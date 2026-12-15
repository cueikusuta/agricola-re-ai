//! Integration tests for C001 / D001 / E004 / E005 vocabulary extensions (Kanban `t_356091d1`).

use agricola_re_ai::farm_accum_vocab_ops::{
    discard_field_grain, is_valid_plow_shape, plow_field_shape, rebuild_fences,
    take_from_accumulations, PlowShape,
};
use agricola_re_ai::model::{
    pasture_border, Animal, Config, Crop, Game, Good, Pasture, Space, Tile,
};

fn new_test_game() -> Game {
    Game::new(Config {
        players: 2,
        seed: 77,
        ..Config::default()
    })
}

#[test]
fn rebuild_fences_reconstructs_within_budget_and_preserves_animals() {
    let mut game = new_test_game();
    // Initial 1-cell pasture at cell 2 (4 fences) holding 2 sheep.
    game.public.players[0].farm[2].tile = Tile::Pasture { id: 0 };
    game.public.players[0].fences = pasture_border(&[2]);
    game.public.players[0].pastures.push(Pasture {
        id: 0,
        cells: vec![2],
        animal: Some(Animal::Sheep),
        quantity: 2,
    });
    // Also place 1 boar as pet.
    game.public.players[0].pet = Some(Animal::Boar);

    // Rebuild into a 2-cell pasture [2, 3] (6 fences = old 4 + 2 <= 4 + 3) + 1-cell pasture [4] (total 8 fences > 7 fails).
    assert!(rebuild_fences(&mut game, 0, &[vec![2, 3], vec![4]], 3, true).is_err());

    // Valid rebuild: [2, 3] (6 fences = +2 <= 3) -> holds 2 sheep + pet holds 1 boar.
    let res = rebuild_fences(&mut game, 0, &[vec![2, 3]], 3, true).expect("valid rebuild");
    assert_eq!(res.old_fences, 4);
    assert_eq!(res.new_fences, 6);
    assert_eq!(res.added_fences, 2);
    assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 2);
    assert_eq!(game.public.players[0].animal_count(Animal::Boar), 1);
    game.validate().expect("game validate after rebuild_fences");
}

#[test]
fn rebuild_fences_fails_closed_if_animals_would_be_lost() {
    let mut game = new_test_game();
    // Two pastures: [2, 3] with 4 sheep, [7] with 2 cattle (total 8 fences).
    for c in [2, 3] {
        game.public.players[0].farm[c].tile = Tile::Pasture { id: 0 };
    }
    game.public.players[0].farm[7].tile = Tile::Pasture { id: 1 };
    let mut edges = pasture_border(&[2, 3]);
    edges.extend(pasture_border(&[7]));
    game.public.players[0].fences = edges;
    game.public.players[0].pastures.push(Pasture {
        id: 0,
        cells: vec![2, 3],
        animal: Some(Animal::Sheep),
        quantity: 4,
    });
    game.public.players[0].pastures.push(Pasture {
        id: 1,
        cells: vec![7],
        animal: Some(Animal::Cattle),
        quantity: 2,
    });
    let before = game.public.players[0].clone();

    // Shrinking to a single 1-cell pasture cannot hold 4 sheep + 2 cattle.
    assert!(rebuild_fences(&mut game, 0, &[vec![2]], 3, true).is_err());
    assert_eq!(game.public.players[0], before);
}

#[test]
fn plow_field_shape_validates_sz_tetromino_and_adjacency() {
    let mut game = new_test_game();
    // Horizontal Z: (0,1)=1, (0,2)=2, (1,2)=7, (1,3)=8
    assert!(is_valid_plow_shape(&[1, 2, 7, 8], PlowShape::ZigzagSZ));
    // Vertical S: (0,2)=2, (1,2)=7, (1,3)=8, (2,3)=13
    assert!(is_valid_plow_shape(&[2, 7, 8, 13], PlowShape::ZigzagSZ));
    // Straight line is not S/Z.
    assert!(!is_valid_plow_shape(&[1, 2, 3, 4], PlowShape::ZigzagSZ));

    let plowed =
        plow_field_shape(&mut game, 0, &[1, 2, 7, 8], PlowShape::ZigzagSZ).expect("initial Z plow");
    assert_eq!(plowed, 4);
    for c in [1, 2, 7, 8] {
        assert!(matches!(
            game.public.players[0].farm[c].tile,
            Tile::Field {
                crop: None,
                remaining: 0
            }
        ));
    }
    // Non-adjacent second shape fails closed (cells 4, 9, 13, 14 isn't even Z; test adjacency with another valid shape).
    // Reset to test adjacency explicitly: field at cell 2 only, try Z at [10, 11, 6, 7] (wait: 7 touches 2),
    // try horizontal S at [11, 12, 7, 8] (7 touches 2). Instead put field at cell 4 and try [6, 7, 10, 11] (no neighbor of 4).
    let mut g2 = new_test_game();
    g2.public.players[0].farm[4].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    assert!(plow_field_shape(&mut g2, 0, &[6, 7, 10, 11], PlowShape::ZigzagSZ).is_err());
    game.validate()
        .expect("game validate after plow_field_shape");
}

#[test]
fn discard_field_grain_updates_field_and_grants_wood() {
    let mut game = new_test_game();
    game.public.players[0].farm[2].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };
    let wood_before = game.public.players[0].supply.wood;

    let rem1 = discard_field_grain(&mut game, 0, 2, 1, Good::Wood, 3).expect("first discard");
    assert_eq!(rem1, 1);
    assert_eq!(game.public.players[0].supply.wood, wood_before + 3);
    assert!(matches!(
        game.public.players[0].farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1
        }
    ));

    let rem2 = discard_field_grain(&mut game, 0, 2, 1, Good::Wood, 3).expect("second discard");
    assert_eq!(rem2, 0);
    assert!(matches!(
        game.public.players[0].farm[2].tile,
        Tile::Field {
            crop: None,
            remaining: 0
        }
    ));

    // Empty field fails closed.
    assert!(discard_field_grain(&mut game, 0, 2, 1, Good::Wood, 3).is_err());
    game.validate()
        .expect("game validate after discard_field_grain");
}

#[test]
fn take_from_accumulations_enforces_distinct_types_and_availability() {
    let mut game = new_test_game();
    game.public.accumulations.insert(Space::Forest, 3);
    game.public.accumulations.insert(Space::ClayPit, 1);
    game.public.accumulations.insert(Space::ReedBank, 0);

    let wood_before = game.public.players[0].supply.wood;
    let clay_before = game.public.players[0].supply.clay;

    // Duplicate good type rejected when distinct_types=true.
    assert!(take_from_accumulations(&mut game, 0, &[Space::Forest, Space::Forest], true).is_err());
    // Empty accumulation rejected atomically.
    assert!(
        take_from_accumulations(&mut game, 0, &[Space::Forest, Space::ReedBank], true).is_err()
    );
    assert_eq!(game.public.accumulations[&Space::Forest], 3);

    // Valid distinct take from Forest (Wood) and ClayPit (Clay).
    let taken = take_from_accumulations(&mut game, 0, &[Space::Forest, Space::ClayPit], true)
        .expect("distinct take");
    assert_eq!(taken, vec![Good::Wood, Good::Clay]);
    assert_eq!(game.public.accumulations[&Space::Forest], 2);
    assert_eq!(game.public.accumulations[&Space::ClayPit], 0);
    assert_eq!(game.public.players[0].supply.wood, wood_before + 1);
    assert_eq!(game.public.players[0].supply.clay, clay_before + 1);
    game.validate()
        .expect("game validate after take_from_accumulations");
}

use agricola_re_ai::cards::{
    card_set_for_game, verified_b_afterworker_simple_cards, verified_band_a_cards,
    verified_band_b_cards, verified_band_d_cards, verified_band_d_three_plus_player_cards,
};
use agricola_re_ai::model::{Animal, Config, Crop, Game, Improvement, Pasture, Tile};

fn setup_game(players: usize, seed: u64, card_ids: &[&str]) -> Game {
    let mut set = card_set_for_game(players, true);
    let existing: std::collections::HashSet<String> =
        set.definitions.iter().map(|c| c.id.clone()).collect();
    set.definitions.extend(
        verified_band_a_cards()
            .into_iter()
            .chain(verified_band_b_cards())
            .chain(verified_b_afterworker_simple_cards())
            .chain(verified_band_d_cards())
            .chain(verified_band_d_three_plus_player_cards())
            .filter(|c| card_ids.contains(&c.id.as_str()) && !existing.contains(&c.id)),
    );
    let mut game = Game::with_cards(
        Config {
            players,
            seed,
            additional_action_space_enabled: false,
        },
        set,
    )
    .expect("game setup");
    for &cid in card_ids {
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|c| c != cid);
        }
        game.cards.undealt.retain(|c| c != cid);
        game.public.players[0].played_cards.push(cid.to_string());
    }
    game
}

#[test]
fn a084_silage_breeds_on_non_harvest_round_using_field_grain() {
    let mut game = setup_game(2, 58901, &["A084"]);
    game.public.round = 2; // non-harvest round
    let p = &mut game.public.players[0];
    p.supply.grain = 0;
    p.farm[2].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };
    p.farm[3].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    p.pastures.push(Pasture {
        id: 0,
        cells: vec![4, 5],
        animal: Some(Animal::Sheep),
        quantity: 2,
    });

    let transition = game
        .run_post_harvest_round_end_stage()
        .expect("A084 offers its option");
    assert!(matches!(
        transition,
        agricola_re_ai::pending::Transition::Paused(_)
    ));
    game.resolve_pending_and_resume(agricola_re_ai::pending::PendingResolution::Custom {
        payload: serde_json::to_value(
            agricola_re_ai::returning_home::ReturningHomeResolution::ChooseOption { index: 0 },
        )
        .unwrap(),
    })
    .expect("A084 option resolves");
    game.dispatch_round_end().expect("round end");

    let p = &game.public.players[0];
    assert_eq!(
        p.pastures[0].quantity, 3,
        "A084 should breed 1 sheep on non-harvest round"
    );
    assert_eq!(
        p.farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        },
        "A084 should allow paying grain from a sown field"
    );
}

#[test]
fn b053_sculpture_course_exchanges_stone_or_wood_on_non_harvest_round_only() {
    let mut game = setup_game(2, 58902, &["B053"]);
    game.public.round = 3; // non-harvest round
    game.public.players[0].supply.wood = 1;
    game.public.players[0].supply.stone = 1;
    game.public.players[0].supply.food = 0;

    game.dispatch_round_end().expect("non-harvest R3");
    assert_eq!(game.public.players[0].supply.stone, 0);
    assert_eq!(game.public.players[0].supply.wood, 1);
    assert_eq!(
        game.public.players[0].supply.food, 4,
        "B053 should prefer 1 stone -> 4 food"
    );

    // Next non-harvest round with only wood left -> 1 wood -> 2 food.
    game.public.round = 5;
    game.dispatch_round_end().expect("non-harvest R5");
    assert_eq!(game.public.players[0].supply.wood, 0);
    assert_eq!(game.public.players[0].supply.food, 6);

    // Harvest round (R4) must NOT trigger B053.
    game.public.round = 4;
    game.public.players[0].supply.stone = 1;
    game.dispatch_round_end().expect("harvest R4");
    assert_eq!(game.public.players[0].supply.stone, 1);
    assert_eq!(game.public.players[0].supply.food, 6);
}

#[test]
fn d064_baking_course_bakes_on_non_harvest_round_only() {
    let mut game = setup_game(2, 58903, &["D064"]);
    game.public.round = 2; // non-harvest round
    let p = &mut game.public.players[0];
    p.improvements.push(Improvement::Fireplace2);
    p.supply.grain = 2;
    p.supply.food = 0;

    game.dispatch_round_end().expect("non-harvest R2");
    assert_eq!(game.public.players[0].supply.grain, 0);
    assert_eq!(
        game.public.players[0].supply.food, 4,
        "D064 should bake 2 grain -> 4 food with Fireplace2"
    );

    // Harvest round (R4) must NOT trigger D064.
    game.public.round = 4;
    game.public.players[0].supply.grain = 1;
    game.dispatch_round_end().expect("harvest R4");
    assert_eq!(game.public.players[0].supply.grain, 1);
    assert_eq!(game.public.players[0].supply.food, 4);
}

#[test]
fn d167_pure_breeder_breeds_free_on_non_harvest_round() {
    let mut game = setup_game(4, 58904, &["D167"]);
    game.public.round = 5; // non-harvest round
    let p = &mut game.public.players[0];
    p.supply.grain = 0;
    p.pastures.push(Pasture {
        id: 0,
        cells: vec![4, 5],
        animal: Some(Animal::Boar),
        quantity: 2,
    });

    game.dispatch_round_end().expect("non-harvest R5");
    assert_eq!(
        game.public.players[0].pastures[0].quantity, 3,
        "D167 should breed 1 boar for free on non-harvest round"
    );
}

#[test]
fn d167_special_breed_counts_as_animal_acquisition_for_a153() {
    let mut game = setup_game(4, 58905, &["D167", "A153"]);
    game.public.round = 5; // non-harvest round
    let p = &mut game.public.players[0];
    p.pastures.push(Pasture {
        id: 0,
        cells: vec![4, 5, 6],
        animal: Some(Animal::Boar),
        quantity: 4,
    });
    assert_eq!(p.animal_count(Animal::Boar), 4);

    game.dispatch_round_end().expect("non-harvest R5");

    let p = &game.public.players[0];
    assert_eq!(
        p.pastures[0].quantity, 5,
        "D167 should breed 1 boar on a non-harvest round"
    );
    assert_eq!(
        p.animal_acquisition_bonus_points, 3,
        "special-breed birth must re-evaluate A153 (5 boars -> +3 VP)"
    );
    assert!(p.animal_acquisition_bonus_fired.contains("A153"));
}

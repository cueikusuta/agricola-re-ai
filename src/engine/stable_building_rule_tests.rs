use super::*;

#[test]
fn farm_expansion_can_build_stable_in_existing_pasture() {
    let mut player = Player::new(0, 0);
    player.supply.wood = 20;
    build_pastures(&mut player, &[vec![14]], None, 0).unwrap();
    player.pastures[0].animal = Some(Animal::Sheep);
    player.pastures[0].quantity = 2;
    let pasture_id = player.pastures[0].id;
    let wood_before = player.supply.wood;

    assert!(stable_site_available(&player, 14));
    assert_eq!(player.pasture_capacity(&player.pastures[0]), 2);
    build_stable(&mut player, 14).unwrap();
    assert_eq!(player.supply.wood, wood_before - 2);
    assert_eq!(player.occupied_stables(), 1);
    assert_eq!(player.pasture_capacity(&player.pastures[0]), 4);
    assert_eq!(player.animal_count(Animal::Sheep), 2);
    assert_eq!(player.farm[14].tile, Tile::Pasture { id: pasture_id });

    let after = player.clone();
    assert!(!stable_site_available(&player, 14));
    assert!(build_stable(&mut player, 14).is_err());
    assert_eq!(player, after);
}

#[test]
fn two_pasture_stables_double_capacity_twice_and_survive_split() {
    let mut player = Player::new(0, 0);
    player.supply.wood = 20;
    build_pastures(&mut player, &[vec![13, 14]], None, 0).unwrap();
    assert_eq!(player.pasture_capacity(&player.pastures[0]), 4);
    build_stable(&mut player, 13).unwrap();
    assert_eq!(player.pasture_capacity(&player.pastures[0]), 8);
    build_stable(&mut player, 14).unwrap();
    assert_eq!(player.pasture_capacity(&player.pastures[0]), 16);
    player.pastures[0].animal = Some(Animal::Sheep);
    player.pastures[0].quantity = 6;

    build_pastures(
        &mut player,
        &[vec![13], vec![14]],
        Some(&[
            PastureOccupancy {
                animal: Some(Animal::Sheep),
                quantity: 3,
            },
            PastureOccupancy {
                animal: Some(Animal::Sheep),
                quantity: 3,
            },
        ]),
        0,
    )
    .unwrap();

    assert_eq!(player.animal_count(Animal::Sheep), 6);
    assert_eq!(player.pastures.len(), 2);
    for pasture in &player.pastures {
        assert_eq!(player.pasture_capacity(pasture), 4);
        assert_eq!(pasture.quantity, 3);
        assert!(player.farm[pasture.cells[0]].stable);
    }
}

#[test]
fn stable_site_rejects_room_field_and_out_of_bounds() {
    let mut player = Player::new(0, 0);
    player.supply.wood = 20;
    player.farm[14].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    for i in [0, 14, FARM_CELLS] {
        assert!(!stable_site_available(&player, i));
        let before = player.clone();
        assert!(build_stable(&mut player, i).is_err());
        assert_eq!(player, before);
    }
}

#[test]
fn pasture_stable_is_legal_through_action_validation_and_hints() {
    let mut game = Game::new(Config::default());
    let active = game.public.active_player;
    game.public.players[active].supply.wood = 20;
    build_pastures(&mut game.public.players[active], &[vec![14]], None, 0).unwrap();
    game.public.players[active].supply.wood = 2;
    let action = Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: vec![],
            stables: vec![14],
        },
    };

    assert!(game.available_spaces().contains(&Space::FarmExpansion));
    assert!(game
        .detail_hints(Space::FarmExpansion)
        .stable_cells
        .contains(&14));
    game.validate_action(&action).unwrap();
    game.apply(action).unwrap();
    let player = &game.public.players[active];
    assert_eq!(player.supply.wood, 0);
    assert!(player.farm[14].stable);
    assert_eq!(player.pasture_capacity(&player.pastures[0]), 4);
}

#[test]
fn previously_built_unfenced_stable_can_later_be_fenced() {
    let mut player = Player::new(0, 0);
    player.supply.wood = 20;
    build_stable(&mut player, 14).unwrap();
    assert_eq!(player.occupied_stables(), 1);
    build_pastures(&mut player, &[vec![14]], None, 0).unwrap();
    assert!(player.farm[14].stable);
    assert!(matches!(player.farm[14].tile, Tile::Pasture { .. }));
    assert_eq!(player.pasture_capacity(&player.pastures[0]), 4);
}

#[test]
fn existing_stable_does_not_count_as_empty_room_or_field_site() {
    let mut player = Player::new(0, 0);
    player.supply.wood = 20;
    player.supply.reed = 10;
    build_stable(&mut player, 14).unwrap();
    assert!(build_room(&mut player, 14).is_err());
    assert!(plow(&mut player, 14).is_err());
}

use agricola_re_ai::farm_geometry::{
    between_room_capacity, between_room_gaps_count, discard_last_field_good_and_sow,
    eligible_out_of_phase_breed_animals, gain_begging_markers,
    gain_grain_without_removing_from_field, has_adjacent_unused_spaces_at_least,
    is_orthogonally_adjacent_to, is_zigzag_s_z_tetromino, largest_connected_unused_component,
    swap_major_improvement, unused_spaces_adjacent_to_house, validate_out_of_phase_breed_selection,
    FarmFeatureKind, OutOfPhaseBreedSpec, CRAFT_MAJOR_IMPROVEMENTS,
};
use agricola_re_ai::model::{Animal, Config, Crop, Game, Improvement, Pasture, Tile};

#[test]
fn farm_geometry_adjacency_unused_components_zigzag_and_room_gaps() {
    let mut game = Game::new(Config::default());
    let p = &mut game.public.players[0];
    // Initial rooms are cells 0 and 5 (col 0, row 0 and row 1) -> 1 room gap.
    assert_eq!(between_room_gaps_count(p), 1);
    assert_eq!(between_room_capacity(p, 2), 2); // D148: 2 sheep per gap

    // Add a 3rd room at cell 1 (adjacent to cell 0) -> 2 gaps (0-5, 0-1).
    p.farm[1].tile = Tile::Room;
    assert_eq!(between_room_gaps_count(p), 2);
    assert_eq!(between_room_capacity(p, 2), 4);

    // Unused cells adjacent to rooms {0, 1, 5} are {2, 6, 10}.
    assert!(is_orthogonally_adjacent_to(p, 2, FarmFeatureKind::Room));
    assert!(!is_orthogonally_adjacent_to(p, 14, FarmFeatureKind::Room));
    assert_eq!(unused_spaces_adjacent_to_house(p), vec![2, 6, 10]);

    // 12 remaining cells are all connected unused spaces.
    assert_eq!(largest_connected_unused_component(p), 12);
    assert!(has_adjacent_unused_spaces_at_least(p, 12));
    assert!(!has_adjacent_unused_spaces_at_least(p, 13));

    // D001 ジグザグ鍬: horizontal S, horizontal Z, vertical S, vertical Z
    assert!(is_zigzag_s_z_tetromino(&[1, 2, 5, 6])); // horiz S
    assert!(is_zigzag_s_z_tetromino(&[0, 1, 6, 7])); // horiz Z
    assert!(is_zigzag_s_z_tetromino(&[0, 5, 6, 11])); // vert S
    assert!(is_zigzag_s_z_tetromino(&[1, 5, 6, 10])); // vert Z
                                                      // Non-zigzag shapes rejected (2x2 square, straight line, 3 cells)
    assert!(!is_zigzag_s_z_tetromino(&[0, 1, 5, 6]));
    assert!(!is_zigzag_s_z_tetromino(&[0, 1, 2, 3]));
    assert!(!is_zigzag_s_z_tetromino(&[0, 1, 2]));
}

#[test]
fn special_field_ops_discard_last_and_sow_and_non_removing_grain_gain() {
    let mut game = Game::new(Config::default());
    let p = &mut game.public.players[0];
    p.supply.vegetable = 1;
    p.supply.grain = 0;
    p.farm[2].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 1,
    };

    // E112 穀物泥棒: gain 1 grain without decrementing field remaining
    gain_grain_without_removing_from_field(p, 2, 1).unwrap();
    assert_eq!(p.supply.grain, 1);
    assert_eq!(
        p.farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1
        }
    );

    // D070/D071: discard last grain (remaining == 1) and sow vegetable
    let discarded = discard_last_field_good_and_sow(p, 2, Crop::Vegetable, false).unwrap();
    assert_eq!(discarded, Crop::Grain);
    assert_eq!(p.supply.vegetable, 0);
    assert_eq!(
        p.farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 2
        }
    );

    // Rejects when remaining != 1
    assert!(discard_last_field_good_and_sow(p, 2, Crop::Grain, false).is_err());
}

#[test]
fn out_of_phase_breeding_major_swap_and_begging_markers() {
    let mut game = Game::new(Config::default());
    let p = &mut game.public.players[0];
    p.pastures.push(Pasture {
        id: 1,
        cells: vec![2, 3],
        animal: Some(Animal::Sheep),
        quantity: 2,
    });
    p.pastures.push(Pasture {
        id: 2,
        cells: vec![7, 8],
        animal: Some(Animal::Boar),
        quantity: 1,
    });

    let spec = OutOfPhaseBreedSpec::any_species(1);
    assert_eq!(
        eligible_out_of_phase_breed_animals(p, &spec),
        vec![Animal::Sheep]
    );
    assert!(validate_out_of_phase_breed_selection(p, &spec, &[Animal::Sheep]).is_ok());
    assert!(validate_out_of_phase_breed_selection(p, &spec, &[Animal::Boar]).is_err());
    assert!(
        validate_out_of_phase_breed_selection(p, &spec, &[Animal::Sheep, Animal::Boar]).is_err()
    );

    // D027/D085/E159 begging marker gain
    gain_begging_markers(p, 2);
    assert_eq!(p.begging, 2);

    // B015 工作台: swap Joinery <-> Pottery within CRAFT_MAJOR_IMPROVEMENTS
    game.public.players[0]
        .improvements
        .push(Improvement::Joinery);
    game.public
        .improvement_market
        .retain(|&imp| imp != Improvement::Joinery);
    swap_major_improvement(
        &mut game.public,
        0,
        Improvement::Joinery,
        Improvement::Pottery,
        Some(&CRAFT_MAJOR_IMPROVEMENTS),
    )
    .unwrap();
    assert!(game.public.players[0]
        .improvements
        .contains(&Improvement::Pottery));
    assert!(game
        .public
        .improvement_market
        .contains(&Improvement::Joinery));
    // Rejects swapping outside craft pool
    assert!(swap_major_improvement(
        &mut game.public,
        0,
        Improvement::Pottery,
        Improvement::Well,
        Some(&CRAFT_MAJOR_IMPROVEMENTS),
    )
    .is_err());
}

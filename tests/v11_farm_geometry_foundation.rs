use agricola_re_ai::breeding::BirthDestination;
use agricola_re_ai::cards::verified_basic_card_set;
use agricola_re_ai::farm_geometry::{
    add_crop_to_matching_fields, adjacent_room_gaps, all_non_house_adjacent_cells_used,
    are_orthogonally_adjacent, can_breed_out_of_phase, cell_coords, connected_components,
    coords_to_cell, cultivated_field_cells, discard_last_crop_and_sow, empty_field_cells,
    execute_out_of_phase_breeding, field_components, field_l_trominoes, field_zigzag_tetrominoes,
    fields_with_crop, fields_with_exact_remaining, find_out_of_phase_birth_destination,
    grant_begging_cards, harvest_fields_without_depleting, has_adjacent_unused_pair,
    has_isolated_l_shaped_fields, has_l_shaped_fields, has_zigzag_fields, indoor_room_gap_capacity,
    is_empty_field_cell, is_field_cell, is_l_tromino, is_room_cell, is_unused_cell,
    is_zigzag_tetromino, orthogonal_neighbors, place_crop_on_empty_field, room_components,
    rooms_adjacent_to_pasture, sow_into_specific_field, swap_major_improvement,
    unused_cells_adjacent_to_house, unused_components, zigzag_completion_candidates, HarvestYield,
    FARM_COLS, FARM_ROWS,
};
use agricola_re_ai::model::{
    Animal, Config, Crop, Game, Improvement, Pasture, Player, Tile, FARM_CELLS, LOG_VERSION,
};

#[test]
fn grid_coordinates_and_orthogonal_neighbors_handle_boundaries() {
    assert_eq!(FARM_ROWS, 3);
    assert_eq!(FARM_COLS, 5);
    assert_eq!(FARM_ROWS * FARM_COLS, FARM_CELLS);

    assert_eq!(cell_coords(0), Some((0, 0)));
    assert_eq!(cell_coords(7), Some((1, 2)));
    assert_eq!(cell_coords(14), Some((2, 4)));
    assert_eq!(cell_coords(15), None);

    assert_eq!(coords_to_cell(0, 0), Some(0));
    assert_eq!(coords_to_cell(1, 2), Some(7));
    assert_eq!(coords_to_cell(2, 4), Some(14));
    assert_eq!(coords_to_cell(3, 0), None);
    assert_eq!(coords_to_cell(0, 5), None);

    // Corners
    assert_eq!(orthogonal_neighbors(0), vec![1, 5]);
    assert_eq!(orthogonal_neighbors(4), vec![3, 9]);
    assert_eq!(orthogonal_neighbors(10), vec![5, 11]);
    assert_eq!(orthogonal_neighbors(14), vec![9, 13]);
    // Interior
    assert_eq!(orthogonal_neighbors(7), vec![2, 6, 8, 12]);
    // Out-of-bounds
    assert!(orthogonal_neighbors(15).is_empty());
    assert!(orthogonal_neighbors(99).is_empty());

    // Adjacency does not wrap across row boundaries (cell 4 and cell 5 are NOT adjacent).
    assert!(are_orthogonally_adjacent(0, 1));
    assert!(are_orthogonally_adjacent(0, 5));
    assert!(!are_orthogonally_adjacent(4, 5));
    assert!(!are_orthogonally_adjacent(0, 6));
    assert!(!are_orthogonally_adjacent(14, 15));
}

#[test]
fn connected_components_and_b031_b038_house_adjacent_unused_queries() {
    let mut p = Player::new(0, 0);
    // Starting farm has rooms at 0 and 5.
    assert!(is_room_cell(&p, 0));
    assert!(is_room_cell(&p, 5));
    assert!(is_unused_cell(&p, 1));
    assert_eq!(room_components(&p), vec![vec![0, 5]]);
    assert!(field_components(&p).is_empty());
    assert_eq!(unused_components(&p).len(), 1);
    assert!(has_adjacent_unused_pair(&p));

    // Unused cells adjacent to rooms {0, 5} are {1, 6, 10}.
    assert_eq!(unused_cells_adjacent_to_house(&p), vec![1, 6, 10]);
    assert!(!all_non_house_adjacent_cells_used(&p));

    // Unfenced stable counts as a used cell, not unused.
    p.farm[1].stable = true;
    assert!(!is_unused_cell(&p, 1));
    assert_eq!(unused_cells_adjacent_to_house(&p), vec![6, 10]);

    // Fill every non-house-adjacent cell with fields; leave only 6 and 10 unused.
    for (cell, farm_cell) in p.farm.iter_mut().enumerate().take(FARM_CELLS) {
        if !matches!(cell, 0 | 5 | 1 | 6 | 10) {
            farm_cell.tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
        }
    }
    assert!(all_non_house_adjacent_cells_used(&p));
    // Cells 6 and 10 are diagonal, not orthogonally adjacent.
    assert_eq!(unused_components(&p), vec![vec![6], vec![10]]);
    assert!(!has_adjacent_unused_pair(&p));

    // Connected components deduplicate and ignore out-of-bounds entries.
    assert_eq!(
        connected_components(&[2, 2, 3, 10, 15, 99, 11]),
        vec![vec![2, 3], vec![10, 11]]
    );
}

#[test]
fn indoor_room_gaps_and_room_pasture_adjacency_match_d148() {
    let mut p = Player::new(0, 0);
    // 2 starting rooms at (0,0)=0 and (1,0)=5 -> 1 gap -> 2 sheep.
    assert_eq!(adjacent_room_gaps(&p), vec![(0, 5)]);
    assert_eq!(indoor_room_gap_capacity(&p, 2), 2);

    // 3 rooms linear: 0, 5, 10 -> 2 gaps -> 4 sheep.
    p.farm[10].tile = Tile::Room;
    assert_eq!(adjacent_room_gaps(&p), vec![(0, 5), (5, 10)]);
    assert_eq!(indoor_room_gap_capacity(&p, 2), 4);

    // 2x2 square: 0, 1, 5, 6 (clear 10) -> 4 gaps -> 8 sheep.
    p.farm[10].tile = Tile::Empty;
    p.farm[1].tile = Tile::Room;
    p.farm[6].tile = Tile::Room;
    assert_eq!(adjacent_room_gaps(&p), vec![(0, 1), (0, 5), (1, 6), (5, 6)]);
    assert_eq!(indoor_room_gap_capacity(&p, 2), 8);

    // Pasture adjacent to room cells 1 and 6.
    p.farm[2].tile = Tile::Pasture { id: 0 };
    assert_eq!(rooms_adjacent_to_pasture(&p), vec![1]);

    // Isolated rooms -> 0 gaps.
    let mut isolated = Player::new(0, 0);
    isolated.farm[5].tile = Tile::Empty;
    isolated.farm[14].tile = Tile::Room;
    assert!(adjacent_room_gaps(&isolated).is_empty());
    assert_eq!(indoor_room_gap_capacity(&isolated, 2), 0);
}

#[test]
fn field_shape_predicates_detect_l_tromino_and_zigzag_tetrominoes() {
    // All 4 L-tromino rotations inside top-left 2x2 block {0, 1, 5, 6}.
    assert!(is_l_tromino(&[0, 1, 5]));
    assert!(is_l_tromino(&[0, 1, 6]));
    assert!(is_l_tromino(&[0, 5, 6]));
    assert!(is_l_tromino(&[1, 5, 6]));

    // Reject straight lines, disconnected triples, duplicates, wrong lengths.
    assert!(!is_l_tromino(&[0, 1, 2]));
    assert!(!is_l_tromino(&[0, 5, 10]));
    assert!(!is_l_tromino(&[0, 1, 14]));
    assert!(!is_l_tromino(&[0, 0, 1]));
    assert!(!is_l_tromino(&[0, 1]));
    assert!(!is_l_tromino(&[14, 15, 16]));

    // All 4 S/Z zigzag tetromino orientations.
    assert!(is_zigzag_tetromino(&[1, 2, 7, 8])); // horizontal Z
    assert!(is_zigzag_tetromino(&[2, 3, 6, 7])); // horizontal S
    assert!(is_zigzag_tetromino(&[1, 6, 7, 12])); // vertical Z
    assert!(is_zigzag_tetromino(&[2, 6, 7, 11])); // vertical S

    // Reject T, O, L, I tetrominoes and disconnected sets.
    assert!(!is_zigzag_tetromino(&[1, 2, 3, 7])); // T
    assert!(!is_zigzag_tetromino(&[1, 2, 6, 7])); // O (2x2)
    assert!(!is_zigzag_tetromino(&[1, 2, 3, 6])); // L
    assert!(!is_zigzag_tetromino(&[1, 2, 3, 4])); // I
    assert!(!is_zigzag_tetromino(&[1, 2, 8, 9])); // disconnected

    // D001 Zigzag Hoe scenario: player has L-tromino at {2, 7, 8}.
    let mut p = Player::new(0, 0);
    for c in [2, 7, 8] {
        p.farm[c].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
    }
    assert!(is_field_cell(&p, 2));
    assert!(is_empty_field_cell(&p, 2));
    assert!(has_l_shaped_fields(&p));
    assert!(has_isolated_l_shaped_fields(&p));
    assert_eq!(field_l_trominoes(&p), vec![[2, 7, 8]]);
    assert!(!has_zigzag_fields(&p));

    // Completing cells for {2, 7, 8}:
    // - cell 1 gives {1, 2, 7, 8} (horizontal Z)
    // - cell 13 gives {2, 7, 8, 13} (vertical Z)
    assert_eq!(zigzag_completion_candidates(&p), vec![1, 13]);

    // Plow cell 13 -> now has a zigzag tetromino and no longer an isolated 3-field L.
    p.farm[13].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    assert!(has_zigzag_fields(&p));
    assert_eq!(field_zigzag_tetrominoes(&p), vec![[2, 7, 8, 13]]);
    assert!(has_l_shaped_fields(&p));
    assert!(!has_isolated_l_shaped_fields(&p));
}

#[test]
fn special_field_ops_sow_discard_resow_non_depleting_harvest_and_add_crops() {
    let mut p = Player::new(0, 0);
    p.supply.grain = 2;
    p.supply.vegetable = 2;
    p.farm[2].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    p.farm[3].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    p.farm[4].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    p.vegetable_only_fields.insert(4);

    // Mandatory immediate sow (D008).
    assert!(sow_into_specific_field(&mut p, 4, Crop::Grain).is_err());
    assert_eq!(p.supply.grain, 2); // atomic on error
    sow_into_specific_field(&mut p, 2, Crop::Grain).unwrap();
    assert_eq!(p.supply.grain, 1);
    assert_eq!(
        p.farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3
        }
    );
    sow_into_specific_field(&mut p, 4, Crop::Vegetable).unwrap();
    assert_eq!(p.supply.vegetable, 1);
    assert_eq!(
        p.farm[4].tile,
        Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 2
        }
    );

    // Reject sowing into already planted, non-field, or out-of-bounds cell.
    assert!(sow_into_specific_field(&mut p, 2, Crop::Grain).is_err());
    assert!(sow_into_specific_field(&mut p, 0, Crop::Grain).is_err());
    assert!(sow_into_specific_field(&mut p, 15, Crop::Grain).is_err());

    // Place crop directly on empty field without spending supply.
    place_crop_on_empty_field(&mut p, 3, Crop::Vegetable, 1).unwrap();
    assert_eq!(p.supply.vegetable, 1);
    assert_eq!(fields_with_crop(&p, Crop::Vegetable), vec![3, 4]);
    assert_eq!(fields_with_exact_remaining(&p, 1), vec![3]);
    assert_eq!(cultivated_field_cells(&p), vec![2, 3, 4]);
    assert!(empty_field_cells(&p).is_empty());

    // D070: add 1 vegetable to up to 2 vegetable fields.
    assert_eq!(
        add_crop_to_matching_fields(&mut p, &[3, 4], Crop::Vegetable, 1).unwrap(),
        2
    );
    assert_eq!(
        p.farm[3].tile,
        Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 2
        }
    );
    assert_eq!(
        p.farm[4].tile,
        Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 3
        }
    );
    // Reject mismatched crop / duplicates / zero amount atomically.
    assert!(add_crop_to_matching_fields(&mut p, &[2, 3], Crop::Vegetable, 1).is_err());
    assert!(add_crop_to_matching_fields(&mut p, &[3, 3], Crop::Vegetable, 1).is_err());
    assert!(add_crop_to_matching_fields(&mut p, &[3], Crop::Vegetable, 0).is_err());

    // Non-depleting harvest (all cultivated fields).
    let before_tiles = (p.farm[2].tile, p.farm[3].tile, p.farm[4].tile);
    let y = harvest_fields_without_depleting(&mut p, None).unwrap();
    assert_eq!(
        y,
        HarvestYield {
            grain: 1,
            vegetable: 2
        }
    );
    assert_eq!(p.supply.grain, 2);
    assert_eq!(p.supply.vegetable, 3);
    assert_eq!(
        (p.farm[2].tile, p.farm[3].tile, p.farm[4].tile),
        before_tiles
    );

    // Non-depleting harvest on explicit subset and error cases.
    let y_sub = harvest_fields_without_depleting(&mut p, Some(&[2])).unwrap();
    assert_eq!(
        y_sub,
        HarvestYield {
            grain: 1,
            vegetable: 0
        }
    );
    assert!(harvest_fields_without_depleting(&mut p, Some(&[2, 2])).is_err());
    assert!(harvest_fields_without_depleting(&mut p, Some(&[0])).is_err());

    // D071 / E070: discard last 1 crop and sow new crop.
    // Field 2 currently has 3 grain -> must reject!
    assert!(discard_last_crop_and_sow(&mut p, 2, Crop::Vegetable).is_err());
    // Set field 2 to 1 grain remaining.
    p.farm[2].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 1,
    };
    let grain_before = p.supply.grain;
    let veg_before = p.supply.vegetable;
    let discarded = discard_last_crop_and_sow(&mut p, 2, Crop::Vegetable).unwrap();
    assert_eq!(discarded, Crop::Grain);
    // Discarded crop is NOT returned to player supply; 1 vegetable was spent.
    assert_eq!(p.supply.grain, grain_before);
    assert_eq!(p.supply.vegetable, veg_before - 1);
    assert_eq!(
        p.farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 2
        }
    );

    // Insufficient supply for resow leaves the 1-crop field untouched (atomic).
    p.farm[2].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };
    p.supply.grain = 0;
    assert!(discard_last_crop_and_sow(&mut p, 2, Crop::Grain).is_err());
    assert_eq!(
        p.farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1
        }
    );
}

#[test]
fn out_of_phase_breeding_respects_threshold_and_capacity() {
    let mut p = Player::new(0, 0);
    // 1 sheep only -> cannot breed.
    p.pet = Some(Animal::Sheep);
    assert!(!can_breed_out_of_phase(&p, Animal::Sheep));
    assert!(execute_out_of_phase_breeding(&mut p, Animal::Sheep, None).is_err());

    // 2 sheep in a 1-cell pasture (capacity 2) and pet occupied -> no capacity!
    p.pastures.push(Pasture {
        id: 0,
        cells: vec![12],
        animal: Some(Animal::Sheep),
        quantity: 2,
    });
    p.farm[12].tile = Tile::Pasture { id: 0 };
    assert!(!can_breed_out_of_phase(&p, Animal::Sheep));
    assert!(execute_out_of_phase_breeding(&mut p, Animal::Sheep, None).is_err());
    assert!(
        execute_out_of_phase_breeding(&mut p, Animal::Sheep, Some(BirthDestination::Discard))
            .is_err()
    );

    // Add an unfenced stable at cell 14 -> now eligible and auto-selects Stable(14).
    p.farm[14].stable = true;
    assert!(can_breed_out_of_phase(&p, Animal::Sheep));
    assert_eq!(
        find_out_of_phase_birth_destination(&p, Animal::Sheep),
        Some(BirthDestination::Stable(14))
    );
    let dest = execute_out_of_phase_breeding(&mut p, Animal::Sheep, None).unwrap();
    assert_eq!(dest, BirthDestination::Stable(14));
    assert_eq!(p.farm[14].stable_animal, Some(Animal::Sheep));
    assert_eq!(p.animal_count(Animal::Sheep), 4);

    // Add a 2-cell empty pasture -> can breed into explicit Pasture(1).
    p.pastures.push(Pasture {
        id: 1,
        cells: vec![8, 9],
        animal: None,
        quantity: 0,
    });
    p.farm[8].tile = Tile::Pasture { id: 1 };
    p.farm[9].tile = Tile::Pasture { id: 1 };
    let dest2 =
        execute_out_of_phase_breeding(&mut p, Animal::Sheep, Some(BirthDestination::Pasture(1)))
            .unwrap();
    assert_eq!(dest2, BirthDestination::Pasture(1));
    assert_eq!(p.pastures[1].animal, Some(Animal::Sheep));
    assert_eq!(p.pastures[1].quantity, 1);

    // Wrong-species pasture is rejected.
    p.farm[13].stable = true;
    p.farm[13].stable_animal = Some(Animal::Boar);
    p.farm[11].stable = true;
    p.farm[11].stable_animal = Some(Animal::Boar);
    assert!(execute_out_of_phase_breeding(
        &mut p,
        Animal::Boar,
        Some(BirthDestination::Pasture(1))
    )
    .is_err());
}

#[test]
fn major_improvement_swap_and_begging_card_grants() {
    let mut game = Game::new(Config {
        seed: 7,
        ..Config::default()
    });
    // Move Fireplace2 from market to player 0.
    let fp_pos = game
        .public
        .improvement_market
        .iter()
        .position(|&i| i == Improvement::Fireplace2)
        .unwrap();
    game.public.improvement_market.remove(fp_pos);
    game.public.players[0]
        .improvements
        .push(Improvement::Fireplace2);

    let total_before =
        game.public.improvement_market.len() + game.public.players[0].improvements.len();

    // Invalid swaps fail atomically.
    assert!(
        swap_major_improvement(&mut game, 99, Improvement::Fireplace2, Improvement::Well).is_err()
    );
    assert!(swap_major_improvement(
        &mut game,
        0,
        Improvement::Fireplace2,
        Improvement::Fireplace2
    )
    .is_err());
    assert!(
        swap_major_improvement(&mut game, 0, Improvement::ClayOven, Improvement::Well).is_err()
    );
    assert!(
        swap_major_improvement(&mut game, 1, Improvement::Fireplace2, Improvement::Well).is_err()
    );

    // Valid swap: player 0 returns Fireplace2 and takes Well.
    swap_major_improvement(&mut game, 0, Improvement::Fireplace2, Improvement::Well).unwrap();
    assert!(game.public.players[0]
        .improvements
        .contains(&Improvement::Well));
    assert!(!game.public.players[0]
        .improvements
        .contains(&Improvement::Fireplace2));
    assert!(game
        .public
        .improvement_market
        .contains(&Improvement::Fireplace2));
    assert!(!game.public.improvement_market.contains(&Improvement::Well));
    assert_eq!(
        game.public.improvement_market.len() + game.public.players[0].improvements.len(),
        total_before
    );

    // Taking Well again fails because it is no longer in the market.
    assert!(swap_major_improvement(&mut game, 0, Improvement::Well, Improvement::Well).is_err());

    // Direct begging card grants.
    let p = &mut game.public.players[0];
    assert_eq!(p.begging, 0);
    assert_eq!(grant_begging_cards(p, 2).unwrap(), 2);
    assert_eq!(grant_begging_cards(p, 1).unwrap(), 3);
    assert_eq!(p.begging, 3);
    p.begging = u32::MAX;
    assert!(grant_begging_cards(p, 1).is_err());
    assert_eq!(p.begging, u32::MAX);
}

#[test]
fn preserves_log_version_5_state_hash_and_verified_basic_card_set_invariance() {
    assert_eq!(LOG_VERSION, 5);

    let game = Game::new(Config {
        seed: 42,
        ..Config::default()
    });
    let hash_before = game.state_hash();
    let json_before = serde_json::to_string(&game.public).unwrap();

    // Pure geometry queries never affect state or serialization.
    let p0 = &game.public.players[0];
    assert_eq!(adjacent_room_gaps(p0).len(), 1);
    assert_eq!(unused_cells_adjacent_to_house(p0), vec![1, 6, 10]);
    assert!(!has_l_shaped_fields(p0));
    assert!(!has_zigzag_fields(p0));

    assert_eq!(game.state_hash(), hash_before);
    assert_eq!(serde_json::to_string(&game.public).unwrap(), json_before);

    // verified_basic_card_set(2) remains unchanged from origin/main (59 cards)
    // and contains no newly registered needs_resolution V11 cards.
    let card_set = verified_basic_card_set(2).unwrap();
    assert_eq!(card_set.definitions.len(), 59);
    for excluded in ["D001", "D008", "D070", "D071", "D167", "E070", "E159"] {
        assert!(
            !card_set.definitions.iter().any(|c| c.id == excluded),
            "needs_resolution card {excluded} must not be in verified_basic_card_set(2)"
        );
    }
}

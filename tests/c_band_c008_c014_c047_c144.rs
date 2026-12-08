//! End-to-end Rust scenario tests for C-band cards:
//! - C008 植物性肥料 (Plant Fertilizer)
//! - C014 わら葺き屋根 (Straw-Thatched Roof)
//! - C047 園芸用熊手 (Garden Claw)
//! - C144 葦屋根の改装業者 (Reed Roof Renovator)

use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Crop, Game, House, RoundCard, Space, Tile};

fn game_with_card_in_seat0(players: usize, seed: u64, card_id: &str) -> Game {
    let set = card_set_for_game(players, true);
    let target_kind = set
        .definition(card_id)
        .unwrap_or_else(|| panic!("{card_id} must be in card_set_for_game({players}, true)"))
        .kind;
    let occs: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::Occupation && c.id != card_id)
        .map(|c| c.id.clone())
        .collect();
    let minors: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::MinorImprovement && c.id != card_id)
        .map(|c| c.id.clone())
        .collect();
    let mut hands = vec![Vec::<String>::new(); players];
    let mut oi = 0usize;
    let mut mi = 0usize;
    for seat in 0..players {
        let need_occ = if seat == 0 && target_kind == CardKind::Occupation {
            6
        } else {
            7
        };
        let need_minor = if seat == 0 && target_kind == CardKind::MinorImprovement {
            6
        } else {
            7
        };
        if seat == 0 {
            hands[0].push(card_id.to_string());
        }
        for _ in 0..need_occ {
            hands[seat].push(occs[oi].clone());
            oi += 1;
        }
        for _ in 0..need_minor {
            hands[seat].push(minors[mi].clone());
            mi += 1;
        }
    }
    let mut game = Game::with_cards_and_hands(
        Config {
            players,
            seed,
            ..Config::default()
        },
        set,
        hands,
    )
    .expect("construct game with custom hand");
    game.public.start_player = 0;
    game.public.active_player = 0;
    game
}

/// Find a seed where `target_space` is already revealed in round 1 (or force it).
fn ensure_space_available(game: &mut Game, space: Space) {
    let round_card = match space {
        Space::MajorImprovement => Some(RoundCard::MajorImprovement),
        Space::HouseRedevelopment => Some(RoundCard::HouseRedevelopment),
        Space::FarmRedevelopment => Some(RoundCard::FarmRedevelopment),
        _ => None,
    };
    if let Some(rc) = round_card {
        if !game.public.revealed.contains(&rc) {
            if let Some(pos) = game.hidden_round_deck.iter().position(|&c| c == rc) {
                game.hidden_round_deck.remove(pos);
            }
            game.public.revealed.push(rc);
            game.public.round = game.public.revealed.len() as u8;
        }
    }
}

// ============================================================================
// C008 植物性肥料 (Plant Fertilizer)
// ============================================================================

#[test]
fn c008_adds_one_same_crop_to_single_good_fields_and_passes_left() {
    let mut game = game_with_card_in_seat0(3, 7, "C008");
    ensure_space_available(&mut game, Space::MajorImprovement);

    {
        let p = &mut game.public.players[0];
        // Field with 1 grain -> should become 2 grain
        p.farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        // Field with 1 vegetable -> should become 2 vegetable
        p.farm[2].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        // Field with 2 grain -> untouched (not == 1)
        p.farm[3].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        // Empty field -> untouched
        p.farm[4].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
    }

    let action = Action {
        space: Space::MajorImprovement,
        detail: Detail::PlayMinor {
            card_id: "C008".into(),
        },
    };
    game.validate_action(&action).unwrap();
    game.apply(action).unwrap();

    let owner = &game.public.players[0];
    assert_eq!(
        owner.farm[1].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2
        }
    );
    assert_eq!(
        owner.farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 2
        }
    );
    assert_eq!(
        owner.farm[3].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2
        }
    );
    assert_eq!(
        owner.farm[4].tile,
        Tile::Field {
            crop: None,
            remaining: 0
        }
    );
    // Pass left in 3-player game: left neighbor of seat 0 is seat 2.
    assert!(!owner.played_cards.iter().any(|c| c == "C008"));
    assert!(game.cards.hands[2].iter().any(|c| c == "C008"));
    assert!(!game.cards.hands[0].iter().any(|c| c == "C008"));
}

#[test]
fn c008_zero_single_good_fields_is_playable_and_passes_left() {
    let mut game = game_with_card_in_seat0(2, 7, "C008");
    ensure_space_available(&mut game, Space::MajorImprovement);

    {
        let p = &mut game.public.players[0];
        p.farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3,
        };
        p.farm[2].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
    }

    let action = Action {
        space: Space::MajorImprovement,
        detail: Detail::PlayMinor {
            card_id: "C008".into(),
        },
    };
    game.apply(action).unwrap();

    let owner = &game.public.players[0];
    assert_eq!(
        owner.farm[1].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3
        }
    );
    assert_eq!(
        owner.farm[2].tile,
        Tile::Field {
            crop: None,
            remaining: 0
        }
    );
    assert!(!owner.played_cards.iter().any(|c| c == "C008"));
    assert!(game.cards.hands[1].iter().any(|c| c == "C008"));
}

#[test]
fn c008_adds_one_stone_to_single_stone_field() {
    let mut game = game_with_card_in_seat0(2, 7, "C008");
    ensure_space_available(&mut game, Space::MajorImprovement);

    {
        let p = &mut game.public.players[0];
        p.farm[1].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p.farm[1].field_stones = 1;
        p.farm[2].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p.farm[2].field_stones = 2;
    }

    game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::PlayMinor {
            card_id: "C008".into(),
        },
    })
    .unwrap();

    assert_eq!(game.public.players[0].farm[1].field_stones, 2);
    assert_eq!(game.public.players[0].farm[2].field_stones, 2);
}

// ============================================================================
// C014 わら葺き屋根 (Straw-Thatched Roof)
// ============================================================================

#[test]
fn c014_requires_three_grain_fields_and_awards_one_point() {
    let mut game = game_with_card_in_seat0(2, 7, "C014");
    ensure_space_available(&mut game, Space::MajorImprovement);

    // 2 grain fields + 1 vegetable field -> prerequisite fails
    {
        let p = &mut game.public.players[0];
        p.farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        p.farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        p.farm[3].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
    }
    let play_c014 = Action {
        space: Space::MajorImprovement,
        detail: Detail::PlayMinor {
            card_id: "C014".into(),
        },
    };
    assert!(game.validate_action(&play_c014).is_err());

    // Add 3rd grain field -> legal
    game.public.players[0].farm[4].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 3,
    };
    game.validate_action(&play_c014).unwrap();
    game.apply(play_c014).unwrap();

    let owner = &game.public.players[0];
    assert!(owner.played_cards.iter().any(|c| c == "C014"));
    assert_eq!(owner.card_points, 1);
    assert_eq!(owner.room_reed_discount, 2);
    assert_eq!(owner.renovation_reed_discount, 1);
}

#[test]
fn c014_room_building_and_renovation_require_zero_reed() {
    let mut game = game_with_card_in_seat0(2, 7, "C014");
    ensure_space_available(&mut game, Space::MajorImprovement);
    ensure_space_available(&mut game, Space::HouseRedevelopment);

    // Give seat 0 three grain fields, 5 wood, 3 clay, 0 reed.
    {
        let p = &mut game.public.players[0];
        for idx in [12, 13, 14] {
            p.farm[idx].tile = Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 2,
            };
        }
        p.supply.wood = 5;
        p.supply.clay = 3;
        p.supply.reed = 0;
    }

    // Play C014 on MajorImprovement (seat 0).
    game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::PlayMinor {
            card_id: "C014".into(),
        },
    })
    .unwrap();

    // Seat 1 takes a dummy action (DayLaborer).
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap();

    // Seat 0 builds a wooden room on cell 1 (adjacent to room at 0) with 0 reed.
    assert_eq!(game.public.players[0].supply.reed, 0);
    assert_eq!(game.public.players[0].rooms(), 2);
    let build_room = Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: vec![1],
            stables: vec![],
        },
    };
    game.validate_action(&build_room).unwrap();
    game.apply(build_room).unwrap();
    assert_eq!(game.public.players[0].rooms(), 3);
    assert_eq!(game.public.players[0].supply.wood, 0);
    assert_eq!(game.public.players[0].supply.reed, 0);

    // Seat 1 takes Forest to finish round 1 and advance cleanly to round 2.
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(game.public.round, 3);

    // Seat 0 renovates Wood -> Clay (3 rooms = 3 clay, 0 reed).
    let renovate_clay = Action {
        space: Space::HouseRedevelopment,
        detail: Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    };
    game.validate_action(&renovate_clay).unwrap();
    game.apply(renovate_clay).unwrap();
    assert_eq!(game.public.players[0].house, House::Clay);
    assert_eq!(game.public.players[0].supply.clay, 0);
    assert_eq!(game.public.players[0].supply.reed, 0);
}

#[test]
fn c014_room_reed_discount_omitted_from_json_when_zero() {
    let p = agricola_re_ai::model::Player::new(0, 2);
    let json = serde_json::to_string(&p).unwrap();
    assert!(
        !json.contains("room_reed_discount"),
        "zero room_reed_discount must be skipped in JSON to preserve v5 state_hash"
    );
}

// ============================================================================
// C047 園芸用熊手 (Garden Claw)
// ============================================================================

#[test]
fn c047_places_food_on_3x_planted_fields_rounds_and_grants_at_round_start() {
    let mut game = game_with_card_in_seat0(2, 7, "C047");
    ensure_space_available(&mut game, Space::MajorImprovement);

    {
        let p = &mut game.public.players[0];
        p.supply.wood = 1;
        // 2 planted fields + 1 empty field
        p.farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        p.farm[2].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        p.farm[3].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
    }

    assert_eq!(game.public.round, 1);
    game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::PlayMinor {
            card_id: "C047".into(),
        },
    })
    .unwrap();

    // Cost paid: 1 wood -> 0.
    assert_eq!(game.public.players[0].supply.wood, 0);
    // 2 planted fields * 3 = 6 upcoming round spaces: rounds 2..=7.
    for r in 2u8..=7u8 {
        assert_eq!(
            game.public.well_food_schedule.get(&r),
            Some(&vec![0usize]),
            "round {r} should have 1 scheduled food for seat 0"
        );
    }
    assert!(
        !game.public.well_food_schedule.contains_key(&8),
        "round 8 must not be scheduled for 2 planted fields from round 1"
    );

    // Finish round 1 so round 2 starts and drains round 2's scheduled food.
    let food_before_r2 = game.public.players[0].supply.food;
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap();
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();
    game.apply(Action {
        space: Space::ClayPit,
        detail: Detail::None,
    })
    .unwrap();

    assert_eq!(game.public.round, 2);
    assert_eq!(game.public.players[0].supply.food, food_before_r2 + 1);
    assert!(!game.public.well_food_schedule.contains_key(&2));
}

#[test]
fn c047_caps_at_round_14_and_handles_zero_planted_fields() {
    // Late-round cap at round 14
    let mut game = game_with_card_in_seat0(2, 7, "C047");
    ensure_space_available(&mut game, Space::MajorImprovement);
    while game.public.revealed.len() < 12 {
        let rc = game.hidden_round_deck.remove(0);
        game.public.revealed.push(rc);
    }
    game.public.round = game.public.revealed.len() as u8;
    assert_eq!(game.public.round, 12);
    {
        let p = &mut game.public.players[0];
        p.supply.wood = 1;
        p.farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        p.farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
    }
    game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::PlayMinor {
            card_id: "C047".into(),
        },
    })
    .unwrap();
    assert_eq!(game.public.well_food_schedule.get(&13), Some(&vec![0usize]));
    assert_eq!(game.public.well_food_schedule.get(&14), Some(&vec![0usize]));
    assert!(!game.public.well_food_schedule.contains_key(&15));

    // Zero planted fields: playable, schedules nothing
    let mut game0 = game_with_card_in_seat0(2, 7, "C047");
    ensure_space_available(&mut game0, Space::MajorImprovement);
    game0.public.players[0].supply.wood = 1;
    game0
        .apply(Action {
            space: Space::MajorImprovement,
            detail: Detail::PlayMinor {
                card_id: "C047".into(),
            },
        })
        .unwrap();
    assert!(game0.public.well_food_schedule.is_empty());
}

// ============================================================================
// C144 葦屋根の改装業者 (Reed Roof Renovator)
// ============================================================================

#[test]
fn c144_player_count_eligibility() {
    let set2 = card_set_for_game(2, true);
    let set3 = card_set_for_game(3, true);
    let set4 = card_set_for_game(4, true);
    assert!(
        set2.definition("C144").is_none(),
        "C144 must be excluded in 2-player games"
    );
    assert!(
        set3.definition("C144").is_some(),
        "C144 must be included in 3-player games"
    );
    assert!(
        set4.definition("C144").is_some(),
        "C144 must be included in 4-player games"
    );
}

#[test]
fn c144_on_play_grants_one_reed_in_3p_and_zero_in_4p() {
    // 3-player game: gain 1 reed on play
    let mut game3 = game_with_card_in_seat0(3, 7, "C144");
    let reed_before_3 = game3.public.players[0].supply.reed;
    game3
        .apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "C144".into(),
            },
        })
        .unwrap();
    assert_eq!(game3.public.players[0].supply.reed, reed_before_3 + 1);

    // 4-player game: gain 0 reed on play
    let mut game4 = game_with_card_in_seat0(4, 7, "C144");
    let reed_before_4 = game4.public.players[0].supply.reed;
    game4
        .apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "C144".into(),
            },
        })
        .unwrap();
    assert_eq!(game4.public.players[0].supply.reed, reed_before_4);
}

#[test]
fn c144_other_player_renovation_grants_one_reed_owner_renovation_grants_zero() {
    let mut game = game_with_card_in_seat0(3, 7, "C144");
    ensure_space_available(&mut game, Space::HouseRedevelopment);
    ensure_space_available(&mut game, Space::FarmRedevelopment);

    // Give seat 0 and seat 1 enough resources to renovate wood -> clay (2 clay + 1 reed).
    for seat in [0usize, 1usize] {
        game.public.players[seat].supply.clay = 2;
        game.public.players[seat].supply.reed = 1;
    }

    // Seat 0 plays C144 in 3p game: reed 1 -> 2.
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "C144".into(),
        },
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.reed, 2);

    // Seat 1 renovates on HouseRedevelopment -> Seat 0 gains +1 reed (2 -> 3).
    game.apply(Action {
        space: Space::HouseRedevelopment,
        detail: Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    })
    .unwrap();
    assert_eq!(game.public.players[1].house, House::Clay);
    assert_eq!(game.public.players[0].supply.reed, 3);

    // Seat 2 takes DayLaborer.
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap();

    // Seat 0 renovates on FarmRedevelopment -> pays 1 reed, gains 0 from own C144 (3 -> 2).
    game.apply(Action {
        space: Space::FarmRedevelopment,
        detail: Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    })
    .unwrap();
    assert_eq!(game.public.players[0].house, House::Clay);
    assert_eq!(game.public.players[0].supply.reed, 2);
}

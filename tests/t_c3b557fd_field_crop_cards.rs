use agricola_re_ai::cards::{verified_band_a_cards, verified_basic_card_set, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::field_crop_ops::{
    add_same_crop_to_single_crop_fields, harvest_single_field, inspect_field_crop, move_field_crop,
    pop_field_crop, push_field_crop, PersonalHarvestPolicy,
};
use agricola_re_ai::model::{Config, Crop, Game, RoundCard, Space, Tile};

fn setup_game(target_id: &str) -> Game {
    let mut set = verified_basic_card_set(2).unwrap();
    let extra = verified_band_a_cards()
        .into_iter()
        .find(|c| c.id == target_id)
        .unwrap();
    set.definitions.push(extra);
    let mut hands = vec![Vec::new(); 2];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut cards = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind && c.id != target_id);
        for hand in &mut hands {
            for _ in 0..7 {
                if let Some(c) = cards.next() {
                    hand.push(c.id.clone());
                }
            }
        }
    }
    hands[0][7] = target_id.to_owned();
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 42,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap()
}

#[test]
fn field_crop_ops_stack_and_single_field_harvest_policy() {
    let mut game = setup_game("A058");
    let p = &mut game.public.players[0];
    p.farm[1].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    p.farm[2].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    push_field_crop(p, 1, Crop::Grain, 3).unwrap();
    assert_eq!(
        inspect_field_crop(p, 1).unwrap(),
        Some((Some(Crop::Grain), 3))
    );

    move_field_crop(p, 1, 2, 1, 2).unwrap();
    assert_eq!(
        inspect_field_crop(p, 1).unwrap(),
        Some((Some(Crop::Grain), 2))
    );
    assert_eq!(
        inspect_field_crop(p, 2).unwrap(),
        Some((Some(Crop::Grain), 1))
    );

    let skip = PersonalHarvestPolicy {
        skip_field_phase: true,
        harvest_per_field: 1,
    };
    assert_eq!(harvest_single_field(p, 1, &skip).unwrap(), None);

    let custom = PersonalHarvestPolicy {
        skip_field_phase: false,
        harvest_per_field: 2,
    };
    assert_eq!(
        harvest_single_field(p, 1, &custom).unwrap(),
        Some((Crop::Grain, 2))
    );
    assert_eq!(p.supply.grain, 2);
    assert_eq!(inspect_field_crop(p, 1).unwrap(), Some((None, 0)));
    assert!(pop_field_crop(p, 1, 1).is_err());
}

#[test]
fn a058_exchanges_field_vegetable_on_rounds_8_10_12_only() {
    let mut game = setup_game("A058");
    game.public.players[0].supply.wood = 1;
    game.public.players[0].farm[1].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 2,
    };

    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "A058".into(),
        },
    })
    .unwrap();
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap();

    // Round 6 is not in [8, 10, 12] -> no trigger.
    game.public.round = 6;
    game.public.revealed.resize(6, RoundCard::GrainUtilization);
    let food_before = game.public.players[0].supply.food;
    let pts_before = game.public.players[0].bonus_points;
    game.public.workers_placed = vec![2, 2];
    game.apply(Action {
        space: Space::Fishing,
        detail: Detail::None,
    })
    .ok();

    // Verify round 8 triggers via full round-end dispatch by finishing round 8.
    let mut game8 = setup_game("A058");
    game8.public.players[0].supply.wood = 1;
    game8.public.players[0].farm[1].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 2,
    };
    game8
        .apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "A058".into(),
            },
        })
        .unwrap();
    game8
        .apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();
    game8.public.round = 8;
    while game8.public.revealed.len() < 8 {
        let card = game8.hidden_round_deck.remove(0);
        game8.public.revealed.push(card);
    }
    game8.public.workers_placed = vec![1, 2];
    game8.public.active_player = 0;
    let food8 = game8.public.players[0].supply.food;
    let pts8 = game8.public.players[0].bonus_points;
    game8
        .apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .unwrap();
    assert_eq!(game8.public.players[0].supply.food, food8 + 3);
    assert_eq!(game8.public.players[0].bonus_points, pts8 + 1);
    assert_eq!(
        game8.public.players[0].farm[1].tile,
        Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1
        }
    );
    assert_eq!(food_before, game.public.players[0].supply.food);
    assert_eq!(pts_before, game.public.players[0].bonus_points);
}

#[test]
fn a070_requires_3_fields_and_moves_vegetable_on_non_harvest_round_end() {
    let mut game = setup_game("A070");
    game.public.players[0].supply.wood = 1;
    game.public.players[0].farm[1].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 2,
    };
    assert!(game
        .apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "A070".into(),
            },
        })
        .is_err());

    game.public.players[0].farm[2].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    game.public.players[0].farm[3].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "A070".into(),
        },
    })
    .unwrap();
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap();

    // Finish round 1 (non-harvest) -> moves 1 vegetable from field 1 to supply.
    game.public.workers_placed = vec![1, 2];
    game.public.active_player = 0;
    let veg_before = game.public.players[0].supply.vegetable;
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.vegetable, veg_before + 1);
    assert_eq!(
        game.public.players[0].farm[1].tile,
        Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1
        }
    );
}

#[test]
fn a071_moves_crop_anytime_from_field_with_at_least_two() {
    let mut game = setup_game("A071");
    game.public.players[0].supply.wood = 1;
    game.public.players[0].farm[1].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };
    game.public.players[0].farm[2].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    game.public.players[0].farm[3].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };

    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "A071".into(),
        },
    })
    .unwrap();
    // Active player is now 1 -> cannot use player 0's A071.
    assert!(game.apply_a071_move_field_crop(1, 2).is_err());

    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap();
    // Field 3 only has 1 crop -> error.
    assert!(game.apply_a071_move_field_crop(3, 2).is_err());
    // Field 1 has 2 grain -> moves 1 grain to empty field 2.
    assert_eq!(game.apply_a071_move_field_crop(1, 2).unwrap(), Crop::Grain);
    assert_eq!(
        inspect_field_crop(&game.public.players[0], 1).unwrap(),
        Some((Some(Crop::Grain), 1))
    );
    assert_eq!(
        inspect_field_crop(&game.public.players[0], 2).unwrap(),
        Some((Some(Crop::Grain), 1))
    );
}

#[test]
fn a072_adds_same_crop_to_planted_fields_on_quarry_use() {
    let mut game = setup_game("A072");
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "A072".into(),
        },
    })
    .unwrap();
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap();

    game.public.players[0].farm[1].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };
    game.public.players[0].farm[2].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };
    game.public.players[0].farm[3].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    if !game.public.revealed.contains(&RoundCard::WesternQuarry) {
        game.public.revealed.push(RoundCard::WesternQuarry);
    }
    game.public.accumulations.insert(Space::WesternQuarry, 1);

    game.apply(Action {
        space: Space::WesternQuarry,
        detail: Detail::None,
    })
    .unwrap();

    assert_eq!(
        inspect_field_crop(&game.public.players[0], 1).unwrap(),
        Some((Some(Crop::Grain), 3))
    );
    assert_eq!(
        inspect_field_crop(&game.public.players[0], 2).unwrap(),
        Some((Some(Crop::Vegetable), 2))
    );
    assert_eq!(
        inspect_field_crop(&game.public.players[0], 3).unwrap(),
        Some((None, 0))
    );
    assert_eq!(
        add_same_crop_to_single_crop_fields(&mut game.public.players[0], 1),
        2
    );
}

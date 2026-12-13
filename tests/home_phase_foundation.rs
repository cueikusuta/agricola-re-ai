//! E2E tests for the returning-home phase & round-end foundation and
//! verified cards (A141, D052, D079, A053, A035).

use agricola_re_ai::cards::{
    verified_band_a_cards, verified_band_d_cards, CardDefinition, CardEffect, CardKind, CardSet,
    HomeCondition, HomeStage, PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Crop, Game, Good, RoundCard, Space, Tile, WorkerPlacement};

fn custom_game(effects_for_m0_0: Vec<CardEffect>) -> Game {
    let mut definitions = Vec::new();
    let mut hands = vec![Vec::new(), Vec::new()];
    for (player, hand) in hands.iter_mut().enumerate() {
        for (kind, prefix) in [
            (CardKind::Occupation, "O"),
            (CardKind::MinorImprovement, "M"),
        ] {
            for index in 0..7 {
                let id = format!("{prefix}{player}_{index}");
                let effects = if id == "M0_0" {
                    effects_for_m0_0.clone()
                } else {
                    vec![]
                };
                definitions.push(CardDefinition {
                    id: id.clone(),
                    kind,
                    cost: vec![],
                    points: 0,
                    effects,
                    use_limit: None,
                    post_play: PostPlayDestination::PlayedArea,
                });
                hand.push(id);
            }
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config::default(),
        CardSet { definitions },
        hands,
        0,
    )
    .unwrap()
}

fn game_with_band_card(card: CardDefinition) -> Game {
    let target_id = card.id.clone();
    let target_kind = card.kind;
    let mut definitions = vec![card];
    let mut hands = vec![vec![target_id], Vec::new()];
    for (player, hand) in hands.iter_mut().enumerate() {
        for (kind, prefix) in [
            (CardKind::Occupation, "O"),
            (CardKind::MinorImprovement, "M"),
        ] {
            let need = if player == 0 && kind == target_kind {
                6
            } else {
                7
            };
            for index in 0..need {
                let id = format!("{prefix}{player}_{index}");
                definitions.push(CardDefinition {
                    id: id.clone(),
                    kind,
                    cost: vec![],
                    points: 0,
                    effects: vec![],
                    use_limit: None,
                    post_play: PostPlayDestination::PlayedArea,
                });
                hand.push(id);
            }
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config::default(),
        CardSet { definitions },
        hands,
        0,
    )
    .unwrap()
}

fn find_band_a(id: &str) -> CardDefinition {
    verified_band_a_cards()
        .into_iter()
        .find(|c| c.id == id)
        .unwrap_or_else(|| panic!("missing {id} in verified_band_a_cards"))
}

fn find_band_d(id: &str) -> CardDefinition {
    verified_band_d_cards()
        .into_iter()
        .find(|c| c.id == id)
        .unwrap_or_else(|| panic!("missing {id} in verified_band_d_cards"))
}

#[test]
fn placements_record_each_owner_and_survive_observation_and_save() {
    let mut game = Game::new(Config::default());
    let first = game.public.active_player;
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();
    let second = game.public.active_player;
    game.apply(Action {
        space: Space::ClayPit,
        detail: Detail::None,
    })
    .unwrap();
    let expected = vec![
        WorkerPlacement {
            player: first,
            space: Space::Forest,
            newborns: 0,
        },
        WorkerPlacement {
            player: second,
            space: Space::ClayPit,
            newborns: 0,
        },
    ];
    assert_eq!(game.public.worker_placements, expected);
    assert_eq!(
        game.observation(first).unwrap().public.worker_placements,
        expected
    );
    let restored = Game::load_json(&game.save_json().unwrap()).unwrap();
    assert_eq!(restored.public.worker_placements, expected);
}

#[test]
fn modified_placement_is_rejected_on_load() {
    let mut game = Game::new(Config::default());
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();
    let mut saved: serde_json::Value = serde_json::from_str(&game.save_json().unwrap()).unwrap();
    saved["public"]["worker_placements"][0]["player"] =
        serde_json::json!(1 - game.public.worker_placements[0].player);
    assert!(Game::load_json(&saved.to_string()).is_err());
}

#[test]
fn newborn_returns_from_the_family_growth_space() {
    let mut game = Game::new(Config::default());
    let player = game.public.active_player;
    let index = game
        .hidden_round_deck
        .iter()
        .position(|card| *card == RoundCard::FamilyGrowthWithRoom)
        .unwrap();
    game.hidden_round_deck[index] = game.public.revealed[0];
    game.public.revealed[0] = RoundCard::FamilyGrowthWithRoom;
    game.public.players[player].farm[1].tile = Tile::Room;
    game.apply(Action {
        space: Space::FamilyGrowthWithRoom,
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(
        game.public.worker_placements,
        vec![WorkerPlacement {
            player,
            space: Space::FamilyGrowthWithRoom,
            newborns: 1
        }]
    );
}

#[test]
fn legacy_save_reconstructs_placements_and_materials_from_replay() {
    let mut game = Game::new(Config::default());
    let player = game.public.active_player;
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();
    let expected_placements = game.public.worker_placements.clone();
    let mut legacy = game.clone();
    legacy.public.worker_placements.clear();
    legacy.public.players[player].supply.work_materials_gained = 0;
    let mut saved: serde_json::Value = serde_json::from_str(&legacy.save_json().unwrap()).unwrap();
    saved["public"]
        .as_object_mut()
        .unwrap()
        .remove("worker_placements");
    let restored = Game::load_json(&saved.to_string()).unwrap();
    assert_eq!(restored.public.worker_placements, expected_placements);
    assert_eq!(
        restored.public.players[player].supply.work_materials_gained,
        3
    );
    Game::load_json(&restored.save_json().unwrap()).unwrap();
}

#[test]
fn material_acquisitions_count_gross_amount_and_reset_on_next_round() {
    let mut game = Game::new(Config::default());
    let player = game.public.active_player;
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(game.public.players[player].supply.work_materials_gained, 3);
    let mut supply = game.public.players[player].supply.clone();
    supply.pay(Good::Wood, 2).unwrap();
    supply.gain(Good::Clay, 4);
    assert_eq!(supply.work_materials_gained, 7);

    // Tampering with work_materials_gained must be rejected on load.
    let mut saved: serde_json::Value = serde_json::from_str(&game.save_json().unwrap()).unwrap();
    saved["public"]["players"][player]["supply"]["work_materials_gained"] = serde_json::json!(9);
    assert!(Game::load_json(&saved.to_string()).is_err());

    game.start_round().unwrap();
    assert_eq!(game.public.players[player].supply.work_materials_gained, 0);
    assert!(game.public.worker_placements.is_empty());
}

#[test]
fn home_stages_run_before_harvest_and_round_end_runs_after_harvest() {
    // 1. All 5 stages fire once in round 1 and survive save/load.
    let mut game = custom_game(vec![
        CardEffect::HomeGain {
            stage: HomeStage::Start,
            rounds: vec![],
            condition: HomeCondition::Always,
            good: Good::Stone,
            amount: 1,
        },
        CardEffect::HomeGain {
            stage: HomeStage::Return,
            rounds: vec![],
            condition: HomeCondition::Always,
            good: Good::Reed,
            amount: 2,
        },
        CardEffect::HomeGain {
            stage: HomeStage::AfterReturn,
            rounds: vec![],
            condition: HomeCondition::Always,
            good: Good::Grain,
            amount: 3,
        },
        CardEffect::HomeGain {
            stage: HomeStage::AfterHome,
            rounds: vec![],
            condition: HomeCondition::Always,
            good: Good::Vegetable,
            amount: 4,
        },
        CardEffect::HomeGain {
            stage: HomeStage::RoundEnd,
            rounds: vec![],
            condition: HomeCondition::Always,
            good: Good::Food,
            amount: 5,
        },
    ]);
    let food = game.public.players[0].supply.food;
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "M0_0".into(),
        },
    })
    .unwrap();
    for space in [Space::Forest, Space::ClayPit, Space::DayLaborer] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    assert_eq!(game.public.round, 2);
    let supply = &game.public.players[0].supply;
    assert_eq!(
        (
            supply.stone,
            supply.reed,
            supply.grain,
            supply.vegetable,
            supply.food,
        ),
        (1, 2, 3, 4, food + 5)
    );
    let loaded = Game::load_json(&game.save_json().unwrap()).unwrap();
    assert_eq!(loaded.public.players[0].supply, *supply);

    // 2. HomeStage::Start food is available for automatic harvest feeding in round 4.
    let mut home_food_game = custom_game(vec![CardEffect::HomeGain {
        stage: HomeStage::Start,
        rounds: vec![],
        condition: HomeCondition::Always,
        good: Good::Food,
        amount: 2,
    }]);
    for _ in 0..3 {
        for space in [
            Space::Forest,
            Space::ClayPit,
            Space::ReedBank,
            Space::GrainSeeds,
        ] {
            home_food_game
                .apply(Action {
                    space,
                    detail: Detail::None,
                })
                .unwrap();
        }
    }
    assert_eq!(home_food_game.public.round, 4);
    assert_eq!(home_food_game.public.players[0].supply.food, 2);
    for space in [Space::Forest, Space::ClayPit] {
        home_food_game
            .apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
    }
    home_food_game
        .apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "M0_0".into(),
            },
        })
        .unwrap();
    home_food_game
        .apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();
    assert_eq!(home_food_game.public.round, 5);
    assert_eq!(home_food_game.public.players[0].begging, 0);
    assert_eq!(home_food_game.public.players[0].supply.food, 0);
    Game::load_json(&home_food_game.save_json().unwrap()).unwrap();

    // 3. HomeStage::RoundEnd food arrives AFTER harvest feeding in round 4.
    let mut round_end_food_game = custom_game(vec![CardEffect::HomeGain {
        stage: HomeStage::RoundEnd,
        rounds: vec![],
        condition: HomeCondition::Always,
        good: Good::Food,
        amount: 2,
    }]);
    for _ in 0..3 {
        for space in [
            Space::Forest,
            Space::ClayPit,
            Space::ReedBank,
            Space::GrainSeeds,
        ] {
            round_end_food_game
                .apply(Action {
                    space,
                    detail: Detail::None,
                })
                .unwrap();
        }
    }
    for space in [Space::Forest, Space::ClayPit] {
        round_end_food_game
            .apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
    }
    round_end_food_game
        .apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "M0_0".into(),
            },
        })
        .unwrap();
    round_end_food_game
        .apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();
    assert_eq!(round_end_food_game.public.players[0].begging, 2);
    assert_eq!(round_end_food_game.public.players[0].supply.food, 2);
}

#[test]
fn a141_turnip_farmer_triggers_only_when_day_laborer_and_grain_seeds_both_occupied() {
    // Normal case: both DayLaborer and GrainSeeds occupied -> +1 vegetable.
    let mut game = game_with_band_card(find_band_a("A141"));
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "A141".into(),
        },
    })
    .unwrap();
    for space in [Space::DayLaborer, Space::GrainSeeds, Space::Forest] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    assert_eq!(game.public.round, 2);
    assert_eq!(game.public.players[0].supply.vegetable, 1);
    Game::load_json(&game.save_json().unwrap()).unwrap();

    // Non-triggering case: only DayLaborer occupied (GrainSeeds empty) -> +0 vegetable.
    for space in [
        Space::DayLaborer,
        Space::Forest,
        Space::ClayPit,
        Space::ReedBank,
    ] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    assert_eq!(game.public.round, 3);
    assert_eq!(game.public.players[0].supply.vegetable, 1);
}

#[test]
fn d052_rolling_pin_grants_food_when_clay_exceeds_wood_and_feeds_in_harvest() {
    let mut game = game_with_band_card(find_band_d("D052"));
    // Round 1: player 0 takes Forest (3 wood) and ClayPit (1 clay); plays D052 in R2.
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();
    game.apply(Action {
        space: Space::ReedBank,
        detail: Detail::None,
    })
    .unwrap();
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "D052".into(),
        },
    })
    .unwrap();
    // P0 now has 2 wood (3 - 1 cost), 0 clay -> clay <= wood -> does NOT trigger in R1.
    let food_before_r1_end = game.public.players[0].supply.food;
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(game.public.round, 2);
    assert_eq!(game.public.players[0].supply.food, food_before_r1_end);

    // Round 2: P0 takes ClayPit (2 clay accumulated) -> clay (2) == wood (2) -> still does NOT trigger!
    game.apply(Action {
        space: Space::ClayPit,
        detail: Detail::None,
    })
    .unwrap();
    for space in [Space::Forest, Space::GrainSeeds, Space::ReedBank] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    assert_eq!(game.public.round, 3);
    assert_eq!(game.public.players[0].supply.clay, 2);
    assert_eq!(game.public.players[0].supply.wood, 2);
    assert_eq!(game.public.players[0].supply.food, food_before_r1_end);

    // Round 3: P0 takes ClayPit again (+1 clay -> 3 clay > 2 wood) -> triggers +1 food!
    game.apply(Action {
        space: Space::ClayPit,
        detail: Detail::None,
    })
    .unwrap();
    for space in [Space::Forest, Space::GrainSeeds, Space::ReedBank] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    assert_eq!(game.public.round, 4);
    assert_eq!(game.public.players[0].supply.food, food_before_r1_end + 1);
    Game::load_json(&game.save_json().unwrap()).unwrap();
}

#[test]
fn d079_carrot_museum_grants_stone_per_veg_field_and_wood_per_veg_in_rounds_8_10_12() {
    let mut game = game_with_band_card(find_band_d("D079"));
    // Put D079 directly into played area for clean round-8 / round-9 boundary check.
    game.cards.hands[0].retain(|id| id != "D079");
    game.public.players[0].played_cards.push("D079".into());
    game.public.players[0].card_points += 2;
    // Give 2 vegetable fields and 3 vegetables in supply.
    game.public.players[0].farm[2].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 2,
    };
    game.public.players[0].farm[3].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };
    game.public.players[0].supply.vegetable = 3;
    // Advance to round 8 (non-harvest round) via start_round so revealed deck stays valid.
    for _ in 0..7 {
        game.start_round().unwrap();
    }
    assert_eq!(game.public.round, 8);
    game.public.players[0].supply.stone = 0;
    game.public.players[0].supply.wood = 0;

    for space in [
        Space::GrainSeeds,
        Space::Forest,
        Space::DayLaborer,
        Space::ClayPit,
    ] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    assert_eq!(game.public.round, 9);
    assert_eq!(game.public.players[0].supply.stone, 2);
    assert_eq!(game.public.players[0].supply.wood, 3);

    // Round 9 is NOT in [8, 10, 12] -> no stone/wood gained at end of round 9.
    game.public.players[0].supply.food = 10;
    game.public.players[1].supply.food = 10;
    let stone_before_r9 = game.public.players[0].supply.stone;
    let wood_before_r9 = game.public.players[0].supply.wood;
    for space in [
        Space::GrainSeeds,
        Space::Forest,
        Space::DayLaborer,
        Space::ClayPit,
    ] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    assert_eq!(game.public.round, 10);
    assert_eq!(game.public.players[0].supply.stone, stone_before_r9);
    assert_eq!(game.public.players[0].supply.wood, wood_before_r9);
}

#[test]
fn a053_claypipe_triggers_at_7_building_materials_and_not_at_6() {
    let mut game = game_with_band_card(find_band_a("A053"));
    game.cards.hands[0].retain(|id| id != "A053");
    game.public.players[0].played_cards.push("A053".into());

    // Round 1: P0 gains 3 wood (Forest) + 1 clay (ClayPit) = 4 materials (< 7) -> no food.
    let food_before = game.public.players[0].supply.food;
    for space in [
        Space::Forest,
        Space::DayLaborer,
        Space::ClayPit,
        Space::GrainSeeds,
    ] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    assert_eq!(game.public.round, 2);
    assert_eq!(game.public.players[0].supply.food, food_before);

    // Round 2: P0 gains 6 materials (Forest 3 + ReedBank 2 + ClayPit 1 — simulate 6 on Forest) -> still < 7.
    game.public.accumulations.insert(Space::Forest, 6);
    for space in [
        Space::Forest,
        Space::DayLaborer,
        Space::GrainSeeds,
        Space::Fishing,
    ] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    assert_eq!(game.public.round, 3);
    assert_eq!(game.public.players[0].supply.food, food_before);

    // Round 3: P0 gains 7 materials (Forest 7) -> >= 7 -> +2 food!
    game.public.accumulations.insert(Space::Forest, 7);
    for space in [
        Space::Forest,
        Space::DayLaborer,
        Space::GrainSeeds,
        Space::Fishing,
    ] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    assert_eq!(game.public.round, 4);
    assert_eq!(game.public.players[0].supply.food, food_before + 2);
}

#[test]
fn a035_swimming_class_awards_2_points_per_newborn_returned_from_fishing() {
    let mut game = game_with_band_card(find_band_a("A035"));
    game.cards.hands[0].retain(|id| id != "A035");
    game.public.players[0].played_cards.push("A035".into());

    // Place 3 workers normally, then inject 2 newborns on P0's Fishing placement before last worker.
    game.apply(Action {
        space: Space::Fishing,
        detail: Detail::None,
    })
    .unwrap();
    game.public.worker_placements[0].newborns = 2;
    for space in [Space::Forest, Space::ClayPit, Space::DayLaborer] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    assert_eq!(game.public.round, 2);
    assert_eq!(game.public.players[0].bonus_points, 4);

    // Round 2: no newborns on Fishing -> no additional bonus points.
    for space in [
        Space::Fishing,
        Space::Forest,
        Space::ClayPit,
        Space::DayLaborer,
    ] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    assert_eq!(game.public.round, 3);
    assert_eq!(game.public.players[0].bonus_points, 4);
}

//! Integration tests for the B5 Turn-Flow (V05) & Anytime Free-Action Window (V10)
//! foundation and the 9 target cards:
//! A071, B024, C018, C057, C069, C094, C108, C140, E115.

use agricola_re_ai::card_pool::builtin_implemented_cards;
use agricola_re_ai::card_pool::Eligibility;
use agricola_re_ai::cards::{
    card_set_for_game, default_registry, v05_v10_turn_flow_cards, verified_basic_card_set,
    CardDefinition, CardEffect, CardKind, PostPlayDestination,
};
use agricola_re_ai::engine::{Action, AnimalPlan, BakeAllocation, Detail, FreeAction, Plant};
use agricola_re_ai::model::{
    Animal, Config, Crop, Game, Good, Improvement, RoundCard, Space, Tile, LOG_VERSION,
};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
use agricola_re_ai::turn_flow::{
    ActionWindow, CardFreeActionOp, ForbiddenActionKind, FreeActionFrequency, GrantedActionKind,
    TurnFlowState,
};
use agricola_re_ai::validation::{check_incremental, Verdict};

fn make_game_with_cards(players: usize, cards: Vec<CardDefinition>) -> Game {
    let mut set = card_set_for_game(players, true);
    for card in cards {
        if !set.definitions.iter().any(|c| c.id == card.id) {
            set.definitions.push(card);
        }
    }
    Game::with_cards(
        Config {
            players,
            seed: 42,
            additional_action_space_enabled: false,
        },
        set,
    )
    .expect("Game::with_cards should succeed")
}

fn give_card_to_hand(g: &mut Game, player: usize, card_id: &str) {
    g.cards.undealt.retain(|c| c != card_id);
    for h in &mut g.cards.hands {
        h.retain(|c| c != card_id);
    }
    g.cards.hands[player].push(card_id.to_owned());
}

fn give_card_to_played(g: &mut Game, player: usize, card_id: &str) {
    g.cards.undealt.retain(|c| c != card_id);
    for h in &mut g.cards.hands {
        h.retain(|c| c != card_id);
    }
    if !g.public.players[player]
        .played_cards
        .iter()
        .any(|c| c == card_id)
    {
        g.public.players[player]
            .played_cards
            .push(card_id.to_owned());
    }
}

fn ensure_revealed_card(g: &mut Game, card: RoundCard) {
    if g.public.revealed.contains(&card) {
        return;
    }
    if let Some(pos) = g.hidden_round_deck.iter().position(|&c| c == card) {
        let old = g.public.revealed[0];
        g.public.revealed[0] = card;
        g.hidden_round_deck[pos] = old;
    } else {
        g.public.revealed[0] = card;
    }
}

fn sheep_pet_detail() -> Detail {
    Detail::Animals(AnimalPlan {
        animal: Animal::Sheep,
        to_pastures: vec![],
        to_stables: vec![],
        to_cards: vec![],
        pet: true,
        cook: 0,
        discard: 0,
    })
}

fn find_v05_v10_card(id: &str, players: usize) -> CardDefinition {
    v05_v10_turn_flow_cards(players)
        .into_iter()
        .find(|c| c.id == id)
        .unwrap_or_else(|| panic!("card {id} not found for {players}p"))
}

// =========================================================================
// 1. Registry, Compatibility & V10 Window/Frequency Foundation Tests
// =========================================================================

#[test]
fn target_nine_cards_registered_in_default_registry_and_excluded_from_verified_2p() {
    let target_ids = [
        "A071", "B024", "C018", "C057", "C069", "C094", "C108", "C140", "E115",
    ];
    let registry = default_registry();
    let builtin: Vec<String> = builtin_implemented_cards()
        .into_iter()
        .map(|c| c.id)
        .collect();
    let basic_2p = verified_basic_card_set(2).expect("verified_basic_card_set(2)");

    for id in target_ids {
        assert!(
            registry.get_by_external(id).is_some(),
            "{id} must be registered in default_registry()"
        );
        assert!(
            builtin.iter().any(|b| b == id),
            "{id} must be in builtin_implemented_cards()"
        );
        assert!(
            !basic_2p.definitions.iter().any(|c| c.id == id),
            "{id} must NOT be in verified_basic_card_set(2)"
        );
    }

    // C140 is 3+ player only; others are 2-4p.
    let c140 = registry.get_by_external("C140").unwrap();
    assert_eq!(c140.review.eligible_at_2, Eligibility::No);
    assert_eq!(c140.review.eligible_at_3, Eligibility::Yes);
    assert_eq!(c140.review.eligible_at_4, Eligibility::Yes);
}

#[test]
fn empty_turn_flow_is_omitted_from_public_state_json_and_v5_hash_stable() {
    let g = Game::new(Config {
        players: 2,
        seed: 123,
        additional_action_space_enabled: false,
    });
    assert_eq!(LOG_VERSION, 5);
    assert!(g.public.turn_flow.is_empty());

    let serialized = serde_json::to_string(&g.public).unwrap();
    assert!(
        !serialized.contains("\"turn_flow\""),
        "empty turn_flow must be omitted via skip_serializing_if"
    );

    let hash_before = g.state_hash();
    let roundtripped: agricola_re_ai::model::PublicState =
        serde_json::from_str(&serialized).unwrap();
    assert!(roundtripped.turn_flow.is_empty());
    let mut g2 = g.clone();
    g2.public = roundtripped;
    assert_eq!(hash_before, g2.state_hash());
}

#[test]
fn action_window_and_frequency_rules_enforced() {
    // PendingDecision closes ALL windows including Anytime.
    for window in [
        ActionWindow::OwnTurn,
        ActionWindow::OtherPlayerTurn,
        ActionWindow::WorkPhaseAnyTurn,
        ActionWindow::FeedingPhase,
        ActionWindow::RoundBoundary,
        ActionWindow::Anytime,
    ] {
        assert!(
            !window.is_open(0, 0, true, true),
            "{window:?} must be closed while PendingDecision is open"
        );
    }

    assert!(ActionWindow::OwnTurn.is_open(0, 0, true, false));
    assert!(!ActionWindow::OwnTurn.is_open(1, 0, true, false));
    assert!(!ActionWindow::OtherPlayerTurn.is_open(0, 0, true, false));
    assert!(ActionWindow::OtherPlayerTurn.is_open(1, 0, true, false));
    assert!(ActionWindow::WorkPhaseAnyTurn.is_open(1, 0, true, false));
    assert!(!ActionWindow::WorkPhaseAnyTurn.is_open(0, 0, false, false));
    assert!(ActionWindow::Anytime.is_open(1, 0, false, false));

    let mut tf = TurnFlowState::default();
    assert!(tf.can_use_free_action(0, "X001", FreeActionFrequency::OncePerTurn));
    tf.record_free_action_use(0, "X001", FreeActionFrequency::OncePerTurn);
    assert!(!tf.can_use_free_action(0, "X001", FreeActionFrequency::OncePerTurn));
    tf.on_turn_advance();
    assert!(tf.can_use_free_action(0, "X001", FreeActionFrequency::OncePerTurn));

    tf.record_free_action_use(0, "X002", FreeActionFrequency::OncePerRound);
    assert!(!tf.can_use_free_action(0, "X002", FreeActionFrequency::OncePerRound));
    tf.on_turn_advance();
    assert!(!tf.can_use_free_action(0, "X002", FreeActionFrequency::OncePerRound));
    tf.on_round_start();
    assert!(tf.can_use_free_action(0, "X002", FreeActionFrequency::OncePerRound));

    tf.record_free_action_use(0, "X003", FreeActionFrequency::OncePerGame);
    assert!(!tf.can_use_free_action(0, "X003", FreeActionFrequency::OncePerGame));
    tf.on_round_start();
    assert!(!tf.can_use_free_action(0, "X003", FreeActionFrequency::OncePerGame));
}

// =========================================================================
// 2. A071 掘り返しシャベル (Clearing Spade)
// =========================================================================

#[test]
fn a071_move_crop_normal_boundary_and_replay() {
    let mut g = make_game_with_cards(2, vec![find_v05_v10_card("A071", 2)]);
    give_card_to_played(&mut g, 0, "A071");
    // Set up fields on non-room cells: cell 2 has 2 grain, cell 3 is empty field, cell 4 has 1 veg.
    g.public.players[0].farm[2].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };
    g.public.players[0].farm[3].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    g.public.players[0].farm[4].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };

    // Boundary: field with only 1 crop cannot be moved.
    let err = g.apply_free(
        0,
        FreeAction::CardEffect {
            card_id: "A071".to_owned(),
            op: CardFreeActionOp::MoveCrop {
                from_field: 4,
                to_field: 3,
            },
        },
    );
    assert!(
        err.is_err(),
        "A071 must reject moving from a field with 1 crop"
    );

    // Normal: move 1 grain from cell 2 (2 grain) -> cell 3 (empty).
    let pre = g.clone();
    g.apply_free(
        0,
        FreeAction::CardEffect {
            card_id: "A071".to_owned(),
            op: CardFreeActionOp::MoveCrop {
                from_field: 2,
                to_field: 3,
            },
        },
    )
    .expect("A071 move should succeed");

    assert_eq!(
        g.public.players[0].farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        }
    );
    assert_eq!(
        g.public.players[0].farm[3].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        }
    );

    // Boundary: no empty field left now (even if cell 2 had 2 crops).
    g.public.players[0].farm[2].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };
    let err_non_empty = g.apply_free(
        0,
        FreeAction::CardEffect {
            card_id: "A071".to_owned(),
            op: CardFreeActionOp::MoveCrop {
                from_field: 2,
                to_field: 3,
            },
        },
    );
    assert!(
        err_non_empty.is_err(),
        "A071 must reject non-empty destination field"
    );
    assert_ne!(pre.state_hash(), g.state_hash());
}

// =========================================================================
// 3. B024 投げ縄 (Lasso)
// =========================================================================

#[test]
fn b024_lasso_consecutive_placement_and_market_constraint() {
    let mut g = make_game_with_cards(2, vec![find_v05_v10_card("B024", 2)]);
    g.public.players[0].supply.reed = 1;
    give_card_to_hand(&mut g, 0, "B024");
    // Ensure SheepMarket is revealed and has sheep.
    ensure_revealed_card(&mut g, RoundCard::SheepMarket);
    g.public.animal_accumulations.insert(Space::SheepMarket, 1);
    // Give player 0 3 workers so after placing 1 on MeetingPlace to play B024, 2 remain.
    g.public.players[0].family = 3;
    g.public.work_quota[0] = 3;

    // Play B024 via MeetingPlace.
    let pre_play = g.clone();
    g.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "B024".to_owned(),
        },
    })
    .expect("playing B024 on MeetingPlace should succeed");

    // Card passes to left neighbor (player 1).
    assert!(g.cards.hands[1].contains(&"B024".to_owned()));
    assert!(!g.public.players[0]
        .played_cards
        .contains(&"B024".to_owned()));
    // Active player remains player 0 for 2 consecutive placements.
    assert_eq!(g.public.active_player, 0);
    assert_eq!(
        g.public
            .turn_flow
            .consecutive_placement
            .as_ref()
            .map(|cp| cp.remaining_placements),
        Some(2)
    );
    let v = check_incremental(&g, &pre_play);
    assert!(
        !matches!(v, Verdict::Fail(_)),
        "incremental check after B024 play failed: {v:?}"
    );

    // 1st consecutive placement: non-market space (Forest).
    let pre_first = g.clone();
    g.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .expect("1st consecutive placement on Forest should succeed");

    // Still player 0's turn, 1 placement left, constraint NOT yet satisfied -> MUST pick livestock market.
    assert_eq!(g.public.active_player, 0);
    assert_eq!(
        g.public
            .turn_flow
            .consecutive_placement
            .as_ref()
            .map(|cp| (cp.remaining_placements, cp.constraint_satisfied)),
        Some((1, false))
    );
    assert!(
        !matches!(check_incremental(&g, &pre_first), Verdict::Fail(_)),
        "incremental check after 1st placement must not fail"
    );

    // Attempting non-market (DayLaborer) on 2nd placement MUST fail.
    let err_non_market = g.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    });
    assert!(
        err_non_market.is_err(),
        "2nd placement must be restricted to livestock market when 1st wasn't"
    );

    // 2nd placement on SheepMarket succeeds and hands turn to player 1.
    let pre_second = g.clone();
    g.apply(Action {
        space: Space::SheepMarket,
        detail: sheep_pet_detail(),
    })
    .expect("2nd consecutive placement on SheepMarket should succeed");

    assert!(g.public.turn_flow.consecutive_placement.is_none());
    assert_eq!(g.public.active_player, 1);
    assert!(
        !matches!(check_incremental(&g, &pre_second), Verdict::Fail(_)),
        "incremental check after 2nd placement must not fail"
    );
}

#[test]
fn b024_lasso_first_on_market_allows_any_second_and_rejects_under_two_workers() {
    let mut g = make_game_with_cards(2, vec![find_v05_v10_card("B024", 2)]);
    g.public.players[0].supply.reed = 1;
    give_card_to_hand(&mut g, 0, "B024");
    ensure_revealed_card(&mut g, RoundCard::SheepMarket);
    g.public.animal_accumulations.insert(Space::SheepMarket, 1);

    // With only 2 total workers, playing B024 uses 1 worker leaving only 1 -> MUST be rejected.
    assert_eq!(g.public.work_quota[0] - g.public.workers_placed[0], 2);
    let err = g.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "B024".to_owned(),
        },
    });
    assert!(
        err.is_err(),
        "B024 must be rejected if <2 workers remain after playing"
    );

    // Give 3 workers, play B024, place 1st on SheepMarket, then 2nd on Forest (any space).
    g.public.players[0].family = 3;
    g.public.work_quota[0] = 3;
    g.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "B024".to_owned(),
        },
    })
    .unwrap();
    g.apply(Action {
        space: Space::SheepMarket,
        detail: sheep_pet_detail(),
    })
    .unwrap();
    assert_eq!(g.public.active_player, 0);
    g.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .expect("2nd placement may be any space once livestock market constraint is satisfied");
    assert!(g.public.turn_flow.consecutive_placement.is_none());
    assert_eq!(g.public.active_player, 1);
}

// =========================================================================
// 4. C018 回転鋤 (Roll-Over Plow)
// =========================================================================

#[test]
fn c018_roll_over_plow_normal_and_boundary() {
    let mut g = make_game_with_cards(2, vec![find_v05_v10_card("C018", 2)]);
    give_card_to_played(&mut g, 0, "C018");
    // Set 2 cultivated fields (cells 2 and 3; cell 4 is empty and adjacent to 3).
    g.public.players[0].farm[2].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };
    g.public.players[0].farm[3].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };

    // Boundary: only 2 cultivated fields -> rejected.
    let err = g.apply_free(
        0,
        FreeAction::CardEffect {
            card_id: "C018".to_owned(),
            op: CardFreeActionOp::DiscardFieldAndPlow {
                clear_field: 2,
                plow_cell: 4,
            },
        },
    );
    assert!(
        err.is_err(),
        "C018 must reject when fewer than 3 cultivated fields exist"
    );

    // Add 3rd cultivated field at cell 7 (adjacent to cell 2).
    g.public.players[0].farm[7].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 3,
    };

    // Normal: discard all goods on cell 2 and plow cell 4 (adjacent to cell 3).
    g.apply_free(
        0,
        FreeAction::CardEffect {
            card_id: "C018".to_owned(),
            op: CardFreeActionOp::DiscardFieldAndPlow {
                clear_field: 2,
                plow_cell: 4,
            },
        },
    )
    .expect("C018 should succeed with 3 cultivated fields");

    assert_eq!(
        g.public.players[0].farm[2].tile,
        Tile::Field {
            crop: None,
            remaining: 0,
        }
    );
    assert_eq!(
        g.public.players[0].farm[4].tile,
        Tile::Field {
            crop: None,
            remaining: 0,
        }
    );
}

// =========================================================================
// 5. C057 生野菜 (Crudite)
// =========================================================================

#[test]
fn c057_crudite_on_play_optional_buy_and_anytime_discard_vegetable() {
    let mut g = make_game_with_cards(2, vec![find_v05_v10_card("C057", 2)]);
    g.public.players[0].supply.food = 5;
    give_card_to_hand(&mut g, 0, "C057");

    // Play C057 choosing option 1 (buy 1 vegetable for 3 food).
    g.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinorChoice {
            card_id: "C057".to_owned(),
            option: 1,
        },
    })
    .expect("C057 play with buy option should succeed");

    assert_eq!(g.public.players[0].supply.food, 2);
    assert_eq!(g.public.players[0].supply.vegetable, 1);
    assert!(g.public.players[0]
        .played_cards
        .contains(&"C057".to_owned()));

    // Set up fields: cell 2 has 2 vegetables, cell 3 has 1 vegetable.
    g.public.players[0].farm[2].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 2,
    };
    g.public.players[0].farm[3].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };

    // Boundary: field with 1 vegetable -> rejected.
    assert!(g
        .apply_free(
            0,
            FreeAction::CardEffect {
                card_id: "C057".to_owned(),
                op: CardFreeActionOp::DiscardStackedVegetableForFood { field: 3 },
            },
        )
        .is_err());

    // Normal: discard top vegetable from cell 2 (2 -> 1) and gain 4 food (2 -> 6).
    g.apply_free(
        0,
        FreeAction::CardEffect {
            card_id: "C057".to_owned(),
            op: CardFreeActionOp::DiscardStackedVegetableForFood { field: 2 },
        },
    )
    .expect("C057 anytime discard should succeed");
    assert_eq!(g.public.players[0].supply.food, 6);
    assert_eq!(
        g.public.players[0].farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        }
    );

    // Decline on-play buy test (plain PlayMinor).
    let mut g2 = make_game_with_cards(2, vec![find_v05_v10_card("C057", 2)]);
    g2.public.players[0].supply.food = 5;
    give_card_to_hand(&mut g2, 0, "C057");
    g2.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "C057".to_owned(),
        },
    })
    .expect("C057 plain PlayMinor should decline optional buy");
    assert_eq!(g2.public.players[0].supply.food, 5);
    assert_eq!(g2.public.players[0].supply.vegetable, 0);
}

// =========================================================================
// 6. C069 区画整理 (Land Consolidation)
// =========================================================================

#[test]
fn c069_land_consolidation_normal_and_boundary() {
    let mut g = make_game_with_cards(2, vec![find_v05_v10_card("C069", 2)]);
    give_card_to_played(&mut g, 0, "C069");
    g.public.players[0].farm[2].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };
    g.public.players[0].farm[3].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 3,
    };

    // Boundary: only 2 grain -> rejected.
    assert!(g
        .apply_free(
            0,
            FreeAction::CardEffect {
                card_id: "C069".to_owned(),
                op: CardFreeActionOp::ReplaceFieldGrainWithVegetable { field: 2 },
            },
        )
        .is_err());

    // Normal: 3 grain in cell 3 -> 1 vegetable in cell 3.
    g.apply_free(
        0,
        FreeAction::CardEffect {
            card_id: "C069".to_owned(),
            op: CardFreeActionOp::ReplaceFieldGrainWithVegetable { field: 3 },
        },
    )
    .expect("C069 should replace 3 grain with 1 vegetable");

    assert_eq!(
        g.public.players[0].farm[3].tile,
        Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        }
    );
}

// =========================================================================
// 7. C094 厩掃除人 (Stable Cleaner)
// =========================================================================

#[test]
fn c094_stable_cleaner_builds_stables_without_person_anytime() {
    let mut g = make_game_with_cards(2, vec![find_v05_v10_card("C094", 2)]);
    give_card_to_played(&mut g, 0, "C094");
    g.public.players[0].supply.wood = 2;
    g.public.players[0].supply.food = 2;
    // Works even with all workers already placed and on another player's turn.
    g.public.workers_placed[0] = g.public.work_quota[0];
    g.public.active_player = 1;

    // Build 2 stables at empty cells 2 and 3 (cost: 2 wood + 2 food).
    g.apply_free(
        0,
        FreeAction::CardEffect {
            card_id: "C094".to_owned(),
            op: CardFreeActionOp::BuildStablesWithoutPerson { cells: vec![2, 3] },
        },
    )
    .expect("C094 should build 2 stables without placing a person");

    assert_eq!(g.public.players[0].supply.wood, 0);
    assert_eq!(g.public.players[0].supply.food, 0);
    assert_eq!(g.public.players[0].occupied_stables(), 2);
    assert!(g.public.players[0].farm[2].stable);
    assert!(g.public.players[0].farm[3].stable);

    // Insufficient resources rejected.
    assert!(g
        .apply_free(
            0,
            FreeAction::CardEffect {
                card_id: "C094".to_owned(),
                op: CardFreeActionOp::BuildStablesWithoutPerson { cells: vec![4] },
            },
        )
        .is_err());
}

// =========================================================================
// 8. C108 居候 (Layabout)
// =========================================================================

#[test]
fn c108_layabout_skips_next_harvest_entirely_then_normal_next_time() {
    let mut g = make_game_with_cards(2, vec![find_v05_v10_card("C108", 2)]);
    give_card_to_hand(&mut g, 0, "C108");
    // Jump directly to Round 4 (first harvest round) with 1 worker left each.
    while g.public.revealed.len() < 4 {
        let next_card = g.hidden_round_deck.remove(0);
        g.public.revealed.push(next_card);
    }
    g.public.round = 4;
    g.public.workers_placed = vec![1, 1];

    // Give both players: 0 food, a planted grain field, and 2 sheep in a 2-cell pasture.
    for player in g.public.players.iter_mut().take(2) {
        player.supply.food = 0;
        player.supply.grain = 0;
        player.farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        // 1 pet sheep + 1 stable sheep + 1 empty stable (capacity 3) -> breeds 2 -> 3.
        player.pet = Some(Animal::Sheep);
        player.farm[3].stable = true;
        player.farm[3].stable_animal = Some(Animal::Sheep);
        player.farm[4].stable = true;
    }

    // Player 0 plays C108 on Lessons (1st occupation is free).
    g.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "C108".to_owned(),
        },
    })
    .expect("playing C108 should succeed");
    assert!(g.public.turn_flow.is_harvest_skipped(0));

    // Player 1 takes Forest -> end of Round 4 triggers Harvest.
    g.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .expect("player 1 Forest should trigger Round 4 harvest");

    // Round should now be 5.
    assert_eq!(g.public.round, 5);
    // Player 0 skipped harvest completely:
    // - field did NOT harvest (still remaining 2, grain still 0)
    // - no feeding / no begging cards (begging == 0)
    // - no breeding (sheep still 2)
    // - skip flag consumed for subsequent harvests
    assert_eq!(
        g.public.players[0].farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        }
    );
    assert_eq!(g.public.players[0].supply.grain, 0);
    assert_eq!(g.public.players[0].begging, 0);
    assert_eq!(g.public.players[0].animal_count(Animal::Sheep), 2);
    assert!(!g.public.turn_flow.is_harvest_skipped(0));

    // Player 1 harvested normally:
    // - field harvested (2 -> 1, grain +1)
    // - begging cards taken (4 food needed with 0 food -> begging > 0)
    // - sheep bred (2 -> 3)
    assert_eq!(
        g.public.players[1].farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        }
    );
    // Player 1 had 0 food and needed 4 food, so they ate their 1 harvested grain
    // and took 3 begging cards (confirming both field harvest and feeding ran).
    assert_eq!(g.public.players[1].supply.grain, 0);
    assert_eq!(g.public.players[1].begging, 3);
    assert_eq!(g.public.players[1].animal_count(Animal::Sheep), 3);
}

// =========================================================================
// 9. C140 包装の達人 (Packaging Artist)
// =========================================================================

#[test]
fn c140_packaging_artist_on_play_grain_and_substitute_bake_bread() {
    let mut g = make_game_with_cards(3, vec![find_v05_v10_card("C140", 3)]);
    give_card_to_hand(&mut g, 0, "C140");
    g.public.players[0]
        .improvements
        .push(Improvement::Fireplace2); // bakes 1 grain -> 2 food
    g.public.players[0].supply.food = 0;
    g.public.players[0].supply.grain = 0;

    // Without C140 played, SubstituteBakeBread on MeetingPlace MUST be rejected.
    let mut g_no_c140 = g.clone();
    g_no_c140.public.players[0].supply.grain = 1;
    assert!(g_no_c140
        .apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::SubstituteBakeBread {
                baking: vec![BakeAllocation {
                    improvement: Improvement::Fireplace2,
                    grain: 1,
                }],
            },
        })
        .is_err());

    // Play C140 via Lessons -> immediately gains 1 grain.
    g.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "C140".to_owned(),
        },
    })
    .expect("playing C140 should succeed");
    assert_eq!(g.public.players[0].supply.grain, 1);

    // Advance P1 and P2 turns so P0 acts again.
    g.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();
    g.apply(Action {
        space: Space::ClayPit,
        detail: Detail::None,
    })
    .unwrap();

    // P0 uses MeetingPlace with SubstituteBakeBread instead of Minor Improvement.
    g.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::SubstituteBakeBread {
            baking: vec![BakeAllocation {
                improvement: Improvement::Fireplace2,
                grain: 1,
            }],
        },
    })
    .expect("C140 should allow SubstituteBakeBread on MeetingPlace");

    assert_eq!(g.public.players[0].supply.grain, 0);
    assert_eq!(g.public.players[0].supply.food, 2);
}

// =========================================================================
// 10. E115 種の下僕 (Seed Servant)
// =========================================================================

#[test]
fn e115_seed_servant_grants_bake_after_grain_seeds_and_sow_after_vegetable_seeds() {
    let mut g = make_game_with_cards(2, vec![find_v05_v10_card("E115", 2)]);
    give_card_to_played(&mut g, 0, "E115");
    g.public.players[0]
        .improvements
        .push(Improvement::Fireplace2);
    g.public.players[0].supply.food = 0;
    g.public.players[0].supply.grain = 0;

    // Using apply_with_decisions on GrainSeeds opens PendingKind::GrantedAction(BakeBread).
    let transition = g
        .apply_with_decisions(Action {
            space: Space::GrainSeeds,
            detail: Detail::None,
        })
        .expect("GrainSeeds apply_with_decisions should succeed");

    let pending = match transition {
        Transition::Paused(p) => p,
        Transition::Completed => panic!("E115 must pause with GrantedAction(BakeBread)"),
    };

    assert_eq!(
        pending.kind,
        PendingKind::GrantedAction {
            action: GrantedActionKind::BakeBread,
            trigger_space: Space::GrainSeeds,
            source_card: "E115".to_owned(),
            optional: true,
        }
    );
    assert_eq!(g.public.players[0].supply.grain, 1);

    // While PendingDecision is open, ALL free actions MUST be rejected.
    assert!(g
        .apply_free(
            0,
            FreeAction::CardEffect {
                card_id: "E115".to_owned(),
                op: CardFreeActionOp::DiscardStackedVegetableForFood { field: 0 },
            },
        )
        .is_err());

    // Resolve PendingDecision by baking 1 grain -> 2 food.
    let resumed = g
        .resolve_pending_and_resume(PendingResolution::GrantedAction {
            detail: Some(Detail::Sow {
                plantings: vec![],
                bake: 1,
            }),
        })
        .expect("resolving GrantedAction(BakeBread) should succeed");
    assert!(matches!(resumed, Transition::Completed));
    assert_eq!(g.public.players[0].supply.grain, 0);
    assert_eq!(g.public.players[0].supply.food, 2);

    // Reveal VegetableSeeds and test GrantedAction(Sow).
    if !g.public.revealed.contains(&RoundCard::VegetableSeeds) {
        g.public.revealed.push(RoundCard::VegetableSeeds);
    }
    // P1 takes Forest so turn returns to P0.
    g.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();
    // Give P0 an empty field at cell 2.
    g.public.players[0].farm[2].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };

    let transition_sow = g
        .apply_with_decisions(Action {
            space: Space::VegetableSeeds,
            detail: Detail::None,
        })
        .expect("VegetableSeeds apply_with_decisions should succeed");
    let pending_sow = match transition_sow {
        Transition::Paused(p) => p,
        Transition::Completed => panic!("E115 must pause with GrantedAction(Sow)"),
    };
    assert_eq!(
        pending_sow.kind,
        PendingKind::GrantedAction {
            action: GrantedActionKind::Sow,
            trigger_space: Space::VegetableSeeds,
            source_card: "E115".to_owned(),
            optional: true,
        }
    );
    assert_eq!(g.public.players[0].supply.vegetable, 1);

    // Resolve by sowing the vegetable onto field cell 2.
    let done = g
        .resolve_pending_and_resume(PendingResolution::GrantedAction {
            detail: Some(Detail::Sow {
                plantings: vec![Plant {
                    cell: 2,
                    crop: Crop::Vegetable,
                    extra: false,
                }],
                bake: 0,
            }),
        })
        .expect("resolving GrantedAction(Sow) should succeed");
    assert!(matches!(done, Transition::Completed));
    assert_eq!(
        g.public.players[0].farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 2,
        }
    );
}

#[test]
fn e115_does_not_trigger_on_grain_utilization_and_auto_declines_in_oneshot_apply() {
    let mut g = make_game_with_cards(2, vec![find_v05_v10_card("E115", 2)]);
    give_card_to_played(&mut g, 0, "E115");
    g.public.players[0]
        .improvements
        .push(Improvement::Fireplace2);
    if !g.public.revealed.contains(&RoundCard::GrainUtilization) {
        g.public.revealed.push(RoundCard::GrainUtilization);
    }
    g.public.players[0].supply.grain = 1;

    // GrainUtilization must NOT trigger E115.
    let transition = g
        .apply_with_decisions(Action {
            space: Space::GrainUtilization,
            detail: Detail::Sow {
                plantings: vec![],
                bake: 1,
            },
        })
        .expect("GrainUtilization should succeed");
    assert!(
        matches!(transition, Transition::Completed),
        "E115 must NOT trigger on GrainUtilization (only GrainSeeds / VegetableSeeds)"
    );

    // Advance P1 -> back to P0; test one-shot Game::apply() on GrainSeeds auto-declines.
    g.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();
    g.apply(Action {
        space: Space::GrainSeeds,
        detail: Detail::None,
    })
    .expect("one-shot Game::apply() must auto-decline GrantedAction without stalling");
    assert!(!g.has_pending());
    assert_eq!(g.public.players[0].supply.grain, 1);
}

// =========================================================================
// 11. ForbidAction Foundation Test
// =========================================================================

#[test]
fn forbid_action_blocks_prohibited_actions() {
    let forbid_card = CardDefinition {
        use_limit: None,
        id: "TEST_FORBID".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::ForbidAction {
                action: ForbiddenActionKind::PlayOccupation,
            },
            CardEffect::ForbidAction {
                action: ForbiddenActionKind::DiscardResource,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    };
    let mut g = make_game_with_cards(2, vec![forbid_card]);
    give_card_to_played(&mut g, 0, "TEST_FORBID");
    g.public.players[0].supply.wood = 2;

    // Occupation spaces should be forbidden for player 0.
    assert!(g
        .apply(Action {
            space: Space::Lessons,
            detail: Detail::None,
        })
        .is_err());
    // Discarding resources should be forbidden for player 0.
    assert!(g
        .apply_free(
            0,
            FreeAction::DiscardGood {
                good: Good::Wood,
                quantity: 1,
            },
        )
        .is_err());
}

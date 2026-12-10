//! End-to-end scenario tests for complex other-player interaction and pre-work
//! timing occupations:
//! - A128 岸辺の建築士 (Riparian Builder, 3-4p)
//! - A132 居酒屋の店主 (Publican, 3-4p)
//! - B159 農家の大将 (Lieutenant General, 4p)
//! - C112 脱穀者 (Thresher, 2-4p)
//! - C152 人形使い (Puppeteer, 4p)

use agricola_re_ai::cards::{
    verified_complex_other_player_and_timing_cards, CardDefinition, CardEffect, CardKind, CardSet,
    PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail, Plant};
use agricola_re_ai::harvest::SimpleHarvestDetails;
use agricola_re_ai::model::{Config, Crop, Game, Good, House, RoundCard, Space, Tile};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
use agricola_re_ai::registry::build_default_registry;

fn build_game_with_card_set(players: usize, extra_cards: Vec<CardDefinition>) -> Game {
    let mut definitions = verified_complex_other_player_and_timing_cards(players);
    definitions.extend(extra_cards);
    let mut occ_idx = 0usize;
    let mut min_idx = 0usize;
    while definitions
        .iter()
        .filter(|c| c.kind == CardKind::Occupation)
        .count()
        < players * 7
    {
        definitions.push(CardDefinition {
            use_limit: None,
            id: format!("TEST_O_{occ_idx}"),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        });
        occ_idx += 1;
    }
    while definitions
        .iter()
        .filter(|c| c.kind == CardKind::MinorImprovement)
        .count()
        < players * 7
    {
        definitions.push(CardDefinition {
            use_limit: None,
            id: format!("TEST_M_{min_idx}"),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        });
        min_idx += 1;
    }

    let cfg = Config {
        seed: 42,
        additional_action_space_enabled: false,
        players,
    };
    Game::with_cards(cfg, CardSet { definitions }).expect("valid game with cards")
}

/// Move `card_id` from whichever player's hand currently holds it into
/// `owner`'s played_cards, keeping the card-zone partition valid.
fn place_in_played(game: &mut Game, owner: usize, card_id: &str) {
    for hand in &mut game.cards.hands {
        if let Some(pos) = hand.iter().position(|id| id == card_id) {
            hand.remove(pos);
        }
    }
    if !game.public.players[owner]
        .played_cards
        .iter()
        .any(|id| id == card_id)
    {
        game.public.players[owner]
            .played_cards
            .push(card_id.to_owned());
    }
}

/// Move `card_id` into `owner`'s hand, removing it from any other hand.
fn place_in_hand(game: &mut Game, owner: usize, card_id: &str) {
    for hand in &mut game.cards.hands {
        if let Some(pos) = hand.iter().position(|id| id == card_id) {
            hand.remove(pos);
        }
    }
    game.cards.hands[owner].push(card_id.to_owned());
}

/// Advance the round deck cleanly by popping from `hidden_round_deck` until
/// `rc` is revealed, keeping `revealed` + `hidden_round_deck` stage-ordered
/// and `game.validate()`-clean.
fn ensure_revealed(game: &mut Game, rc: RoundCard) {
    while !game.public.revealed.contains(&rc) {
        let next = game.hidden_round_deck.remove(0);
        game.public.revealed.push(next);
        game.public.round = game.public.revealed.len() as u8;
    }
}

/// Advance the round deck cleanly to `target_round` (1..=14).
fn advance_to_round(game: &mut Game, target_round: u8) {
    while game.public.round < target_round {
        let next = game.hidden_round_deck.remove(0);
        game.public.revealed.push(next);
        game.public.round = game.public.revealed.len() as u8;
    }
}

// ============================================================================
// Registry & player-count eligibility
// ============================================================================

#[test]
fn registry_eligibility_matches_player_counts() {
    let reg = build_default_registry().expect("default registry builds");
    let two: Vec<String> = verified_complex_other_player_and_timing_cards(2)
        .into_iter()
        .map(|c| c.id)
        .collect();
    assert_eq!(two, vec!["C112"]);

    let three: Vec<String> = verified_complex_other_player_and_timing_cards(3)
        .into_iter()
        .map(|c| c.id)
        .collect();
    assert!(three.contains(&"C112".to_string()));
    assert!(three.contains(&"A128".to_string()));
    assert!(three.contains(&"A132".to_string()));
    assert!(!three.contains(&"B159".to_string()));
    assert!(!three.contains(&"C152".to_string()));

    let four: Vec<String> = verified_complex_other_player_and_timing_cards(4)
        .into_iter()
        .map(|c| c.id)
        .collect();
    for id in ["A128", "A132", "B159", "C112", "C152"] {
        assert!(four.contains(&id.to_string()), "{id} missing in 4p");
        assert!(
            reg.get_by_external(id).is_some(),
            "{id} missing in registry"
        );
    }
}

// ============================================================================
// A128 岸辺の建築士 (Riparian Builder)
// ============================================================================

#[test]
fn a128_clay_and_stone_room_discounts_and_wood_full_cost() {
    for (house, mat, start_mat, expected_mat_after) in [
        (House::Wood, Good::Wood, 5, 0),   // 5 wood - 0 discount = 5
        (House::Clay, Good::Clay, 4, 0),   // 5 clay - 1 discount = 4
        (House::Stone, Good::Stone, 3, 0), // 5 stone - 2 discount = 3
    ] {
        let mut game = build_game_with_card_set(3, vec![]);
        place_in_played(&mut game, 1, "A128");
        game.public.players[1].house = house;
        game.public.players[1].supply.set(mat, start_mat);
        game.public.players[1].supply.reed = 2;
        game.public.active_player = 0;

        let rooms_before = game.public.players[1].rooms();
        let transition = game
            .apply_with_plans(
                Action {
                    space: Space::ReedBank,
                    detail: Detail::None,
                },
                None,
                None,
                &SimpleHarvestDetails,
            )
            .expect("ReedBank triggers A128 pause");

        let pending = match transition {
            Transition::Paused(p) => p,
            Transition::Completed => panic!("expected A128 pause for {house:?}"),
        };
        assert_eq!(pending.player, 1);
        match &pending.kind {
            PendingKind::BuildRoomDiscountAction {
                source_card,
                valid_room_sites,
                clay_discount,
                stone_discount,
            } => {
                assert_eq!(source_card, "A128");
                assert!(!valid_room_sites.is_empty());
                assert_eq!(*clay_discount, 1);
                assert_eq!(*stone_discount, 2);
            }
            other => panic!("unexpected pending kind: {other:?}"),
        }

        let final_t = game
            .resolve_pending_and_resume(PendingResolution::BuildRoomDiscountAction {
                room_site: Some(0),
            })
            .expect("A128 room build succeeds");
        assert!(matches!(final_t, Transition::Completed));
        assert_eq!(game.public.players[1].rooms(), rooms_before + 1);
        assert_eq!(game.public.players[1].supply.get(mat), expected_mat_after);
        assert_eq!(game.public.players[1].supply.reed, 0);
        game.validate().expect("game state valid after A128");
    }
}

#[test]
fn a128_decline_and_not_triggered_by_owner_or_unaffordable() {
    // 1) Decline leaves resources and room count unchanged
    let mut game = build_game_with_card_set(3, vec![]);
    place_in_played(&mut game, 1, "A128");
    game.public.players[1].house = House::Clay;
    game.public.players[1].supply.clay = 4;
    game.public.players[1].supply.reed = 2;
    game.public.active_player = 0;

    let t = game
        .apply_with_plans(
            Action {
                space: Space::ReedBank,
                detail: Detail::None,
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .unwrap();
    assert!(matches!(t, Transition::Paused(_)));
    let rooms_before = game.public.players[1].rooms();
    game.resolve_pending_and_resume(PendingResolution::BuildRoomDiscountAction { room_site: None })
        .unwrap();
    assert_eq!(game.public.players[1].rooms(), rooms_before);
    assert_eq!(game.public.players[1].supply.clay, 4);
    assert_eq!(game.public.players[1].supply.reed, 2);

    // 2) Owner uses ReedBank -> does NOT trigger A128
    let mut game2 = build_game_with_card_set(3, vec![]);
    place_in_played(&mut game2, 0, "A128");
    game2.public.players[0].house = House::Stone;
    game2.public.players[0].supply.stone = 3;
    game2.public.players[0].supply.reed = 2;
    game2.public.active_player = 0;
    let t2 = game2
        .apply_with_plans(
            Action {
                space: Space::ReedBank,
                detail: Detail::None,
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .unwrap();
    assert!(matches!(t2, Transition::Completed));

    // 3) Unaffordable (only 2 stone instead of 3) -> no pointless pause
    let mut game3 = build_game_with_card_set(3, vec![]);
    place_in_played(&mut game3, 1, "A128");
    game3.public.players[1].house = House::Stone;
    game3.public.players[1].supply.stone = 2;
    game3.public.players[1].supply.reed = 2;
    game3.public.active_player = 0;
    let t3 = game3
        .apply_with_plans(
            Action {
                space: Space::ReedBank,
                detail: Detail::None,
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .unwrap();
    assert!(matches!(t3, Transition::Completed));
}

// ============================================================================
// A132 居酒屋の店主 (Publican)
// ============================================================================

#[test]
fn a132_gift_grain_before_sow_lets_actor_sow_it_and_awards_bonus_point() {
    let mut game = build_game_with_card_set(3, vec![]);
    ensure_revealed(&mut game, RoundCard::GrainUtilization);
    place_in_played(&mut game, 1, "A132");
    // Actor (player 0) has an empty field and 0 grain initially, relying on
    // A132's pre-sow gift of 1 grain to sow!
    game.public.players[0].farm[2].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    game.public.players[0].supply.grain = 0;
    game.public.players[1].supply.grain = 1;
    game.public.active_player = 0;

    let t = game
        .apply_with_plans(
            Action {
                space: Space::GrainUtilization,
                detail: Detail::Sow {
                    plantings: vec![Plant {
                        cell: 2,
                        crop: Crop::Grain,
                    }],
                    bake: 0,
                },
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("GrainUtilization sow pauses for A132");

    let pending = match t {
        Transition::Paused(p) => p,
        Transition::Completed => panic!("expected A132 pre-sow pause"),
    };
    assert_eq!(pending.player, 1);
    assert!(matches!(
        pending.kind,
        PendingKind::BeforeOtherPlayerSowGift {
            actor: 0,
            good: Good::Grain,
            amount: 1,
            bonus_points: 1,
            ..
        }
    ));

    let final_t = game
        .resolve_pending_and_resume(PendingResolution::BeforeOtherPlayerSowGift { give: true })
        .expect("A132 gift enables actor's sow");
    assert!(matches!(final_t, Transition::Completed));
    assert_eq!(game.public.players[1].supply.grain, 0);
    assert_eq!(game.public.players[1].bonus_points, 1);
    assert_eq!(game.public.players[0].supply.grain, 0);
    assert_eq!(
        game.public.players[0].farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3,
        }
    );
    game.validate().expect("game state valid after A132");
}

#[test]
fn a132_decline_and_bake_only_and_owner_sow_do_not_grant_points() {
    // 1) Decline
    let mut game = build_game_with_card_set(3, vec![]);
    ensure_revealed(&mut game, RoundCard::GrainUtilization);
    place_in_played(&mut game, 1, "A132");
    game.public.players[0].farm[2].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    game.public.players[0].supply.grain = 1;
    game.public.players[1].supply.grain = 1;
    game.public.active_player = 0;

    let t = game
        .apply_with_plans(
            Action {
                space: Space::GrainUtilization,
                detail: Detail::Sow {
                    plantings: vec![Plant {
                        cell: 2,
                        crop: Crop::Grain,
                    }],
                    bake: 0,
                },
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .unwrap();
    assert!(matches!(t, Transition::Paused(_)));
    game.resolve_pending_and_resume(PendingResolution::BeforeOtherPlayerSowGift { give: false })
        .unwrap();
    assert_eq!(game.public.players[1].supply.grain, 1);
    assert_eq!(game.public.players[1].bonus_points, 0);

    // 2) Bake-only GrainUtilization (no plantings) does NOT trigger A132
    let mut game2 = build_game_with_card_set(3, vec![]);
    ensure_revealed(&mut game2, RoundCard::GrainUtilization);
    place_in_played(&mut game2, 1, "A132");
    game2.public.players[0]
        .improvements
        .push(agricola_re_ai::model::Improvement::Fireplace2);
    game2
        .public
        .improvement_market
        .retain(|i| *i != agricola_re_ai::model::Improvement::Fireplace2);
    game2.public.players[0].supply.grain = 1;
    game2.public.players[1].supply.grain = 1;
    game2.public.active_player = 0;

    let t2 = game2
        .apply_with_plans(
            Action {
                space: Space::GrainUtilization,
                detail: Detail::Sow {
                    plantings: vec![],
                    bake: 1,
                },
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .unwrap();
    assert!(matches!(t2, Transition::Completed));
    assert_eq!(game2.public.players[1].bonus_points, 0);

    // 3) Owner's own Sow does NOT trigger A132
    let mut game3 = build_game_with_card_set(3, vec![]);
    ensure_revealed(&mut game3, RoundCard::GrainUtilization);
    place_in_played(&mut game3, 0, "A132");
    game3.public.players[0].farm[2].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    game3.public.players[0].supply.grain = 2;
    game3.public.active_player = 0;
    let t3 = game3
        .apply_with_plans(
            Action {
                space: Space::GrainUtilization,
                detail: Detail::Sow {
                    plantings: vec![Plant {
                        cell: 2,
                        crop: Crop::Grain,
                    }],
                    bake: 0,
                },
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .unwrap();
    assert!(matches!(t3, Transition::Completed));
    assert_eq!(game3.public.players[0].bonus_points, 0);
}

// ============================================================================
// B159 農家の大将 (Lieutenant General)
// ============================================================================

#[test]
fn b159_first_field_zero_adjacent_field_food_and_round_14_grain() {
    // 1) First field (no existing field) -> 0 food
    let mut game = build_game_with_card_set(4, vec![]);
    place_in_played(&mut game, 1, "B159");
    let food_before = game.public.players[1].supply.food;
    game.public.active_player = 0;
    game.apply(Action {
        space: Space::Farmland,
        detail: Detail::Plow { cell: 2 },
    })
    .unwrap();
    assert_eq!(game.public.players[1].supply.food, food_before);

    // 2) Second field placed adjacent to existing field in round 5 -> +1 food
    let mut game2 = build_game_with_card_set(4, vec![]);
    place_in_played(&mut game2, 1, "B159");
    advance_to_round(&mut game2, 5);
    game2.public.players[0].farm[2].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    let food_before = game2.public.players[1].supply.food;
    game2.public.active_player = 0;
    game2
        .apply(Action {
            space: Space::Farmland,
            detail: Detail::Plow { cell: 3 }, // orthogonally adjacent to cell 2
        })
        .unwrap();
    assert_eq!(game2.public.players[1].supply.food, food_before + 1);
    assert_eq!(game2.public.players[1].supply.grain, 0);

    // 3) Round 14 -> +1 grain instead of food
    let mut game3 = build_game_with_card_set(4, vec![]);
    place_in_played(&mut game3, 1, "B159");
    advance_to_round(&mut game3, 14);
    game3.public.players[0].farm[2].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    let food_before = game3.public.players[1].supply.food;
    let grain_before = game3.public.players[1].supply.grain;
    game3.public.active_player = 0;
    game3
        .apply(Action {
            space: Space::Farmland,
            detail: Detail::Plow { cell: 3 },
        })
        .unwrap();
    assert_eq!(game3.public.players[1].supply.food, food_before);
    assert_eq!(game3.public.players[1].supply.grain, grain_before + 1);

    // 4) Owner's own adjacent field -> 0
    let mut game4 = build_game_with_card_set(4, vec![]);
    place_in_played(&mut game4, 0, "B159");
    game4.public.players[0].farm[2].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    let food_before = game4.public.players[0].supply.food;
    game4.public.active_player = 0;
    game4
        .apply(Action {
            space: Space::Farmland,
            detail: Detail::Plow { cell: 3 },
        })
        .unwrap();
    assert_eq!(game4.public.players[0].supply.food, food_before);
}

#[test]
fn b159_multi_field_count_helper_covers_detached_and_chained_plows() {
    use agricola_re_ai::card_events::count_adjacent_new_fields;
    use agricola_re_ai::model::Cell;

    let empty = vec![Cell::default(); 15];
    let mut one_field = empty.clone();
    one_field[2].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    assert_eq!(count_adjacent_new_fields(&empty, &one_field), 0);

    // Detached second field (cell 14 not adjacent to cell 2) -> 0
    let mut detached = one_field.clone();
    detached[14].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    assert_eq!(count_adjacent_new_fields(&one_field, &detached), 0);

    // Two new fields chained from cell 2 -> cell 3 -> cell 4: both adjacent -> 2
    let mut chained = one_field.clone();
    chained[3].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    chained[4].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    assert_eq!(count_adjacent_new_fields(&one_field, &chained), 2);

    // Two adjacent fields placed on an empty farm (cell 2 + cell 3): 1st=0, 2nd=1 -> 1
    let mut pair_on_empty = empty.clone();
    pair_on_empty[2].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    pair_on_empty[3].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    assert_eq!(count_adjacent_new_fields(&empty, &pair_on_empty), 1);
}

// ============================================================================
// C112 脱穀者 (Thresher) + C112/A132 Chaining
// ============================================================================

#[test]
fn c112_unlocks_grain_utilization_at_zero_grain_and_buys_before_sow() {
    let mut game = build_game_with_card_set(2, vec![]);
    ensure_revealed(&mut game, RoundCard::GrainUtilization);
    place_in_played(&mut game, 0, "C112");
    game.public.players[0].farm[2].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    game.public.players[0].supply.grain = 0;
    game.public.players[0].supply.food = 1;
    game.public.active_player = 0;

    // C112 unlocks GrainUtilization in legal_spaces even with 0 grain
    assert!(game.legal_spaces().contains(&Space::GrainUtilization));

    let t = game
        .apply_with_plans(
            Action {
                space: Space::GrainUtilization,
                detail: Detail::Sow {
                    plantings: vec![Plant {
                        cell: 2,
                        crop: Crop::Grain,
                    }],
                    bake: 0,
                },
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("GrainUtilization pauses for C112");
    let pending = match t {
        Transition::Paused(p) => p,
        Transition::Completed => panic!("expected C112 pause"),
    };
    assert_eq!(pending.player, 0);
    assert!(matches!(
        pending.kind,
        PendingKind::BeforeWorkerExchange {
            pay_good: Good::Food,
            pay_amount: 1,
            gain_good: Good::Grain,
            gain_amount: 1,
            auto_take: true,
            ..
        }
    ));

    let final_t = game
        .resolve_pending_and_resume(PendingResolution::BeforeWorkerExchange { take: true })
        .expect("C112 buy + sow completes");
    assert!(matches!(final_t, Transition::Completed));
    assert_eq!(game.public.players[0].supply.food, 0);
    assert_eq!(game.public.players[0].supply.grain, 0);
    assert_eq!(
        game.public.players[0].farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3,
        }
    );
    game.validate().expect("game state valid after C112");
}

#[test]
fn c112_triggers_on_farmland_not_forest_and_chains_with_a132() {
    // 1) Forest does NOT trigger C112
    let mut game = build_game_with_card_set(3, vec![]);
    place_in_played(&mut game, 0, "C112");
    game.public.players[0].supply.food = 2;
    game.public.active_player = 0;
    let t = game
        .apply_with_plans(
            Action {
                space: Space::Forest,
                detail: Detail::None,
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .unwrap();
    assert!(matches!(t, Transition::Completed));

    // 2) Farmland triggers C112 (decline works cleanly)
    let mut game2 = build_game_with_card_set(3, vec![]);
    place_in_played(&mut game2, 0, "C112");
    game2.public.players[0].supply.food = 2;
    game2.public.active_player = 0;
    let t2 = game2
        .apply_with_plans(
            Action {
                space: Space::Farmland,
                detail: Detail::Plow { cell: 2 },
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .unwrap();
    assert!(matches!(t2, Transition::Paused(_)));
    game2
        .resolve_pending_and_resume(PendingResolution::BeforeWorkerExchange { take: false })
        .unwrap();
    assert_eq!(game2.public.players[0].supply.food, 2);
    assert_eq!(game2.public.players[0].supply.grain, 0);

    // 3) C112 (actor, p0) + A132 (other player, p1) chain on Cultivation!
    let mut game3 = build_game_with_card_set(3, vec![]);
    ensure_revealed(&mut game3, RoundCard::Cultivation);
    place_in_played(&mut game3, 0, "C112");
    place_in_played(&mut game3, 1, "A132");
    game3.public.players[0].farm[2].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    game3.public.players[0].supply.food = 1;
    game3.public.players[0].supply.grain = 0;
    game3.public.players[1].supply.grain = 1;
    game3.public.active_player = 0;

    // Actor plows cell 3 and sows BOTH cell 2 and cell 3 with grain (needs 2 grain: 1 from C112 + 1 from A132!)
    let t3 = game3
        .apply_with_plans(
            Action {
                space: Space::Cultivation,
                detail: Detail::Cultivate {
                    plow: Some(3),
                    plantings: vec![
                        Plant {
                            cell: 2,
                            crop: Crop::Grain,
                        },
                        Plant {
                            cell: 3,
                            crop: Crop::Grain,
                        },
                    ],
                },
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .unwrap();
    let p1 = match t3 {
        Transition::Paused(p) => p,
        Transition::Completed => panic!("expected C112 pause first"),
    };
    assert_eq!(p1.player, 0);
    assert!(matches!(p1.kind, PendingKind::BeforeWorkerExchange { .. }));

    // Save & load round-trip while paused on Continuation::BeforeWork!
    let saved = serde_json::to_string(&game3).expect("save paused BeforeWork game");
    let mut loaded: Game = serde_json::from_str(&saved).expect("load paused BeforeWork game");
    assert_eq!(loaded.state_hash(), game3.state_hash());

    let t4 = loaded
        .resolve_pending_and_resume(PendingResolution::BeforeWorkerExchange { take: true })
        .unwrap();
    let p2 = match t4 {
        Transition::Paused(p) => p,
        Transition::Completed => panic!("expected A132 pause second"),
    };
    assert_eq!(p2.player, 1);
    assert!(matches!(
        p2.kind,
        PendingKind::BeforeOtherPlayerSowGift { .. }
    ));

    let t5 = loaded
        .resolve_pending_and_resume(PendingResolution::BeforeOtherPlayerSowGift { give: true })
        .unwrap();
    assert!(matches!(t5, Transition::Completed));
    assert_eq!(loaded.public.players[0].supply.food, 0);
    assert_eq!(loaded.public.players[0].supply.grain, 0);
    assert_eq!(loaded.public.players[1].supply.grain, 0);
    assert_eq!(loaded.public.players[1].bonus_points, 1);
    assert_eq!(
        loaded.public.players[0].farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3,
        }
    );
    assert_eq!(
        loaded.public.players[0].farm[3].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3,
        }
    );
    loaded.validate().expect("loaded chained game valid");
}

// ============================================================================
// C152 人形使い (Puppeteer)
// ============================================================================

#[test]
fn c152_pay_actor_one_food_to_play_free_occupation_with_on_play_effect() {
    let bonus_occ = CardDefinition {
        use_limit: None,
        id: "TEST_ON_PLAY_OCC".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::OnPlayGain {
            good: Good::Wood,
            amount: 2,
        }],
        post_play: PostPlayDestination::PlayedArea,
    };
    let mut game = build_game_with_card_set(4, vec![bonus_occ]);
    place_in_played(&mut game, 1, "C152");
    place_in_hand(&mut game, 1, "TEST_ON_PLAY_OCC");
    game.public.players[1].supply.food = 1; // Only 1 food (enough for actor, 0 for occupation cost!)
    let actor_food_before = game.public.players[0].supply.food;
    let tp_accum = *game
        .public
        .accumulations
        .get(&Space::TravelingPlayers)
        .unwrap_or(&0);
    game.public.active_player = 0;

    let t = game
        .apply_with_plans(
            Action {
                space: Space::TravelingPlayers,
                detail: Detail::None,
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("TravelingPlayers triggers C152");

    let pending = match t {
        Transition::Paused(p) => p,
        Transition::Completed => panic!("expected C152 pause"),
    };
    assert_eq!(pending.player, 1);
    match &pending.kind {
        PendingKind::PayActorPlayFreeOccupation {
            source_card,
            actor,
            food_to_actor,
            playable_occupations,
        } => {
            assert_eq!(source_card, "C152");
            assert_eq!(*actor, 0);
            assert_eq!(*food_to_actor, 1);
            assert!(playable_occupations.contains(&"TEST_ON_PLAY_OCC".to_string()));
        }
        other => panic!("unexpected pending kind: {other:?}"),
    }

    let final_t = game
        .resolve_pending_and_resume(PendingResolution::PayActorPlayFreeOccupation {
            card_id: Some("TEST_ON_PLAY_OCC".to_owned()),
        })
        .expect("C152 occupation play succeeds");
    assert!(matches!(final_t, Transition::Completed));
    assert_eq!(game.public.players[1].supply.food, 0);
    assert_eq!(
        game.public.players[0].supply.food,
        actor_food_before + tp_accum + 1
    );
    assert!(game.public.players[1]
        .played_cards
        .contains(&"TEST_ON_PLAY_OCC".to_string()));
    assert_eq!(game.public.players[1].supply.wood, 2); // on_play effect fired!
    game.validate().expect("game state valid after C152");
}

#[test]
fn c152_decline_and_fishing_not_triggered_and_headless_apply_never_stalls() {
    // 1) Decline
    let mut game = build_game_with_card_set(4, vec![]);
    place_in_played(&mut game, 1, "C152");
    game.public.players[1].supply.food = 2;
    let played_before = game.public.players[1].played_cards.len();
    game.public.active_player = 0;

    let t = game
        .apply_with_plans(
            Action {
                space: Space::TravelingPlayers,
                detail: Detail::None,
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .unwrap();
    assert!(matches!(t, Transition::Paused(_)));
    game.resolve_pending_and_resume(PendingResolution::PayActorPlayFreeOccupation {
        card_id: None,
    })
    .unwrap();
    assert_eq!(game.public.players[1].supply.food, 2);
    assert_eq!(game.public.players[1].played_cards.len(), played_before);

    // 2) Fishing does NOT trigger C152
    let mut game2 = build_game_with_card_set(4, vec![]);
    place_in_played(&mut game2, 1, "C152");
    game2.public.players[1].supply.food = 2;
    game2.public.active_player = 0;
    let t2 = game2
        .apply_with_plans(
            Action {
                space: Space::Fishing,
                detail: Detail::None,
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .unwrap();
    assert!(matches!(t2, Transition::Completed));

    // 3) Headless one-shot `Game::apply` never stalls on A128 / C152 / C112 / A132
    let mut game3 = build_game_with_card_set(4, vec![]);
    place_in_played(&mut game3, 1, "A128");
    place_in_played(&mut game3, 2, "C152");
    game3.public.players[1].house = House::Stone;
    game3.public.players[1].supply.stone = 3;
    game3.public.players[1].supply.reed = 2;
    game3.public.players[2].supply.food = 2;
    game3.public.active_player = 0;
    game3
        .apply(Action {
            space: Space::ReedBank,
            detail: Detail::None,
        })
        .expect("headless apply completes cleanly with A128");
    game3
        .apply(Action {
            space: Space::TravelingPlayers,
            detail: Detail::None,
        })
        .expect("headless apply completes cleanly with C152");
    game3.validate().expect("headless game valid");
}

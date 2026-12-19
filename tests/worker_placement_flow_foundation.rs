//! Foundation tests for Worker Placement Flow Exceptions (P1 items 4–7):
//! 1. `AccumulationMatcher::AnyGoods` + generalized `BakeBread` (`AfterWorkerMatcherBakeBread`
//!    and dynamic `source_card` ID)
//! 2. `PublicState::deferred_placements` + turn derivation, round-end, and validation
//! 3. `PendingKind::PlaceAdditionalWorker` + `DeltaExpectation` + save/load/replay + v5 hash
//!    invariance.

use agricola_re_ai::cards::{
    AccumulationMatcher, CardDefinition, CardEffect, CardKind, CardSet, PostPlayDestination,
};
use agricola_re_ai::engine::{expected_active_player_with_deferred, Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, Improvement, Space};
use agricola_re_ai::pending::{PendingDecision, PendingKind, PendingResolution, Transition};
use agricola_re_ai::validation::{check_incremental_additional_worker, Verdict};

fn make_card(id: &str, kind: CardKind, effects: Vec<CardEffect>) -> CardDefinition {
    CardDefinition {
        id: id.to_string(),
        kind,
        cost: vec![],
        points: 0,
        effects,
        post_play: PostPlayDestination::PlayedArea,
        use_limit: None,
    }
}

/// Build a valid 2-player fixture game whose player 0 already has `fixture_card`
/// in play (without touching `verified_basic_card_set`).
fn fixture_game_with_played_minor(fixture_card: CardDefinition) -> Game {
    let fixture_id = fixture_card.id.clone();
    let mut definitions = vec![fixture_card];
    let mut p0_hand = vec![fixture_id.clone()];
    let mut p1_hand = Vec::new();

    // Pad to 7 minors + 7 occupations per player (14 + 14 total) so CardSet::validate passes.
    for i in 1..14 {
        let id = format!("FX_M{i:02}");
        definitions.push(make_card(
            &id,
            CardKind::MinorImprovement,
            vec![CardEffect::OnPlayGain {
                good: Good::Food,
                amount: 1,
            }],
        ));
        if i < 7 {
            p0_hand.push(id);
        } else {
            p1_hand.push(id);
        }
    }
    for i in 0..14 {
        let id = format!("FX_O{i:02}");
        definitions.push(make_card(
            &id,
            CardKind::Occupation,
            vec![CardEffect::OnPlayGain {
                good: Good::Food,
                amount: 1,
            }],
        ));
        if i < 7 {
            p0_hand.push(id);
        } else {
            p1_hand.push(id);
        }
    }

    let config = Config {
        players: 2,
        seed: 11,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards_and_hands_with_start_player(
        config,
        CardSet { definitions },
        vec![p0_hand, p1_hand],
        0,
    )
    .expect("fixture game should initialize");

    // Move the fixture card from P0's hand into P0's played area so card-location
    // partition invariants remain valid.
    game.cards.hands[0].retain(|id| id != &fixture_id);
    game.public.players[0].played_cards.push(fixture_id);
    game.validate()
        .expect("fixture setup must pass full validation");
    game
}

#[test]
fn any_goods_matcher_bake_bread_triggers_on_goods_accumulations_with_fixture_card_id() {
    let fixture_card = make_card(
        "FX_STEAM",
        CardKind::MinorImprovement,
        vec![CardEffect::AfterWorkerMatcherBakeBread {
            matcher: AccumulationMatcher::AnyGoods,
        }],
    );

    for target_space in [
        Space::Forest,
        Space::ClayPit,
        Space::ReedBank,
        Space::Fishing,
    ] {
        let mut game = fixture_game_with_played_minor(fixture_card.clone());
        // Give P0 a baking improvement (Fireplace2: 1 grain -> 2 food) and 2 grain.
        game.public
            .improvement_market
            .retain(|&imp| imp != Improvement::Fireplace2);
        game.public.players[0]
            .improvements
            .push(Improvement::Fireplace2);
        game.public.players[0].supply.grain = 2;
        let food_before = game.public.players[0].supply.food;

        let transition = game
            .apply_with_decisions(Action {
                space: target_space,
                detail: Detail::None,
            })
            .expect("placement on goods accumulation space should succeed");

        let Transition::Paused(pending) = transition else {
            panic!("expected PendingKind::BakeBread pause on {target_space:?}");
        };
        match &pending.kind {
            PendingKind::BakeBread {
                source_card,
                trigger_space,
            } => {
                assert_eq!(
                    source_card, "FX_STEAM",
                    "BakeBread must use the triggering card's actual ID, not hardcoded A024"
                );
                assert_eq!(*trigger_space, target_space);
            }
            other => panic!("expected BakeBread pending on {target_space:?}, got {other:?}"),
        }

        let resumed = game
            .resolve_pending_and_resume(PendingResolution::BakeBread { confirmed: true })
            .expect("resolving BakeBread should succeed");
        assert_eq!(resumed, Transition::Completed);
        assert_eq!(game.public.players[0].supply.grain, 0);
        // Fishing also yields 1 food on round 1; Fireplace2 bakes 2 grain -> 4 food.
        let expected_space_food = if target_space == Space::Fishing { 1 } else { 0 };
        assert_eq!(
            game.public.players[0].supply.food,
            food_before + expected_space_food + 4
        );
        game.validate().expect("state after bake must validate");
    }

    // Non-accumulation space (Farmland / PlowField) must NOT trigger AnyGoods.
    let mut game = fixture_game_with_played_minor(fixture_card);
    game.public
        .improvement_market
        .retain(|&imp| imp != Improvement::Fireplace2);
    game.public.players[0]
        .improvements
        .push(Improvement::Fireplace2);
    game.public.players[0].supply.grain = 2;

    let transition = game
        .apply_with_decisions(Action {
            space: Space::Farmland,
            detail: Detail::Plow { cell: 2 },
        })
        .expect("Farmland placement should succeed");
    assert_eq!(
        transition,
        Transition::Completed,
        "Farmland is not a goods accumulation space and must not trigger BakeBread"
    );
    assert_eq!(game.public.players[0].supply.grain, 2);
}

#[test]
fn after_worker_space_bake_bread_uses_actual_card_id() {
    let fixture_card = make_card(
        "FX_THRESH",
        CardKind::MinorImprovement,
        vec![CardEffect::AfterWorkerSpaceBakeBread {
            spaces: vec![Space::Farmland],
        }],
    );
    let mut game = fixture_game_with_played_minor(fixture_card);
    game.public
        .improvement_market
        .retain(|&imp| imp != Improvement::Fireplace2);
    game.public.players[0]
        .improvements
        .push(Improvement::Fireplace2);
    game.public.players[0].supply.grain = 1;

    let Transition::Paused(pending) = game
        .apply_with_decisions(Action {
            space: Space::Farmland,
            detail: Detail::Plow { cell: 2 },
        })
        .expect("Farmland should trigger fixture space bake")
    else {
        panic!("expected BakeBread pause");
    };
    assert_eq!(
        pending.kind,
        PendingKind::BakeBread {
            source_card: "FX_THRESH".to_string(),
            trigger_space: Space::Farmland,
        }
    );
}

#[test]
fn deferred_placements_delay_round_end_and_reset_on_start_round() {
    let config = Config {
        players: 2,
        seed: 7,
        additional_action_space_enabled: false,
    };
    let mut game = Game::new(config);
    let first = game.public.active_player;
    let second = 1 - first;
    assert_eq!(game.public.round, 1);
    assert!(game.public.deferred_placements.is_empty());

    // Defer `first`'s first normal turn: consumes 1 normal turn slot, adds 1 deferred
    // placement, and passes turn to `second`.
    game.public
        .defer_worker_placement(first)
        .expect("deferring first player's turn should succeed");
    assert_eq!(game.public.workers_placed[first], 1);
    assert_eq!(game.public.workers_placed[second], 0);
    assert_eq!(game.public.deferred_for(first), 1);
    assert_eq!(game.public.deferred_for(second), 0);
    assert_eq!(game.public.remaining_placements(first), 2);
    assert_eq!(game.public.remaining_placements(second), 2);
    assert_eq!(game.public.active_player, second);
    game.validate()
        .expect("state with deferred placement must pass full validation");

    // `second` normal turn 1 -> `first` normal turn 2 -> `second` normal turn 2.
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .expect("second player normal turn 1");
    assert_eq!(game.public.active_player, first);
    assert_eq!(game.public.round, 1);

    game.apply(Action {
        space: Space::ClayPit,
        detail: Detail::None,
    })
    .expect("first player normal turn 2");
    assert_eq!(game.public.active_player, second);
    assert_eq!(game.public.round, 1);

    game.apply(Action {
        space: Space::ReedBank,
        detail: Detail::None,
    })
    .expect("second player normal turn 2");

    // Both players exhausted normal quota, but `first` still has 1 deferred placement:
    // round MUST NOT end early, and `first` becomes active for the deferred placement.
    assert_eq!(
        game.public.round, 1,
        "round must not end while deferred placements remain"
    );
    assert_eq!(game.public.workers_placed, vec![2, 2]);
    assert_eq!(game.public.deferred_for(first), 1);
    assert_eq!(game.public.active_player, first);
    assert_eq!(
        expected_active_player_with_deferred(
            second,
            &game.public.workers_placed,
            &game.public.work_quota,
            &game.public.deferred_placements,
        ),
        first
    );
    game.validate()
        .expect("state entering deferred phase must pass full validation");

    // Cannot defer again when normal quota is already exhausted.
    assert!(game.public.defer_worker_placement(first).is_err());
    assert!(game.public.defer_worker_placement(99).is_err());

    // `first` places the deferred worker -> round completes and advances to round 2.
    game.apply(Action {
        space: Space::Fishing,
        detail: Detail::None,
    })
    .expect("first player deferred placement");

    assert_eq!(
        game.public.round, 2,
        "round should advance once deferred placement finishes"
    );
    assert!(
        game.public.deferred_placements.is_empty(),
        "start_round must reset deferred_placements"
    );
    game.validate()
        .expect("round 2 state after deferred placement must validate");
}

#[test]
fn place_additional_worker_accept_decline_occupied_validation_and_replay() {
    let make_game = |seed| {
        Game::new(Config {
            players: 2,
            seed,
            additional_action_space_enabled: false,
        })
    };

    // 1. Default resolution declines (`None`), and declining changes nothing.
    let mut game = make_game(31);
    let p0 = game.public.active_player;
    let kind_decline = PendingKind::PlaceAdditionalWorker {
        source_card: "FX_EXTRA".to_string(),
        player: p0,
        offered_spaces: vec![Space::ClayPit, Space::ReedBank],
        allow_occupied: false,
        execute_space_action: true,
        consume_quota: true,
    };
    assert_eq!(
        kind_decline.default_resolution(),
        Some(PendingResolution::PlaceAdditionalWorker { action: None })
    );

    let baseline_hash = game.state_hash();
    game.pending = Some(PendingDecision::new(
        1,
        p0,
        kind_decline,
        baseline_hash.clone(),
        serde_json::json!({ "card": "FX_EXTRA" }),
    ));

    // Reject unoffered space cleanly without consuming pending.
    let bad = game.resolve_pending_and_resume(PendingResolution::PlaceAdditionalWorker {
        action: Some(Action {
            space: Space::Fishing,
            detail: Detail::None,
        }),
    });
    assert!(bad.is_err(), "unoffered space must be rejected");
    assert!(
        game.pending.is_some(),
        "failed resolution must keep pending intact"
    );

    // Decline leaves state identical to baseline.
    let res = game
        .resolve_pending_and_resume(PendingResolution::PlaceAdditionalWorker { action: None })
        .expect("declining additional worker should succeed");
    assert_eq!(res, Transition::Completed);
    assert_eq!(game.state_hash(), baseline_hash);
    game.validate().expect("declined state must validate");

    // 2. Accept with consume_quota = true, execute_space_action = true, allow_occupied = false.
    let mut game_accept = make_game(41);
    let actor = game_accept.public.active_player;
    let clay_before = game_accept.public.players[actor].supply.clay;
    game_accept.pending = Some(PendingDecision::new(
        1,
        actor,
        PendingKind::PlaceAdditionalWorker {
            source_card: "FX_B094".to_string(),
            player: actor,
            offered_spaces: vec![Space::ClayPit, Space::ReedBank],
            allow_occupied: false,
            execute_space_action: true,
            consume_quota: true,
        },
        game_accept.state_hash(),
        serde_json::json!({ "card": "FX_B094" }),
    ));
    game_accept
        .resolve_pending_and_resume(PendingResolution::PlaceAdditionalWorker {
            action: Some(Action {
                space: Space::ClayPit,
                detail: Detail::None,
            }),
        })
        .expect("accepting offered unused space should succeed");
    assert!(game_accept.public.used.contains(&Space::ClayPit));
    assert_eq!(
        game_accept.public.space_occupants.get(&Space::ClayPit),
        Some(&1)
    );
    assert_eq!(game_accept.public.workers_placed[actor], 1);
    assert_eq!(
        game_accept.public.players[actor].supply.clay,
        clay_before + 1
    );
    game_accept
        .validate()
        .expect("accepted quota placement must validate");

    // 3. allow_occupied = false rejects an already-occupied space; allow_occupied = true with
    //    consume_quota = false and execute_space_action = false places an extra token cleanly.
    let mut game_occ = make_game(53);
    game_occ
        .apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("first player occupies Forest");
    let other = game_occ.public.active_player;
    let wood_other_before = game_occ.public.players[other].supply.wood;
    let placed_other_before = game_occ.public.workers_placed[other];

    game_occ.pending = Some(PendingDecision::new(
        1,
        other,
        PendingKind::PlaceAdditionalWorker {
            source_card: "FX_NO_OCC".to_string(),
            player: other,
            offered_spaces: vec![Space::Forest],
            allow_occupied: false,
            execute_space_action: false,
            consume_quota: false,
        },
        game_occ.state_hash(),
        serde_json::json!({ "card": "FX_NO_OCC" }),
    ));
    assert!(
        game_occ
            .resolve_pending_and_resume(PendingResolution::PlaceAdditionalWorker {
                action: Some(Action {
                    space: Space::Forest,
                    detail: Detail::None,
                }),
            })
            .is_err(),
        "occupied space must be rejected when allow_occupied is false"
    );

    game_occ.pending = Some(PendingDecision::new(
        2,
        other,
        PendingKind::PlaceAdditionalWorker {
            source_card: "FX_D151".to_string(),
            player: other,
            offered_spaces: vec![Space::Forest],
            allow_occupied: true,
            execute_space_action: false,
            consume_quota: false,
        },
        game_occ.state_hash(),
        serde_json::json!({ "card": "FX_D151" }),
    ));
    game_occ
        .resolve_pending_and_resume(PendingResolution::PlaceAdditionalWorker {
            action: Some(Action {
                space: Space::Forest,
                detail: Detail::None,
            }),
        })
        .expect("occupied space must succeed when allow_occupied is true");
    assert_eq!(
        game_occ.public.space_occupants.get(&Space::Forest),
        Some(&2)
    );
    assert_eq!(game_occ.public.workers_placed[other], placed_other_before);
    assert_eq!(game_occ.public.extra_placements, 1);
    assert_eq!(
        game_occ.public.players[other].supply.wood,
        wood_other_before
    );
    game_occ
        .validate()
        .expect("non-quota occupied placement must validate");

    // 4. Serde round-trip for PendingKind/PendingResolution + save/load/replay + v5 hash
    //    invariance.
    let decision = PendingDecision::new(
        9,
        p0,
        PendingKind::PlaceAdditionalWorker {
            source_card: "FX_SAVE".to_string(),
            player: p0,
            offered_spaces: vec![Space::ClayPit],
            allow_occupied: true,
            execute_space_action: true,
            consume_quota: true,
        },
        baseline_hash,
        serde_json::json!({}),
    );
    let encoded_dec = serde_json::to_string(&decision).expect("serialize PendingDecision");
    let decoded_dec: PendingDecision =
        serde_json::from_str(&encoded_dec).expect("deserialize PendingDecision");
    assert_eq!(decoded_dec, decision);

    let resolution = PendingResolution::PlaceAdditionalWorker {
        action: Some(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        }),
    };
    let encoded_res = serde_json::to_string(&resolution).expect("serialize PendingResolution");
    let decoded_res: PendingResolution =
        serde_json::from_str(&encoded_res).expect("deserialize PendingResolution");
    assert_eq!(decoded_res, resolution);

    // Save/load round-trip on a normal game proves v5 state_hash invariance and
    // skip_serializing_if cleanliness for unused deferred_placements / extra_placements.
    let g_save = make_game(61);
    let hash_before_save = g_save.state_hash();
    let json = g_save.save_json().expect("save_json should succeed");
    assert!(
        !json.contains("deferred_placements"),
        "unused deferred_placements must be omitted from JSON"
    );
    assert!(
        !json.contains("extra_placements"),
        "zero extra_placements must be omitted from JSON"
    );
    let loaded = Game::load_json(&json).expect("load_json should succeed");
    assert_eq!(loaded.state_hash(), hash_before_save);

    // 5. DeltaExpectation / check_incremental_additional_worker accepts a 2-worker,
    //    2-space logical move by the active player.
    let pre = make_game(71);
    let actor = pre.public.active_player;
    let mut post = pre.clone();
    post.pending = Some(PendingDecision::new(
        1,
        actor,
        PendingKind::PlaceAdditionalWorker {
            source_card: "FX_DELTA".to_string(),
            player: actor,
            offered_spaces: vec![Space::ClayPit],
            allow_occupied: false,
            execute_space_action: true,
            consume_quota: true,
        },
        post.state_hash(),
        serde_json::json!({}),
    ));
    post.resolve_pending_and_resume(PendingResolution::PlaceAdditionalWorker {
        action: Some(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        }),
    })
    .expect("additional worker placement");
    post.apply(Action {
        space: Space::ReedBank,
        detail: Detail::None,
    })
    .expect("normal worker placement");
    assert_eq!(
        check_incremental_additional_worker(&post, &pre),
        Verdict::Pass,
        "2-worker 2-space logical move must pass additional-worker incremental validation"
    );
}

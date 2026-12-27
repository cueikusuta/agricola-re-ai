use super::*;
use crate::engine::{Action, Detail, FreeAction};
use crate::model::{Config, Game, Space};
use crate::policy::{CardChoiceDetails, DetailPolicy, RandomPolicy, SpacePolicy};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

fn cardless(players: usize, seed: u64) -> Game {
    Game::new(Config {
        players,
        seed,
        additional_action_space_enabled: false,
    })
}

#[test]
fn turn_flow_preserves_empty_v5_and_protects_open_windows() {
    use crate::turn_flow_windows::{ActionWindowKind, TurnFlowState};

    let game = cardless(2, 2635);
    let mut post = game.clone();
    post.turn_flow = TurnFlowState::new(game.public.round);
    assert_eq!(post.state_hash(), game.state_hash());
    assert_eq!(post.integrity_hash(), game.integrity_hash());
    let json = serde_json::to_value(&post).unwrap();
    assert!(json.get("turn_flow").is_none());
    let restored: Game = serde_json::from_value(json).unwrap();
    assert_eq!(restored.integrity_hash(), game.integrity_hash());

    let actor = game.public.active_player;
    post.turn_flow
        .open_window(actor, "B024", ActionWindowKind::Anytime, true);
    assert_ne!(post.state_hash(), game.state_hash());
    assert_ne!(post.integrity_hash(), game.integrity_hash());
    assert_eq!(post.search_clone().state_hash(), post.state_hash());
    let mut tampered = post.clone();
    tampered.turn_flow.open_windows[0].consumed = true;
    assert_ne!(tampered.state_hash(), post.state_hash());
    assert_ne!(tampered.integrity_hash(), post.integrity_hash());
    assert!(matches!(
        check_free_action(&tampered, &post, actor),
        Verdict::Fail(_)
    ));
    assert_eq!(check_free_action(&post, &post, actor), Verdict::Unsure);
}

#[test]
fn turn_flow_injection_rejected_on_valid_placement() {
    let (pre, mut post) = transitions(2, 2635, 8)
        .into_iter()
        .find(|(pre, post)| check_incremental(post, pre) == Verdict::Pass)
        .unwrap();
    post.turn_flow.next_window_id = 42;
    assert!(matches!(check_incremental(&post, &pre), Verdict::Fail(_)));
}

/// Drive a cardless game with a fixed-seed random policy and produce
/// (pre, post) pairs around every applied work move.
fn transitions(players: usize, seed: u64, moves: usize) -> Vec<(Game, Game)> {
    let mut game = cardless(players, seed);
    let mut rng = ChaCha8Rng::seed_from_u64(seed ^ 0xBEEF);
    let mut result = Vec::new();
    for _ in 0..moves {
        let id = game.public.active_player;
        let obs = game.observation(id).unwrap();
        let legal = game.legal_spaces();
        let space = RandomPolicy
            .select(&obs, &legal, &mut rng)
            .expect("random policy must find a legal space");
        let action = CardChoiceDetails
            .produce(&obs, space)
            .expect("detail producer must supply a legal action");
        let pre = game.clone();
        game.apply(action).expect("random policy action must apply");
        result.push((pre, game.clone()));
    }
    result
}

#[test]
fn mid_round_moves_pass_incremental_and_match_full() {
    for players in [2usize, 3, 4] {
        let pairs = transitions(players, 7, 24);
        let mid_round: Vec<_> = pairs
            .iter()
            .filter(|(pre, post)| {
                post.public.round == pre.public.round
                    && post.public.start_player == pre.public.start_player
            })
            .collect();
        assert!(
            !mid_round.is_empty(),
            "no plain mid-round moves sampled for {players} players"
        );
        for (pre, post) in mid_round {
            assert_eq!(
                check_incremental(post, pre),
                Verdict::Pass,
                "mid-round move must pass incremental validation"
            );
            check_incremental_or_full(post, pre).unwrap();
            assert_eq!(check_full(post), Ok(()));
        }
        // MeetingPlace moves legitimately change the start player; they
        // must still be accepted, via the fallback path.
        let start_moves: Vec<_> = pairs
            .iter()
            .filter(|(pre, post)| {
                post.public.round == pre.public.round
                    && post.public.start_player != pre.public.start_player
            })
            .collect();
        for (pre, post) in start_moves {
            assert_eq!(check_incremental(post, pre), Verdict::Unsure);
            check_incremental_or_full(post, pre).unwrap();
        }
    }
}

#[test]
fn round_transitions_decline_to_full() {
    let mut game = cardless(2, 19);
    let before = game.clone();
    let mut rng = ChaCha8Rng::seed_from_u64(31);
    for _ in 0..4 {
        let id = game.public.active_player;
        let obs = game.observation(id).unwrap();
        let legal = game.legal_spaces();
        let space = RandomPolicy
            .select(&obs, &legal, &mut rng)
            .expect("legal space");
        let action = CardChoiceDetails
            .produce(&obs, space)
            .expect("legal detail");
        game.apply(action).unwrap();
    }
    assert_eq!(game.public.round, 2);
    assert_eq!(check_incremental(&game, &before), Verdict::Unsure);
    // Fallback path accepts it via the full validator.
    check_incremental_or_full(&game, &before).unwrap();
}

#[test]
fn tampered_actor_farm_is_never_accepted() {
    let (pre, mut post) = transitions(2, 23, 6)
        .into_iter()
        .next()
        .expect("at least one transition");
    // Corrupt the actor's farm: a stable on a room tile.
    let actor = pre.public.active_player;
    post.public.players[actor].farm[0].stable = true;
    let verdict = check_incremental(&post, &pre);
    assert!(
        matches!(verdict, Verdict::Fail(_) | Verdict::Unsure),
        "corrupted farm must not pass"
    );
    if let Verdict::Unsure = verdict {
        assert!(check_full(&post).is_err());
    }
}

#[test]
fn missing_used_space_is_rejected() {
    let (pre, mut post) = transitions(2, 29, 6)
        .into_iter()
        .next()
        .expect("at least one transition");
    // Roll back the used-set change: worker counts then disagree.
    let space = *post
        .public
        .used
        .difference(&pre.public.used)
        .next()
        .expect("one new space");
    post.public.used.remove(&space);
    assert!(matches!(check_incremental(&post, &pre), Verdict::Fail(_)));
}

#[test]
fn full_validation_wraps_engine_validate() {
    let game = cardless(3, 37);
    assert_eq!(check_full(&game), Ok(()));
    let mut broken = game.clone();
    broken.public.round = 99;
    assert!(check_full(&broken).is_err());
}

#[test]
fn search_clone_is_lightweight_and_independent() {
    let mut game = cardless(4, 41);
    let mut rng = ChaCha8Rng::seed_from_u64(41);
    for _ in 0..8 {
        let id = game.public.active_player;
        let obs = game.observation(id).unwrap();
        let legal = game.legal_spaces();
        let space = RandomPolicy
            .select(&obs, &legal, &mut rng)
            .expect("legal space");
        let action = CardChoiceDetails
            .produce(&obs, space)
            .expect("legal detail");
        game.apply(action).unwrap();
    }
    let original_hash = game.state_hash();
    let original_events = game.log.events.len();
    let probe = game.search_clone();
    // Lightweight: no events, hash preserved, record disabled.
    assert_eq!(probe.state_hash(), original_hash);
    assert_eq!(probe.log.events.len(), 0);
    assert!(!probe.record_events);
    // Independence: a failed application must not touch the original.
    let mut failing = probe.clone();
    let bad = Action {
        space: Space::Forest,
        detail: Detail::Fence {
            pastures: vec![vec![0, 5]],
        },
    };
    assert!(failing.apply(bad).is_err());
    assert_eq!(game.state_hash(), original_hash);
    assert_eq!(game.log.events.len(), original_events);
    // Card definitions are shared, mutating a clone never writes through.
    assert!(std::sync::Arc::ptr_eq(&probe.card_set, &game.card_set));
}

#[test]
fn improvement_market_and_cards_decline_to_full() {
    let set = crate::cards::verified_basic_card_set(2).expect("verified card set");
    let game = Game::with_cards(
        Config {
            players: 2,
            seed: 43,
            additional_action_space_enabled: false,
        },
        set,
    )
    .expect("card game");
    let pre = game.clone();
    let mut post = game.clone();
    let id = post
        .public
        .improvement_market
        .pop()
        .expect("non-empty market");
    post.public.players[0].improvements.push(id);
    // A purchase outside the engine's work-move shape: the incremental
    // layer must decline (Fail/Unsure), never guess.
    let verdict = check_incremental(&post, &pre);
    assert!(matches!(verdict, Verdict::Fail(_) | Verdict::Unsure));
    // Restore the market and re-check: legal state again.
    let mut restored = post;
    let imp = restored.public.players[0].improvements.pop().unwrap();
    restored.public.improvement_market.push(imp);
    restored.public.improvement_market.sort();
    assert_eq!(check_full(&restored), Ok(()));
}

/// Review P1-2 regression: a major improvement outright REMOVED (the
/// counter-example from the review: `improvement_market.pop()` without
/// re-adding it anywhere) must never reach `Pass`, because
/// `check_full` rejects it ("major improvement duplicated or missing").
/// The per-item multiset check makes this a definite `Fail`.
#[test]
fn removed_major_improvement_is_never_pass() {
    let (pre, mut post) = transitions(2, 47, 6)
        .into_iter()
        .next()
        .expect("at least one transition");
    assert!(
        !post.public.improvement_market.is_empty(),
        "setup: market must be non-empty"
    );
    post.public.improvement_market.pop();
    let verdict = check_incremental(&post, &pre);
    assert!(
        matches!(verdict, Verdict::Fail(_) | Verdict::Unsure),
        "vanished major improvement must not Pass (got {verdict:?})"
    );
    assert!(check_full(&post).is_err());
    // And the fallback wrapper must reject it too.
    assert!(check_incremental_or_full(&post, &pre).is_err());
}

/// Review P1-2 regression: removing an already-used space from `used`
/// (monotonicity is a hard mid-round law; the full validator's
/// available-space check does not cover every removal).
#[test]
fn removed_used_space_is_a_definite_fail() {
    let pairs = transitions(3, 53, 8);
    // Use a transition where pre already has used spaces (not the first move).
    let (pre, mut post) = pairs
        .into_iter()
        .nth(2)
        .expect("need at least 3 transitions");
    let any_pre_used = *pre.public.used.iter().next().expect("used spaces exist");
    assert!(post.public.used.remove(&any_pre_used));
    let verdict = check_incremental(&post, &pre);
    assert!(
        matches!(verdict, Verdict::Fail(_)),
        "removing a used space must be a definite Fail (got {verdict:?})"
    );
}

/// Review P1-2 regression: a non-actor's supply changing cannot `Pass`.
#[test]
fn non_actor_supply_drift_declines() {
    let (pre, mut post) = transitions(2, 59, 6)
        .into_iter()
        .next()
        .expect("at least one transition");
    let actor = pre.public.active_player;
    let other = (actor + 1) % pre.public.players.len();
    post.public.players[other].supply.food += 10;
    let verdict = check_incremental(&post, &pre);
    assert!(
        matches!(verdict, Verdict::Unsure),
        "non-actor supply drift must be Unsure (got {verdict:?})"
    );
    // The full validator doesn't check supply reachability, only structural
    // invariants. This is correct — both validators accept, no disagreement.
    assert_eq!(check_full(&post), Ok(()));
    // The fallback wrapper therefore accepts via the full path.
    assert_eq!(check_incremental_or_full(&post, &pre), Ok(()));
}

#[cfg(feature = "perf-count-alloc")]
#[test]
fn search_clone_allocs_do_not_scale_with_log_size() {
    use crate::counting::allocation_count;
    use crate::model::{Config, Event, Game};

    // Warmup: run once to initialize allocator internals
    let mut warmup_game = Game::new(Config {
        players: 2,
        seed: 999,
        additional_action_space_enabled: false,
    });
    for i in 0..10 {
        warmup_game.log.events.push(Event {
            player: Some(i % 2),
            kind: "test".into(),
            payload: serde_json::json!({}),
            before: "{}".into(),
            after: "{}".into(),
        });
    }
    let _ = warmup_game.search_clone();

    // Test with large log (500 events)
    let mut game_large = Game::new(Config {
        players: 2,
        seed: 1,
        additional_action_space_enabled: false,
    });
    for i in 0..500 {
        game_large.log.events.push(Event {
            player: Some(i % 2),
            kind: "test".into(),
            payload: serde_json::json!({}),
            before: "{}".into(),
            after: "{}".into(),
        });
    }
    assert_eq!(game_large.log.events.len(), 500);

    // Measure allocations for search_clone with large log (run 3x, take median)
    let mut large_allocs = Vec::new();
    for _ in 0..3 {
        let before = allocation_count();
        let _probe = game_large.search_clone();
        large_allocs.push(allocation_count() - before);
    }
    large_allocs.sort();
    let median_large = large_allocs[1];

    // Test with small log (5 events)
    let mut game_small = Game::new(Config {
        players: 2,
        seed: 2,
        additional_action_space_enabled: false,
    });
    for i in 0..5 {
        game_small.log.events.push(Event {
            player: Some(i % 2),
            kind: "test".into(),
            payload: serde_json::json!({}),
            before: "{}".into(),
            after: "{}".into(),
        });
    }
    assert_eq!(game_small.log.events.len(), 5);

    // Measure allocations for search_clone with small log (run 3x, take median)
    let mut small_allocs = Vec::new();
    for _ in 0..3 {
        let before = allocation_count();
        let _probe = game_small.search_clone();
        small_allocs.push(allocation_count() - before);
    }
    small_allocs.sort();
    let median_small = small_allocs[1];

    // Allocations should not scale with log size (O(1) wrt log size).
    // Median allocations should be equal (or very close).
    let diff = (median_large as i64 - median_small as i64).abs();
    assert!(
            diff <= 10,
            "search_clone allocations must not scale with log size: large={median_large} small={median_small} diff={diff} (raw: large={large_allocs:?} small={small_allocs:?})"
        );
}

#[cfg(feature = "perf-count-alloc")]
#[test]
fn search_from_parts_log_card_set_shares_arc() {
    use crate::cards::verified_basic_card_set;
    use crate::model::{Config, Game};
    use std::sync::Arc;

    let game = Game::with_cards(
        Config {
            players: 2,
            seed: 1,
            additional_action_space_enabled: false,
        },
        verified_basic_card_set(2).unwrap(),
    )
    .unwrap();

    // search_from_parts shares the card_set Arc with the log
    assert!(
        Arc::ptr_eq(&game.log.card_set, &game.card_set),
        "log.card_set and game.card_set must be the same Arc"
    );
}

#[cfg(feature = "perf-count-alloc")]
#[test]
fn search_clone_log_card_set_shares_arc() {
    use crate::cards::verified_basic_card_set;
    use crate::model::{Config, Game};
    use std::sync::Arc;

    let game = Game::with_cards(
        Config {
            players: 2,
            seed: 1,
            additional_action_space_enabled: false,
        },
        verified_basic_card_set(2).unwrap(),
    )
    .unwrap();

    let clone = game.search_clone();
    // search_clone shares the card_set Arc with the original log
    assert!(
        Arc::ptr_eq(&clone.log.card_set, &game.log.card_set),
        "cloned log.card_set and original log.card_set must be the same Arc"
    );
    assert!(
        Arc::ptr_eq(&clone.card_set, &game.card_set),
        "cloned game.card_set and original game.card_set must be the same Arc"
    );
}

/// Review re-review P1-A counterexample reproduction (issuecomment-6766412202):
/// a valid mid-round transition whose non-actor `Player.id` is tampered must
/// never yield `Pass`, and `check_incremental_or_full` must reject what
/// `check_full` rejects.
#[test]
fn tampered_non_actor_id_declines_and_full_rejects() {
    let (pre, mut post) = mid_round_pair();
    let non_actor = 1 - pre.public.active_player;
    post.public.players[non_actor].id = 999;
    let verdict = check_incremental(&post, &pre);
    assert_ne!(verdict, Verdict::Pass, "tampered id must not Pass");
    assert!(check_incremental_or_full(&post, &pre).is_err());
    assert_eq!(check_full(&post).unwrap_err(), "farm shape/player mismatch");
}

/// P1-A: post.active_player tampered to an out-of-range value fails fast.
#[test]
fn tampered_active_player_out_of_range_fails() {
    let (pre, mut post) = mid_round_pair();
    post.public.active_player = 999;
    assert!(matches!(check_incremental(&post, &pre), Verdict::Fail(_)));
    assert!(check_incremental_or_full(&post, &pre).is_err());
}

/// P1-A: post.active_player set back to the player who just moved (rotation
/// says the other player is next) is a definite Fail.
#[test]
fn tampered_active_player_regression_fails() {
    let (pre, mut post) = mid_round_pair();
    post.public.active_player = pre.public.active_player;
    assert!(matches!(check_incremental(&post, &pre), Verdict::Fail(_)));
}

/// P1-A: non-actor `pet` (uncompared in the old field list) drifts -> Unsure,
/// so the full validator arbitrates.
#[test]
fn tampered_non_actor_pet_declines() {
    let (pre, mut post) = mid_round_pair();
    let non_actor = 1 - pre.public.active_player;
    post.public.players[non_actor].pet = Some(crate::model::Animal::Sheep);
    let verdict = check_incremental(&post, &pre);
    assert_ne!(verdict, Verdict::Pass);
    if matches!(verdict, Verdict::Unsure) {
        // The full validator accepts this particular drift (pet is not
        // cross-checked there); the contract only requires incremental to
        // never Pass when it cannot prove the delta.
        check_incremental_or_full(&post, &pre).unwrap();
    }
}

/// P1-A: swapping `post.card_set` for a different (even valid) Arc is not
/// provable -> Unsure, never Pass.
#[test]
fn tampered_card_set_swap_declines() {
    let (pre, mut post) = mid_round_pair();
    post.replace_card_set(crate::cards::CardSet::default());
    assert_eq!(check_incremental(&post, &pre), Verdict::Unsure);
}

/// P1-A: mutating `post.delayed_well` (hidden ledger) is not proved -> Unsure.
#[test]
fn tampered_delayed_well_declines() {
    let (pre, mut post) = mid_round_pair();
    post.delayed_well.insert(5, vec![pre.public.active_player]);
    assert_eq!(check_incremental(&post, &pre), Verdict::Unsure);
}

/// P1-A: an untampered mid-round pair still passes — the soundness fixes
/// must not degrade the legitimate fast path.
#[test]
fn untampered_mid_round_still_passes() {
    let (pre, post) = mid_round_pair();
    assert_eq!(check_incremental(&post, &pre), Verdict::Pass);
}

/// Review P1-A/2 counterexample 1 (issuecomment-6769764161): actor card_points
/// tampered in a mid-round work move (cards enabled or disabled) must not Pass.
/// incremental must reject (Fail), or_full must reject, and full must reject.
// P2 fix: exercise the 12b consistency path on a genuine transition by applying
// one legal action first, then tampering post's actor.card_points.
#[test]
fn tampered_actor_card_points_declines_and_full_rejects() {
    // Cards-enabled variant: drive to a mid-round state, apply ONE legal action,
    // then tamper card_points on the resulting post state.
    let set = crate::cards::verified_basic_card_set(2).expect("verified card set");
    let game = Game::with_cards(
        Config {
            players: 2,
            seed: 7,
            additional_action_space_enabled: false,
        },
        set,
    )
    .expect("card game");
    // Drive to a mid-round state.
    let mut rng = ChaCha8Rng::seed_from_u64(0xBEEF);
    let mut game = game;
    for _ in 0..6 {
        let id = game.public.active_player;
        let obs = game.observation(id).unwrap();
        let legal = game.legal_spaces();
        let space = RandomPolicy
            .select(&obs, &legal, &mut rng)
            .expect("legal space");
        let action = CardChoiceDetails
            .produce(&obs, space)
            .expect("legal detail");
        game.apply(action).unwrap();
    }
    let pre = game.clone();
    let actor = pre.public.active_player;
    // Apply ONE real work move to get a genuine pre/post pair.
    let id = game.public.active_player;
    let obs = game.observation(id).unwrap();
    let legal = game.legal_spaces();
    let space = RandomPolicy
        .select(&obs, &legal, &mut rng)
        .expect("legal space");
    let action = CardChoiceDetails
        .produce(&obs, space)
        .expect("legal detail");
    game.apply(action).unwrap();
    let post = game.clone();
    // Tamper: increment actor card_points by 1 on the real post state.
    let mut post = post;
    post.public.players[actor].card_points += 1;
    let verdict = check_incremental(&post, &pre);
    assert_ne!(
        verdict,
        Verdict::Pass,
        "tampered card_points must not Pass (got {verdict:?})"
    );
    assert!(check_incremental_or_full(&post, &pre).is_err());
    assert!(check_full(&post).is_err());
}

/// Review P1-A/2 counterexample 1 variant: card_set disabled but actor card_points changed.
#[test]
fn tampered_actor_card_points_cardless_declines() {
    let (pre, mut post) = mid_round_pair();
    let actor = pre.public.active_player;
    post.public.players[actor].card_points += 1;
    let verdict = check_incremental(&post, &pre);
    assert_ne!(
        verdict,
        Verdict::Pass,
        "tampered card_points (cardless) must not Pass (got {verdict:?})"
    );
    assert!(check_incremental_or_full(&post, &pre).is_err());
    assert!(check_full(&post).is_err());
}

/// Review P1-A/2 counterexample 2 (issuecomment-6769764161): free action with
/// actor hand card removed must not Pass.
#[test]
fn tampered_free_action_hand_removal_declines() {
    let set = crate::cards::verified_basic_card_set(2).expect("verified card set");
    let game = Game::with_cards(
        Config {
            players: 2,
            seed: 11,
            additional_action_space_enabled: false,
        },
        set,
    )
    .expect("card game");
    // Drive to a state where free actions are available (e.g., after some moves).
    let mut rng = ChaCha8Rng::seed_from_u64(0xFEED);
    let mut game = game;
    for _ in 0..8 {
        let id = game.public.active_player;
        let obs = game.observation(id).unwrap();
        let legal = game.legal_spaces();
        let space = RandomPolicy
            .select(&obs, &legal, &mut rng)
            .expect("legal space");
        let action = CardChoiceDetails
            .produce(&obs, space)
            .expect("legal detail");
        game.apply(action).unwrap();
    }
    let pre = game.clone();
    let actor = pre.public.active_player;
    // Apply a free action (DiscardGood is always legal if actor has food).
    // Use the engine's free action execution via Game::apply_free.
    let mut post = pre.clone();
    // Ensure actor has food to discard.
    post.public.players[actor].supply.food = 3;
    post.apply_free(
        actor,
        FreeAction::DiscardGood {
            good: crate::model::Good::Food,
            quantity: 1,
        },
    )
    .expect("free action must apply");
    // Now tamper: remove a card from actor's hand.
    assert!(
        !post.cards.hands[actor].is_empty(),
        "setup: actor must have cards"
    );
    post.cards.hands[actor].pop();
    let verdict = check_free_action(&post, &pre, actor);
    assert_ne!(
        verdict,
        Verdict::Pass,
        "tampered free action hand must not Pass (got {verdict:?})"
    );
    assert!(check_free_action_or_full(&post, &pre, actor).is_err());
    assert!(check_full(&post).is_err());
}

/// Review P1-A/2 counterexample 2 variant: free action with actor card_points tampered.
#[test]
fn tampered_free_action_actor_card_points_declines() {
    let set = crate::cards::verified_basic_card_set(2).expect("verified card set");
    let game = Game::with_cards(
        Config {
            players: 2,
            seed: 13,
            additional_action_space_enabled: false,
        },
        set,
    )
    .expect("card game");
    let mut rng = ChaCha8Rng::seed_from_u64(0xCAFE);
    let mut game = game;
    for _ in 0..8 {
        let id = game.public.active_player;
        let obs = game.observation(id).unwrap();
        let legal = game.legal_spaces();
        let space = RandomPolicy
            .select(&obs, &legal, &mut rng)
            .expect("legal space");
        let action = CardChoiceDetails
            .produce(&obs, space)
            .expect("legal detail");
        game.apply(action).unwrap();
    }
    let pre = game.clone();
    let actor = pre.public.active_player;
    let mut post = pre.clone();
    post.public.players[actor].supply.food = 3;
    post.apply_free(
        actor,
        FreeAction::DiscardGood {
            good: crate::model::Good::Food,
            quantity: 1,
        },
    )
    .expect("free action must apply");
    // Tamper: increment actor card_points.
    post.public.players[actor].card_points += 1;
    let verdict = check_free_action(&post, &pre, actor);
    assert_ne!(
        verdict,
        Verdict::Pass,
        "tampered free action card_points must not Pass (got {verdict:?})"
    );
    assert!(check_free_action_or_full(&post, &pre, actor).is_err());
    assert!(check_full(&post).is_err());
}

/// Normal card play regression: a legal work move that plays a card (Occupation/Minor
/// on Lessons space) must still Pass incremental validation.
#[test]
fn legal_card_play_passes_incremental() {
    let set = crate::cards::verified_basic_card_set(2).expect("verified card set");
    let game = Game::with_cards(
        Config {
            players: 2,
            seed: 17,
            additional_action_space_enabled: false,
        },
        set,
    )
    .expect("card game");
    let mut rng = ChaCha8Rng::seed_from_u64(0xBABA);
    let mut game = game;
    // Drive until we hit a Lessons/ExtraLessons space or similar.
    for _ in 0..20 {
        let id = game.public.active_player;
        let obs = game.observation(id).unwrap();
        let legal = game.legal_spaces();
        let space = RandomPolicy
            .select(&obs, &legal, &mut rng)
            .expect("legal space");
        let action = CardChoiceDetails
            .produce(&obs, space)
            .expect("legal detail");
        let pre = game.clone();
        game.apply(action).unwrap();
        let post = game.clone();
        // If this was a card play (actor played_cards grew), verify incremental passes.
        if post.public.players[id].played_cards.len() > pre.public.players[id].played_cards.len() {
            let verdict = check_incremental(&post, &pre);
            assert_eq!(
                verdict,
                Verdict::Pass,
                "legal card play must Pass incremental (got {verdict:?})"
            );
            check_incremental_or_full(&post, &pre).unwrap();
            assert_eq!(check_full(&post), Ok(()));
            return; // Found at least one card play, test passes.
        }
    }
    panic!("no card play observed in 20 moves — test setup may need adjustment");
}

/// 4th review P1 (issuecomment-6772921046): duplicate played-card ID in
/// check_incremental (work-path, 0-point card) must not Pass.
/// Drive a real transition where actor has played cards, then tamper by
/// pushing a duplicate of a 0-point played card. The explicit duplicate
/// guard in section 12 must catch this with a definite Fail.
#[test]
fn duplicate_played_card_zero_point_declines_incremental() {
    let set = crate::cards::verified_basic_card_set(2).expect("verified card set");
    let game = Game::with_cards(
        Config {
            players: 2,
            // PR #472 merge: the verified pool grew to 21 occupations +
            // 34 minors, so the seed-19 deal no longer plays a 0-point
            // card within 50 moves; seed 1 does (re-measured).
            seed: 1,
            additional_action_space_enabled: false,
        },
        set,
    )
    .expect("card game");
    let mut rng = ChaCha8Rng::seed_from_u64(0xDEAD);
    let mut game = game;
    let mut found = false;
    let mut pre = Game::new(Config::default());
    let mut post = Game::new(Config::default());
    let mut actor = 0;
    // Drive up to 50 moves to find a transition where actor has at least one played card.
    for _ in 0..50 {
        let id = game.public.active_player;
        let obs = game.observation(id).unwrap();
        let legal = game.legal_spaces();
        let space = RandomPolicy
            .select(&obs, &legal, &mut rng)
            .expect("legal space");
        let action = CardChoiceDetails
            .produce(&obs, space)
            .expect("legal detail");
        let pre_candidate = game.clone();
        game.apply(action).unwrap();
        let post_candidate = game.clone();
        let mover = pre_candidate.public.active_player;
        let has_zero_point = post_candidate.public.players[mover]
            .played_cards
            .iter()
            .any(|id| {
                post_candidate
                    .card_set
                    .definition(id)
                    .is_some_and(|c| c.points == 0)
            });
        if has_zero_point && check_incremental(&post_candidate, &pre_candidate) == Verdict::Pass {
            pre = pre_candidate;
            post = post_candidate;
            actor = mover;
            found = true;
            break;
        }
    }
    assert!(found, "could not find a played-card transition in 50 moves");
    // Find a 0-point card in actor's played_cards to duplicate.
    let zero_point_id = post.public.players[actor]
        .played_cards
        .iter()
        .find(|id| {
            post.card_set
                .definition(id)
                .map(|c| c.points == 0)
                .unwrap_or(false)
        })
        .cloned();
    let Some(zero_point_id) = zero_point_id else {
        panic!("no 0-point card in actor's played_cards — test needs different seed");
    };
    // Tamper: push a duplicate of the 0-point played card.
    post.public.players[actor].played_cards.push(zero_point_id);
    // The duplicate guard must produce a definite Fail.
    let verdict = check_incremental(&post, &pre);
    assert!(
        matches!(verdict, Verdict::Fail(_)),
        "duplicate 0-point card must be definite Fail (got {verdict:?})"
    );
    // Full validation must also reject.
    assert!(check_incremental_or_full(&post, &pre).is_err());
    assert!(check_full(&post).is_err());
}

/// 4th review P1 (issuecomment-6772921046): duplicate played-card ID in
/// check_incremental (work-path, non-zero-point card) must not Pass.
/// Duplicate a non-zero-point card AND bump card_points by its points so
/// the points check alone would pass — the duplicate guard must still catch it.
#[test]
fn duplicate_played_card_nonzero_point_declines_incremental() {
    let set = crate::cards::verified_basic_card_set(2).expect("verified card set");
    let game = Game::with_cards(
        Config {
            players: 2,
            seed: 23,
            additional_action_space_enabled: false,
        },
        set,
    )
    .expect("card game");
    let mut rng = ChaCha8Rng::seed_from_u64(0xBEEF);
    let mut game = game;
    let mut found = false;
    let mut pre = Game::new(Config::default());
    let mut post = Game::new(Config::default());
    let mut actor = 0;
    // Drive up to 50 moves to find a transition where actor has a non-zero-point played card.
    for _ in 0..50 {
        let id = game.public.active_player;
        let obs = game.observation(id).unwrap();
        let legal = game.legal_spaces();
        let space = RandomPolicy
            .select(&obs, &legal, &mut rng)
            .expect("legal space");
        let action = CardChoiceDetails
            .produce(&obs, space)
            .expect("legal detail");
        let pre_candidate = game.clone();
        game.apply(action).unwrap();
        let post_candidate = game.clone();
        let mover = pre_candidate.public.active_player;
        if !post_candidate.public.players[mover].played_cards.is_empty()
            && check_incremental(&post_candidate, &pre_candidate) == Verdict::Pass
        {
            // Check if actor has a non-zero-point played card.
            let has_nonzero = post_candidate.public.players[mover]
                .played_cards
                .iter()
                .any(|id| {
                    post_candidate
                        .card_set
                        .definition(id)
                        .map(|c| c.points != 0)
                        .unwrap_or(false)
                });
            if has_nonzero {
                pre = pre_candidate;
                post = post_candidate;
                actor = mover;
                found = true;
                break;
            }
        }
    }
    assert!(
        found,
        "could not find a non-zero-point played-card transition in 50 moves"
    );
    // Find a non-zero-point card in actor's played_cards to duplicate.
    let nonzero_id = post.public.players[actor]
        .played_cards
        .iter()
        .find(|id| {
            post.card_set
                .definition(id)
                .map(|c| c.points != 0)
                .unwrap_or(false)
        })
        .cloned();
    let Some(nonzero_id) = nonzero_id else {
        panic!("no non-zero-point card in actor's played_cards — test needs different seed");
    };
    let card_points = post.card_set.definition(&nonzero_id).unwrap().points;
    // Tamper: push a duplicate of the non-zero-point played card AND bump card_points.
    post.public.players[actor]
        .played_cards
        .push(nonzero_id.clone());
    post.public.players[actor].card_points += card_points;
    // The duplicate guard must produce a definite Fail (points check would pass alone).
    let verdict = check_incremental(&post, &pre);
    assert!(
        matches!(verdict, Verdict::Fail(_)),
        "duplicate non-zero-point card must be definite Fail (got {verdict:?})"
    );
    // Full validation must also reject.
    assert!(check_incremental_or_full(&post, &pre).is_err());
    assert!(check_full(&post).is_err());
}

/// 4th review P1 (issuecomment-6772921046): duplicate played-card ID in
/// check_free_action must not Pass.
/// Drive a real free action transition, then tamper by pushing a duplicate
/// of an existing played card. The exact Vec equality check must catch this.
#[test]
fn duplicate_played_card_declines_free_action() {
    let set = crate::cards::verified_basic_card_set(2).expect("verified card set");
    let game = Game::with_cards(
        Config {
            players: 2,
            seed: 29,
            additional_action_space_enabled: false,
        },
        set,
    )
    .expect("card game");
    let mut rng = ChaCha8Rng::seed_from_u64(0xFEED);
    let mut game = game;
    // Drive up to 30 moves, then apply a free action, looking for a state
    // where the actor has at least one played card.
    for _ in 0..30 {
        let id = game.public.active_player;
        let obs = game.observation(id).unwrap();
        let legal = game.legal_spaces();
        let space = RandomPolicy
            .select(&obs, &legal, &mut rng)
            .expect("legal space");
        let action = CardChoiceDetails
            .produce(&obs, space)
            .expect("legal detail");
        game.apply(action).unwrap();
    }
    // Now apply a free action on the current state.
    let mut pre = game.clone();
    let actor = pre.public.active_player;
    // Ensure actor has food for DiscardGood.
    if pre.public.players[actor].supply.food < 3 {
        pre.public.players[actor].supply.food = 3;
    }
    let mut post = pre.clone();
    post.apply_free(
        actor,
        FreeAction::DiscardGood {
            good: crate::model::Good::Food,
            quantity: 1,
        },
    )
    .expect("free action must apply");
    // Verify this is a legitimate free action transition.
    assert_eq!(check_free_action(&post, &pre, actor), Verdict::Pass);
    // Check actor has played cards to duplicate.
    if post.public.players[actor].played_cards.is_empty() {
        panic!("actor has no played cards after free action — test needs different seed");
    }
    // Tamper: push a duplicate of an existing played card.
    let existing_id = post.public.players[actor].played_cards[0].clone();
    post.public.players[actor].played_cards.push(existing_id);
    // The exact Vec equality check must produce a definite Fail.
    let verdict = check_free_action(&post, &pre, actor);
    assert!(
        matches!(verdict, Verdict::Fail(_)),
        "duplicate played card in free action must be definite Fail (got {verdict:?})"
    );
    // Full validation must also reject.
    assert!(check_free_action_or_full(&post, &pre, actor).is_err());
    assert!(check_full(&post).is_err());
}

/// A plain mid-round (pre, post) pair: same round, quota not exhausted.
fn mid_round_pair() -> (Game, Game) {
    transitions(2, 7, 24)
        .into_iter()
        .find(|(pre, post)| {
            post.public.round == pre.public.round
                && post.public.start_player == pre.public.start_player
                && post.public.workers_placed != post.public.work_quota
        })
        .expect("no plain mid-round move sampled")
}

/// Reproduction test: using an unrevealed round-card space (WesternQuarry)
/// must not return Pass from incremental validation.
/// WesternQuarry is a RoundCard-derived space that only becomes available
/// when the corresponding RoundCard is in `revealed`. Mid-round, revealed is
/// frozen, so a move onto WesternQuarry when it's not revealed must Fail/Unsure.
#[test]
fn unrevealed_round_card_space_western_quarry_not_pass() {
    let (pre, mut post) = mid_round_pair();
    let _actor = pre.public.active_player;
    // Replace the added space with WesternQuarry (unrevealed round card space).
    let added = *post
        .public
        .used
        .difference(&pre.public.used)
        .next()
        .expect("one new space");
    post.public.used.remove(&added);
    post.public.used.insert(Space::WesternQuarry);
    // Verify the full validator rejects this state.
    assert!(
        check_full(&post).is_err(),
        "full validator must reject unrevealed WesternQuarry"
    );
    // Incremental validation must NOT return Pass.
    let verdict = check_incremental(&post, &pre);
    assert!(
        matches!(verdict, Verdict::Fail(_) | Verdict::Unsure),
        "unrevealed WesternQuarry must not Pass (got {verdict:?})"
    );
}

/// Reproduction test: using Copse with additional_action_space_enabled=false
/// must not return Pass from incremental validation.
/// Copse is an additional space (Space::extra_for) and is unavailable when
/// the setting is OFF.
#[test]
fn additional_space_copse_disabled_not_pass() {
    let mut game = cardless(2, 99);
    // Drive to a mid-round state.
    let mut rng = ChaCha8Rng::seed_from_u64(0xC0FFEE);
    for _ in 0..6 {
        let id = game.public.active_player;
        let obs = game.observation(id).unwrap();
        let legal = game.legal_spaces();
        let space = RandomPolicy
            .select(&obs, &legal, &mut rng)
            .expect("legal space");
        let action = CardChoiceDetails
            .produce(&obs, space)
            .expect("legal detail");
        game.apply(action).unwrap();
    }
    let pre = game.clone();
    // Verify additional spaces are OFF.
    assert!(!pre.public.additional_action_space_enabled);
    // Apply one more action to get a legitimate post state.
    let actor = pre.public.active_player;
    let obs = pre.observation(actor).unwrap();
    let legal = pre.legal_spaces();
    let space = RandomPolicy
        .select(&obs, &legal, &mut rng)
        .expect("legal space");
    let action = CardChoiceDetails
        .produce(&obs, space)
        .expect("legal detail");
    let mut post = pre.clone();
    post.apply(action).expect("legitimate action must apply");
    // Now tamper: replace the added space with Copse (additional space).
    let added = *post
        .public
        .used
        .difference(&pre.public.used)
        .next()
        .expect("one new space");
    post.public.used.remove(&added);
    post.public.used.insert(Space::Copse);
    // Verify the full validator rejects this state.
    assert!(
        check_full(&post).is_err(),
        "full validator must reject Copse when disabled"
    );
    // Incremental validation must NOT return Pass.
    let verdict = check_incremental(&post, &pre);
    assert!(
        matches!(verdict, Verdict::Fail(_) | Verdict::Unsure),
        "disabled Copse must not Pass (got {verdict:?})"
    );
}

/// Sanity test: Forest (regular_for space) must still Pass.
#[test]
fn regular_forest_space_still_passes() {
    let (pre, post) = mid_round_pair();
    // Forest is a regular space (BASE). The added space in mid_round_pair
    // should already be valid, so just verify Pass.
    assert_eq!(check_incremental(&post, &pre), Verdict::Pass);
}

/// Regression (card accumulation state, PR #357-series follow-up): a work
/// move whose `card_accumulations` ledger changed must never return
/// `Pass` — card effects can legally modify it mid-round, but the cheap
/// checks cannot prove the delta, so the transition must downgrade to
/// `Unsure` and fall back to full validation.
#[test]
fn tampered_card_accumulations_decline_incremental() {
    let (pre, mut post) = mid_round_pair();
    // Add an entry for the actor's own played card (or any card id — the
    // cheap layer cannot prove legality either way).
    post.public
        .card_accumulations
        .entry(post.public.active_player)
        .or_default()
        .entry("B118".to_string())
        .or_default()
        .insert(crate::model::Good::Wood, 1);
    let verdict = check_incremental(&post, &pre);
    assert_ne!(
        verdict,
        Verdict::Pass,
        "changed card_accumulations must not Pass (got {verdict:?})"
    );
    assert!(matches!(verdict, Verdict::Unsure));
}

/// Regression (card accumulation state): a free action that changes
/// `card_accumulations` must be a definite `Fail` — the free executor has
/// no card-effect dispatch, so the ledger cannot legally change there.
#[test]
fn tampered_card_accumulations_decline_free_action() {
    let set = crate::cards::verified_basic_card_set(2).expect("verified card set");
    let game = Game::with_cards(
        Config {
            players: 2,
            seed: 61,
            additional_action_space_enabled: false,
        },
        set,
    )
    .expect("card game");
    let mut rng = ChaCha8Rng::seed_from_u64(0xFADE);
    let mut game = game;
    for _ in 0..8 {
        let id = game.public.active_player;
        let obs = game.observation(id).unwrap();
        let legal = game.legal_spaces();
        let space = RandomPolicy
            .select(&obs, &legal, &mut rng)
            .expect("legal space");
        let action = CardChoiceDetails
            .produce(&obs, space)
            .expect("legal detail");
        game.apply(action).unwrap();
    }
    let pre = game.clone();
    let actor = pre.public.active_player;
    let mut post = pre.clone();
    post.public.players[actor].supply.food = 3;
    post.apply_free(
        actor,
        crate::engine::FreeAction::DiscardGood {
            good: crate::model::Good::Food,
            quantity: 1,
        },
    )
    .expect("free action must apply");
    // Sanity: the legitimate free action passes.
    assert_eq!(check_free_action(&post, &pre, actor), Verdict::Pass);
    // Now tamper: add a card accumulation entry.
    post.public
        .card_accumulations
        .entry(actor)
        .or_default()
        .entry("X000".to_string())
        .or_default()
        .insert(crate::model::Good::Clay, 2);
    let verdict = check_free_action(&post, &pre, actor);
    assert!(
        matches!(verdict, Verdict::Fail(_)),
        "changed card_accumulations in free action must be definite Fail (got {verdict:?})"
    );
    assert!(check_free_action_or_full(&post, &pre, actor).is_err());
}
/// Layer-1 contract (design decision 3, stage C): across real
/// fixed-seed games and player counts, every layer-1 verdict satisfies
/// the documented contract:
/// - Pass   => layer 2 (`check_full`) accepts the same state (soundness);
/// - Fail   => a definite violation, and the fallback wrapper rejects;
/// - Unsure => not an acceptance: the `*_or_full` wrapper must agree
///   with `check_full` verbatim, never accepting what it rejects.
#[test]
fn incremental_layer_contract_holds_over_real_games() {
    for players in [2usize, 3, 4] {
        for seed in [7u64, 23, 101] {
            for (pre, post) in transitions(players, seed, 20) {
                match check_incremental(&post, &pre) {
                    Verdict::Pass => assert_eq!(
                        check_full(&post),
                        Ok(()),
                        "Pass must imply full acceptance (players={players} seed={seed})"
                    ),
                    Verdict::Fail(_) => assert!(
                        check_incremental_or_full(&post, &pre).is_err(),
                        "Fail must reject via the wrapper (players={players} seed={seed})"
                    ),
                    Verdict::Unsure => assert_eq!(
                        check_incremental_or_full(&post, &pre),
                        check_full(&post),
                        "Unsure must defer to the full layer verbatim (players={players} seed={seed})"
                    ),
                }
            }
        }
    }
}

/// Layer-2 contract: `check_full` is exactly `Game::validate` — the same
/// accept/reject decision and the same arbiter message — and every other
/// layer defers to it verbatim (it is the fallback target of layer 1 and
/// gate 1 of layer 3, never re-implemented per caller).
#[test]
fn full_layer_contract_is_the_complete_arbiter() {
    let game = cardless(3, 37);
    let mut broken = game.clone();
    broken.public.round = 99;
    assert_eq!(check_full(&game), game.validate());
    assert_eq!(check_full(&game), Ok(()));
    assert_eq!(check_full(&broken), broken.validate());
    assert!(check_full(&broken).is_err());
    // A definite layer-1 violation propagates its own message (full
    // validation is not even needed), and either way the wrapper rejects.
    let (pre, mut post) = mid_round_pair();
    post.public.players[pre.public.active_player].card_points += 1;
    assert!(check_incremental_or_full(&post, &pre).is_err());
    assert!(check_full(&post).is_err());
    // The Unsure path defers to layer 2 verbatim: the wrapper decides
    // exactly what `check_full` decides — no second implementation.
    let (pre2, mut post2) = mid_round_pair();
    let other = (pre2.public.active_player + 1) % pre2.public.players.len();
    post2.public.players[other].supply.food += 10;
    assert!(matches!(check_incremental(&post2, &pre2), Verdict::Unsure));
    assert_eq!(
        check_incremental_or_full(&post2, &pre2),
        check_full(&post2),
        "the Unsure fallback must defer to the full layer verbatim"
    );
}

/// Layer-3 contract: a committed game with a complete logged history
/// passes all three gates at every checkpoint; a log with a dropped
/// event fails at the replay gate by gate 2's exact message (which a
/// gate-3 `load_json` failure cannot impersonate); a tampered save
/// fails to load (the mechanism gate 3 relies on).
#[test]
fn replay_layer_contract_round_trip_consistency() {
    let mut game = cardless(2, 83);
    let mut rng = ChaCha8Rng::seed_from_u64(0x5EED);
    for _ in 0..6 {
        let actor = game.public.active_player;
        let obs = game.observation(actor).unwrap();
        let legal = game.legal_spaces();
        let space = RandomPolicy
            .select(&obs, &legal, &mut rng)
            .expect("legal space");
        let action = CardChoiceDetails
            .produce(&obs, space)
            .expect("legal detail");
        game.apply(action).expect("action must apply");
        // Every intermediate committed state is a trust boundary.
        check_replay(&game).unwrap_or_else(|error| panic!("check_replay failed mid-game: {error}"));
    }
    assert!(game.log.events.len() >= 6, "setup: logged actions");

    // Dropping the last event desynchronizes the log from the state:
    // the replay gate must reject it — and that gate specifically.
    //
    // Gate 2's hash-mismatch message names the replayed log
    // ("replayed state hash differs from the recorded state"), while
    // gate 3's load-side replay failure says "saved game differs from
    // logged action replay" and gate 3's own mismatch says "restored
    // state hash differs from the saved state". A `contains("replay")`
    // style assertion cannot tell gate 2 from gate 3's load-side
    // replay failure, so this negative control pins the exact gate-2
    // message instead: the two gates stay mutually non-substitutable.
    let mut truncated = game.clone();
    truncated.log.events.pop();
    // Gate 1 still accepts the mutated state, so the mutation cannot
    // short-circuit into a layer-2 rejection before gate 2 runs.
    assert_eq!(
        check_full(&truncated),
        Ok(()),
        "the truncated log must leave the state itself acceptable, so only gate 2 can fire"
    );
    let error = check_replay(&truncated).expect_err("a truncated log must fail replay validation");
    assert_eq!(
        error, "replayed state hash differs from the recorded state",
        "a truncated log must fail at the replay gate (gate 2), not gate 1 or gate 3"
    );

    // Negative-control specificity probe (the PR #430 P2 fix): the
    // SAME mutant, evaluated one gate later, fails inside
    // `load_json`'s own event-chain replay — an error that also
    // contains the word "replay". The old `contains("replay")`
    // assertion therefore accepted a gate-3 failure as if it were
    // gate 2, so it could not pin the gate. The gate-2 assertion
    // above must reject it, so the two gates remain discriminated by
    // exact message, never by a shared substring.
    let gate3_replay_failure = Game::load_json(&truncated.save_json().expect("save must succeed"))
        .expect_err("a truncated log must also fail the save/load round-trip");
    assert_ne!(
        gate3_replay_failure, "replayed state hash differs from the recorded state",
        "a gate-3 load-side replay failure must not satisfy the gate-2 assertion; got: {gate3_replay_failure}"
    );
    assert!(
        gate3_replay_failure.contains("replay"),
        "this gate-3 failure is exactly the kind the pre-fix `contains(\"replay\")` assertion wrongly accepted as gate 2; got: {gate3_replay_failure}"
    );

    // Tampering with the serialized save: `load_json` (the gate-3
    // mechanism) must reject it.
    let saved = game.save_json().expect("save must succeed");
    let mut value: serde_json::Value = serde_json::from_str(&saved).expect("valid json");
    value["public"]["round"] = serde_json::json!(99);
    let tampered = serde_json::to_string(&value).expect("serialize");
    assert!(
        Game::load_json(&tampered).is_err(),
        "a tampered save must not load"
    );
}

#[test]
fn extra_placement_incremental_check_admits_only_d151_traveling_players() {
    let mut pre = cardless(4, 4111);
    pre.public.active_player = 0;
    pre.public.players[0].played_cards.push("D151".to_owned());

    // Without Traveling Players newly used, a +2 worker delta stays rejected.
    let mut tampered = pre.clone();
    tampered.public.workers_placed[0] = 2;
    tampered.public.used.insert(Space::Forest);
    tampered.public.used.insert(Space::ClayPit);
    tampered.public.active_player = 1;
    assert!(matches!(
        check_incremental_extra_placement(&tampered, &pre),
        Verdict::Fail(_)
    ));

    // Free second space: worker_delta == 2, used_added == 2 -> Unsure (deferred to full check).
    let mut post_free = pre.clone();
    post_free.public.workers_placed[0] = 2;
    post_free.public.used.insert(Space::TravelingPlayers);
    post_free.public.used.insert(Space::Forest);
    post_free.public.active_player = 1;
    assert_eq!(
        check_incremental_extra_placement(&post_free, &pre),
        Verdict::Unsure
    );

    // Occupied second space: worker_delta == 2, used_added == 1 -> Unsure (deferred to full check).
    let mut pre_occ = pre.clone();
    pre_occ.public.used.insert(Space::DayLaborer);
    let mut post_occ = pre_occ.clone();
    post_occ.public.workers_placed[0] = 2;
    post_occ.public.used.insert(Space::TravelingPlayers);
    post_occ.public.active_player = 1;
    assert_eq!(
        check_incremental_extra_placement(&post_occ, &pre_occ),
        Verdict::Unsure
    );

    // Adding 3 used spaces on a D151 turn fails closed.
    let mut too_many = post_free.clone();
    too_many.public.used.insert(Space::ClayPit);
    assert!(matches!(
        check_incremental_extra_placement(&too_many, &pre),
        Verdict::Fail(_)
    ));
}

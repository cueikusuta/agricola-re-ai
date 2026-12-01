//! A034 剪定ばさみ (Loppers): engine-level coverage for the shared fence
//! budget ledger.
//!
//! Spec: data/bga-card-specs/A034.json (trigger `after_fence_build`,
//! `optional: true`, `frequency: every_use`). The ストックの柵 payment is an
//! unbuilt fence MATERIAL booked on `Player::fences_paid`, so one payment
//! lowers the usable 15-segment budget to 14 — the common fence-payment
//! mechanism decided 2026-11-30 (built fences may never be demolished, so the
//! payment can only ever come from the unbuilt stock).
//!
//! The contract cases (data/bga-card-tests/A034.json: A034-normal /
//! A034-declined) are covered at effect scope in `src/cards/band_a.rs`, and
//! the engine pause/resume path in `src/card_events.rs`
//! (`a034_optional_decision_e2e_engine_path_pause_resume`). This file drives
//! the public engine APIs for the budget ledger itself: building gates,
//! invariant validation, save/load round-trips, and the shared optional
//! decision resolver.

use agricola_re_ai::card_events::apply_after_worker_optional_decision;
use agricola_re_ai::cards::{verified_basic_card_set, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{validate_player_state, Config, Game, Player, RoundCard, Space};
use agricola_re_ai::pending::{PendingDecision, PendingKind, PendingResolution};
use serde_json::json;
use std::collections::BTreeMap;

/// A cardless two-player game whose seat 0 (the explicit start player) already
/// fenced one real single-cell pasture at cell 14 (4 segments) in round 1, so
/// the fence set always matches the pasture borders. Round 2 opens with seat 0
/// active and the Fencing space unused again.
fn fenced_game(fences_paid: u32) -> Game {
    // Explicit 7+7 hands from the verified two-player preset (the same fixture
    // shape as tests/a068_asparagus_gift.rs) with seat 0 as the start player.
    // seed 0 reveals Fencing as the round-2 card, and the space stays revealed
    // for later rounds.
    let set = verified_basic_card_set(2).expect("verified two-player card set");
    let occupations: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| matches!(c.kind, CardKind::Occupation))
        .map(|c| c.id.clone())
        .collect();
    let minors: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| matches!(c.kind, CardKind::MinorImprovement))
        .map(|c| c.id.clone())
        .collect();
    assert!(occupations.len() >= 14 && minors.len() >= 14);
    let mut hands: Vec<Vec<String>> = Vec::new();
    for seat in 0..2 {
        let mut hand: Vec<String> = occupations[seat * 7..(seat + 1) * 7].to_vec();
        hand.extend(minors[seat * 7..(seat + 1) * 7].iter().cloned());
        hands.push(hand);
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 0,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .expect("setup with an explicit start player");
    game.public.players[0].supply.wood = 10;
    // Round 1: both seats fill their quota (2 family members each).
    for (space, detail) in [
        (Space::Forest, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::ReedBank, Detail::None),
    ] {
        game.apply(Action { space, detail })
            .expect("round 1 filler");
    }
    assert_eq!(game.public.round, 2, "round 2 opened");
    assert!(
        game.public.revealed.contains(&RoundCard::Fencing),
        "seed 0 reveals Fencing in round 2"
    );
    // Round 2: seat 0 fences one single-cell pasture at cell 14 (4 segments).
    game.apply(Action {
        space: Space::Fencing,
        detail: Detail::Fence {
            pastures: vec![vec![14]],
        },
    })
    .expect("the first single-cell pasture is legal");
    assert_eq!(game.public.players[0].fences.len(), 4, "4 segments built");
    // Round 2 closes with the remaining workers; round 3 opens with seat 0
    // active and the Fencing space unused again.
    for (space, detail) in [
        (Space::DayLaborer, Detail::None),
        (Space::Forest, Detail::None),
        (Space::ReedBank, Detail::None),
    ] {
        game.apply(Action { space, detail })
            .expect("round 2 filler");
    }
    assert_eq!(game.public.round, 3, "round 3 opened");
    assert_eq!(game.public.active_player, 0, "seat 0 starts round 3");
    assert_eq!(game.public.players[0].fences.len(), 4, "4 segments built");
    game.public.players[0].fences_paid = fences_paid;
    game
}

/// A paid fence material counts against the 15-segment budget: the very next
/// fence build is blocked once built + paid exhausts it, and stays legal while
/// segments remain.
#[test]
fn a034_fence_budget_ledger_gates_the_next_build() {
    let mut allowed = fenced_game(0);
    assert_eq!(
        allowed.public.players[0].fence_materials_remaining(),
        11,
        "4 built segments leave 11 materials"
    );
    assert_eq!(allowed.fence_hints().remaining_segments, 11);
    let extend = Action {
        space: Space::Fencing,
        detail: Detail::Fence {
            pastures: vec![vec![13]],
        },
    };
    allowed
        .validate_action(&extend)
        .expect("with 11 materials left the adjacent cell may be fenced");
    allowed
        .apply(extend)
        .expect("the adjacent single-cell pasture is legal");
    assert_eq!(allowed.public.players[0].fences.len(), 7, "4 + 3 segments");

    let mut blocked = fenced_game(11);
    assert_eq!(
        blocked.public.players[0].fence_materials_remaining(),
        0,
        "4 built + 11 paid exhaust the 15-segment budget"
    );
    assert_eq!(blocked.fence_hints().remaining_segments, 0);
    let err = blocked
        .apply(Action {
            space: Space::Fencing,
            detail: Detail::Fence {
                pastures: vec![vec![13]],
            },
        })
        .expect_err("with no segment left the same build must be rejected");
    assert!(
        err.contains("fence limit 15") || err.contains("Fencing"),
        "the shared budget must reject the build, got: {err}"
    );
    // The rejection changed nothing.
    assert_eq!(blocked.public.players[0].fences.len(), 4);
    assert_eq!(blocked.public.players[0].fences_paid, 11);
}

/// The paid ledger is part of the per-player invariants: built + paid beyond
/// 15 fails validation, and a paid material never touches the built set.
#[test]
fn a034_fence_budget_is_validated() {
    let mut game = fenced_game(11);
    let quota = game.public.work_quota.clone();
    let placed = game.public.workers_placed.clone();
    assert_eq!(game.public.players[0].fence_budget_used(), 15);
    validate_player_state(&quota, &placed, 0, &game.public.players[0])
        .expect("built 4 + paid 11 is exactly the budget");

    game.public.players[0].fences_paid = 12;
    assert_eq!(game.public.players[0].fence_budget_used(), 16);
    assert!(
        validate_player_state(&quota, &placed, 0, &game.public.players[0]).is_err(),
        "built + paid beyond 15 must fail validation"
    );
    // The payment never mutates the built set or the pasture borders.
    assert_eq!(game.public.players[0].fences.len(), 4);
    assert_eq!(game.public.players[0].pastures.len(), 1);
}

/// A confirmed A034 decision resolves once through the public resolver, the
/// ledger survives a save/load round trip with the state hash intact, and the
/// synthetic (game-less) harness agrees with the engine arm exactly.
#[test]
fn a034_decision_survives_save_load_and_resolves_once() {
    fn a034_decision(player: usize, state_hash_before: &str) -> PendingDecision {
        PendingDecision::new(
            0,
            player,
            PendingKind::Custom {
                source_card: "A034".to_string(),
                payload: json!({
                    "type": "after_worker_optional",
                    "card": "A034",
                    "action": "fence_exchange",
                    "cost_good": "wood",
                    "cost_amount": 1,
                    "cost_fence_amount": 1,
                    "receive_good": "food",
                    "receive_amount": 2,
                    "receive_points": 1,
                }),
            },
            state_hash_before.to_string(),
            serde_json::json!({}),
        )
    }

    // A logged Forest action banks the wood, so the save replays cleanly.
    let mut game = Game::new(Config {
        players: 2,
        seed: 9,
        additional_action_space_enabled: false,
    });
    let seat = game.public.active_player;
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .expect("Forest gathers wood");
    let banked = game.public.players[seat].supply.wood;
    assert!(banked >= 1, "Forest banks wood, got {banked}");
    game.pending = Some(a034_decision(seat, &game.state_hash()));

    let saved = game.save_json().expect("save must succeed");
    // The engine arm reads the confirmed decision from the RESOLVED game, so
    // capture the pre-resolution food of that seat for the delta check.
    let food_before = game.public.players[seat].supply.food;
    let mut restored = Game::load_json(&saved).expect("load must succeed");
    assert!(restored.has_pending(), "pending survives save/load");

    restored
        .resolve_pending(PendingResolution::Custom {
            payload: json!({ "confirmed": true }),
        })
        .expect("the confirmed decision resolves");
    assert!(!restored.has_pending(), "the decision is consumed");
    let p = &restored.public.players[seat];
    assert_eq!(p.supply.wood, banked - 1, "1 wood paid");
    assert_eq!(p.supply.food, food_before + 2, "2 food received");
    assert_eq!(p.bonus_points, 1, "1 bonus point");
    assert_eq!(p.fences_paid, 1, "1 fence material booked");
    assert_eq!(p.fence_budget_used(), 1, "built 0 + paid 1");
    assert_eq!(p.fence_materials_remaining(), 14, "the cap drops to 14");
    restored.validate().expect("game stays valid");

    // The shared resolver: the synthetic (game-less) harness applies the
    // identical behavior from the same decision shape.
    let mut synthetic = Player::new(seat, 0);
    synthetic.supply.wood = 1;
    apply_after_worker_optional_decision(
        &a034_decision(seat, ""),
        &mut synthetic,
        &mut BTreeMap::new(),
        &mut BTreeMap::new(),
        None,
        1,
        true,
    )
    .expect("the synthetic resolution applies");
    assert_eq!(synthetic.supply.wood, 0);
    assert_eq!(synthetic.supply.food, 2);
    assert_eq!(synthetic.bonus_points, 1);
    assert_eq!(synthetic.fences_paid, 1);

    // A declined decision resolves too, and changes nothing.
    let mut declined = Player::new(seat, 0);
    declined.supply.wood = 1;
    apply_after_worker_optional_decision(
        &a034_decision(seat, ""),
        &mut declined,
        &mut BTreeMap::new(),
        &mut BTreeMap::new(),
        None,
        1,
        false,
    )
    .expect("the declined decision resolves");
    assert_eq!(declined.supply.wood, 1, "a decline pays nothing");
    assert_eq!(declined.supply.food, 0, "a decline receives nothing");
    assert_eq!(declined.bonus_points, 0, "a decline scores nothing");
    assert_eq!(declined.fences_paid, 0, "a decline pays no material");
}

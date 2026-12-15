//! B060 仕込み水 (Brewing Water) scenario tests.
//!
//! Spec: data/bga-card-specs/B060.json (bga_checked; optional, decision_owner
//! owner, frequency every_use; eligibility 2/3/4 = yes). Contract:
//! data/bga-card-tests/B060.json (B060-normal / B060-decline / B060-late).
//! Printed text (data/bga-card-base-ledger.csv card_text): 「累積スペース「漁」
//! を使うたびに、小麦1を払えばその先6ラウンドスペースに食料1ずつ置ける。各
//! ラウンドのはじめにその食料を得る。」
//!
//! Coverage:
//! - the owner's Fishing use pauses on exactly one `PendingKind::Custom`
//!   carrying the printed parameters, and nothing is applied before the
//!   decision resolves (B060-normal decision shape)
//! - confirm pays 1 grain and reserves 1 food on each of the next 6 round
//!   spaces in BOTH `Game::delayed_well` and
//!   `PublicState::well_food_schedule` (rounds_with_food = 6), and the next
//!   round start consumes the round-6 reservation
//! - decline pays nothing and reserves nothing (rounds_with_food = 0)
//! - a round-12 use reserves only rounds 13 and 14 (rounds_with_food = 2)
//! - an unpayable owner, a non-Fishing space and another actor's Fishing use
//!   never create a decision
//!
//! Pause idiom (ch03/C142): the tests drive the real
//! `card_events::dispatch_after_worker` against the scenario's own game
//! state, stamp `state_hash_before` (dispatch leaves it empty), and resume
//! through `Game::resolve_pending_and_resume`.

use super::harness::Scenario;
use agricola_re_ai::card_events::dispatch_after_worker;
use agricola_re_ai::model::{Good, Space};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
use serde_json::json;

/// Run the after-worker dispatch for `actor` on `space` against the
/// scenario's own game state, exactly as the engine does, leaving any created
/// decision in `game.pending` (un-stamped — stamp before resolving).
fn dispatch_after_worker_on(scenario: &mut Scenario, actor: usize, space: Space) -> Transition {
    let game = &mut scenario.game;
    dispatch_after_worker(
        &game.card_set,
        actor,
        space,
        None,
        &mut game.cards,
        &mut game.public.players,
        &mut game.public.improvement_market,
        &mut game.delayed_well,
        game.public.round,
        game.public.start_player,
        &game.public.used,
        &mut game.public.accumulations,
        &game.public.animal_accumulations,
        &mut game.event_budget,
        &mut game.public.card_uses,
        &mut game.public.card_uses_game,
        &game.card_use_limits,
        &mut game.pending,
        false,
        &mut game.public.well_food_schedule,
    )
    .expect("dispatch_after_worker must succeed")
}

/// Stamp the pending decision with the current state hash (the engine's
/// pause-commit step) so `resolve_pending_and_resume` accepts it.
fn stamp(scenario: &mut Scenario) {
    let hash = scenario.game.state_hash();
    if let Some(pending) = scenario.game.pending.as_mut() {
        pending.state_hash_before = hash;
    }
}

/// B060-normal: an affordable owner's Fishing use pauses on one Custom
/// decision; confirming pays the grain and reserves rounds 6..=11 in both
/// maps, and the next round start consumes the first reservation.
#[test]
fn b060_normal_confirmed_pays_and_schedules_six_rounds() {
    let mut s = Scenario::new(2);
    s.set_round(5)
        .set_good(0, Good::Grain, 1)
        .place_played_card(0, "B060");

    let transition = dispatch_after_worker_on(&mut s, 0, Space::Fishing);
    assert!(
        matches!(transition, Transition::Paused(_)),
        "affordable owner must pause on the optional decision"
    );
    let pending = s
        .game
        .pending
        .as_ref()
        .expect("the pause carries a pending decision");
    // The decision parameters ride in the Custom kind payload
    // (`type`/`card`/`action`/`cost_*`/`rounds`); the context is resume
    // bookkeeping overwritten by the phase scan.
    match &pending.kind {
        PendingKind::Custom {
            source_card,
            payload,
        } => {
            assert_eq!(source_card, "B060");
            assert_eq!(
                payload.get("type").and_then(|v| v.as_str()),
                Some("after_worker_optional")
            );
            assert_eq!(payload.get("card").and_then(|v| v.as_str()), Some("B060"));
            assert_eq!(
                payload.get("action").and_then(|v| v.as_str()),
                Some("pay_to_schedule_food")
            );
            assert_eq!(
                payload.get("cost_good").and_then(|v| v.as_str()),
                Some("grain")
            );
            assert_eq!(payload.get("cost_amount").and_then(|v| v.as_u64()), Some(1));
            assert_eq!(payload.get("rounds").and_then(|v| v.as_u64()), Some(6));
        }
        other => panic!("expected Custom pending, got {other:?}"),
    }
    assert_eq!(pending.player, 0, "the decision belongs to the owner");
    // Nothing is paid or reserved before the decision resolves.
    assert_eq!(s.good(0, Good::Grain), 1);
    assert!(s.game.public.well_food_schedule.is_empty());
    assert!(s.game.public.well_food_schedule.is_empty());

    // Confirm: pay 1 grain, reserve rounds 6..=11 (round 5 + 1..=6) in both
    // the source of truth and the public mirror.
    stamp(&mut s);
    s.resolve_pending(PendingResolution::Custom {
        payload: json!({ "confirmed": true }),
    })
    .expect("confirmed decision must resolve");
    assert_eq!(s.good(0, Good::Grain), 0, "the grain is paid");
    for r in 6..=11u8 {
        assert_eq!(
            s.game.public.well_food_schedule.get(&r),
            Some(&vec![0]),
            "delayed_well must reserve food for round {r}"
        );
        assert_eq!(
            s.game.public.well_food_schedule.get(&r),
            Some(&vec![0]),
            "public mirror must reserve food for round {r}"
        );
    }
    assert_eq!(
        s.game.public.well_food_schedule.get(&12),
        None,
        "only six rounds"
    );
    assert_eq!(s.game.public.well_food_schedule.get(&12), None);
    s.game.validate().expect("game stays valid after resolve");

    // The reservation is real: advancing to round 6 consumes round 6's entry
    // through the pre-existing round-start well-relief path (which grants the
    // food and clears both maps), while rounds 7..=11 stay reserved.
    s.finish_round();
    assert_eq!(s.game.public.round, 6);
    assert_eq!(
        s.game.public.well_food_schedule.get(&6),
        None,
        "round 6 consumed"
    );
    assert_eq!(s.game.public.well_food_schedule.get(&6), None);
    for r in 7..=11u8 {
        assert_eq!(s.game.public.well_food_schedule.get(&r), Some(&vec![0]));
        assert_eq!(s.game.public.well_food_schedule.get(&r), Some(&vec![0]));
    }
}

/// B060-decline: an affordable owner may decline; nothing is paid and
/// nothing is reserved (rounds_with_food = 0).
#[test]
fn b060_declined_pays_and_schedules_nothing() {
    let mut s = Scenario::new(2);
    s.set_round(5)
        .set_good(0, Good::Grain, 1)
        .place_played_card(0, "B060");

    let transition = dispatch_after_worker_on(&mut s, 0, Space::Fishing);
    assert!(matches!(transition, Transition::Paused(_)));
    stamp(&mut s);
    s.resolve_pending(PendingResolution::Custom {
        payload: json!({ "confirmed": false }),
    })
    .expect("declined decision must resolve");
    assert_eq!(s.good(0, Good::Grain), 1, "declining keeps the grain");
    assert!(
        s.game.public.well_food_schedule.is_empty(),
        "declining reserves no round spaces"
    );
    assert!(
        s.game.public.well_food_schedule.is_empty(),
        "declining reserves no round spaces in the mirror either"
    );
    assert!(!s.game.has_pending(), "decision is cleared");
    s.game.validate().expect("game stays valid after decline");
}

/// B060-late: used at round 12 the six-round window runs past the end of the
/// game, so only rounds 13 and 14 receive food (rounds_with_food = 2).
#[test]
fn b060_late_use_caps_at_round_fourteen() {
    let mut s = Scenario::new(2);
    s.set_round(12)
        .set_good(0, Good::Grain, 1)
        .place_played_card(0, "B060");

    let transition = dispatch_after_worker_on(&mut s, 0, Space::Fishing);
    assert!(matches!(transition, Transition::Paused(_)));
    stamp(&mut s);
    s.resolve_pending(PendingResolution::Custom {
        payload: json!({ "confirmed": true }),
    })
    .expect("confirmed decision must resolve");
    assert_eq!(s.good(0, Good::Grain), 0);
    let reserved: Vec<u8> = s.game.public.well_food_schedule.keys().copied().collect();
    assert_eq!(reserved, vec![13, 14], "only pre-14 rounds are reserved");
    let mirrored: Vec<u8> = s.game.public.well_food_schedule.keys().copied().collect();
    assert_eq!(mirrored, vec![13, 14], "mirror matches the source of truth");
    for r in [13u8, 14] {
        assert_eq!(s.game.public.well_food_schedule.get(&r), Some(&vec![0]));
        assert_eq!(s.game.public.well_food_schedule.get(&r), Some(&vec![0]));
    }
    s.game.validate().expect("game stays valid after late use");
}

/// An owner who cannot pay never sees the decision; nothing happens.
#[test]
fn b060_unpayable_owner_gets_no_decision() {
    let mut s = Scenario::new(2);
    s.set_round(5)
        .set_good(0, Good::Grain, 0)
        .place_played_card(0, "B060");

    let transition = dispatch_after_worker_on(&mut s, 0, Space::Fishing);
    assert!(
        matches!(transition, Transition::Completed),
        "an unpayable owner completes without a pause"
    );
    assert!(s.game.pending.is_none());
    assert!(s.game.public.well_food_schedule.is_empty());
    assert!(s.game.public.well_food_schedule.is_empty());
}

/// The trigger is the owner's own Fishing use only: another space, or
/// another actor's Fishing use, never creates a decision.
#[test]
fn b060_other_space_and_other_actor_never_trigger() {
    // Non-Fishing space by the owner.
    let mut s = Scenario::new(2);
    s.set_round(5)
        .set_good(0, Good::Grain, 1)
        .place_played_card(0, "B060");
    let transition = dispatch_after_worker_on(&mut s, 0, Space::Farmland);
    assert!(matches!(transition, Transition::Completed));
    assert!(s.game.pending.is_none());
    assert!(s.game.public.well_food_schedule.is_empty());

    // Another player's Fishing use does not fire the owner's B060.
    let mut s = Scenario::new(2);
    s.set_round(5)
        .set_good(0, Good::Grain, 1)
        .place_played_card(0, "B060");
    let transition = dispatch_after_worker_on(&mut s, 1, Space::Fishing);
    assert!(matches!(transition, Transition::Completed));
    assert!(s.game.pending.is_none());
    assert_eq!(s.good(0, Good::Grain), 1, "owner's grain untouched");
    assert!(s.game.public.well_food_schedule.is_empty());
}

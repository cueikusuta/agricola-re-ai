//! D051 アーチ道 (Archway) scenario tests.
//!
//! Spec: data/bga-card-specs/D051.json (bga_checked). Contract:
//! data/bga-card-tests/D051.json (12 cases: D051-cost-prereq …
//! D051-window-non-harvest-round).
//!
//! The card has two printed effects (paraphrased): while it sits in the
//! owner's played area it stands for an action space every player may use
//! (the user gains 1 food immediately), and immediately before the
//! returning-home phase — after the work phase and its end triggers, before
//! the harvest — each person standing on the card may move to one truly
//! UNoccupied action space and take that space's action.
//!
//! Coverage:
//! - cost (2 clay) and prerequisite (no occupation in front) at real play
//!   time, including both rejection paths
//! - the shared action space: a non-owner's use gains the USER 1 food and the
//!   owner nothing; one person per copy per round; occupy-ignoring share
//!   effects (A025 Bassinet) are NOT synergistic with the card space
//! - the pre-returning-home window: the moved person TAKES the target action,
//!   declining is safe, occupied/card spaces are never targets, a rejected
//!   resolution leaves the decision resolvable, the frozen queue gives each
//!   person one decision in seat order (two copies, two players), and the
//!   window fires in non-harvest rounds and before the harvest
//! - the headless one-shot apply declines the optional move via the default
//!   resolution and records it as a real `pending_resolution` event
//!
//! Boundary: `open_archway_window` returning `None` for a person with an
//! empty target list is unit-tested in `src/engine.rs`
//! (`d051_window_no_unoccupied_space_returns_none`), since filling every
//! action space exceeds the maximum legal worker count.

use super::harness::Scenario;
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::harvest::SimpleHarvestDetails;
use agricola_re_ai::model::{Good, Space};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};

/// Standard 2-player round setup for the window tests: D051 in P0's played
/// area, P1's person standing on the card space, and one free placement left
/// (P1's) to complete the work quota. Returns the scenario and the food each
/// player has at this checkpoint.
fn scenario_with_p1_on_archway(round: u8) -> Scenario {
    let mut s = Scenario::new(2);
    s.set_round(round);
    s.set_good(0, Good::Food, 0);
    s.set_good(1, Good::Food, 0);
    s.place_played_card(0, "D051");
    s.must_apply(Space::Fishing, Detail::None); // P0 placement 1
    s.must_apply(Space::Archway, Detail::None); // P1 placement 2 (on the card)
    s.must_apply(Space::ClayPit, Detail::None); // P0 placement 3
    s
}

/// P1's last placement of the round, through the pause-allowing apply path
/// (`Game::apply` cannot represent a player decision). Returns the transition.
fn finish_with_last_placement(s: &mut Scenario) -> Transition {
    s.game
        .apply_with_plans(
            Action {
                space: Space::Forest,
                detail: Detail::None,
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("last placement completes the work quota")
}

/// Extract the archway window decision from a pause.
fn archway_pause(transition: Transition) -> agricola_re_ai::pending::PendingDecision {
    match transition {
        Transition::Paused(p) => {
            assert_eq!(p.player, 1, "the person on the card belongs to P1");
            match &p.kind {
                PendingKind::MovePersonToUnoccupiedSpace {
                    source_card,
                    card_space,
                    ..
                } => {
                    assert_eq!(source_card, "D051");
                    assert_eq!(*card_space, Space::Archway);
                }
                other => panic!("expected archway window decision, got {other:?}"),
            }
            *p
        }
        Transition::Completed => panic!("expected the window to pause"),
    }
}

/// D051-cost-prereq: paying 2 clay with no occupation in front plays the card
/// through the real MeetingPlace action.
#[test]
fn d051_cost_prereq_accepts() {
    let mut s = Scenario::new(2);
    s.set_good(0, Good::Clay, 2);
    s.give_hand_card(0, "D051");
    s.play_minor("D051").expect("card plays");
    assert!(s.player(0).played_cards.iter().any(|id| id == "D051"));
    assert_eq!(s.good(0, Good::Clay), 0, "the 2 clay cost was paid");
}

/// D051-cost-prereq (reject 1): without the full clay cost the play is
/// rejected and nothing changes.
#[test]
fn d051_cost_missing_clay_rejected() {
    let mut s = Scenario::new(2);
    s.set_good(0, Good::Clay, 1);
    s.give_hand_card(0, "D051");
    assert!(s.play_minor("D051").is_err(), "1 clay cannot pay clay:2");
    assert_eq!(s.good(0, Good::Clay), 1);
    assert!(
        s.hand(0).iter().any(|id| id == "D051"),
        "card stays in hand"
    );
}

/// D051-cost-prereq (reject 2): the printed prerequisite is "no occupation",
/// so one occupation in front already blocks the play.
#[test]
fn d051_prereq_occupation_rejected() {
    let mut s = Scenario::new(2);
    s.add_played_occupations(0, 1, &[]);
    s.set_good(0, Good::Clay, 2);
    s.give_hand_card(0, "D051");
    assert!(
        s.play_minor("D051").is_err(),
        "an occupation in front fails the 職業なし prerequisite"
    );
    assert_eq!(s.good(0, Good::Clay), 2);
}

/// D051-shared-space-gain-food: a NON-owner's use of the card space gives the
/// acting player 1 food and the owner nothing.
#[test]
fn d051_shared_space_gains_food_for_user() {
    let mut s = Scenario::new(2);
    s.set_good(0, Good::Food, 0);
    s.set_good(1, Good::Food, 0);
    s.place_played_card(0, "D051");
    // P0 takes a NON-food space first (turn order), so any food P0 holds can
    // only have come from the card's shared use — of which the owner gets none.
    s.must_apply(Space::ClayPit, Detail::None);
    s.must_apply(Space::Archway, Detail::None); // P1 (non-owner) uses it
    assert_eq!(s.good(1, Good::Food), 1, "the user gains 1 food");
    assert_eq!(s.good(0, Good::Food), 0, "the owner gains nothing");
}

/// D051-one-use-per-round: one copy = one person per round. A second person —
/// and an occupy-ignoring share (A025 Bassinet) — may not enter the space.
#[test]
fn d051_one_person_per_copy_per_round() {
    let mut s = Scenario::new(2);
    s.set_good(0, Good::Food, 0);
    s.place_played_card(0, "D051");
    // P0 takes Fishing; P1 occupies the only copy of the card space.
    s.must_apply(Space::Fishing, Detail::None);
    s.must_apply(Space::Archway, Detail::None);
    // The base rule: no second person on the used space.
    assert!(s.apply(Space::Archway, Detail::None).is_err());
    // Occupy-ignoring share effects are NOT synergistic: the printed window
    // targets truly unoccupied spaces only, and the same non-synergy keeps
    // A025 Bassinet out of the card space even though Archway was the round's
    // first non-accumulating space.
    s.place_played_card(0, "A025");
    assert!(
        s.apply(Space::Archway, Detail::None).is_err(),
        "the Bassinet share cannot enter the card action space"
    );
}

/// D051-window-move-resolves-target-action: the window move TAKES the target
/// space's action (DayLaborer grants its 2 food) and then the round completes.
#[test]
fn d051_window_move_resolves_target_action() {
    let mut s = scenario_with_p1_on_archway(1);
    let transition = finish_with_last_placement(&mut s);
    let _decision = archway_pause(transition);
    let done = s
        .game
        .resolve_pending_and_resume(PendingResolution::MovePersonToUnoccupiedSpace {
            action: Some(Action {
                space: Space::DayLaborer,
                detail: Detail::None,
            }),
        })
        .expect("the move to DayLaborer resolves");
    assert!(matches!(done, Transition::Completed));
    assert_eq!(
        s.good(1, Good::Food),
        1 + 2,
        "1 (card use) + 2 (target action)"
    );
    assert_eq!(s.game.public.round, 2, "the round completed");
    assert!(s.game.pending.is_none());
    s.game.validate().expect("game state valid after the move");
}

/// D051-window-decline: the move is optional; declining leaves the person on
/// the card and still completes the round.
#[test]
fn d051_window_decline_completes_round() {
    let mut s = scenario_with_p1_on_archway(1);
    let transition = finish_with_last_placement(&mut s);
    let _decision = archway_pause(transition);
    let done = s
        .game
        .resolve_pending_and_resume(PendingResolution::MovePersonToUnoccupiedSpace { action: None })
        .expect("declining the optional move is legal");
    assert!(matches!(done, Transition::Completed));
    assert_eq!(s.good(1, Good::Food), 1, "only the earlier card use");
    assert_eq!(s.game.public.round, 2);
    s.game
        .validate()
        .expect("game state valid after the decline");
}

/// D051-window-no-unoccupied-space (scenario half): with nobody on the card
/// there is nothing to decide and the round completes without any pause. The
/// person-with-empty-targets half is `d051_window_no_unoccupied_space_returns_none`
/// in `src/engine.rs`.
#[test]
fn d051_window_no_person_never_pauses() {
    let mut s = Scenario::new(2);
    s.set_round(1);
    s.place_played_card(0, "D051");
    s.must_apply(Space::Fishing, Detail::None);
    s.must_apply(Space::ClayPit, Detail::None);
    s.must_apply(Space::Forest, Detail::None);
    // Nobody sits on the card space for this placement's window…
    s.must_apply(Space::DayLaborer, Detail::None);
    // …but the card space itself was used this round: the window has no pair
    // to decide and the round completed headlessly.
    assert!(s.game.pending.is_none());
    assert_eq!(s.game.public.round, 2);
}

/// D051-window-occupied-target-rejected: a used space is not a legal target;
/// the rejected resolution leaves the decision resolvable and the decline
/// then completes the round.
#[test]
fn d051_window_occupied_target_rejected_then_decline_works() {
    let mut s = scenario_with_p1_on_archway(1);
    let transition = finish_with_last_placement(&mut s);
    let _decision = archway_pause(transition);
    // Forest holds P1's own last placement — occupied, never a target.
    let rejected =
        s.game
            .resolve_pending_and_resume(PendingResolution::MovePersonToUnoccupiedSpace {
                action: Some(Action {
                    space: Space::Forest,
                    detail: Detail::None,
                }),
            });
    assert!(rejected.is_err(), "an occupied target is rejected");
    assert!(s.game.pending.is_some(), "the decision stays resolvable");
    let done = s
        .game
        .resolve_pending_and_resume(PendingResolution::MovePersonToUnoccupiedSpace { action: None })
        .expect("decline after the rejection");
    assert!(matches!(done, Transition::Completed));
    s.game.validate().expect("game state valid");
}

/// D051-window-targets-exclude-occupied: the offered list excludes every used
/// space and the card space itself.
#[test]
fn d051_window_targets_exclude_occupied_and_card_space() {
    let mut s = scenario_with_p1_on_archway(1);
    let transition = finish_with_last_placement(&mut s);
    let decision = archway_pause(transition);
    let PendingKind::MovePersonToUnoccupiedSpace { valid_targets, .. } = &decision.kind else {
        panic!("expected the archway window decision");
    };
    for occupied in [
        Space::Fishing,
        Space::ClayPit,
        Space::Forest,
        Space::Archway,
    ] {
        assert!(
            !valid_targets.contains(&occupied),
            "{occupied:?} must not be a target"
        );
    }
    assert!(
        valid_targets.contains(&Space::DayLaborer),
        "an unoccupied ordinary space is a target"
    );
    let _ = s
        .game
        .resolve_pending_and_resume(PendingResolution::MovePersonToUnoccupiedSpace {
            action: None,
        });
}

/// D051-window-headless-default-decline: the one-shot apply cannot represent a
/// player decision; it declines the optional move via the default resolution,
/// records a real `pending_resolution` event, and completes the round.
#[test]
fn d051_window_headless_default_declines_with_event() {
    let mut s = scenario_with_p1_on_archway(1);
    s.must_apply(Space::Forest, Detail::None); // last placement, headless
    assert!(s.game.pending.is_none());
    assert_eq!(s.game.public.round, 2);
    assert_eq!(s.good(1, Good::Food), 1, "the optional move was declined");
    let resolution_events: Vec<_> = s
        .game
        .log
        .events
        .iter()
        .filter(|e| e.kind == "pending_resolution")
        .collect();
    assert_eq!(
        resolution_events.len(),
        1,
        "the decline travels as one pending_resolution event"
    );
    let payload = resolution_events[0].payload.to_string();
    assert!(
        payload.contains("move_person_to_unoccupied_space"),
        "payload names the window resolution: {payload}"
    );
    assert!(
        payload.contains("\"action\":null"),
        "payload is the decline: {payload}"
    );
}

/// D051-move-triggers-after-worker-cards: the moved person's action resolves
/// fully INCLUDING after-worker card triggers for the mover (D109 種まきの達人
/// pays 2 food for a sow-space use), and the frozen queue grants no second
/// move after it.
#[test]
fn d051_move_triggers_after_worker_cards() {
    let mut s = Scenario::new(2);
    s.set_round(1);
    s.set_good(0, Good::Food, 0);
    s.set_good(0, Good::Grain, 0);
    s.place_played_card(0, "D051");
    s.place_played_card(0, "D109");
    s.must_apply(Space::Archway, Detail::None); // P0's person on the card
    s.must_apply(Space::Fishing, Detail::None); // P1
    s.must_apply(Space::ClayPit, Detail::None); // P0's second
    let transition = finish_with_last_placement(&mut s); // P1's last
    let decision = match transition {
        Transition::Paused(p) => *p,
        Transition::Completed => panic!("expected the window to pause"),
    };
    assert_eq!(decision.player, 0, "the person on the card belongs to P0");
    let done = s
        .game
        .resolve_pending_and_resume(PendingResolution::MovePersonToUnoccupiedSpace {
            action: Some(Action {
                space: Space::GrainSeeds,
                detail: Detail::None,
            }),
        })
        .expect("the move to GrainSeeds resolves");
    assert!(matches!(done, Transition::Completed), "no second move");
    assert_eq!(s.good(0, Good::Grain), 1, "the target action gave 1 grain");
    assert_eq!(
        s.good(0, Good::Food),
        1 + 2,
        "1 (card use) + 2 (D109 fires for the moved sow-space use)"
    );
    assert!(s.game.pending.is_none());
    s.game.validate().expect("game state valid");
}

/// D051-window-two-players-two-cards: with two copies in play and a person on
/// each, both players decide from one frozen queue in seat order; the second
/// player's target list is re-derived after the first move.
#[test]
fn d051_window_two_players_two_cards_seat_order() {
    let mut s = Scenario::new(2);
    s.set_round(1);
    s.set_good(0, Good::Food, 0);
    s.set_good(1, Good::Food, 0);
    s.set_good(1, Good::Grain, 0);
    s.place_played_card(0, "D051");
    // The harness helper removes earlier zones' copy of the same card id (one
    // physical card), so the second copy in play is registered directly: the
    // printed card is a shared action space PER COPY IN PLAY.
    s.game.public.players[1].played_cards.push("D051".to_string()); // two copies: two person slots
    s.must_apply(Space::Archway, Detail::None); // P0's person (copy slot 1)
    s.must_apply(Space::Archway, Detail::None); // P1's person (copy slot 2)
    s.must_apply(Space::ClayPit, Detail::None); // P0's second
    let transition = finish_with_last_placement(&mut s);
    // First decision: seat order starts with P0.
    let first = match transition {
        Transition::Paused(p) => *p,
        Transition::Completed => panic!("expected the window to pause"),
    };
    assert_eq!(first.player, 0);
    let second_transition = s
        .game
        .resolve_pending_and_resume(PendingResolution::MovePersonToUnoccupiedSpace {
            action: Some(Action {
                space: Space::DayLaborer,
                detail: Detail::None,
            }),
        })
        .expect("P0's move resolves");
    // Second decision: P1, and DayLaborer is gone from the re-derived list.
    let second = match second_transition {
        Transition::Paused(p) => *p,
        Transition::Completed => panic!("expected P1's decision"),
    };
    assert_eq!(second.player, 1, "seat order: P0 then P1");
    let PendingKind::MovePersonToUnoccupiedSpace { valid_targets, .. } = &second.kind else {
        panic!("expected the archway window decision");
    };
    assert!(
        !valid_targets.contains(&Space::DayLaborer),
        "the first move's target is occupied for the second decision"
    );
    let done = s
        .game
        .resolve_pending_and_resume(PendingResolution::MovePersonToUnoccupiedSpace {
            action: Some(Action {
                space: Space::GrainSeeds,
                detail: Detail::None,
            }),
        })
        .expect("P1's move resolves");
    assert!(
        matches!(done, Transition::Completed),
        "queue spent: no third move"
    );
    assert_eq!(s.good(0, Good::Food), 1 + 2, "P0: card use + DayLaborer");
    assert_eq!(s.good(1, Good::Grain), 1, "P1: GrainSeeds target action");
    s.game.validate().expect("game state valid with two copies");
}

/// D051-window-non-harvest-round: the window sits before the returning-home
/// phase of EVERY round, so it fires in non-harvest rounds too.
#[test]
fn d051_window_fires_in_non_harvest_round() {
    let mut s = scenario_with_p1_on_archway(3);
    let transition = finish_with_last_placement(&mut s);
    let _decision = archway_pause(transition);
    let done = s
        .game
        .resolve_pending_and_resume(PendingResolution::MovePersonToUnoccupiedSpace { action: None })
        .expect("decline completes the non-harvest round");
    assert!(
        matches!(done, Transition::Completed),
        "no harvest in round 3"
    );
    assert_eq!(s.game.public.round, 4);
}

/// Boundary: in a harvest round the window runs BEFORE the harvest — the
/// move's resources count toward feeding and no feeding decision is required
/// before the optional move resolves.
#[test]
fn d051_window_precedes_harvest() {
    let mut s = Scenario::new(2);
    s.set_round(4); // harvest round
    s.set_good(0, Good::Food, 10);
    s.set_good(1, Good::Food, 10);
    s.place_played_card(0, "D051");
    s.must_apply(Space::Fishing, Detail::None);
    s.must_apply(Space::Archway, Detail::None);
    s.must_apply(Space::ClayPit, Detail::None);
    // Last placement of a harvest round: the window pauses BEFORE the harvest
    // plans are computed (the pause carries no feeding decision).
    let transition = s
        .game
        .apply_with_plans(
            Action {
                space: Space::Forest,
                detail: Detail::None,
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("last placement");
    let _decision = archway_pause(transition);
    let done = s
        .game
        .resolve_pending_and_resume(PendingResolution::MovePersonToUnoccupiedSpace {
            action: Some(Action {
                space: Space::DayLaborer,
                detail: Detail::None,
            }),
        })
        .expect("the move resolves and the harvest follows");
    assert!(matches!(done, Transition::Completed));
    // Feeding (family 2 -> 4 food) ran AFTER the move, so the +2 food from
    // DayLaborer is already in the supply that fed: 10 + 1 (card) + 2 (move)
    // - 4 (feeding) = 9.
    assert_eq!(
        s.good(1, Good::Food),
        9,
        "harvest fed after the window move"
    );
    assert_eq!(s.game.public.round, 5);
    s.game.validate().expect("game state valid");
}

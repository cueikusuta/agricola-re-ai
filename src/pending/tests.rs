use super::*;
use crate::model::{Config, Game, Good};

#[test]
fn pending_decision_serialize_roundtrip() {
    let decision = PendingDecision::new(
        1,
        0,
        PendingKind::ChooseGain {
            source_card: "TEST".into(),
            options: vec![
                GainOption {
                    good: Good::Food,
                    amount: 1,
                },
                GainOption {
                    good: Good::Wood,
                    amount: 2,
                },
            ],
        },
        "abc123".into(),
        serde_json::json!({ "space": "Forest" }),
    );

    let json = serde_json::to_string(&decision).unwrap();
    let decoded: PendingDecision = serde_json::from_str(&json).unwrap();
    assert_eq!(decision, decoded);
}

#[test]
fn pending_decision_validate_resolution() {
    let decision = PendingDecision::new(
        1,
        0,
        PendingKind::ChooseGain {
            source_card: "TEST".into(),
            options: vec![
                GainOption {
                    good: Good::Food,
                    amount: 1,
                },
                GainOption {
                    good: Good::Wood,
                    amount: 2,
                },
            ],
        },
        "hash".into(),
        serde_json::json!({}),
    );

    assert!(decision
        .validate_resolution(&PendingResolution::ChooseGain {
            chosen: GainOption {
                good: Good::Food,
                amount: 1
            }
        })
        .is_ok());

    assert!(decision
        .validate_resolution(&PendingResolution::ChooseGain {
            chosen: GainOption {
                good: Good::Stone,
                amount: 1
            }
        })
        .is_err());
}

#[test]
fn payment_option_equality() {
    let mut opt1 = BTreeMap::new();
    opt1.insert(Good::Wood, 3);
    let mut opt2 = BTreeMap::new();
    opt2.insert(Good::Wood, 3);
    let mut opt3 = BTreeMap::new();
    opt3.insert(Good::Clay, 2);

    assert_eq!(opt1, opt2);
    assert_ne!(opt1, opt3);
}

/// Regression for B063's before-payment Lessons exchange: when the owner
/// holds grain, the interactive path pauses before the occupation cost and
/// the one-shot `apply` path uses the safe decline default when the fee is
/// already affordable. Both paths must land on the same state hash.
#[test]
fn b063_lessons_exchange_headless_decline_matches_interactive_decline() {
    use crate::cards::{verified_b_afterworker_simple_cards, verified_basic_card_set, CardKind};
    use crate::engine::{Action, Detail};
    use crate::model::Space;

    let mut set = verified_basic_card_set(2).unwrap();
    set.definitions.extend(
        verified_b_afterworker_simple_cards()
            .into_iter()
            .filter(|c| c.id == "B063"),
    );
    // Sort the preset pools and pin the played occupation (B107) to the
    // front, so the hand split cannot depend on the preset's definition
    // order, which differs per branch (the B067 headless-test pattern).
    let mut minors: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::MinorImprovement && c.id != "B063")
        .map(|c| c.id.clone())
        .collect();
    minors.sort();
    let mut occs: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::Occupation)
        .map(|c| c.id.clone())
        .collect();
    occs.sort();
    let pinned = "B107".to_owned();
    occs.retain(|id| *id != pinned);
    occs.insert(0, pinned);
    let mut p0_hand = vec!["B063".to_owned()];
    p0_hand.extend(minors.iter().take(6).cloned());
    p0_hand.extend(occs.iter().take(7).cloned());
    let mut p1_hand = Vec::new();
    p1_hand.extend(minors.iter().skip(6).take(7).cloned());
    p1_hand.extend(occs.iter().skip(7).take(7).cloned());
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config::default(),
        set,
        vec![p0_hand, p1_hand],
        0,
    )
    .unwrap();
    game.public.players[0].supply.set(Good::Wood, 5);
    game.public.players[0].supply.set(Good::Food, 5);
    // Play B063 itself so the owner has it in play for later Lessons uses.
    // MeetingPlace accepts minor improvements from round 1 (same path as
    // the B067/B033 game tests); the MajorImprovement round space is only
    // revealed in some seeds, so it is not reliably legal here.
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "B063".into(),
        },
    })
    .expect("playing B063 succeeds");
    // Opponent filler so seat 0 acts again with its second worker (same
    // turn-order pattern as the A055 game test).
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .expect("opponent filler succeeds");
    game.public.players[0].supply.set(Good::Grain, 1);
    let food_before = game.public.players[0].supply.get(Good::Food);

    let action = Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "B107".into(),
        },
    };
    let mut headless = game.clone();
    headless
        .apply(action.clone())
        .expect("headless B063 declines the optional exchange");
    assert!(!headless.has_pending());
    assert_eq!(
        headless.public.players[0].supply.grain, 1,
        "a decline pays no grain"
    );
    assert_eq!(
        headless.public.players[0].supply.get(Good::Food),
        food_before,
        "a decline receives no food"
    );

    game.apply_with_plans(action, None, None, &crate::harvest::SimpleHarvestDetails)
        .expect("the interactive Lessons play pauses for the printed choice");
    assert!(game.pending.is_some());
    game.resolve_pending_and_resume(PendingResolution::BeforeWorkerExchange { take: false })
        .expect("declining B063 resumes the Lessons play");
    assert_eq!(
        game.state_hash(),
        headless.state_hash(),
        "declined interactive play and the headless default agree"
    );
}

/// B063's pre-cost answer is applied before the occupation fee, and the
/// resulting work action remains byte-replayable. Declining is legal when
/// the player can already afford the fee; with no food the headless path
/// takes the exchange so Lessons remains payable.
#[test]
fn b063_preoccupation_exchange_funds_cost_and_replays() {
    use crate::cards::{
        verified_b_afterworker_simple_cards, verified_basic_card_set, verified_simple_occupations,
        CardKind,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Space};
    use crate::pending::{PendingKind, PendingResolution, Transition};

    let ready = || {
        let mut set = verified_basic_card_set(2).unwrap();
        set.definitions.extend(
            verified_b_afterworker_simple_cards()
                .into_iter()
                .filter(|card| card.id == "B063"),
        );
        if set.definition("A110").is_none() {
            set.definitions.extend(
                verified_simple_occupations(2)
                    .into_iter()
                    .filter(|card| card.id == "A110"),
            );
        }
        let mut minors: Vec<_> = set
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::MinorImprovement && card.id != "B063")
            .map(|card| card.id.clone())
            .collect();
        minors.sort();
        let mut occupations: Vec<_> = set
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::Occupation)
            .map(|card| card.id.clone())
            .collect();
        occupations.sort();
        occupations.retain(|id| id != "B107" && id != "A110");
        let mut p0 = vec!["B063".to_owned(), "B107".to_owned(), "A110".to_owned()];
        p0.extend(minors.iter().take(6).cloned());
        p0.extend(occupations.iter().take(5).cloned());
        let mut p1: Vec<_> = minors.iter().skip(6).take(7).cloned().collect();
        p1.extend(occupations.iter().skip(5).take(7).cloned());
        let mut game =
            Game::with_cards_and_hands_with_start_player(Config::default(), set, vec![p0, p1], 0)
                .unwrap();
        game.public.players[0].supply.set(Good::Wood, 5);
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "B063".into(),
            },
        })
        .unwrap();
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "B107".into(),
            },
        })
        .unwrap();
        // Forest is seat 1's second round-1 worker, so the round boundary
        // runs inside this apply: round 2 opens with the start player
        // (seat 0; no automatic marker rotation and seat 0 holds the
        // marker). Copse would be illegal here — it is an additional
        // action space and `Config::default()` keeps those disabled.
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .unwrap();
        assert_eq!(game.public.round, 2);
        assert_eq!(game.public.active_player, 0);
        game
    };

    let action = Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "A110".into(),
        },
    };

    let mut headless = ready();
    // The supply edits below — and ready()'s wood grant before the first
    // logged action (it funds B063's 2-wood play cost) — are test-only
    // out-of-band changes with no log event, so a whole-log replay cannot
    // reproduce the recorded prestate of the final work action. Rebuild
    // the game, mirror every edit at its log position, and replay each
    // event through the recorded path (the episode_data.rs pattern).
    let setup_event_count = headless.log.events.len();
    headless.public.players[0].supply.set(Good::Food, 0);
    headless.public.players[0].supply.set(Good::Grain, 1);
    headless
        .apply(action.clone())
        .expect("exchange funds the fee");
    assert_eq!(headless.public.players[0].supply.grain, 0);
    assert_eq!(headless.public.players[0].supply.food, 3);
    assert!(headless.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "A110"));
    let mut replay = Game::with_cards_and_hands_with_start_player(
        headless.config.clone(),
        (*headless.card_set).clone(),
        headless.log.initial_hands.clone().expect("drafted hands"),
        headless
            .log
            .initial_start_player_override
            .expect("start player override"),
    )
    .expect("replay base game");
    replay.public.players[0].supply.set(Good::Wood, 5);
    for index in 0..setup_event_count {
        replay
            .apply_recorded_at(&headless.log.events, index, false)
            .expect("setup prefix replay");
    }
    replay.public.players[0].supply.set(Good::Food, 0);
    replay.public.players[0].supply.set(Good::Grain, 1);
    for index in setup_event_count..headless.log.events.len() {
        replay
            .apply_recorded_at(&headless.log.events, index, false)
            .expect("pre-cost exchange and occupation payment replay");
    }
    assert_eq!(replay.state_hash(), headless.state_hash());
    assert_eq!(replay.integrity_hash(), headless.integrity_hash());

    let mut interactive = ready();
    interactive.public.players[0].supply.set(Good::Food, 0);
    interactive.public.players[0].supply.set(Good::Grain, 1);
    assert!(matches!(
        interactive
            .apply_with_plans(
                action.clone(),
                None,
                None,
                &crate::harvest::SimpleHarvestDetails,
            )
            .unwrap(),
        Transition::Paused(_)
    ));
    assert!(matches!(
        interactive.pending().map(|pending| &pending.kind),
        Some(PendingKind::BeforeWorkerExchange { source_card, .. }) if source_card == "B063"
    ));
    interactive
        .resolve_pending_and_resume(PendingResolution::BeforeWorkerExchange { take: true })
        .expect("accepted exchange precedes the fee");
    assert_eq!(interactive.state_hash(), headless.state_hash());

    let mut declining = ready();
    declining.public.players[0].supply.set(Good::Food, 1);
    declining.public.players[0].supply.set(Good::Grain, 1);
    assert!(matches!(
        declining
            .apply_with_plans(action, None, None, &crate::harvest::SimpleHarvestDetails)
            .unwrap(),
        Transition::Paused(_)
    ));
    declining
        .resolve_pending_and_resume(PendingResolution::BeforeWorkerExchange { take: false })
        .expect("decline still pays the affordable fee");
    assert_eq!(declining.public.players[0].supply.grain, 1);
    assert_eq!(declining.public.players[0].supply.food, 0);
}

/// End-to-end PendingDecision lifecycle: create -> save -> load -> resume,
/// with `integrity_hash` stable across the round-trip and the pending
/// decision still resolvable afterwards.
#[test]
fn pending_decision_survives_save_restore_and_resumes() {
    let mut game = Game::new(Config {
        players: 2,
        seed: 11,
        additional_action_space_enabled: false,
    });
    let decision = PendingDecision::new(
        game.next_decision_id,
        0,
        PendingKind::ChooseGain {
            source_card: "A001".into(),
            options: vec![
                GainOption {
                    good: Good::Food,
                    amount: 2,
                },
                GainOption {
                    good: Good::Wood,
                    amount: 1,
                },
            ],
        },
        game.state_hash(),
        serde_json::json!({ "space": "Forest" }),
    );
    game.next_decision_id += 1;
    game.pending = Some(decision.clone());
    assert!(game.has_pending());

    let integrity = game.integrity_hash();
    let saved = game.save_json().unwrap();

    let mut restored = Game::load_json(&saved).unwrap();
    assert_eq!(
        restored.integrity_hash(),
        integrity,
        "integrity hash must survive save/load"
    );
    assert_eq!(
        restored.pending(),
        Some(&decision),
        "pending decision must survive save/load"
    );
    assert_eq!(
        restored.next_decision_id, 1,
        "decision counter must survive save/load"
    );
    assert!(restored.has_pending());

    // Resume: the stored state_hash_before still matches, so the choice applies.
    let food_before = restored.public.players[0].supply.food;
    restored
        .resolve_pending(PendingResolution::ChooseGain {
            chosen: GainOption {
                good: Good::Food,
                amount: 2,
            },
        })
        .unwrap();
    assert_eq!(restored.public.players[0].supply.food, food_before + 2);
    assert!(!restored.has_pending(), "decision cleared after resolution");
}

/// A mismatch between the recorded `state_hash_before` and the current
/// state must refuse the resolution and keep the decision pending.
#[test]
fn pending_decision_rejects_a_changed_state_and_stays_pending() {
    let mut game = Game::new(Config {
        players: 2,
        seed: 12,
        additional_action_space_enabled: false,
    });
    game.pending = Some(PendingDecision::new(
        game.next_decision_id,
        0,
        PendingKind::ChooseGain {
            source_card: "A001".into(),
            options: vec![GainOption {
                good: Good::Food,
                amount: 1,
            }],
        },
        game.state_hash(),
        serde_json::json!({}),
    ));
    // Mutate the game after the decision was created.
    game.public.players[0].supply.wood += 1;

    let err = game
        .resolve_pending(PendingResolution::ChooseGain {
            chosen: GainOption {
                good: Good::Food,
                amount: 1,
            },
        })
        .unwrap_err();
    assert!(err.contains("state hash mismatch"), "got: {err}");
    assert!(
        game.has_pending(),
        "decision must stay pending after a rejected resume"
    );
}

/// Only one pending decision can be outstanding: resolving without one is
/// an explicit error rather than a silent no-op.
#[test]
fn resolving_without_a_pending_decision_is_an_error() {
    let mut game = Game::new(Config {
        players: 2,
        seed: 13,
        additional_action_space_enabled: false,
    });
    assert!(!game.has_pending());
    let err = game
        .resolve_pending(PendingResolution::ChooseGain {
            chosen: GainOption {
                good: Good::Food,
                amount: 1,
            },
        })
        .unwrap_err();
    assert!(err.contains("no pending decision"), "got: {err}");
}

/// Minimum reproduction for P1-B (Issue #268): the previous
/// `resolve_pending` called `take()` before validating, so a selection that
/// was not one of the offered options destroyed the decision and left the
/// game unresolvable. The decision, the state hash and the supply must all
/// be untouched by the rejected attempt.
#[test]
fn an_invalid_selection_leaves_the_decision_and_the_state_unchanged() {
    let mut game = Game::new(Config {
        players: 2,
        seed: 41,
        additional_action_space_enabled: false,
    });
    let options = vec![
        GainOption {
            good: Good::Food,
            amount: 1,
        },
        GainOption {
            good: Good::Wood,
            amount: 2,
        },
    ];
    let decision = PendingDecision::new(
        game.next_decision_id,
        0,
        PendingKind::ChooseGain {
            source_card: "A001".into(),
            options,
        },
        game.state_hash(),
        serde_json::json!({}),
    );
    game.pending = Some(decision.clone());

    let hash_before = game.state_hash();
    let integrity_before = game.integrity_hash();
    let supply_before = game.public.players[0].supply.clone();

    // Stone is not offered.
    let err = game
        .resolve_pending(PendingResolution::ChooseGain {
            chosen: GainOption {
                good: Good::Stone,
                amount: 1,
            },
        })
        .unwrap_err();
    assert!(
        err.contains("not in available options"),
        "the selection must be rejected as unavailable, got: {err}"
    );
    assert_eq!(
        game.pending(),
        Some(&decision),
        "a rejected selection must not consume the decision"
    );
    assert_eq!(game.state_hash(), hash_before, "state must be unchanged");
    assert_eq!(
        game.integrity_hash(),
        integrity_before,
        "no bookkeeping may change either"
    );
    assert_eq!(
        game.public.players[0].supply, supply_before,
        "no resource may be granted"
    );

    // The decision is still usable: a legal option now succeeds.
    game.resolve_pending(PendingResolution::ChooseGain {
        chosen: GainOption {
            good: Good::Wood,
            amount: 2,
        },
    })
    .expect("a legal selection must still resolve after a rejected attempt");
    assert_eq!(game.public.players[0].supply.wood, supply_before.wood + 2);
    assert!(!game.has_pending());
}

/// Same defect, different branch: a resolution of the wrong kind used to be
/// an error raised *after* the decision had already been taken.
#[test]
fn a_resolution_of_the_wrong_kind_keeps_the_decision_pending() {
    let mut game = Game::new(Config {
        players: 2,
        seed: 42,
        additional_action_space_enabled: false,
    });
    let decision = PendingDecision::new(
        game.next_decision_id,
        0,
        PendingKind::ChooseGain {
            source_card: "A001".into(),
            options: vec![GainOption {
                good: Good::Food,
                amount: 1,
            }],
        },
        game.state_hash(),
        serde_json::json!({}),
    );
    game.pending = Some(decision.clone());
    let mut cost = BTreeMap::new();
    cost.insert(Good::Wood, 1);

    let err = game
        .resolve_pending(PendingResolution::ChoosePayment {
            chosen: PaymentOption { cost },
        })
        .unwrap_err();
    assert!(err.contains("does not match"), "got: {err}");
    assert_eq!(
        game.pending(),
        Some(&decision),
        "a kind mismatch must not consume the decision"
    );
}

/// Minimum reproduction for the ChoosePayment atomicity requirement
/// (Issue #268): `Food` sorts before `Wood`, so the old sequential loop
/// deducted the affordable food and only then failed on the wood.
#[test]
fn a_failed_multi_good_payment_leaves_no_partial_deduction() {
    let mut game = Game::new(Config {
        players: 2,
        seed: 43,
        additional_action_space_enabled: false,
    });
    game.public.players[0].supply.food = 1;
    game.public.players[0].supply.wood = 1;

    let mut cost = BTreeMap::new();
    cost.insert(Good::Food, 1);
    cost.insert(Good::Wood, 5);
    let offered = PaymentOption { cost };
    let decision = PendingDecision::new(
        game.next_decision_id,
        0,
        PendingKind::ChoosePayment {
            card_id: "A002".into(),
            options: vec![offered.clone()],
        },
        game.state_hash(),
        serde_json::json!({}),
    );
    game.pending = Some(decision.clone());

    // The offered option is legal as a *choice*, but unaffordable.
    let err = game
        .resolve_pending(PendingResolution::ChoosePayment {
            chosen: offered.clone(),
        })
        .unwrap_err();
    assert!(err.contains("insufficient"), "got: {err}");
    assert_eq!(
        game.public.players[0].supply.food, 1,
        "the affordable prefix of the cost must not be deducted"
    );
    assert_eq!(game.public.players[0].supply.wood, 1);
    assert_eq!(
        game.pending(),
        Some(&decision),
        "a failed payment must not consume the decision"
    );

    // Once affordable, the same choice deducts the whole cost exactly once.
    game.public.players[0].supply.wood = 5;
    let hash_after_topup = game.state_hash();
    game.pending.as_mut().unwrap().state_hash_before = hash_after_topup;
    game.resolve_pending(PendingResolution::ChoosePayment { chosen: offered })
        .expect("an affordable payment resolves");
    assert_eq!(game.public.players[0].supply.food, 0);
    assert_eq!(game.public.players[0].supply.wood, 0);
}

/// Per-card use limits and the event budget are both enforced (Issue #266
/// acceptance: "use limits and unbounded-chain guards proven by tests").
#[test]
fn card_use_limit_and_event_budget_are_enforced() {
    use crate::card_events::dispatch_start_round;
    use crate::cards::CardSet;
    // Build a two-card chain where the same card fires repeatedly.
    let set = CardSet {
        definitions: vec![crate::cards::CardDefinition {
            use_limit: None,
            id: "LOOP".into(),
            kind: crate::cards::CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![crate::cards::CardEffect::StartRoundGain {
                good: Good::Food,
                amount: 1,
                house: None,
                rooms: None,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        }],
    };
    let mut players = vec![crate::model::Player::new(0, 0)];
    for _ in 0..5 {
        players[0].played_cards.push("LOOP".into());
    }
    let mut cards = crate::cards::CardState::default();
    let mut market = vec![];
    let mut well = std::collections::BTreeMap::new();
    let mut uses = std::collections::BTreeMap::new();
    let mut uses_game = std::collections::BTreeMap::new();
    let card_use_limits = std::collections::BTreeMap::new();
    let mut pending = None;
    let mut budget = 64u32;

    // Budget generous: all five instances resolve and each is counted.
    dispatch_start_round(
        &set,
        &mut players,
        &mut cards,
        &mut market,
        &mut well,
        1,
        &std::collections::BTreeSet::new(),
        &mut std::collections::BTreeMap::new(),
        &mut budget,
        &mut uses,
        &mut uses_game,
        &card_use_limits,
        &mut pending,
        &[],
    )
    .unwrap();
    assert_eq!(players[0].supply.food, 5);
    assert_eq!(
        uses.get(&format!("LOOP:{:?}", EventKind::RoundStart)),
        Some(&5),
        "each resolution must be counted"
    );
    assert_eq!(budget, 59, "one budget unit per resolved effect");

    // Now a budget of 2 must stop the chain mid-way with an explicit error.
    let mut players2 = vec![crate::model::Player::new(0, 0)];
    for _ in 0..5 {
        players2[0].played_cards.push("LOOP".into());
    }
    let mut uses2 = std::collections::BTreeMap::new();
    let mut uses_game2 = std::collections::BTreeMap::new();
    let mut budget2 = 2u32;
    let mut pending2 = None;
    let err = dispatch_start_round(
        &set,
        &mut players2,
        &mut cards,
        &mut market,
        &mut well,
        1,
        &std::collections::BTreeSet::new(),
        &mut std::collections::BTreeMap::new(),
        &mut budget2,
        &mut uses2,
        &mut uses_game2,
        &card_use_limits,
        &mut pending2,
        &[],
    )
    .unwrap_err();
    assert!(err.contains("budget exhausted"), "got: {err}");
    assert_eq!(budget2, 0, "the budget is fully consumed before the error");
    assert_eq!(
        players2[0].supply.food, 2,
        "only the affordable prefix of the chain resolved"
    );
}

/// A save whose Step 3 bookkeeping (here: the pending decision) was edited
/// after the fact must be rejected on load. This is the defence the
/// `integrity_hash` stamping in `save_json`/`load_json` provides.
#[test]
fn a_tampered_pending_decision_is_rejected_on_load() {
    let mut game = Game::new(Config {
        players: 2,
        seed: 21,
        additional_action_space_enabled: false,
    });
    game.pending = Some(PendingDecision::new(
        0,
        0,
        PendingKind::ChooseGain {
            source_card: "A001".into(),
            options: vec![GainOption {
                good: Good::Food,
                amount: 1,
            }],
        },
        game.state_hash(),
        serde_json::json!({}),
    ));
    let saved = game.save_json().unwrap();
    assert!(
        Game::load_json(&saved).is_ok(),
        "the untampered save must load"
    );

    // Tamper: change the pending decision's options (a bigger gain).
    let tampered = saved.replace("\"amount\": 1", "\"amount\": 99");
    assert_ne!(tampered, saved, "the tamper must actually change the file");
    let err = Game::load_json(&tampered).unwrap_err();
    assert!(
        err.contains("integrity"),
        "tampering must be caught by the integrity stamp, got: {err}"
    );
}

/// A legacy (pre-Step3) save has no integrity stamp and no pending
/// decision; it must still load, while one that somehow carries a pending
/// decision is refused.
#[test]
fn a_legacy_save_without_a_stamp_still_loads() {
    let game = Game::new(Config {
        players: 2,
        seed: 22,
        additional_action_space_enabled: false,
    });
    let mut value: serde_json::Value = serde_json::from_str(&game.save_json().unwrap()).unwrap();
    // Drop the stamp to emulate a pre-Step3 save.
    value["log"]
        .as_object_mut()
        .unwrap()
        .remove("integrity_hash");
    let legacy = serde_json::to_string(&value).unwrap();
    assert!(
        Game::load_json(&legacy).is_ok(),
        "a legacy save without the stamp must keep loading"
    );

    // Same file, but with a pending decision injected: refuse it.
    value["pending"] = serde_json::json!({
        "id": 0,
        "player": 0,
        "kind": {"kind": "custom", "source_card": "A001", "payload": null},
        "state_hash_before": "",
        "context": null
    });
    let forged = serde_json::to_string(&value).unwrap();
    let err = Game::load_json(&forged).unwrap_err();
    assert!(
        err.contains("legacy save must not carry a pending decision"),
        "got: {err}"
    );
}

/// The event budget bounds one action's chain and is replenished for the
/// next action, so it cannot starve a long game.
#[test]
fn the_event_budget_is_replenished_per_action() {
    use crate::model::DEFAULT_EVENT_BUDGET;
    let mut game = Game::new(Config {
        players: 2,
        seed: 23,
        additional_action_space_enabled: false,
    });
    // Simulate a chain that consumed the whole budget in a previous action.
    game.event_budget = 0;
    let obs = game.observation(game.public.active_player).unwrap();
    let legal = game.legal_spaces();
    use crate::policy::DetailPolicy;
    let action = crate::policy::SimpleDetails
        .produce(&obs, legal[0])
        .expect("a detail for the first legal space");
    game.apply(action).unwrap();
    assert_eq!(
        game.event_budget, DEFAULT_EVENT_BUDGET,
        "a new action must start from the full budget, not a depleted one"
    );
}

/// The production engine path must enforce the same guards as the
/// dispatcher: a card's declared per-round use limit is honoured by a real
/// CommittedAction, not just by a direct dispatcher call.
#[test]
fn a_real_card_use_limit_is_enforced_through_the_engine() {
    use crate::cards::{CardDefinition, CardEffect, CardKind, CardSet};
    // Occupation whose effects fire on every worker placement, limited to
    // one resolution per round.
    let card = |id: &str| CardDefinition {
        id: id.into(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::AfterWorkerGain {
            space: crate::model::Space::DayLaborer,
            good: Good::Wood,
            amount: 1,
        }],
        use_limit: Some(1),
        post_play: crate::cards::PostPlayDestination::PlayedArea,
    };
    let set = CardSet {
        definitions: vec![card("LIMITED"), card("USER")],
    };
    let mut game = Game::new(Config {
        players: 2,
        seed: 31,
        additional_action_space_enabled: false,
    });
    // Install the probe set directly: the deck-shape validation applies to
    // real pools, while this test isolates the use-limit guard.
    game.replace_card_set(set.clone());
    game.card_use_limits = set
        .definitions
        .iter()
        .filter_map(|c| c.use_limit.map(|l| (c.id.clone(), l)))
        .collect();
    game.cards = crate::cards::CardState {
        discarded: Default::default(),
        hands: vec![vec![], vec![]],
        undealt: vec![],
    };
    // Both cards are played in front of the ACTIVE player, so both would
    // fire on DayLaborer and the second one must hit its limit.
    let active = game.public.active_player;
    // The same id twice: two resolutions of ONE limited card. This isolates
    // the limit from card-count effects.
    game.public.players[active].played_cards = vec!["LIMITED".to_string(), "LIMITED".to_string()];

    // The engine reads the limit from card data.
    assert_eq!(game.card_use_limits.get("LIMITED"), Some(&1));

    // A legal DayLaborer action must fail: the second resolution hits the
    // limit, which the engine reports rather than silently over-granting.
    let action = crate::engine::Action {
        space: crate::model::Space::DayLaborer,
        detail: crate::engine::Detail::None,
    };
    let err = game.apply(action).unwrap_err();
    assert!(
        err.contains("use limit"),
        "the production path must enforce the declared limit, got: {err}"
    );
}

/// A card without a declared limit resolves freely, so limits are opt-in
/// data and do not change existing card behaviour.
#[test]
fn cards_without_a_declared_limit_are_unlimited() {
    use crate::cards::{CardDefinition, CardEffect, CardKind, CardSet};
    let set = CardSet {
        definitions: vec![CardDefinition {
            id: "FREE".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterWorkerGain {
                space: crate::model::Space::DayLaborer,
                good: Good::Wood,
                amount: 1,
            }],
            use_limit: None,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        }],
    };
    let mut game = Game::new(Config {
        players: 2,
        seed: 32,
        additional_action_space_enabled: false,
    });
    game.replace_card_set(set.clone());
    game.card_use_limits = set
        .definitions
        .iter()
        .filter_map(|c| c.use_limit.map(|l| (c.id.clone(), l)))
        .collect();
    game.cards = crate::cards::CardState {
        discarded: Default::default(),
        hands: vec![vec![], vec![]],
        undealt: vec![],
    };
    assert!(
        game.card_use_limits.is_empty(),
        "no limit declared means no entry"
    );
    let active = game.public.active_player;
    game.public.players[active].played_cards.push("FREE".into());
    game.apply(crate::engine::Action {
        space: crate::model::Space::DayLaborer,
        detail: crate::engine::Detail::None,
    })
    .unwrap();
    assert_eq!(
        game.public.players[active].supply.wood, 1,
        "an unlimited card resolves normally"
    );
}

/// End-to-end test for Issue #268 completion condition:
/// real card event → pause → save → restore → resolve → resume → replay succeeds consistently.
///
/// This test uses a real card (PendingProbe) that triggers a pending decision during
/// the post-work card effect chain, exercises the full pause/resume cycle including
/// save/restore, and verifies the replay produces identical state.
#[test]
fn e2e_real_card_event_pause_save_restore_resolve_resume_replay() {
    use crate::cards::{CardDefinition, CardEffect, CardKind, CardSet};
    use crate::engine::Action;
    use crate::model::Space;

    // Create a valid card set with 14 occupations and 14 minor improvements
    // (required by CardState::deal for 2 players: 7 cards of each kind per player).
    let mut definitions = Vec::new();
    // The probe card that triggers a pending decision on worker completion (Occupation played via Lessons)
    definitions.push(CardDefinition {
        use_limit: None,
        id: "CHOICE_CARD".into(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::PendingProbe {
            options: vec![(Good::Food, 2), (Good::Wood, 1)],
        }],
        post_play: crate::cards::PostPlayDestination::PlayedArea,
    });
    // Add 13 more occupations to reach 14 total
    for i in 1..=13 {
        definitions.push(CardDefinition {
            use_limit: None,
            id: format!("OCC_{i}"),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        });
    }
    // Add 14 minor improvements
    for i in 1..=14 {
        definitions.push(CardDefinition {
            use_limit: None,
            id: format!("MINOR_{i}"),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 1,
            effects: vec![],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        });
    }
    let set = CardSet { definitions };

    // Create a game with the custom card set and exact initial hands from the start
    let active = 0; // We'll make player 0 the active player
                    // Split 14 occupations and 14 minors between the two players (7 each)
    let occ_ids: Vec<String> = (1..=13).map(|i| format!("OCC_{i}")).collect();
    let minor_ids: Vec<String> = (1..=14).map(|i| format!("MINOR_{i}")).collect();
    let mut hands = vec![
        vec!["CHOICE_CARD".to_string()], // Player 0 gets the probe card (Occupation)
        vec![],
    ];
    // Player 0: probe card (Occupation) + 6 more occupations + 7 minor improvements = 14 cards
    hands[0].extend(occ_ids.iter().take(6).cloned());
    hands[0].extend(minor_ids[0..7].iter().cloned());
    // Player 1: 7 occupations + 7 minor improvements = 14 cards
    hands[1].extend(occ_ids[6..13].iter().cloned());
    hands[1].extend(minor_ids[7..14].iter().cloned());

    let mut game = Game::with_cards_and_hands(
        Config {
            players: 2,
            seed: 42,
            additional_action_space_enabled: false,
        },
        set.clone(),
        hands.clone(),
    )
    .expect("game creation must succeed");
    // Ensure player 0 is the active player (start player)
    game.public.active_player = active;
    game.public.start_player = active;
    game.card_use_limits = set
        .definitions
        .iter()
        .filter_map(|c| c.use_limit.map(|l| (c.id.clone(), l)))
        .collect();

    // First worker action: Player 0 uses Lessons to play the probe card (Occupation).
    // This triggers a pause during AfterWorker phase (probe card fires in Interrupt phase).
    // We resolve it AND resume the continuation to complete the play action.
    let play_action = Action {
        space: Space::Lessons,
        detail: crate::engine::Detail::PlayOccupation {
            card_id: "CHOICE_CARD".into(),
        },
    };
    let play_result = game.apply_with_plans(
        play_action,
        None,
        None,
        &crate::harvest::SimpleHarvestDetails,
    );
    assert!(
        matches!(play_result, Ok(Transition::Paused(_))),
        "playing probe card should pause during AfterWorker, got: {play_result:?}"
    );
    assert!(game.has_pending(), "pending decision after play action");
    // Resolve the pause AND resume the continuation (completes the work action)
    let play_resolution = crate::pending::PendingResolution::ChooseGain {
        chosen: crate::pending::GainOption {
            good: Good::Food,
            amount: 2,
        },
    };
    let play_resume_result = game
        .resolve_pending_and_resume(play_resolution)
        .expect("resolve and resume for play action must succeed");
    assert_eq!(
        play_resume_result,
        Transition::Completed,
        "play action resume should complete"
    );
    assert!(
        !game.has_pending(),
        "no pending decision after play action resume"
    );

    // Second worker action: Player 1 does a dummy action (DayLaborer) so turn advances back to player 0.
    let dummy_action = Action {
        space: Space::DayLaborer,
        detail: crate::engine::Detail::None,
    };
    game.apply(dummy_action).expect("dummy action must succeed");

    // Third worker action: Player 0 uses Forest. The probe card is now in played_cards,
    // so its PendingProbe effect will fire during the AfterWorker -> Interrupt phase chain,
    // triggering the pause we want to test.
    let action = Action {
        space: Space::Forest,
        detail: crate::engine::Detail::None,
    };
    let result = game.apply_with_plans(
        action.clone(),
        None,
        None,
        &crate::harvest::SimpleHarvestDetails,
    );

    // The chain should pause with a pending decision
    assert!(
        matches!(result, Ok(Transition::Paused(_))),
        "worker action should pause, got: {result:?}"
    );
    assert!(
        game.has_pending(),
        "game should have pending decision after pause"
    );

    // Save the game state (includes the pending decision with continuation)
    let saved = game.save_json().expect("save must succeed");
    let integrity_hash = game.integrity_hash();

    // Restore the game from save
    let mut restored = Game::load_json(&saved).expect("load must succeed");
    assert_eq!(
        restored.integrity_hash(),
        integrity_hash,
        "integrity hash must survive save/load"
    );
    assert!(
        restored.has_pending(),
        "pending decision must survive save/load"
    );

    // Resolve the pending decision AND resume the continuation
    let food_before = restored.public.players[active].supply.food;
    let resolution = crate::pending::PendingResolution::ChooseGain {
        chosen: crate::pending::GainOption {
            good: Good::Food,
            amount: 2,
        },
    };
    let resume_result = restored
        .resolve_pending_and_resume(resolution)
        .expect("resolve and resume must succeed");

    // The action should now be fully completed
    assert_eq!(
        resume_result,
        Transition::Completed,
        "resume should complete the action"
    );
    assert!(
        !restored.has_pending(),
        "decision should be cleared after resolution"
    );

    // Verify the choice was applied (the resolution grants 2 food). The
    // absolute total is not asserted: the play action earlier in the game
    // also resolved a probe choice, so only the delta is meaningful.
    assert_eq!(
        restored.public.players[active].supply.food,
        food_before + 2,
        "the resumed choice must grant exactly its 2 food"
    );

    // Verify the action completed for real (space marked used, worker placed):
    // a resume that merely applied the choice would leave these unset.
    assert!(
        restored.public.used.contains(&Space::Forest),
        "action space should be marked used"
    );
    assert_eq!(
        restored.public.workers_placed[active], 2,
        "both of player 0's workers (Lessons then Forest) must be placed"
    );

    // Now test replay: replay the events from the restored game and verify
    // the final state matches
    let replayed = Game::replay_with_setup_and_start_player(
        restored.config.clone(),
        (*restored.card_set).clone(),
        restored.log.initial_hands.clone(),
        restored.log.initial_start_player_override,
        &restored.log.events,
    )
    .expect("replay must succeed");

    // The replayed game should have the same state hash as the restored game
    assert_eq!(
        replayed.state_hash(),
        restored.state_hash(),
        "replay must produce identical state hash"
    );
    assert_eq!(
        replayed.integrity_hash(),
        restored.integrity_hash(),
        "replay must produce identical integrity hash"
    );

    // Verify the replayed game also has the final food total and used space
    assert_eq!(
        replayed.public.players[active].supply.food, restored.public.players[active].supply.food,
        "replay must reproduce the final food total"
    );
    assert!(
        replayed.public.used.contains(&Space::Forest),
        "replay must have the used space"
    );
    assert_eq!(
        replayed.public.workers_placed, restored.public.workers_placed,
        "replay must reproduce the worker placements"
    );
}

/// R2-P0-2 regression: the one-shot `apply` API must refuse a card-effect
/// interrupt with a precise `Err` and leave the game byte-for-byte unchanged,
/// instead of silently committing a mid-action state that later surfaces as
/// an opaque "illegal space" refusal.
#[test]
fn apply_rejects_a_card_interrupt_without_changing_state() {
    use crate::cards::{CardDefinition, CardEffect, CardKind, CardSet};
    use crate::engine::Action;
    use crate::model::Space;

    // The probe must queue a decision with NO headless default so the
    // one-shot refusal contract below stays exercised. `ChooseGain`
    // itself now takes the first printed free gain on the one-shot path
    // (the E122/E105/B156 mandatory-choice precedent, needed by the m7
    // seeded benchmark), so a non-empty offer would be auto-resolved
    // with `Ok` instead of refused. An empty offer list keeps returning
    // `None` via the `!options.is_empty()` guard in
    // `PendingKind::default_resolution`, which is exactly the
    // "genuinely needs a player choice" shape this regression guards.
    let probe = CardDefinition {
        use_limit: None,
        id: "PROBE".into(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::PendingProbe { options: vec![] }],
        post_play: crate::cards::PostPlayDestination::PlayedArea,
    };
    let set = CardSet {
        definitions: vec![probe],
    };

    let mut game = Game::new(Config {
        players: 2,
        seed: 51,
        additional_action_space_enabled: false,
    });
    game.replace_card_set(set.clone());
    game.card_use_limits = std::collections::BTreeMap::new();
    game.cards = crate::cards::CardState {
        discarded: Default::default(),
        hands: vec![vec![], vec![]],
        undealt: vec![],
    };
    let active = game.public.active_player;
    game.public.players[active]
        .played_cards
        .push("PROBE".into());

    let hash_before = game.state_hash();
    let food_before = game.public.players[active].supply.food;
    let wood_before = game.public.players[active].supply.wood;
    let used_before = game.public.used.clone();
    let workers_before = game.public.workers_placed.clone();

    let action = Action {
        space: Space::Forest,
        detail: crate::engine::Detail::None,
    };
    let err = game.apply(action).unwrap_err();
    assert!(
        err.contains("cannot represent an"),
        "apply must refuse with a precise Err, got: {err}"
    );
    // No state change at all: no pending, no hash drift, no resources granted.
    assert!(!game.has_pending(), "no mid-action pause may be committed");
    assert_eq!(game.state_hash(), hash_before, "state must be unchanged");
    assert_eq!(
        game.public.players[active].supply.food, food_before,
        "food must be unchanged"
    );
    assert_eq!(
        game.public.players[active].supply.wood, wood_before,
        "wood must be unchanged"
    );
    assert_eq!(game.public.used, used_before, "no space may be marked used");
    assert_eq!(
        game.public.workers_placed, workers_before,
        "no worker may be placed"
    );
}

/// R2-P1-1 regression: a pending work resume must re-check that the frozen
/// action's space is still revealed/available. A stale or tampered save must
/// not smuggle a space that is not on the board into `used`.
#[test]
fn resume_rejects_a_space_that_is_not_available_at_resume_time() {
    use crate::engine::Action;
    use crate::model::Space;

    let mut game = Game::new(Config {
        players: 2,
        seed: 61,
        additional_action_space_enabled: false,
    });
    // `Copse` is an additional space and additional spaces are OFF, so it is not
    // on this board.
    let bogus = Space::Copse;
    assert!(
        !game.available_spaces_for_resume().contains(&bogus),
        "the probe space must genuinely be unavailable"
    );

    game.pending = Some(PendingDecision {
        id: 0,
        player: 0,
        kind: PendingKind::ChooseGain {
            source_card: "PROBE".into(),
            options: vec![GainOption {
                good: Good::Food,
                amount: 1,
            }],
        },
        state_hash_before: game.state_hash(),
        context: serde_json::json!({}),
        continuation: Continuation::PostWork {
            player: 0,
            resume: PostWorkResume {
                step: ChainStep::AfterWorker,
                phase: crate::card_events::TriggerPhase::Interrupt,
                after: ChainPosition {
                    card_index: 0,
                    effect_index: 0,
                },
                space_applied: false,
                optional_tail_next: 0,
                optional_tail_eligible: None,
            },
            completion: Box::new(WorkCompletion {
                action: Action {
                    space: bogus,
                    detail: crate::engine::Detail::None,
                },
                previous_player: game.public.players[0].clone(),
                placement: None,
                harvest_plans: None,
                breeding_plans: None,
                site_manager_baked: false,
                a097_bake_cancelled: false,
                logged_before: String::new(),
            }),
        },
    });
    let food_before = game.public.players[0].supply.food;
    let used_before = game.public.used.clone();
    let workers_before = game.public.workers_placed.clone();

    let err = game
        .resolve_pending_and_resume(PendingResolution::ChooseGain {
            chosen: GainOption {
                good: Good::Food,
                amount: 1,
            },
        })
        .unwrap_err();
    assert!(
        err.contains("not available at resume time"),
        "the resume must refuse an unavailable space, got: {err}"
    );
    // Refused atomically: nothing applied, decision preserved.
    assert_eq!(game.public.used, used_before, "no space may be marked used");
    assert_eq!(
        game.public.workers_placed, workers_before,
        "no worker may be placed"
    );
    assert_eq!(
        game.public.players[0].supply.food, food_before,
        "the choice must not be applied"
    );
    assert!(game.has_pending(), "the decision must stay resolvable");
}

/// P1-1 (PR #352 Round 2): a paused work action may not resume onto a space
/// that is already used -- including one used by another player. With
/// `space_applied == false` the original availability filter
/// (`available_spaces_for_resume`) is re-run, which excludes used spaces, so
/// a stale or tampered save is refused atomically.
#[test]
fn resume_rejects_another_player_s_used_space() {
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Space};
    use crate::pending::{
        ChainPosition, ChainStep, Continuation, GainOption, PendingDecision, PendingKind,
        PendingResolution, PostWorkResume, WorkCompletion,
    };

    let mut game = Game::new(Config {
        players: 2,
        seed: 61,
        additional_action_space_enabled: false,
    });
    let space = Space::DayLaborer;

    // Another player used the space this round: it is no longer available.
    game.public.used.insert(space);
    assert!(!game.available_spaces_for_resume().contains(&space));

    game.pending = Some(PendingDecision {
        id: 0,
        player: 0,
        kind: PendingKind::ChooseGain {
            source_card: "PROBE".into(),
            options: vec![GainOption {
                good: Good::Food,
                amount: 1,
            }],
        },
        state_hash_before: game.state_hash(),
        context: serde_json::json!({}),
        continuation: Continuation::PostWork {
            player: 0,
            resume: PostWorkResume {
                step: ChainStep::AfterWorker,
                phase: crate::card_events::TriggerPhase::Interrupt,
                after: ChainPosition {
                    card_index: 0,
                    effect_index: 0,
                },
                space_applied: false,
                optional_tail_next: 0,
                optional_tail_eligible: None,
            },
            completion: Box::new(WorkCompletion {
                action: Action {
                    space,
                    detail: Detail::None,
                },
                previous_player: game.public.players[0].clone(),
                placement: None,
                harvest_plans: None,
                breeding_plans: None,
                site_manager_baked: false,
                a097_bake_cancelled: false,
                logged_before: String::new(),
            }),
        },
    });
    let used_before = game.public.used.clone();
    let workers_before = game.public.workers_placed.clone();
    let food_before = game.public.players[0].supply.food;

    let err = game
        .resolve_pending_and_resume(PendingResolution::ChooseGain {
            chosen: GainOption {
                good: Good::Food,
                amount: 1,
            },
        })
        .unwrap_err();
    assert!(
        err.contains("not available at resume time"),
        "the resume must refuse a used space, got: {err}"
    );
    // Refused atomically: nothing applied, decision preserved.
    assert_eq!(game.public.used, used_before, "no space may be marked used");
    assert_eq!(
        game.public.workers_placed, workers_before,
        "no worker may be placed"
    );
    assert_eq!(
        game.public.players[0].supply.food, food_before,
        "the choice must not be applied"
    );
    assert!(game.has_pending(), "the decision must stay resolvable");
}

/// ChooseTriggerOrder deserializes without `site` field (legacy save compat).
/// Missing `site` defaults to WorkerPlaced via serde(default).
#[test]
fn choose_trigger_order_legacy_without_site_deserializes() {
    use crate::card_events::TriggerPhase;
    use crate::registry::EventKind;

    // JSON without `site` field (legacy format)
    let json = r#"{
                "kind": "choose_trigger_order",
                "phase": "after",
                "triggers": [["CARD1", 0, "Effect 1"], ["CARD2", 1, "Effect 2"]]
            }"#;

    let kind: PendingKind = serde_json::from_str(json).unwrap();
    match kind {
        PendingKind::ChooseTriggerOrder {
            phase,
            site,
            triggers,
        } => {
            assert_eq!(phase, TriggerPhase::After);
            assert_eq!(
                site,
                EventKind::WorkerPlaced,
                "missing site defaults to WorkerPlaced"
            );
            assert_eq!(triggers.len(), 2);
        }
        other => panic!("expected ChooseTriggerOrder, got: {other:?}"),
    }
}

/// The m7 seeded-benchmark fix: ChooseTriggerOrder has a headless default
/// that resolves the group in offer order, so a one-shot `apply` whose
/// resumed post-work chain re-derives a simultaneous-trigger group
/// (A024 + C058 after Farmland) no longer aborts. The interactive path
/// still receives the choice; replay re-derives the same default, so the
/// recorded `pending_resolution` event stays hash-stable.
#[test]
fn choose_trigger_order_headless_default_is_offer_order() {
    let kind = PendingKind::ChooseTriggerOrder {
        phase: TriggerPhase::After,
        site: EventKind::WorkerPlaced,
        triggers: vec![
            (
                "A024".into(),
                1,
                "AfterWorkerSpaceBakeBread { spaces: [Farmland, Cultivation] }".into(),
            ),
            (
                "C058".into(),
                1,
                "AfterWorkerGainIfStockAtMost { matcher: Wood, good: Wood, max: 5 }".into(),
            ),
        ],
    };
    let resolution = kind
        .default_resolution()
        .expect("trigger order must resolve headlessly after the m7 fix");
    match resolution {
        PendingResolution::ChooseTriggerOrder { chosen_order } => {
            assert_eq!(chosen_order, vec![0, 1], "offer order must be identity");
        }
        other => panic!("expected ChooseTriggerOrder resolution, got: {other:?}"),
    }
    // The default must stay a legal answer for the same decision.
    let decision = PendingDecision::new(
        1,
        0,
        kind,
        "hash".into(),
        serde_json::json!({ "phase": "After" }),
    );
    let PendingResolution::ChooseTriggerOrder { chosen_order } = decision
        .headless_default_resolution()
        .expect("decision-level default exists")
    else {
        panic!("expected ChooseTriggerOrder resolution");
    };
    decision
        .validate_resolution(&PendingResolution::ChooseTriggerOrder { chosen_order })
        .expect("the identity order must validate against the pending");
}

/// PhaseTriggerData deserializes with legacy `event_kind` field only.
/// The custom Deserialize implementation converts `event_kind` to `site`.
#[test]
fn phase_trigger_data_legacy_event_kind_deserializes() {
    use crate::model::Space;
    use crate::registry::EventKind;

    // JSON with legacy `event_kind` but no `site` field
    let json = r#"{
                "space": "forest",
                "improvement": null,
                "baked": false,
                "previous_player": null,
                "used_spaces": [],
                "event_kind": "clay_construction"
            }"#;

    let trigger: crate::card_events::PhaseTriggerData = serde_json::from_str(json).unwrap();
    assert_eq!(trigger.site, EventKind::ClayConstruction);
    assert_eq!(trigger.event_kind, EventKind::ClayConstruction);
    assert_eq!(trigger.space, Some(Space::Forest));
}

/// PhaseTriggerData deserializes with new `site` field (takes precedence over event_kind).
#[test]
fn phase_trigger_data_new_site_field_takes_precedence() {
    use crate::registry::EventKind;

    // JSON with both `site` and `event_kind` - site should win
    let json = r#"{
                "space": null,
                "improvement": null,
                "baked": false,
                "previous_player": null,
                "used_spaces": [],
                "site": "bake",
                "event_kind": "worker_placed"
            }"#;

    let trigger: crate::card_events::PhaseTriggerData = serde_json::from_str(json).unwrap();
    assert_eq!(trigger.site, EventKind::Bake);
    assert_eq!(trigger.event_kind, EventKind::Bake); // synced to site
}

/// PhaseTriggerData: the `site` field wins by presence even when its value
/// is the WorkerPlaced default, matching the documented "site takes
/// precedence when present" behavior (review P3-2).
#[test]
fn phase_trigger_data_site_present_wins_over_event_kind() {
    use crate::registry::EventKind;

    let json = r#"{
                "space": null,
                "improvement": null,
                "baked": false,
                "previous_player": null,
                "used_spaces": [],
                "site": "worker_placed",
                "event_kind": "bake"
            }"#;

    let trigger: crate::card_events::PhaseTriggerData = serde_json::from_str(json).unwrap();
    assert_eq!(trigger.site, EventKind::WorkerPlaced);
    assert_eq!(trigger.event_kind, EventKind::WorkerPlaced); // synced to site
}

/// PhaseTriggerData: when both `site` and legacy `event_kind` are absent,
/// the site defaults to WorkerPlaced.
#[test]
fn phase_trigger_data_missing_site_fields_default_to_worker_placed() {
    use crate::registry::EventKind;

    let json = r#"{
                "space": null,
                "improvement": null,
                "baked": false,
                "previous_player": null,
                "used_spaces": []
            }"#;

    let trigger: crate::card_events::PhaseTriggerData = serde_json::from_str(json).unwrap();
    assert_eq!(trigger.site, EventKind::WorkerPlaced);
    assert_eq!(trigger.event_kind, EventKind::WorkerPlaced);
}

/// Regression (E136 PR #901 m7 seeded benchmark): a C082 owner's Day
/// Laborer with enough food pauses the post-work chain for its optional
/// building-resource exchange. The one-shot `apply` contract used by batch
/// runs, AI policies and seeded benchmarks cannot represent that pause, so
/// the whole action aborted with "action paused on a pending decision".
/// The headless default declines the exchange, while the interactive path
/// keeps the real decision; both answers must land on the same state hash.
/// The distinct test name avoids collision with the sibling B063 test.
#[test]
fn headless_day_laborer_declines_c082_general_store_exchange() {
    use crate::cards::{verified_band_c_cards, verified_basic_card_set, CardKind};
    use crate::engine::{Action, Detail};
    use crate::harvest::SimpleHarvestDetails;

    let mut set = verified_basic_card_set(2).unwrap();
    let c082 = verified_band_c_cards()
        .into_iter()
        .find(|c| c.id == "C082")
        .unwrap();
    let replace_idx = set
        .definitions
        .iter()
        .position(|c| c.kind == CardKind::MinorImprovement)
        .unwrap();
    set.definitions[replace_idx] = c082;
    let minors: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::MinorImprovement && c.id != "C082")
        .map(|c| c.id.clone())
        .collect();
    let occs: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::Occupation)
        .map(|c| c.id.clone())
        .collect();
    let mut p0_hand = vec!["C082".to_owned()];
    p0_hand.extend(minors.iter().take(6).cloned());
    p0_hand.extend(occs.iter().take(7).cloned());
    let mut p1_hand: Vec<String> = minors.iter().skip(6).take(7).cloned().collect();
    p1_hand.extend(occs.iter().skip(7).take(7).cloned());
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config::default(),
        set,
        vec![p0_hand, p1_hand],
        0,
    )
    .unwrap();
    // C082's play cost (1 wood + 1 clay) and its 2-food exchange cost.
    game.public.players[0].supply.set(Good::Wood, 1);
    game.public.players[0].supply.set(Good::Clay, 1);
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "C082".into(),
        },
    })
    .expect("playing C082 succeeds");
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();
    let pre = game.public.players[0].supply.clone();
    let action = Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    };

    let mut headless = game.clone();
    headless
        .apply(action.clone())
        .expect("headless C082 declines the optional exchange");
    assert!(!headless.has_pending());
    let stock = &headless.public.players[0].supply;
    assert_eq!(
        stock.get(Good::Food),
        pre.get(Good::Food) + 2,
        "the Day Laborer gain still applies"
    );
    assert_eq!(
        stock.get(Good::Stone),
        pre.get(Good::Stone),
        "a decline receives no stone"
    );
    assert_eq!(
        stock.get(Good::Wood) + stock.get(Good::Clay) + stock.get(Good::Reed),
        pre.get(Good::Wood) + pre.get(Good::Clay) + pre.get(Good::Reed),
        "a decline pays and receives no other building resource"
    );

    let transition = game
        .apply_with_plans(action, None, None, &SimpleHarvestDetails)
        .expect("the interactive Day Laborer pauses for the printed choice");
    assert!(matches!(transition, Transition::Paused(_)));
    assert!(game.pending.is_some());
    game.resolve_pending_and_resume(PendingResolution::Custom {
        payload: serde_json::json!({ "confirmed": false }),
    })
    .expect("declining C082 resumes the Day Laborer");
    assert_eq!(
        game.state_hash(),
        headless.state_hash(),
        "declined interactive play and the headless default agree"
    );
}

#[test]
fn work_phase_end_optional_action_roundtrip() {
    use crate::work_phase_end_triggers::FreeWorkPhaseEndAction;
    let decision = PendingDecision::new(
        42,
        1,
        PendingKind::WorkPhaseEndOptionalAction {
            source_card: "D130".into(),
            action: FreeWorkPhaseEndAction::BuildRoom,
        },
        "hash".into(),
        serde_json::json!({}),
    );
    let json = serde_json::to_string(&decision).unwrap();
    let restored: PendingDecision = serde_json::from_str(&json).unwrap();
    assert_eq!(restored, decision);
    restored
        .validate_resolution(&PendingResolution::WorkPhaseEndOptionalAction { accepted: true })
        .unwrap();
    // Wrong-kind resolution must be refused.
    assert!(restored
        .validate_resolution(&PendingResolution::BakeBread { confirmed: true })
        .is_err());
}

#[test]
fn play_one_hand_card_roundtrip_and_validation() {
    let decision = PendingDecision::new(
        42,
        1,
        PendingKind::PlayOneHandCard {
            source_card: "B097".into(),
            options: vec![
                HandPlayOption::Occupation {
                    card_id: "OCC".into(),
                    extra_food_cost: 1,
                },
                HandPlayOption::Minor {
                    card_id: "MIN".into(),
                },
            ],
            declinable: true,
        },
        "hash".into(),
        serde_json::json!({}),
    );
    let json = serde_json::to_string(&decision).unwrap();
    let restored: PendingDecision = serde_json::from_str(&json).unwrap();
    assert_eq!(restored, decision);
    restored
        .validate_resolution(&PendingResolution::PlayOneHandCard { option: Some(1) })
        .unwrap();
    restored
        .validate_resolution(&PendingResolution::PlayOneHandCard { option: None })
        .unwrap();
    // An out-of-range position and a wrong-kind resolution must be refused.
    assert!(restored
        .validate_resolution(&PendingResolution::PlayOneHandCard { option: Some(2) })
        .is_err());
    assert!(restored
        .validate_resolution(&PendingResolution::BakeBread { confirmed: true })
        .is_err());
    // Headless default declines the printed optional; a mandatory sibling
    // takes the first legal offer.
    assert_eq!(
        restored.kind.default_resolution().unwrap(),
        PendingResolution::PlayOneHandCard { option: None }
    );
    let mandatory = PendingDecision::new(
        43,
        1,
        PendingKind::PlayOneHandCard {
            source_card: "TEST".into(),
            options: vec![HandPlayOption::Minor {
                card_id: "MIN".into(),
            }],
            declinable: false,
        },
        "hash".into(),
        serde_json::json!({}),
    );
    assert_eq!(
        mandatory.kind.default_resolution().unwrap(),
        PendingResolution::PlayOneHandCard { option: Some(0) }
    );
    assert!(mandatory
        .validate_resolution(&PendingResolution::PlayOneHandCard { option: None })
        .is_err());
}

#[test]
fn optional_protocol_defaults_and_c126_opt_out() {
    use serde_json::json;
    for (card, protocol) in [
        ("Z999", "after_worker_optional"),
        ("D125", "buy_building_resource"),
        ("A168", "optional_buy_animal"),
        ("A147", "optional_buy_animal"),
        ("Z999", "optional_buy_animal"),
    ] {
        let decision = PendingDecision::new(
            1,
            0,
            PendingKind::Custom {
                source_card: card.into(),
                payload: json!({"type": protocol}),
            },
            "hash".into(),
            json!({}),
        );
        let answer = decision.kind.default_resolution().unwrap();
        assert_eq!(
            answer,
            PendingResolution::Custom {
                payload: json!({"confirmed": false})
            }
        );
        decision.validate_resolution(&answer).unwrap();
    }
    assert!(PendingKind::Custom {
        source_card: "C126".into(),
        payload: json!({"type":"after_worker_optional"})
    }
    .default_resolution()
    .is_none());
}

#[test]
fn work_phase_end_defaults_to_decline() {
    let decision = PendingDecision::new(
        1,
        0,
        PendingKind::WorkPhaseEndOptionalAction {
            source_card: "Z999".into(),
            action: crate::work_phase_end_triggers::FreeWorkPhaseEndAction::PlowField,
        },
        "hash".into(),
        serde_json::json!({}),
    );
    let answer = decision.kind.default_resolution().unwrap();
    assert_eq!(
        answer,
        PendingResolution::WorkPhaseEndOptionalAction { accepted: false }
    );
    decision.validate_resolution(&answer).unwrap();
}

#[test]
fn bundle_gain_decline_uses_context_for_any_card() {
    use serde_json::json;
    let decision = PendingDecision::new(
        1,
        0,
        PendingKind::Custom {
            source_card: "Z999".into(),
            payload: json!({}),
        },
        "hash".into(),
        json!({"type":"after_worker_optional_bundle_gain"}),
    );
    assert_eq!(
        decision.headless_default_resolution(),
        Some(PendingResolution::Custom {
            payload: json!({"confirmed":false})
        })
    );
}
#[test]
fn c153_headless_decline_is_separate_from_the_web_human_guard() {
    let decision = |player| {
        PendingDecision::new(
            1,
            player,
            PendingKind::Custom {
                source_card: "C153".into(),
                payload: serde_json::json!({
                    "type": "c153_pattern_maker_exchange",
                    "actor_seat": 2,
                    "from_house": "wood",
                    "to_house": "clay"
                }),
            },
            "hash".into(),
            serde_json::json!({}),
        )
    };
    let decline = PendingResolution::Custom {
        payload: serde_json::json!({"confirmed": false}),
    };

    // A native game has no Web human-seat marker. Its one-shot policy must
    // still converge even when seat 0 is a CPU; the Web layer explicitly
    // preserves seat 0's interactive offer before using this policy.
    for player in 0..=1 {
        let decision = decision(player);
        assert_eq!(
            decision.headless_default_resolution(),
            Some(decline.clone())
        );
        decision.validate_resolution(&decline).unwrap();
    }
    assert!(decision(0).cpu_renovation_owner_choice_default().is_none());
    assert_eq!(
        decision(1).cpu_renovation_owner_choice_default(),
        Some(decline)
    );
}

mod chained_interrupt {
    use super::*;
    use crate::cards::{CardEffect, CardKind};
    use crate::engine::{Action, Detail};
    use crate::model::{Improvement, RoundCard, Space};

    fn setup(probes: bool) -> Game {
        let mut set = crate::cards::card_set_for_game(2, true);
        for card in crate::cards::verified_band_e_cards() {
            if matches!(card.id.as_str(), "E122" | "E146")
                && !set.definitions.iter().any(|c| c.id == card.id)
            {
                set.definitions.push(card);
            }
        }
        let ids = if probes {
            ["PROBE_A", "PROBE_B"]
        } else {
            ["E122", "E146"]
        };
        if probes {
            for id in ids {
                set.definitions.push(crate::cards::CardDefinition {
                    id: id.into(),
                    kind: if id == "PROBE_A" {
                        CardKind::Occupation
                    } else {
                        CardKind::MinorImprovement
                    },
                    cost: vec![],
                    points: 0,
                    effects: vec![CardEffect::PendingProbe {
                        options: vec![(Good::Wood, 1), (Good::Clay, 1)],
                    }],
                    post_play: crate::cards::PostPlayDestination::PlayedArea,
                    use_limit: None,
                });
            }
        }
        let mut hands = vec![vec![], vec![]];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut cards: Vec<_> = set
                .definitions
                .iter()
                .filter(|c| c.kind == kind)
                .map(|c| c.id.clone())
                .collect();
            cards.sort_by_key(|id| ids.iter().position(|s| s == id).unwrap_or(2));
            for (seat, hand) in hands.iter_mut().enumerate() {
                hand.extend_from_slice(&cards[seat * 7..seat * 7 + 7]);
            }
        }
        (0..100)
            .find_map(|seed| {
                let g = Game::with_cards_and_hands_with_start_player(
                    Config {
                        players: 2,
                        seed,
                        ..Config::default()
                    },
                    set.clone(),
                    hands.clone(),
                    0,
                )
                .unwrap();
                g.public
                    .revealed
                    .contains(&RoundCard::MajorImprovement)
                    .then_some(g)
            })
            .unwrap()
    }

    fn gain(good: Good) -> PendingResolution {
        PendingResolution::ChooseGain {
            chosen: GainOption { good, amount: 1 },
        }
    }

    fn check_pause(
        game: &mut Game,
        transition: Transition,
        id: u64,
        step: ChainStep,
        after: ChainPosition,
    ) -> PendingKind {
        let Transition::Paused(p) = transition else {
            panic!("missing pause")
        };
        assert_eq!(p.id, id);
        assert_eq!(game.next_decision_id, id + 1);
        let Continuation::PostWork { resume, .. } = &p.continuation else {
            panic!("expected post-work continuation")
        };
        assert_eq!(resume.step, step);
        assert_eq!(resume.after, after);
        let phase = match &p.kind {
            PendingKind::AfterImprovementPrintedCostGain { .. } => {
                crate::card_events::TriggerPhase::After
            }
            _ => crate::card_events::TriggerPhase::Interrupt,
        };
        assert_eq!(resume.phase, phase);
        let restored = Game::load_json(&game.save_json().unwrap()).unwrap();
        assert_eq!(restored.pending.as_ref(), Some(p.as_ref()));
        assert_eq!(restored.state_hash(), game.state_hash());
        *game = restored;
        p.kind
    }

    fn finish(mut replay: Game, game: &mut Game, resolution: PendingResolution) {
        assert_eq!(
            game.resolve_pending_and_resume(resolution).unwrap(),
            Transition::Completed
        );
        assert!(!game.has_pending());
        for index in 0..game.log.events.len() {
            replay
                .apply_recorded_at(&game.log.events, index, false)
                .unwrap();
        }
        assert_eq!(replay.state_hash(), game.state_hash());
        assert_eq!(replay.integrity_hash(), game.integrity_hash());
        assert_eq!(replay.next_decision_id, game.next_decision_id);
    }

    #[test]
    fn e146_then_e122_on_fireplace() {
        let mut game = setup(false);
        let replay = game.clone();
        for card in ["E122", "E146"] {
            game.apply(Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: card.into(),
                },
            })
            .unwrap();
            game.apply(Action {
                space: Space::Fishing,
                detail: Detail::None,
            })
            .unwrap();
            if card == "E122" {
                for space in [Space::DayLaborer, Space::Forest] {
                    game.apply(Action {
                        space,
                        detail: Detail::None,
                    })
                    .unwrap();
                }
            }
        }
        // Two rounds of clay have accumulated while the occupations were played.
        for space in [Space::ClayPit, Space::Forest] {
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
        let id = game.next_decision_id;
        let first = game
            .apply_with_plans(
                Action {
                    space: Space::MajorImprovement,
                    detail: Detail::Buy {
                        improvement: Improvement::Fireplace2,
                        instant_bake: 0,
                    },
                },
                None,
                None,
                &crate::harvest::SimpleHarvestDetails,
            )
            .unwrap();
        let step = ChainStep::AfterClayConstruction;
        let PendingKind::AfterImprovementPrintedCostGain {
            source_card, gains, ..
        } = check_pause(
            &mut game,
            first,
            id,
            step,
            ChainPosition {
                card_index: 1,
                effect_index: 0,
            },
        )
        else {
            panic!("expected E146 printed cost")
        };
        assert_eq!(source_card, "E146");
        assert_eq!(gains, vec![(Good::Clay, 2)]);
        assert_eq!(game.public.players[0].supply.clay, 0);
        let second = game
            .resolve_pending_and_resume(PendingResolution::AfterImprovementPrintedCostGain {
                confirmed: true,
            })
            .unwrap();
        let kind = check_pause(
            &mut game,
            second,
            id + 1,
            step,
            ChainPosition {
                card_index: 0,
                effect_index: 0,
            },
        );
        assert!(
            matches!(kind, PendingKind::ChooseGain { source_card, .. } if source_card == "E122")
        );
        finish(replay, &mut game, gain(Good::Wood));
        assert_eq!(game.public.players[0].supply.wood, 1);
        assert_eq!(game.public.players[0].supply.clay, 2);
    }

    #[test]
    fn two_after_worker_interrupts_on_meeting_place() {
        let mut game = setup(true);
        let replay = game.clone();
        // The first probe also fires on its own Lessons placement.
        let setup_pause = game
            .apply_with_plans(
                Action {
                    space: Space::Lessons,
                    detail: Detail::PlayOccupation {
                        card_id: "PROBE_A".into(),
                    },
                },
                None,
                None,
                &crate::harvest::SimpleHarvestDetails,
            )
            .unwrap();
        assert!(matches!(setup_pause, Transition::Paused(_)));
        assert_eq!(
            game.resolve_pending_and_resume(gain(Good::Wood)).unwrap(),
            Transition::Completed
        );
        game.apply(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .unwrap();
        // The improvement joins the played area before the worker scan.
        let id = game.next_decision_id;
        let wood = game.public.players[0].supply.wood;
        let first = game
            .apply_with_plans(
                Action {
                    space: Space::MeetingPlace,
                    detail: Detail::PlayMinor {
                        card_id: "PROBE_B".into(),
                    },
                },
                None,
                None,
                &crate::harvest::SimpleHarvestDetails,
            )
            .unwrap();
        let kind = check_pause(
            &mut game,
            first,
            id,
            ChainStep::AfterWorker,
            ChainPosition {
                card_index: 0,
                effect_index: 0,
            },
        );
        assert!(
            matches!(kind, PendingKind::ChooseGain { source_card, .. } if source_card == "PROBE_A")
        );
        let second = game.resolve_pending_and_resume(gain(Good::Wood)).unwrap();
        let kind = check_pause(
            &mut game,
            second,
            id + 1,
            ChainStep::AfterWorker,
            ChainPosition {
                card_index: 1,
                effect_index: 0,
            },
        );
        assert!(
            matches!(kind, PendingKind::ChooseGain { source_card, .. } if source_card == "PROBE_B")
        );
        finish(replay, &mut game, gain(Good::Clay));
        assert_eq!(game.public.players[0].supply.wood, wood + 1);
        assert_eq!(game.public.players[0].supply.clay, 1);
    }
}

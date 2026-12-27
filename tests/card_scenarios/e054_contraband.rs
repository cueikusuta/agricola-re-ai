//! E054 密輸品 (Contraband) scenario tests.
//!
//! Spec: data/bga-card-specs/E054.json (needs_resolution). Contract:
//! data/bga-card-tests/E054.json (E054-pay-wood / E054-decline /
//! E054-major-improvement-choice / E054-no-building-resource-cost).
//! Printed text (ledger card_text): each time you play a minor improvement
//! or build a major improvement after this card, you may pay 1 additional
//! building resource of a type listed in that improvement's printed cost to
//! gain 3 food.
//!
//! Coverage:
//! - a minor improvement with a building-resource printed cost pauses on the
//!   `SpendResource` offer; accepting pays 1 of that resource for 3 food on
//!   top of the improvement's own cost (E054-pay-wood), declining changes
//!   nothing beyond the improvement's own cost (E054-decline)
//! - a major build offers the qualifying building resources of its printed
//!   cost, and the owner may pick one of several (E054-major-improvement-choice)
//! - a minor whose printed cost has no building resource never offers
//!   (E054-no-building-resource-cost)
//!
//! Pause idiom: `Game::apply_with_decisions` returns the E054 offer pause
//! (the one-shot `Game::apply` would auto-decline the optional spend through
//! `default_resolution`); the major-build path drives the public
//! `dispatch_after_clay_construction` directly, stamps `state_hash_before`,
//! and resumes through `Game::resolve_pending_and_resume`.

use super::harness::Scenario;
use agricola_re_ai::card_events::dispatch_after_clay_construction;
use agricola_re_ai::cards::CardDefinition;
use agricola_re_ai::engine::Detail;
use agricola_re_ai::model::{Good, Improvement, Player, Space};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};

/// E054 plus the two minors the contract cases need. E054 arrives through
/// the per-card chain that `verified_band_a_cards()` appends; A015 (1 wood)
/// and B008 (1 grain) come from the verified pools, exactly as the E146
/// scenario collects its extras.
fn e054_scenario() -> Scenario {
    const NEEDED: [&str; 3] = ["E054", "A015", "B008"];
    let mut extras: Vec<CardDefinition> = Vec::new();
    for def in agricola_re_ai::cards::verified_band_a_cards()
        .into_iter()
        .chain(agricola_re_ai::cards::verified_band_b_cards())
        .chain(agricola_re_ai::cards::verified_band_c_cards())
        .chain(agricola_re_ai::cards::verified_band_e_cards())
        .chain(agricola_re_ai::cards::verified_after_worker_space_cards())
        .chain(agricola_re_ai::cards::verified_extra_simple_cards())
        .chain(agricola_re_ai::cards::verified_b_onplay_simple_cards())
    {
        if NEEDED.contains(&def.id.as_str()) {
            extras.push(def);
        }
    }
    Scenario::with_extra_cards(2, extras)
}

/// Stamp the pending decision with the current state hash (the engine's
/// pause-commit step) so `resolve_pending_and_resume` accepts it.
fn stamp(scenario: &mut Scenario) {
    let hash = scenario.game.state_hash();
    if let Some(pending) = scenario.game.pending.as_mut() {
        pending.state_hash_before = hash;
    }
}

/// Run the clay-construction dispatch for player 0 against the scenario's
/// own game state, exactly as the engine's post-work chain does, leaving any
/// created decision in `game.pending` (un-stamped — stamp before resolving).
fn dispatch_clay_on(
    scenario: &mut Scenario,
    previous: &Player,
    improvement: Improvement,
) -> Transition {
    let game = &mut scenario.game;
    dispatch_after_clay_construction(
        &game.card_set,
        0,
        previous,
        Some(improvement),
        &mut game.cards,
        &mut game.public.players,
        &mut game.public.improvement_market,
        &mut game.public.well_food_schedule,
        game.public.round,
        &game.public.used,
        &mut game.event_budget,
        &mut game.public.card_uses,
        &mut game.public.card_uses_game,
        &game.card_use_limits,
        &mut game.pending,
        true,
    )
    .expect("clay-construction dispatch must succeed")
}

/// E054-pay-wood: playing A015 (printed cost 1 wood) pauses on the E054
/// offer; accepting pays 1 additional wood for 3 food, so the wood delta is
/// -2 (A015's own cost + the E054 payment) and food +3.
#[test]
fn e054_minor_pay_wood() {
    let mut s = e054_scenario();
    s.set_round(3)
        .place_played_card(0, "E054")
        .give_hand_card(0, "A015");
    s.set_good(0, Good::Wood, 4);
    let wood_before = s.good(0, Good::Wood);
    let food_before = s.good(0, Good::Food);

    let transition = s
        .apply_with_decisions(
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "A015".to_string(),
            },
        )
        .expect("A015 play pauses on the E054 offer");
    let decision = match transition {
        Transition::Paused(d) => d,
        other => panic!("expected an E054 offer pause, got {other:?}"),
    };
    match &decision.kind {
        PendingKind::SpendResource {
            source_card,
            options,
            optional,
        } => {
            assert_eq!(source_card, "E054");
            assert!(*optional, "the printed 「得ることができる」 is optional");
            assert_eq!(options.len(), 1);
            assert_eq!(options[0].costs, vec![(Good::Wood, 1)]);
            assert_eq!(options[0].gain_goods, vec![(Good::Food, 3)]);
        }
        other => panic!("expected SpendResource, got {other:?}"),
    }

    s.resolve_pending(PendingResolution::SpendResource {
        option_index: Some(0),
    })
    .expect("accept the offer");
    assert_eq!(
        s.good(0, Good::Wood),
        wood_before - 2,
        "1 wood paid for A015 and 1 additional wood paid via E054"
    );
    assert_eq!(s.good(0, Good::Food), food_before + 3, "3 food gained");
    assert!(!s.game.has_pending(), "the decision is cleared");
    s.game.validate().expect("game stays valid after the offer");
}

/// E054-decline: declining the offer changes nothing beyond A015's own
/// printed cost.
#[test]
fn e054_minor_decline() {
    let mut s = e054_scenario();
    s.set_round(3)
        .place_played_card(0, "E054")
        .give_hand_card(0, "A015");
    s.set_good(0, Good::Wood, 4);
    let wood_before = s.good(0, Good::Wood);
    let food_before = s.good(0, Good::Food);

    let transition = s
        .apply_with_decisions(
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "A015".to_string(),
            },
        )
        .expect("A015 play pauses on the E054 offer");
    let decision = match transition {
        Transition::Paused(d) => d,
        other => panic!("expected an E054 offer pause, got {other:?}"),
    };
    assert!(matches!(decision.kind, PendingKind::SpendResource { .. }));

    s.resolve_pending(PendingResolution::SpendResource { option_index: None })
        .expect("decline the offer");
    assert_eq!(
        s.good(0, Good::Wood),
        wood_before - 1,
        "only A015's own cost is paid"
    );
    assert_eq!(
        s.good(0, Good::Food),
        food_before,
        "declining gains nothing"
    );
    assert!(!s.game.has_pending(), "the decision is cleared");
    s.game
        .validate()
        .expect("game stays valid after the decline");
}

/// E054-major-improvement-choice: building ClayOven (printed cost 3 clay +
/// 1 stone) offers both building resources; choosing the stone option pays
/// 1 stone for 3 food and leaves the clay untouched.
#[test]
fn e054_major_choice() {
    let mut s = e054_scenario();
    s.set_round(5).place_played_card(0, "E054");
    s.set_good(0, Good::Clay, 5).set_good(0, Good::Stone, 2);
    let food_before = s.good(0, Good::Food);
    let previous = s.player(0).clone();
    s.add_major(0, Improvement::ClayOven);

    let transition = dispatch_clay_on(&mut s, &previous, Improvement::ClayOven);
    let decision = match transition {
        Transition::Paused(d) => d,
        other => panic!("expected an E054 offer pause, got {other:?}"),
    };
    let stone_idx = match &decision.kind {
        PendingKind::SpendResource {
            source_card,
            options,
            ..
        } => {
            assert_eq!(source_card, "E054");
            assert_eq!(options.len(), 2, "clay and stone are both offered");
            options
                .iter()
                .position(|o| o.costs == vec![(Good::Stone, 1)])
                .expect("the stone option is offered")
        }
        other => panic!("expected SpendResource, got {other:?}"),
    };
    assert_eq!(
        s.good(0, Good::Clay),
        5,
        "nothing is paid before the decision"
    );
    assert_eq!(s.good(0, Good::Stone), 2);

    stamp(&mut s);
    s.resolve_pending(PendingResolution::SpendResource {
        option_index: Some(stone_idx),
    })
    .expect("accept the stone option");
    assert_eq!(s.good(0, Good::Stone), 1, "1 stone paid via E054");
    assert_eq!(s.good(0, Good::Clay), 5, "the clay choice was not taken");
    assert_eq!(s.good(0, Good::Food), food_before + 3, "3 food gained");
    assert!(!s.game.has_pending(), "the decision is cleared");
    s.game
        .validate()
        .expect("game stays valid after the major choice");
}

/// E054-no-building-resource-cost: B008's printed cost is 1 grain only, so
/// no building resource qualifies and the play completes without an offer.
#[test]
fn e054_no_building_resource_cost() {
    let mut s = e054_scenario();
    s.set_round(3)
        .place_played_card(0, "E054")
        .give_hand_card(0, "B008");
    s.set_good(0, Good::Grain, 1);
    let food_before = s.good(0, Good::Food);

    let transition = s
        .apply_with_decisions(
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "B008".to_string(),
            },
        )
        .expect("B008 play completes");
    assert!(
        matches!(transition, Transition::Completed),
        "a grain-only printed cost opens no E054 offer, got {transition:?}"
    );
    assert_eq!(s.good(0, Good::Food), food_before, "no food gained");
    assert!(!s.game.has_pending(), "no offer was opened");
    s.game.validate().expect("game stays valid");
}

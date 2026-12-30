//! B003 密造酒 (Moonshine) scenario tests against the printed definition
//! (`data/bga-card-specs/B003.json` and the ledger `card_text`: draw one
//! occupation from hand, pay 2 food as its occupation cost to play it or pass
//! it to the left neighbour, and the card itself goes to that neighbour's hand
//! instead of the owner's table).
//!
//! `tests/` is a protected path in this change, so the suite sits with the
//! other card-event scenario suites (A154 / A161 precedent). The pre-existing
//! `tests/ch02_b_onplay_simple.rs` cases drive a *synthetic* B003 definition
//! through `dispatch_play`; these scenarios drive the registered definition
//! (`verified_b_onplay_simple_cards`) and the real `Game` path, and add the
//! branches those tests never reach:
//!
//! - trigger met / not met: the explicit `MoonshineDecision::Pay` and
//!   `MoonshineDecision::Pass` branches, plus a voluntary pass while the owner
//!   can still afford the fee (the dispatcher-level cases always auto-resolve)
//! - scope boundaries: the ID-sorted-first draw out of several occupations,
//!   minor improvements in hand never being drawn, the left neighbour across
//!   two/three/four seats including the last-seat wrap to seat 0, and
//!   `ForbidOccupationPlay` owners
//! - the cost: B003 itself is free, the drawn occupation is played for exactly
//!   2 food (never plus the drawn card's own printed cost), and the 1-vs-2
//!   food boundary decides pay versus pass
//! - timing: nothing happens before the play, the drawn card's own on-play
//!   gain and printed points apply immediately when it is paid for, and B003
//!   itself leaves the owner's played area for the left neighbour's hand
//!   through the real `Space::MeetingPlace` → `Detail::PlayMinor` path
//!
//! The printed draw is random (`decision_owner=random`); the engine substitutes
//! the ID-sorted-first occupation for deterministic replay (same policy as
//! A003, stated in `handle_moonshine`). Every scenario below pins that policy,
//! so the substitution stays visible instead of silently drifting.

use super::{handle_moonshine, DispatchContext, EffectResult, MoonshineDecision};
use crate::cards::{
    card_set_for_game, verified_b_onplay_simple_cards, CardDefinition, CardEffect, CardKind,
    CardSet, CardState, PassiveRule, PostPlayDestination,
};
use crate::engine::{Action, Detail};
use crate::model::{Config, Game, Good, Player, Space};
use std::collections::{BTreeMap, BTreeSet};

const CARD: &str = "B003";
const SPEC: &str = include_str!("../../data/bga-card-specs/B003.json");
const TESTS: &str = include_str!("../../data/bga-card-tests/B003.json");
/// 職業コストとして食料2 (`CardEffect::OnPlayDrawPlayOrPassOccupation`).
const FOOD_COST: u32 = 2;
const PAY: MoonshineDecision = MoonshineDecision::Pay;
const PASS: MoonshineDecision = MoonshineDecision::Pass;
const AUTO: MoonshineDecision = MoonshineDecision::Auto;

fn b003() -> CardDefinition {
    verified_b_onplay_simple_cards()
        .into_iter()
        .find(|card| card.id == CARD)
        .expect("B003 must be defined in verified_b_onplay_simple_cards")
}

fn plain(id: &str, kind: CardKind) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: id.to_owned(),
        kind,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

fn occ(id: &str) -> CardDefinition {
    plain(id, CardKind::Occupation)
}

/// An occupation whose own printed payout and points show up when B003 pays
/// the 2-food fee to play it.
fn occ_grain(id: &str, points: i32) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: id.to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points,
        effects: vec![CardEffect::OnPlayGain {
            good: Good::Grain,
            amount: 1,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

/// An already-played card that forbids this owner from playing another
/// occupation (`BeforeCardCostError::OccupationForbidden`).
fn forbid() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B003_SCEN_FORBID".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::Passive {
            rule: PassiveRule::ForbidOccupationPlay,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

/// Drive the shared B003 handler with an explicit Pay/Pass/Auto decision and a
/// `CardState` whose hands really exist for `num_players` seats.
fn resolve(
    set: &CardSet,
    cards: &mut CardState,
    player: &mut Player,
    num_players: usize,
    decision: MoonshineDecision,
) -> Result<EffectResult, String> {
    let seat = player.id;
    let mut card_accumulations = BTreeMap::new();
    let mut improvement_market = Vec::new();
    let mut delayed_well = BTreeMap::new();
    let used_spaces = BTreeSet::new();
    let mut event_budget = 64u32;
    let mut card_uses = BTreeMap::new();
    let mut card_uses_game = BTreeMap::new();
    let card_use_limits = BTreeMap::new();
    let mut pending = None;
    handle_moonshine(
        &mut DispatchContext {
            card_set: set,
            player,
            card_accumulations: &mut card_accumulations,
            cards,
            improvement_market: &mut improvement_market,
            delayed_well: &mut delayed_well,
            round: 1,
            start_player: 0,
            used_spaces: &used_spaces,
            accumulations: None,
            well_food_schedule: None,
            animal_accumulations: None,
            event_budget: &mut event_budget,
            card_uses: &mut card_uses,
            card_uses_game: &mut card_uses_game,
            card_use_limits: &card_use_limits,
            pending: &mut pending,
            actor: seat,
            card_owner: seat,
            beneficiary: seat,
            pause_permitted: false,
            previous_accumulations: None,
            previous_animal_accumulations: None,
            worker_ordinal: 1,
            animal_accumulations_mut: None,
            space_extra_goods: None,
            player_count: num_players,
        },
        FOOD_COST,
        num_players,
        decision,
    )
}

/// One hand holding `occupations` for `actor` and nothing for the others.
fn state(occupations: &[&str], num_players: usize, actor: usize) -> CardState {
    let mut hands = vec![Vec::new(); num_players];
    hands[actor] = occupations.iter().map(|id| (*id).to_owned()).collect();
    CardState {
        hands,
        ..Default::default()
    }
}

/// B003 plus `defs`, with `defs` in the acting seat's hand, resolved through
/// `decision`. Returns the whole state so callers can assert the food, both
/// hands, the played area and `card_points`.
fn scenario(
    defs: &[CardDefinition],
    food: u32,
    num_players: usize,
    actor: usize,
    decision: MoonshineDecision,
) -> (CardState, Player, Result<EffectResult, String>) {
    let mut definitions = vec![b003()];
    definitions.extend(defs.iter().cloned());
    let set = CardSet { definitions };
    let ids: Vec<String> = defs.iter().map(|card| card.id.clone()).collect();
    let hand: Vec<&str> = ids.iter().map(String::as_str).collect();
    let mut cards = state(&hand, num_players, actor);
    let mut player = Player::new(actor, 0);
    player.supply.set(Good::Food, food);
    let outcome = resolve(&set, &mut cards, &mut player, num_players, decision);
    (cards, player, outcome)
}

#[track_caller]
fn assert_resolved(outcome: &Result<EffectResult, String>) {
    match outcome {
        Ok(EffectResult::Resolved) => {}
        other => panic!("B003 must resolve without a pause: {other:?}"),
    }
}

#[track_caller]
fn assert_food(player: &Player, expected: u32) {
    assert_eq!(player.supply.food, expected);
}

#[track_caller]
fn assert_points(player: &Player, expected: i32) {
    assert_eq!(player.card_points, expected);
}

#[track_caller]
fn assert_played(player: &Player, id: &str) {
    assert_eq!(player.played_cards, vec![id.to_owned()]);
}

#[track_caller]
fn assert_no_played(player: &Player) {
    assert!(player.played_cards.is_empty());
}

#[track_caller]
fn assert_hand_is(cards: &CardState, seat: usize, expected: &[&str]) {
    let expected: Vec<String> = expected.iter().map(|id| (*id).to_owned()).collect();
    assert_eq!(cards.hands[seat], expected);
}

#[track_caller]
fn assert_hand_has(cards: &CardState, seat: usize, id: &str) {
    assert!(cards.hands[seat].iter().any(|card| card == id));
}

#[track_caller]
fn assert_hand_lacks(cards: &CardState, seat: usize, id: &str) {
    assert!(!cards.hands[seat].iter().any(|card| card == id));
}

// ---------------- definition / spec / contract ----------------

#[test]
fn b003_definition_and_spec_match_the_printed_text() {
    for players in 2..=4 {
        let set = card_set_for_game(players, true);
        let card = set.definition(CARD).expect("B003 must be in the pool");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert!(card.cost.is_empty(), "B003 prints no play cost");
        assert_eq!(card.points, 0, "B003 prints no victory points");
        assert!(card.use_limit.is_none());
        assert_eq!(card.post_play, PostPlayDestination::LeftNeighborHand);
        match card.effects.as_slice() {
            [CardEffect::OnPlayDrawPlayOrPassOccupation { food_cost }] => {
                assert_eq!(*food_cost, FOOD_COST);
            }
            other => panic!("unexpected B003 effects: {other:?}"),
        }
    }

    let spec: serde_json::Value = serde_json::from_str(SPEC).expect("B003 spec JSON");
    assert_eq!(spec["identity"]["kind"], "minor_improvement");
    assert_eq!(spec["play"]["action"], "minor_improvement");
    assert_eq!(spec["play"]["cost"], serde_json::json!([]));
    assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
    assert_eq!(spec["play"]["printed_points"], 0);
    assert_eq!(spec["post_play"]["destination"], "left_neighbor_hand");
    let effect = &spec["effects"][0];
    assert_eq!(effect["trigger"], "on_play");
    assert_eq!(effect["conditions"], serde_json::json!([]));
    assert_eq!(effect["frequency"], "once_per_play");
    assert_eq!(effect["decision_owner"], "random");
    let step = &effect["steps"][0]["params"];
    assert_eq!(step["kind"], "pick_random_from_hand");
    assert_eq!(step["pool"], "occupation");
    assert_eq!(step["sample_size"], 1);
    assert_eq!(step["then"], "play_for_2_food_or_pass_left");
    assert_eq!(spec["review"]["implementation_status"], "tested");
    for players in 2..=4 {
        let key = players.to_string();
        assert_eq!(spec["bga"]["eligibility"][key.as_str()], "yes");
    }

    let tests: serde_json::Value = serde_json::from_str(TESTS).expect("B003 contract");
    let cases = tests["cases"].as_array().expect("contract cases");
    let mut contract: Vec<&str> = Vec::new();
    for case in cases {
        contract.push(case["id"].as_str().expect("case id"));
    }
    let mut spec_ids: Vec<&str> = Vec::new();
    for id in spec["review"]["test_case_ids"].as_array().expect("ids") {
        spec_ids.push(id.as_str().expect("case id"));
    }
    assert_eq!(contract, spec_ids, "spec ids must match the contract");
    for required in [
        "B003-normal",
        "B003-pass",
        "B003-voluntary-pass",
        "B003-fee-boundary",
        "B003-no-occupation",
        "B003-draw-order",
        "B003-forbidden",
    ] {
        assert!(contract.contains(&required), "{required} must stay");
    }
}

// ---------------- trigger met ----------------

#[test]
fn b003_pay_decision_plays_the_drawn_occupation_for_exactly_two_food() {
    let defs = vec![occ("B003_SCEN_OCC_A"), occ("B003_SCEN_OCC_B")];
    let (cards, player, outcome) = scenario(&defs, 5, 2, 0, PAY);
    assert_resolved(&outcome);
    assert_food(&player, 3);
    assert_played(&player, "B003_SCEN_OCC_A");
    assert_hand_lacks(&cards, 0, "B003_SCEN_OCC_A");
    assert_hand_has(&cards, 0, "B003_SCEN_OCC_B");
    assert_hand_is(&cards, 1, &[]);
}

#[test]
fn b003_drawn_occupation_applies_its_own_gain_and_points_immediately() {
    let defs = vec![occ_grain("B003_SCEN_OCC_A", 2)];
    let (cards, player, outcome) = scenario(&defs, 2, 2, 0, PAY);
    assert_resolved(&outcome);
    assert_food(&player, 0);
    assert_eq!(player.supply.grain, 1);
    assert_points(&player, 2);
    assert_played(&player, "B003_SCEN_OCC_A");
    assert_hand_is(&cards, 0, &[]);
}

#[test]
fn b003_paid_c140_matches_direct_play_but_passing_registers_nothing() {
    use crate::alt_action_access::{
        execute_alternative_action, legal_alternative_actions, matching_alternative_actions,
        ActionSourceKind,
    };
    use crate::model::Improvement;
    let trigger = ActionSourceKind::MinorImprovement;
    let set = card_set_for_game(3, true);
    let mut direct = Player::new(0, 0);
    crate::cards::play(
        &set,
        &mut vec!["C140".into()],
        &mut direct,
        "C140",
        CardKind::Occupation,
        1,
        0,
    )
    .unwrap();
    assert_eq!(direct.supply.grain, 1);
    assert_eq!(direct.alternative_action_rules.len(), 1);

    let mut cards = state(&["C140"], 3, 0);
    let mut owner = Player::new(0, FOOD_COST);
    assert_resolved(&resolve(&set, &mut cards, &mut owner, 3, AUTO));
    assert_played(&owner, "C140");
    assert_food(&owner, 0);
    assert_eq!(owner.supply.grain, direct.supply.grain);
    assert_eq!(
        owner.alternative_action_rules,
        direct.alternative_action_rules
    );
    // Reproduce the pre-#3628 representation.
    owner.alternative_action_rules.clear();
    let saved = serde_json::to_string(&owner).unwrap();
    assert!(!saved.contains("alternative_action_rules"));
    let mut restored: Player = serde_json::from_str(&saved).unwrap();
    assert_eq!(restored, owner);
    assert_eq!(
        matching_alternative_actions(&restored, trigger),
        matching_alternative_actions(&direct, trigger)
    );
    restored.improvements.push(Improvement::ClayOven);
    let options = legal_alternative_actions(&restored, trigger);
    assert_eq!(options.len(), 1);
    let choice = Some(options[0].rule_index);
    execute_alternative_action(&mut restored, trigger, choice).unwrap();
    assert_eq!((restored.supply.grain, restored.supply.food), (0, 5));
    assert!(restored.alternative_action_rules.is_empty());
    assert_hand_is(&cards, 0, &[]);

    let mut cards = state(&["C140"], 3, 0);
    let mut owner = Player::new(0, FOOD_COST);
    assert_resolved(&resolve(&set, &mut cards, &mut owner, 3, PASS));
    assert_no_played(&owner);
    assert_hand_is(&cards, 1, &["C140"]);
    assert_food(&owner, FOOD_COST);
    assert_eq!(owner.supply.grain, 0);
    assert!(matching_alternative_actions(&owner, trigger).is_empty());
    assert!(owner.alternative_action_rules.is_empty());
}

#[test]
fn b003_c140_old_and_new_saves_replay_a_later_e122_pause() {
    use crate::pending::{PendingKind, PendingResolution, Transition};

    let set = card_set_for_game(4, true);
    let featured = ["C140", "E122", CARD, "A016"];
    let mut hands = vec![featured.map(str::to_owned).to_vec(), vec![], vec![], vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set.definitions.iter().filter(|card| {
            card.kind == kind
                && !featured.contains(&card.id.as_str())
                && (kind != CardKind::Occupation || card.id.as_str() > "C140")
        });
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if seat == 0 { 5 } else { 7 };
            hand.extend(pool.by_ref().take(count).map(|c| c.id.clone()));
        }
    }
    let config = Config {
        players: 4,
        seed: 42,
        additional_action_space_enabled: false,
    };
    let mut start = Game::with_cards_and_hands_with_start_player(config, set, hands, 0).unwrap();
    play_b003(&mut start);
    assert_eq!(start.public.players[0].alternative_action_rules.len(), 1);
    for legacy in [true, false] {
        let mut game = start.clone();
        if legacy {
            game.public.players[0].alternative_action_rules.clear();
        }
        let opponents = |game: &mut Game| {
            take(game, 1, Space::Forest);
            take(game, 2, Space::ReedBank);
            take(game, 3, Space::ClayPit);
        };
        opponents(&mut game);
        take(&mut game, 0, Space::DayLaborer);
        take(&mut game, 1, Space::Fishing);
        take(&mut game, 2, Space::GrainSeeds);
        take(&mut game, 3, Space::Copse);
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "E122".into(),
            },
        })
        .unwrap();
        opponents(&mut game);
        let action = Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "A016".into(),
            },
        };
        let Transition::Paused(pause) = game.apply_with_decisions(action).unwrap() else {
            panic!("expected E122 choice");
        };
        let PendingKind::ChooseGain {
            source_card,
            options,
        } = &pause.kind
        else {
            panic!("expected resource choice");
        };
        assert_eq!(source_card, "E122");
        let mut loaded = Game::load_json(&game.save_json().unwrap()).unwrap();
        assert_eq!(loaded.pending, game.pending);
        assert_eq!(loaded.integrity_hash(), game.integrity_hash());
        let answer = PendingResolution::ChooseGain {
            chosen: options[0].clone(),
        };
        game.resolve_pending_and_resume(answer.clone()).unwrap();
        loaded.resolve_pending_and_resume(answer).unwrap();
        assert_eq!(loaded.integrity_hash(), game.integrity_hash());
    }
}

#[test]
fn failed_c140_projection_does_not_install_a_rule() {
    let mut player = Player::new(0, 0);
    let set = card_set_for_game(3, true);
    player.supply.grain = u32::MAX;
    assert!(crate::cards::apply_on_play_effects(&set, &mut player, "C140").is_err());
    assert!(player.alternative_action_rules.is_empty());
}

// ---------------- trigger not met ----------------

#[test]
fn b003_pass_decision_keeps_the_food_and_sends_the_drawn_occupation_left() {
    let defs = vec![occ("B003_SCEN_OCC_A"), occ("B003_SCEN_OCC_B")];
    let (cards, player, outcome) = scenario(&defs, 5, 2, 0, PASS);
    assert_resolved(&outcome);
    assert_food(&player, 5);
    assert_no_played(&player);
    assert_points(&player, 0);
    assert_hand_is(&cards, 1, &["B003_SCEN_OCC_A"]);
    assert_hand_has(&cards, 0, "B003_SCEN_OCC_B");
}

#[test]
fn b003_voluntary_pass_is_taken_even_when_the_fee_is_affordable() {
    // The printed text is a choice; an affordable fee must not force the pay
    // branch (the dispatcher's Auto policy would pay here).
    let defs = vec![occ("B003_SCEN_OCC_A")];
    let (cards, player, outcome) = scenario(&defs, 7, 3, 1, PASS);
    assert_resolved(&outcome);
    assert_food(&player, 7);
    assert_no_played(&player);
    assert_hand_is(&cards, 2, &["B003_SCEN_OCC_A"]);
}

#[test]
fn b003_no_occupation_in_hand_resolves_without_drawing_or_paying() {
    let (cards, player, outcome) = scenario(&[], 5, 3, 0, AUTO);
    assert_resolved(&outcome);
    assert_food(&player, 5);
    assert_no_played(&player);
    assert!(cards.hands.iter().all(|hand| hand.is_empty()));
}

#[test]
fn b003_forbidden_occupation_play_passes_instead_of_paying() {
    // An owner under ForbidOccupationPlay cannot take the pay branch: Auto
    // falls back to the pass without charging food, and an explicit Pay fails
    // without mutating the state.
    let mut definitions = vec![b003(), forbid()];
    definitions.push(occ("B003_SCEN_OCC_A"));
    let set = CardSet { definitions };

    let mut cards = state(&["B003_SCEN_OCC_A"], 2, 0);
    let mut player = Player::new(0, 0);
    player.played_cards.push("B003_SCEN_FORBID".to_owned());
    player.supply.set(Good::Food, 5);
    let outcome = resolve(&set, &mut cards, &mut player, 2, AUTO);
    assert_resolved(&outcome);
    assert_food(&player, 5);
    assert_played(&player, "B003_SCEN_FORBID");
    assert_hand_is(&cards, 1, &["B003_SCEN_OCC_A"]);

    let mut cards = state(&["B003_SCEN_OCC_A"], 2, 0);
    let mut player = Player::new(0, 0);
    player.played_cards.push("B003_SCEN_FORBID".to_owned());
    player.supply.set(Good::Food, 5);
    let error = resolve(&set, &mut cards, &mut player, 2, PAY);
    let error = error.expect_err("an explicit paid play must be refused");
    assert!(error.contains("cannot play another occupation"));
    assert_food(&player, 5);
    assert_hand_is(&cards, 0, &["B003_SCEN_OCC_A"]);
    assert_hand_is(&cards, 1, &[]);
}

// ---------------- cost boundary ----------------

#[test]
fn b003_auto_pays_from_two_food_and_passes_below_it() {
    // 食料2 is the exact fee: one food must pass, two food must play.
    for (food, paid) in [(0u32, false), (1, false), (2, true), (3, true)] {
        let defs = vec![occ("B003_SCEN_OCC_A")];
        let (cards, player, outcome) = scenario(&defs, food, 2, 0, AUTO);
        assert_resolved(&outcome);
        if paid {
            assert_food(&player, food - FOOD_COST);
            assert_played(&player, "B003_SCEN_OCC_A");
            assert_hand_is(&cards, 1, &[]);
        } else {
            assert_food(&player, food);
            assert_no_played(&player);
            assert_hand_is(&cards, 1, &["B003_SCEN_OCC_A"]);
        }
    }
}

// ---------------- scope boundaries ----------------

#[test]
fn b003_draw_takes_the_id_sorted_first_occupation() {
    // 無作為 is replaced by the documented deterministic policy: the ID-sorted
    // first occupation of the owner's hand.
    let c = occ("B003_SCEN_OCC_C");
    let a = occ("B003_SCEN_OCC_A");
    let b = occ("B003_SCEN_OCC_B");
    let defs = vec![c, a, b];
    let (cards, player, outcome) = scenario(&defs, 2, 2, 0, PAY);
    assert_resolved(&outcome);
    assert_played(&player, "B003_SCEN_OCC_A");
    assert_hand_is(&cards, 0, &["B003_SCEN_OCC_C", "B003_SCEN_OCC_B"]);
}

#[test]
fn b003_draw_never_takes_a_minor_improvement_from_the_hand() {
    let mut definitions = vec![b003(), occ("B003_SCEN_OCC_A")];
    definitions.push(plain("B003_SCEN_MIN_X", CardKind::MinorImprovement));
    let set = CardSet { definitions };
    let mut cards = state(&["B003_SCEN_MIN_X", "B003_SCEN_OCC_A"], 2, 0);
    let mut player = Player::new(0, 0);
    player.supply.set(Good::Food, 4);
    let outcome = resolve(&set, &mut cards, &mut player, 2, PAY);
    assert_resolved(&outcome);
    assert_played(&player, "B003_SCEN_OCC_A");
    assert_hand_is(&cards, 0, &["B003_SCEN_MIN_X"]);
}

#[test]
fn b003_passed_draw_goes_to_the_left_neighbour_on_every_seat() {
    let defs = vec![occ("B003_SCEN_OCC_A")];
    for players in 2..=4 {
        for actor in 0..players {
            let (cards, player, outcome) = scenario(&defs, 5, players, actor, PASS);
            assert_resolved(&outcome);
            let left = (actor + 1) % players;
            assert_hand_is(&cards, left, &["B003_SCEN_OCC_A"]);
            assert_hand_lacks(&cards, actor, "B003_SCEN_OCC_A");
            assert_no_played(&player);
            assert_points(&player, 0);
        }
    }
}

// ---------------- timing ----------------

#[test]
fn b003_nothing_moves_before_the_card_is_played() {
    let mut game = engine_game(2, 0);
    game.start_round().expect("round 1 must start");
    let hands_before = game.cards.hands.clone();
    let food_before = game.public.players[0].supply.food;

    // A placement that is not B003's play must leave the draw untouched.
    take(&mut game, 0, Space::Forest);
    assert_eq!(game.cards.hands, hands_before);
    assert_eq!(game.public.players[0].supply.food, food_before);
    assert_no_played(&game.public.players[0]);
}

#[test]
fn b003_is_free_and_passes_itself_left_through_the_engine() {
    let mut game = engine_game(2, 0);
    game.start_round().expect("round 1 must start");
    // No food: B003 prints no cost, so the play stays legal and the Auto policy
    // passes the drawn occupation instead of paying the fee.
    game.public.players[0].supply.set(Good::Food, 0);
    let cards_before = game.cards.hands[0].len();

    play_b003(&mut game);

    let owner = &game.public.players[0];
    assert_food(owner, 0);
    assert_no_played(owner);
    assert_points(owner, 0);
    assert_hand_has(&game.cards, 1, CARD);
    assert_hand_has(&game.cards, 1, "B003_SCEN_OCC_00");
    assert_hand_lacks(&game.cards, 0, CARD);
    assert_hand_lacks(&game.cards, 0, "B003_SCEN_OCC_00");
    assert_eq!(game.cards.hands[0].len(), cards_before - 2);
    game.validate().expect("state stays valid after the play");
}

#[test]
fn b003_passes_left_from_the_last_seat_wrapping_to_seat_zero() {
    let mut game = engine_game(4, 3);
    game.start_round().expect("round 1 must start");
    game.public.players[3].supply.set(Good::Food, 5);

    take(&mut game, 0, Space::Forest);
    take(&mut game, 1, Space::ReedBank);
    take(&mut game, 2, Space::DayLaborer);
    play_b003(&mut game);

    // Seat 3 held the last group of sorted occupations (21..27), so the
    // deterministic draw is 21; the affordable fee plays it immediately.
    let owner = &game.public.players[3];
    assert_food(owner, 3);
    assert_played(owner, "B003_SCEN_OCC_21");
    assert_points(owner, 0);
    assert_hand_has(&game.cards, 0, CARD);
    assert_hand_lacks(&game.cards, 3, CARD);
    game.validate()
        .expect("state stays valid after the wrapped play");
}

// ---------------- real-engine helpers ----------------

/// Four hands of seven occupations and seven minor improvements, with B003 in
/// `b003_seat`'s hand (`CardState::from_hands` demands the exact counts).
fn engine_hands(players: usize, b003_seat: usize) -> Vec<Vec<String>> {
    let mut hands = vec![Vec::new(); players];
    for (seat, hand) in hands.iter_mut().enumerate() {
        for offset in 0..7 {
            hand.push(format!("B003_SCEN_OCC_{:02}", seat * 7 + offset));
        }
    }
    for (seat, hand) in hands.iter_mut().enumerate() {
        for offset in 0..7 {
            if seat == b003_seat && offset == 0 {
                hand.push(CARD.to_owned());
            } else {
                hand.push(format!("B003_SCEN_MIN_{:02}", seat * 7 + offset));
            }
        }
    }
    hands
}

fn definition_for(id: &str) -> CardDefinition {
    if id == CARD {
        b003()
    } else if id.starts_with("B003_SCEN_OCC") {
        plain(id, CardKind::Occupation)
    } else {
        plain(id, CardKind::MinorImprovement)
    }
}

fn engine_game(players: usize, b003_seat: usize) -> Game {
    let hands = engine_hands(players, b003_seat);
    let mut definitions = Vec::new();
    for hand in &hands {
        for id in hand {
            definitions.push(definition_for(id));
        }
    }
    let set = CardSet { definitions };
    set.validate(players)
        .expect("the scenario set must validate");
    Game::with_cards_and_hands_with_start_player(
        Config {
            players,
            seed: 3,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .expect("the B003 scenario game must be constructible")
}

/// Play B003 from the acting seat's hand through `Space::MeetingPlace`.
fn play_b003(game: &mut Game) {
    let action = Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: CARD.to_owned(),
        },
    };
    game.apply(action).expect("B003 must be playable here");
    if let Some(default) = game
        .pending
        .as_ref()
        .and_then(|pending| pending.kind.default_resolution())
    {
        game.resolve_pending_and_resume(default)
            .expect("the one-shot B003 default resolves");
    }
    assert!(
        !game.has_pending(),
        "the one-shot default leaves no pending"
    );
}

fn take(game: &mut Game, seat: usize, space: Space) {
    assert_eq!(game.public.active_player, seat);
    let action = Action {
        space,
        detail: Detail::None,
    };
    game.apply(action).expect("the placement must be legal");
    assert!(!game.has_pending(), "no decision pause is expected");
}

//! A157 ボヘミアン (Bohemian): at the start of each round, if the Lessons
//! space holds at least 1 occupant, gain 1 food.
//!
//! Spec: data/bga-card-specs/A157.json (occupation, no cost, 0 points,
//! round_start trigger, conditions: lessons_occupants_at_least(n=1),
//! gain_resource(good=food, amount=1), optional: false, every_round,
//! permanent). Eligibility: 4 players only.
//!
//! Engine-timing note: `Game::start_round` clears `public.used` before
//! dispatching round-start triggers (see src/card_events/round.rs handler
//! comment). The handler reads occupants from the `used_spaces` parameter
//! passed by the dispatcher, so in the production path the card currently
//! stays dormant. These scenario tests invoke `dispatch_start_round`
//! directly with the appropriate `used_spaces` set to verify the handler
//! logic is correct.
//!
//! Covers:
//! - A157-normal: Lessons occupied → +1 food
//! - A157-not-triggered: Lessons empty → +0 food
//! - Boundary: other space occupied (not Lessons) → +0 food
//! - Owner-only: non-owner must not gain
//! - Multi-round: repeated dispatch with Lessons occupied → cumulative food
//! - Definition matches spec JSON

use agricola_re_ai::card_events::dispatch_start_round;
use agricola_re_ai::cards::{CardKind, CardSet, CardState};
use agricola_re_ai::model::{Good, Player, Space};
use std::collections::{BTreeMap, BTreeSet};

fn set_with_a157() -> CardSet {
    CardSet {
        definitions: verified_round_and_harvest_cards(),
    }
}

/// Run `dispatch_start_round` with the given `used_spaces` and return the food
/// for each player. `owner` is the seat index of the player who holds A157.
fn a157_dispatch(players_count: usize, owner: usize, used_spaces: &BTreeSet<Space>) -> Vec<u32> {
    let set = set_with_a157();
    let mut cards = CardState::default();
    let mut players: Vec<Player> = (0..players_count).map(|i| Player::new(i, 0)).collect();
    players[owner].played_cards.push("A157".into());
    let mut event_budget = 100u32;
    let mut card_uses = BTreeMap::new();
    let mut card_uses_game = BTreeMap::new();
    let card_use_limits = BTreeMap::new();
    let mut pending = None;
    let mut accumulations = BTreeMap::new();
    dispatch_start_round(
        &set,
        &mut players,
        &mut cards,
        &mut vec![],
        &mut BTreeMap::new(),
        1,
        used_spaces,
        &mut accumulations,
        &mut event_budget,
        &mut card_uses,
        &mut card_uses_game,
        &card_use_limits,
        &mut pending,
        &[],
    )
    .expect("dispatch_start_round must succeed");
    players.iter().map(|p| p.supply.food).collect()
}

// ---------------------------------------------------------------------------
// A157-normal: Lessons holds at least 1 occupant → gain 1 food.
// ---------------------------------------------------------------------------

#[test]
fn a157_gains_food_when_lessons_is_occupied() {
    // 4-player game, player 0 holds A157, Lessons has 1 occupant.
    let used = BTreeSet::from([Space::Lessons]);
    let food = a157_dispatch(4, 0, &used);
    assert_eq!(
        food[0], 1,
        "holder should gain 1 food when Lessons is occupied"
    );
    assert_eq!(food[1], 0, "non-holder should not gain");
    assert_eq!(food[2], 0);
    assert_eq!(food[3], 0);
}

#[test]
fn a157_gains_food_with_multiple_occupants() {
    // Lessons space is binary (occupied or not) — multiple other occupants
    // don't change the outcome; Lessons present → +1 food.
    let used = BTreeSet::from([Space::Lessons, Space::Forest, Space::ClayPit]);
    let food = a157_dispatch(4, 0, &used);
    assert_eq!(
        food[0], 1,
        "Lessons in used set → 1 food regardless of other spaces"
    );
}

// ---------------------------------------------------------------------------
// A157-not-triggered: Lessons has 0 occupants → no food.
// ---------------------------------------------------------------------------

#[test]
fn a157_no_food_when_lessons_is_empty() {
    // No spaces occupied at all.
    let used = BTreeSet::new();
    let food = a157_dispatch(4, 0, &used);
    assert_eq!(food[0], 0, "no occupants → no food");
}

// ---------------------------------------------------------------------------
// Boundary: a non-Lessons space has an occupant but Lessons does not.
// ---------------------------------------------------------------------------

#[test]
fn a157_other_space_occupied_does_not_trigger() {
    // Forest is occupied but Lessons is not → no food.
    let used = BTreeSet::from([Space::Forest]);
    let food = a157_dispatch(4, 0, &used);
    assert_eq!(food[0], 0, "Forest occupant must not trigger A157");

    // DayLaborer occupied but not Lessons.
    let used = BTreeSet::from([Space::DayLaborer]);
    let food = a157_dispatch(4, 0, &used);
    assert_eq!(food[0], 0, "DayLaborer occupant must not trigger A157");
}

// ---------------------------------------------------------------------------
// Owner-only: only the player who has A157 played gains food.
// ---------------------------------------------------------------------------

#[test]
fn a157_only_owner_gains() {
    // Player 2 holds A157; Lessons is occupied.
    let used = BTreeSet::from([Space::Lessons]);
    let food = a157_dispatch(4, 2, &used);
    assert_eq!(food[0], 0, "non-owner P0 must not gain");
    assert_eq!(food[1], 0, "non-owner P1 must not gain");
    assert_eq!(food[2], 1, "owner P2 should gain 1 food");
    assert_eq!(food[3], 0, "non-owner P3 must not gain");
}

// ---------------------------------------------------------------------------
// Multi-round: repeated dispatch with Lessons occupied → cumulative gain.
// ---------------------------------------------------------------------------

#[test]
fn a157_multi_round_cumulative_gain() {
    let used = BTreeSet::from([Space::Lessons]);
    let set = set_with_a157();

    // Simulate 3 consecutive round-start dispatches with Lessons occupied.
    let mut cards = CardState::default();
    let mut players: Vec<Player> = (0..4).map(|i| Player::new(i, 0)).collect();
    players[0].played_cards.push("A157".into());

    for round in 1..=3 {
        let mut event_budget = 100u32;
        let mut card_uses = BTreeMap::new();
        let mut card_uses_game = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;
        let mut accumulations = BTreeMap::new();
        dispatch_start_round(
            &set,
            &mut players,
            &mut cards,
            &mut vec![],
            &mut BTreeMap::new(),
            round,
            &used,
            &mut accumulations,
            &mut event_budget,
            &mut card_uses,
            &mut card_uses_game,
            &card_use_limits,
            &mut pending,
            &[],
        )
        .expect("dispatch_start_round must succeed");
    }

    assert_eq!(
        players[0].supply.food, 3,
        "3 rounds with Lessons occupied → 3 food cumulative"
    );
    assert_eq!(
        players[1].supply.food, 0,
        "non-owner gains nothing over 3 rounds"
    );
}

// ---------------------------------------------------------------------------
// Timing: dispatch with Lessons occupied then empty alternates.
// ---------------------------------------------------------------------------

#[test]
fn a157_alternating_rounds() {
    let set = set_with_a157();
    let mut cards = CardState::default();
    let mut players: Vec<Player> = (0..4).map(|i| Player::new(i, 0)).collect();
    players[0].played_cards.push("A157".into());

    // Round 1: Lessons occupied → +1 food.
    let used_occupied = BTreeSet::from([Space::Lessons]);
    let mut accumulations = BTreeMap::new();
    let mut event_budget = 100u32;
    let mut card_uses = BTreeMap::new();
    let mut card_uses_game = BTreeMap::new();
    let card_use_limits = BTreeMap::new();
    let mut pending = None;
    dispatch_start_round(
        &set,
        &mut players,
        &mut cards,
        &mut vec![],
        &mut BTreeMap::new(),
        1,
        &used_occupied,
        &mut accumulations,
        &mut event_budget,
        &mut card_uses,
        &mut card_uses_game,
        &card_use_limits,
        &mut pending,
        &[],
    )
    .unwrap();
    assert_eq!(players[0].supply.food, 1);

    // Round 2: Lessons empty → +0 food.
    let used_empty = BTreeSet::new();
    let mut accumulations = BTreeMap::new();
    let mut event_budget = 100u32;
    let mut card_uses = BTreeMap::new();
    let mut card_uses_game = BTreeMap::new();
    let mut pending = None;
    dispatch_start_round(
        &set,
        &mut players,
        &mut cards,
        &mut vec![],
        &mut BTreeMap::new(),
        2,
        &used_empty,
        &mut accumulations,
        &mut event_budget,
        &mut card_uses,
        &mut card_uses_game,
        &card_use_limits,
        &mut pending,
        &[],
    )
    .unwrap();
    assert_eq!(
        players[0].supply.food, 1,
        "empty Lessons should not add food"
    );

    // Round 3: Lessons occupied again → +1 food.
    let mut accumulations = BTreeMap::new();
    let mut event_budget = 100u32;
    let mut card_uses = BTreeMap::new();
    let mut card_uses_game = BTreeMap::new();
    let mut pending = None;
    dispatch_start_round(
        &set,
        &mut players,
        &mut cards,
        &mut vec![],
        &mut BTreeMap::new(),
        3,
        &used_occupied,
        &mut accumulations,
        &mut event_budget,
        &mut card_uses,
        &mut card_uses_game,
        &card_use_limits,
        &mut pending,
        &[],
    )
    .unwrap();
    assert_eq!(
        players[0].supply.food, 2,
        "re-occupied Lessons should add food again"
    );
}

// ---------------------------------------------------------------------------
// Cost check: A157 is a free occupation (no play cost).
// ---------------------------------------------------------------------------

#[test]
fn a157_has_no_play_cost() {
    let cards = verified_round_and_harvest_cards();
    let a157 = cards
        .iter()
        .find(|c| c.id == "A157")
        .expect("A157 must be in the implemented catalog");
    assert!(
        a157.cost.is_empty(),
        "A157 should have no play cost (spec: cost: [])"
    );
}

// ---------------------------------------------------------------------------
// Definition matches spec JSON:
// data/bga-card-specs/A157.json
// ---------------------------------------------------------------------------

#[test]
fn a157_definition_matches_spec_json() {
    let cards = verified_round_and_harvest_cards();
    let a157 = cards
        .iter()
        .find(|c| c.id == "A157")
        .expect("A157 must be in the implemented catalog");

    // identity.kind: occupation
    assert_eq!(a157.kind, CardKind::Occupation, "kind must be Occupation");

    // play.cost: [] (no resources to play)
    assert!(a157.cost.is_empty(), "cost must be empty");

    // play.printed_points: 0
    assert_eq!(a157.points, 0, "printed points must be 0");

    // effect: StartRoundGainIfLessonsOccupants { min: 1, good: Food, amount: 1 }
    assert_eq!(a157.effects.len(), 1, "A157 should have exactly 1 effect");
    assert!(
        matches!(
            a157.effects.as_slice(),
            [
                agricola_re_ai::cards::CardEffect::StartRoundGainIfLessonsOccupants {
                    min: 1,
                    good: Good::Food,
                    amount: 1,
                }
            ]
        ),
        "effect must be StartRoundGainIfLessonsOccupants {{ min: 1, good: Food, amount: 1 }}"
    );
}

fn verified_round_and_harvest_cards() -> Vec<agricola_re_ai::cards::CardDefinition> {
    agricola_re_ai::cards::verified_round_and_harvest_cards()
}

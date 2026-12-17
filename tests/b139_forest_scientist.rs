//! B139 森林科学者 (Forest Scientist): occupation, cost 0, 0 points, 3-4
//! players. Each returning-home phase, if no wood is accumulated on any board
//! accumulation space, grant food 1 in rounds 1-4 and food 2 from round 5.
//!
//! Effect-only dispatcher tests mirroring data/bga-card-tests/B139.json
//! (B139-round3, B139-round5, B139-wood-remains).

use agricola_re_ai::card_events::dispatch_round_end;
use agricola_re_ai::cards::{card_set_for_game, verified_band_b_cards, CardSet, CardState};
use agricola_re_ai::model::{Good, Player, Space};
use std::collections::{BTreeMap, BTreeSet};

fn set_with_b139() -> CardSet {
    CardSet {
        definitions: verified_band_b_cards()
            .into_iter()
            .filter(|card| card.id == "B139")
            .collect(),
    }
}

/// Run one returning-home-phase dispatch for a lone B139 owner and report
/// their food after resolution. `board_wood` wood is left accumulated on the
/// Forest accumulation space of the board.
fn round_end_food(round: u8, board_wood: u32) -> u32 {
    let set = set_with_b139();
    let mut cards = CardState::default();
    let mut players = vec![Player::new(0, 0)];
    players[0].played_cards.push("B139".to_string());
    let mut accumulations = BTreeMap::new();
    if board_wood > 0 {
        accumulations.insert(Space::Forest, board_wood);
    }
    let mut improvement_market = vec![];
    let mut well_food_schedule = BTreeMap::new();
    let mut event_budget = 100u32;
    let mut card_uses = BTreeMap::new();
    let mut card_uses_game = BTreeMap::new();
    let card_use_limits = BTreeMap::new();
    let mut pending = None;
    let used_spaces = BTreeSet::new();

    dispatch_round_end(
        &set,
        &mut cards,
        &mut players,
        &mut improvement_market,
        &mut well_food_schedule,
        round,
        &accumulations,
        &used_spaces,
        &mut event_budget,
        &mut card_uses,
        &mut card_uses_game,
        &card_use_limits,
        &mut pending,
    )
    .expect("dispatch_round_end must succeed");
    players[0].supply.get(Good::Food)
}

#[test]
fn b139_round1_no_wood_grants_food_one() {
    assert_eq!(round_end_food(1, 0), 1, "round 1, empty board -> food 1");
}

#[test]
fn b139_round3_no_wood_grants_food_one() {
    assert_eq!(round_end_food(3, 0), 1, "round 3, empty board -> food 1 (B139-round3)");
}

#[test]
fn b139_round5_no_wood_grants_food_two() {
    assert_eq!(round_end_food(5, 0), 2, "round 5, empty board -> food 2 (B139-round5)");
}

#[test]
fn b139_round14_no_wood_grants_food_two() {
    assert_eq!(round_end_food(14, 0), 2, "round 14, empty board -> food 2");
}

#[test]
fn b139_wood_remains_grants_nothing() {
    assert_eq!(round_end_food(3, 2), 0, "round 3, wood on board -> no food (B139-wood-remains)");
    assert_eq!(round_end_food(5, 2), 0, "round 5, wood on board -> no food");
}

#[test]
fn b139_other_good_on_board_does_not_block() {
    let set = set_with_b139();
    // clay on an accumulation space must not be mistaken for wood
    let mut accumulations = BTreeMap::new();
    accumulations.insert(Space::ClayPit, 3);
    let mut cards = CardState::default();
    let mut players = vec![Player::new(0, 0)];
    players[0].played_cards.push("B139".to_string());
    let mut improvement_market = vec![];
    let mut well_food_schedule = BTreeMap::new();
    let mut event_budget = 100u32;
    let mut card_uses = BTreeMap::new();
    let mut card_uses_game = BTreeMap::new();
    let card_use_limits = BTreeMap::new();
    let mut pending = None;
    let used_spaces = BTreeSet::new();
    dispatch_round_end(
        &set,
        &mut cards,
        &mut players,
        &mut improvement_market,
        &mut well_food_schedule,
        3,
        &accumulations,
        &used_spaces,
        &mut event_budget,
        &mut card_uses,
        &mut card_uses_game,
        &card_use_limits,
        &mut pending,
    )
    .unwrap();
    assert_eq!(players[0].supply.get(Good::Food), 1, "clay-only board still grants food 1");
}

#[test]
fn b139_card_metadata() {
    let set = set_with_b139();
    let card = set.definition("B139").expect("B139 defined");
    assert_eq!(card.kind, agricola_re_ai::cards::CardKind::Occupation);
    assert!(card.cost.is_empty());
    assert_eq!(card.points, 0);
}

#[test]
fn b139_pool_eligibility_three_and_four_yes_two_no() {
    assert!(card_set_for_game(2, true).definition("B139").is_none());
    assert!(card_set_for_game(3, true).definition("B139").is_some());
    assert!(card_set_for_game(4, true).definition("B139").is_some());
}

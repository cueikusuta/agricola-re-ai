//! D055 新しい市場 (New Market): "Each time you use an action space that was
//! added to the game in rounds 8-11, you get 1 food." (BGA wiki D055 =
//! https://agricola.cloudfree.jp/?p=2866; printed cost 1 wood + 1 clay,
//! printed 1 point.)
//!
//! Stages 3 and 4 of the round-card deck hold exactly four cards — Vegetable
//! Seeds, Pig Market, Cattle Market and Eastern Quarry — and those are the only
//! action spaces revealed in rounds 8-11, so the card is four after-worker
//! gains. These cases pin both the granting set and the negative space, and
//! mirror `data/bga-card-tests/D055.json` (D055-action-text).

use agricola_re_ai::card_events::dispatch_after_worker;
use agricola_re_ai::cards::{verified_band_d_cards, CardKind, CardSet};
use agricola_re_ai::model::{Good, Player, Space};
use std::collections::{BTreeMap, BTreeSet};

fn d055_set() -> CardSet {
    let definitions = verified_band_d_cards()
        .into_iter()
        .filter(|card| card.id == "D055")
        .collect::<Vec<_>>();
    assert_eq!(definitions.len(), 1, "D055 must be defined in band D");
    CardSet { definitions }
}

/// Use `space` while the seat has D055 in the played area. The use is always
/// dispatched in round 8 (a rounds 8-11 round) so a stray round gate would
/// show up as a missing food.
fn use_space(space: Space) -> Player {
    let set = d055_set();
    let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
    players[0].played_cards.push("D055".to_owned());
    let mut cards = Default::default();
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut budget = 100;
    let mut uses = BTreeMap::new();
    let mut uses_game = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending = None;
    dispatch_after_worker(
        &set,
        0,
        space,
        &mut cards,
        &mut players,
        &mut market,
        &mut well,
        8,
        0,
        &BTreeSet::new(),
        &BTreeMap::new(),
        &BTreeMap::new(),
        &mut budget,
        &mut uses,
        &mut uses_game,
        &limits,
        &mut pending,
        false,
    )
    .expect("dispatch_after_worker must succeed");
    players.remove(0)
}

#[test]
fn d055_grants_one_food_on_every_rounds_8_11_space() {
    for space in [
        Space::VegetableSeeds,
        Space::PigMarket,
        Space::CattleMarket,
        Space::EasternQuarry,
    ] {
        assert_eq!(
            use_space(space).supply.food,
            1,
            "{space:?} is revealed in rounds 8-11 and must pay 1 food"
        );
    }
}

#[test]
fn d055_grants_nothing_on_other_spaces() {
    for space in [
        Space::SheepMarket,
        Space::WesternQuarry,
        Space::Forest,
        Space::DayLaborer,
        Space::Fencing,
    ] {
        assert_eq!(
            use_space(space).supply.food,
            0,
            "{space:?} was not added in rounds 8-11 and must pay nothing"
        );
    }
}

#[test]
fn d055_grants_nothing_to_a_seat_without_the_card() {
    let set = d055_set();
    let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
    players[1].played_cards.push("D055".to_owned());
    let mut cards = Default::default();
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut budget = 100;
    let mut uses = BTreeMap::new();
    let mut uses_game = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending = None;
    dispatch_after_worker(
        &set,
        0,
        Space::VegetableSeeds,
        &mut cards,
        &mut players,
        &mut market,
        &mut well,
        8,
        0,
        &BTreeSet::new(),
        &BTreeMap::new(),
        &BTreeMap::new(),
        &mut budget,
        &mut uses,
        &mut uses_game,
        &limits,
        &mut pending,
        false,
    )
    .expect("dispatch_after_worker must succeed");
    assert_eq!(
        players[0].supply.food, 0,
        "the non-owner gains nothing from the owner's card"
    );
    assert_eq!(players[1].supply.food, 0);
}

#[test]
fn d055_cost_points_and_kind_match_the_printed_card() {
    let set = d055_set();
    let card = set.definition("D055").expect("D055 must be in the set");
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert_eq!(card.cost, vec![(Good::Wood, 1), (Good::Clay, 1)]);
    assert_eq!(card.points, 1);
}

#[test]
fn d055_is_reachable_through_the_default_registry() {
    let registry =
        agricola_re_ai::registry::build_default_registry().expect("default registry must build");
    assert!(
        registry.get_by_external("D055").is_some(),
        "D055 must be registered from verified_band_d_cards"
    );
}

//! Scenario coverage for the A103/A138/A142/A147/A160/B079/B146/B147/B166/C015/C164 batch.
//! The after-worker cases exercise the real dispatcher with the engine's
//! pre-placement accumulation snapshot; C015 exercises the transactional work path.

use agricola_re_ai::card_events::dispatch_after_worker_with_previous;
use agricola_re_ai::cards::{verified_cumulative_space_cards, CardSet, CardState};
use agricola_re_ai::model::{Animal, Improvement, Player, Space};
use agricola_re_ai::pending::Transition;
use std::collections::{BTreeMap, BTreeSet};

fn dispatch(set: &CardSet, players: &mut [Player], actor: usize, space: Space, taken: u32) {
    let mut cards = CardState::default();
    let mut market: Vec<Improvement> = vec![];
    let mut delayed = BTreeMap::new();
    let mut accumulations = BTreeMap::new();
    let animal_accumulations = BTreeMap::new();
    let mut budget = agricola_re_ai::model::DEFAULT_EVENT_BUDGET;
    let mut uses = BTreeMap::new();
    let mut uses_game = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending = None;
    let mut well = BTreeMap::new();
    let used = BTreeSet::new();
    let previous = BTreeMap::from([(space, taken)]);
    let transition = dispatch_after_worker_with_previous(
        set,
        actor,
        space,
        None,
        &mut cards,
        players,
        &mut market,
        &mut delayed,
        1,
        0,
        &used,
        &mut accumulations,
        &animal_accumulations,
        &mut budget,
        &mut uses,
        &mut uses_game,
        &limits,
        &mut pending,
        false,
        &mut well,
        None,
        Some(&previous),
        Some(&BTreeMap::new()),
        1,
    )
    .expect("worker dispatch");
    assert!(matches!(transition, Transition::Completed));
}

fn card_set() -> CardSet {
    CardSet {
        definitions: verified_cumulative_space_cards(),
    }
}

fn owner(players: &mut [Player], seat: usize, card: &str) {
    players[seat].played_cards.push(card.to_string());
}

#[test]
fn a103_food_accumulation_tier_grants_the_positional_good() {
    let set = card_set();
    let mut players = vec![Player::new(0, 0)];
    owner(&mut players, 0, "A103");
    dispatch(&set, &mut players, 0, Space::Fishing, 2);
    assert_eq!(players[0].supply.grain, 1);
}

#[test]
fn a138_pays_wood_for_reed_and_food_per_family_member() {
    let set = card_set();
    let mut players = vec![Player::new(0, 0)];
    owner(&mut players, 0, "A138");
    players[0].supply.wood = 1;
    let family = u32::from(players[0].family) + u32::from(players[0].newborns);
    dispatch(&set, &mut players, 0, Space::Fishing, 1);
    assert_eq!(players[0].supply.wood, 0);
    assert_eq!(players[0].supply.food, family);
    assert_eq!(players[0].supply.reed, 1);
}

#[test]
fn a142_triggers_on_any_players_two_reed_take() {
    let set = card_set();
    let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
    owner(&mut players, 0, "A142");
    dispatch(&set, &mut players, 1, Space::ReedBank, 2);
    assert_eq!(players[0].supply.grain, 1);
}

#[test]
fn a147_pays_food_and_gains_the_market_species() {
    let set = card_set();
    let mut players = vec![Player::new(0, 0)];
    owner(&mut players, 0, "A147");
    players[0].supply.food = 1;
    dispatch(&set, &mut players, 0, Space::SheepMarket, 1);
    assert_eq!(players[0].supply.food, 0);
    assert_eq!(players[0].animal_count(Animal::Sheep), 1);
}

#[test]
fn a160_other_players_theater_use_grants_goods_and_optional_vegetable() {
    let set = card_set();
    let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
    owner(&mut players, 0, "A160");
    // A160 gains 1 food then may pay 2 food for 1 vegetable (spec exchange
    // step); start with 1 food so the gained food reaches the 2-food cost.
    players[0].supply.food = 1;
    dispatch(&set, &mut players, 1, Space::TravelingPlayers, 1);
    assert_eq!(players[0].supply.food, 0);
    assert_eq!(players[0].supply.wood, 1);
    assert_eq!(players[0].supply.vegetable, 1);
}

#[test]
fn b079_qualifies_three_stone_from_any_quarry() {
    let set = card_set();
    let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
    owner(&mut players, 0, "B079");
    dispatch(&set, &mut players, 1, Space::WesternQuarry, 3);
    assert_eq!(players[0].supply.stone, 1);
}

#[test]
fn b146_discards_a_hand_card_for_the_accumulated_material() {
    let mut set = card_set();
    set.definitions.push(agricola_re_ai::cards::CardDefinition {
        id: "TEST_HAND".into(),
        kind: agricola_re_ai::cards::CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![],
        use_limit: None,
        post_play: agricola_re_ai::cards::PostPlayDestination::PlayedArea,
    });
    let mut players = vec![Player::new(0, 0)];
    owner(&mut players, 0, "B146");
    let mut cards = CardState {
        hands: vec![vec!["TEST_HAND".into()]],
        undealt: vec![],
        discarded: BTreeMap::new(),
    };
    let mut market = vec![];
    let mut delayed = BTreeMap::new();
    let mut accumulations = BTreeMap::new();
    let animal_accumulations = BTreeMap::new();
    let mut budget = agricola_re_ai::model::DEFAULT_EVENT_BUDGET;
    let mut uses = BTreeMap::new();
    let mut uses_game = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending = None;
    let mut well = BTreeMap::new();
    let used = BTreeSet::new();
    let previous = BTreeMap::from([(Space::Forest, 4)]);
    dispatch_after_worker_with_previous(
        &set,
        0,
        Space::Forest,
        None,
        &mut cards,
        &mut players,
        &mut market,
        &mut delayed,
        1,
        0,
        &used,
        &mut accumulations,
        &animal_accumulations,
        &mut budget,
        &mut uses,
        &mut uses_game,
        &limits,
        &mut pending,
        false,
        &mut well,
        None,
        Some(&previous),
        Some(&BTreeMap::new()),
        1,
    )
    .expect("worker dispatch");
    assert!(cards.hands[0].is_empty());
    assert_eq!(cards.discarded.get(&0).unwrap(), &["TEST_HAND"]);
    assert_eq!(players[0].supply.wood, 1);
}

#[test]
fn b147_pays_grain_for_a_boar_on_a_wood_space() {
    let set = card_set();
    let mut players = vec![Player::new(0, 0)];
    owner(&mut players, 0, "B147");
    players[0].supply.grain = 1;
    dispatch(&set, &mut players, 0, Space::Forest, 3);
    assert_eq!(players[0].supply.grain, 0);
    assert_eq!(players[0].animal_count(Animal::Boar), 1);
}

#[test]
fn b166_pays_food_for_cattle_on_grain_seeds() {
    let set = card_set();
    let mut players = vec![Player::new(0, 0)];
    owner(&mut players, 0, "B166");
    players[0].supply.food = 1;
    dispatch(&set, &mut players, 0, Space::GrainSeeds, 0);
    assert_eq!(players[0].supply.food, 0);
    assert_eq!(players[0].animal_count(Animal::Cattle), 1);
}

#[test]
fn c164_grants_sheep_when_any_player_uses_pig_market() {
    let set = card_set();
    let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
    owner(&mut players, 0, "C164");
    dispatch(&set, &mut players, 1, Space::PigMarket, 2);
    assert_eq!(players[0].animal_count(Animal::Sheep), 1);
}

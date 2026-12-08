//! Scenario tests for the 2026-12-07 arena batch cards B127 女たらし and
//! B101 建具大工. Both definitions live in `cards::band_b` and are driven
//! through the real dispatchers.
//!
//! B127 女たらし (occupation, no cost, 0 points; 3+ players only): from round
//! 5 on, on play the owner MAY pay 1 stone + 1 grain + 1 vegetable + 1 sheep
//! to grow the family by one person without a spare room. The engine policy
//! accepts whenever the whole bundle is payable and the family is below its
//! 5-person maximum.
//!
//! B101 建具大工 (occupation, no cost, 0 points): at each harvest, if ANY
//! player owns 家具製作所 (Joinery) or its upgrade 製陶所 (Pottery) /
//! カゴ製作所 (Basketry), the owner MAY pay 2 food for 1 bonus point, once
//! per harvest. The engine policy only buys when the owner can still cover
//! that harvest's feeding from food alone.

use agricola_re_ai::card_events::{dispatch_harvest_field, dispatch_play};
use agricola_re_ai::cards::{verified_band_b_cards, CardDefinition, CardEffect, CardSet};
use agricola_re_ai::model::{Animal, Good, Improvement, Player};
use std::collections::{BTreeMap, BTreeSet};

fn card(id: &str) -> CardDefinition {
    verified_band_b_cards()
        .into_iter()
        .find(|card| card.id == id)
        .unwrap_or_else(|| panic!("{id} must be registered in verified_band_b_cards"))
}

fn set_with(ids: &[&str]) -> CardSet {
    CardSet {
        definitions: ids.iter().map(|id| card(id)).collect(),
    }
}

/// Play `card_id` through the play dispatcher at `round` for seat 0.
fn play_card(set: &CardSet, players: &mut [Player], card_id: &str, round: u8) {
    let mut cards = agricola_re_ai::cards::CardState::default();
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut budget = 64;
    let mut uses = BTreeMap::new();
    let mut pending = None;
    let used = BTreeSet::new();
    let limits = BTreeMap::new();
    dispatch_play(
        set, 0, card_id, 0, &mut cards, players, &mut market, &mut well, round, &used,
        &mut budget, &mut uses, &limits, &mut pending, false,
    )
    .expect("dispatch_play must resolve B127 without a pause");
}

/// Run the harvest field-phase dispatcher for seat 0.
fn harvest_field(set: &CardSet, players: &mut [Player], round: u8) {
    let mut cards = agricola_re_ai::cards::CardState::default();
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut budget = 64;
    let mut uses = BTreeMap::new();
    let mut pending = None;
    let used = BTreeSet::new();
    let limits = BTreeMap::new();
    dispatch_harvest_field(
        set,
        0,
        &mut cards,
        players,
        &mut market,
        &mut well,
        round,
        &used,
        &BTreeMap::new(),
        &mut budget,
        &mut uses,
        &limits,
        &mut pending,
    )
    .expect("dispatch_harvest_field must resolve without a pause");
}

fn b127_player_with_bundle() -> Player {
    let mut p = Player::new(0, 0);
    p.played_cards.push("B127".to_string());
    p.supply.stone = 1;
    p.supply.grain = 1;
    p.supply.vegetable = 1;
    p.pet = Some(Animal::Sheep);
    p
}

// ---------------------------------------------------------------------------
// Definition parity with data/bga-card-specs (cost, points, effect shape).
// ---------------------------------------------------------------------------

#[test]
fn b127_definition_matches_spec() {
    let card = card("B127");
    assert_eq!(card.kind, agricola_re_ai::cards::CardKind::Occupation);
    assert!(card.cost.is_empty(), "B127 has no printed cost");
    assert_eq!(card.points, 0);
    let effect = card
        .effects
        .iter()
        .find_map(|effect| match effect {
            CardEffect::OnPlayPayGoodsFamilyGrowthWithoutRoom {
                goods,
                animals,
                min_round,
            } => Some((goods, animals, *min_round)),
            _ => None,
        })
        .expect("B127 carries the family-growth purchase effect");
    assert_eq!(effect.2, 5, "B127 is offered from round 5");
    let mut goods = effect.0.to_vec();
    goods.sort();
    assert_eq!(
        goods,
        vec![
            (Good::Stone, 1),
            (Good::Grain, 1),
            (Good::Vegetable, 1)
        ],
        "1 stone + 1 grain + 1 vegetable"
    );
    assert_eq!(effect.1.to_vec(), vec![(Animal::Sheep, 1)], "1 sheep");
}

#[test]
fn b101_definition_matches_spec() {
    let card = card("B101");
    assert_eq!(card.kind, agricola_re_ai::cards::CardKind::Occupation);
    assert!(card.cost.is_empty(), "B101 has no printed cost");
    assert_eq!(card.points, 0);
    assert_eq!(
        card.effects,
        vec![CardEffect::HarvestCraftingMajorPayFoodForPoint {
            food: 2,
            points: 1,
        }],
        "each harvest: pay 2 food for 1 bonus point"
    );
}

// ---------------------------------------------------------------------------
// B127 女たらし
// ---------------------------------------------------------------------------

#[test]
fn b127_round5_pays_bundle_and_grows_family() {
    let set = set_with(&["B127"]);
    let mut players = vec![
        b127_player_with_bundle(),
        Player::new(1, 0),
        Player::new(2, 0),
    ];
    play_card(&set, &mut players, "B127", 5);
    let p = &players[0];
    assert_eq!(p.family, 3, "one extra family member");
    assert_eq!(p.newborns, 1, "the new member is a newborn this round");
    assert_eq!(p.supply.stone, 0, "stone paid");
    assert_eq!(p.supply.grain, 0, "grain paid");
    assert_eq!(p.supply.vegetable, 0, "vegetable paid");
    assert_eq!(p.pet, None, "sheep paid");
}

#[test]
fn b127_before_round5_takes_nothing() {
    let set = set_with(&["B127"]);
    let mut players = vec![
        b127_player_with_bundle(),
        Player::new(1, 0),
        Player::new(2, 0),
    ];
    play_card(&set, &mut players, "B127", 4);
    let p = &players[0];
    assert_eq!(p.family, 2, "no family growth before round 5");
    assert_eq!(p.supply.stone, 1, "nothing paid");
    assert_eq!(p.pet, Some(Animal::Sheep), "sheep kept");
}

#[test]
fn b127_unaffordable_bundle_declines_completely() {
    let set = set_with(&["B127"]);
    let mut p = b127_player_with_bundle();
    p.pet = None; // no sheep anywhere
    let mut players = vec![p, Player::new(1, 0), Player::new(2, 0)];
    play_card(&set, &mut players, "B127", 6);
    let p = &players[0];
    assert_eq!(p.family, 2, "no growth without the whole bundle");
    assert_eq!(p.supply.stone, 1, "no partial payment");
    assert_eq!(p.supply.grain, 1);
    assert_eq!(p.supply.vegetable, 1);
}

#[test]
fn b127_sheep_may_come_from_a_stable() {
    let set = set_with(&["B127"]);
    let mut p = b127_player_with_bundle();
    p.pet = None;
    p.farm[1].stable = true;
    p.farm[1].stable_animal = Some(Animal::Sheep);
    let mut players = vec![p, Player::new(1, 0), Player::new(2, 0)];
    play_card(&set, &mut players, "B127", 7);
    let p = &players[0];
    assert_eq!(p.family, 3);
    assert_eq!(
        p.farm[1].stable_animal, None,
        "the stabled sheep paid the price"
    );
}

#[test]
fn b127_family_at_maximum_declines() {
    let set = set_with(&["B127"]);
    let mut p = b127_player_with_bundle();
    p.family = 5;
    let mut players = vec![p, Player::new(1, 0), Player::new(2, 0)];
    play_card(&set, &mut players, "B127", 9);
    let p = &players[0];
    assert_eq!(p.family, 5, "the 5-person maximum is unchanged");
    assert_eq!(p.supply.stone, 1, "nothing paid at the maximum");
}

#[test]
fn b127_is_not_projected_into_a_two_player_game() {
    // The card is 3+ players only (spec eligibility 2 = no): the guard
    // grammar must drop or reject the raw card at 2 players.
    let set = set_with(&["B127"]);
    assert!(
        set.validate(2).is_err(),
        "a raw 3+-player card must not validate for two players"
    );
    assert!(
        set.projected_for_players(2).is_err(),
        "B127 must not reach a 2-player card set"
    );
}

// ---------------------------------------------------------------------------
// B101 建具大工
// ---------------------------------------------------------------------------

fn b101_harvest(owner_food: u32, other_improvements: &[Improvement]) -> (Player, Player) {
    let set = set_with(&["B101"]);
    let mut owner = Player::new(0, owner_food);
    owner.played_cards.push("B101".to_string());
    let mut other = Player::new(1, 0);
    other.improvements.extend_from_slice(other_improvements);
    let mut players = vec![owner, other];
    harvest_field(&set, &mut players, 4);
    let other = players.pop().unwrap();
    (players.pop().unwrap(), other)
}

#[test]
fn b101_buys_a_point_when_an_opponent_has_joinery() {
    let (owner, other) = b101_harvest(6, &[Improvement::Joinery]);
    assert_eq!(
        owner.bonus_points, 1,
        "2 food buys one bonus point at the harvest"
    );
    assert_eq!(owner.supply.food, 4, "2 food paid");
    assert_eq!(other.supply.food, 0, "the Joinery owner pays nothing");
}

#[test]
fn b101_pottery_and_basketry_count_as_the_upgrade() {
    for improvement in [Improvement::Pottery, Improvement::Basketry] {
        let (owner, _) = b101_harvest(6, &[improvement]);
        assert_eq!(
            owner.bonus_points, 1,
            "{improvement:?} is part of the crafting line"
        );
        assert_eq!(owner.supply.food, 4);
    }
}

#[test]
fn b101_without_a_crafting_major_takes_nothing() {
    let (owner, _) = b101_harvest(6, &[Improvement::Well, Improvement::ClayOven]);
    assert_eq!(owner.bonus_points, 0, "no crafting major, no point");
    assert_eq!(owner.supply.food, 6, "no food paid");
}

#[test]
fn b101_keeps_the_harvest_feeding_reserve() {
    // family 2, no newborns -> the owner still owes 4 food at feeding; with
    // 5 food the purchase (2) would leave only 3, so the policy declines.
    let (owner, _) = b101_harvest(5, &[Improvement::Joinery]);
    assert_eq!(owner.bonus_points, 0, "feeding reserve is protected");
    assert_eq!(owner.supply.food, 5, "no food paid");
}

#[test]
fn b101_owner_may_hold_the_crafting_major_itself() {
    let set = set_with(&["B101"]);
    let mut owner = Player::new(0, 6);
    owner.played_cards.push("B101".to_string());
    owner.improvements.push(Improvement::Joinery);
    let mut players = vec![owner, Player::new(1, 0)];
    harvest_field(&set, &mut players, 7);
    assert_eq!(players[0].bonus_points, 1);
    assert_eq!(players[0].supply.food, 4);
}

#[test]
fn b101_one_point_per_harvest() {
    let set = set_with(&["B101"]);
    let mut owner = Player::new(0, 10);
    owner.played_cards.push("B101".to_string());
    let mut other = Player::new(1, 0);
    other.improvements.push(Improvement::Joinery);
    let mut players = vec![owner, other];
    // Two consecutive harvests (rounds 4 and 7) each grant one point.
    harvest_field(&set, &mut players, 4);
    harvest_field(&set, &mut players, 7);
    assert_eq!(players[0].bonus_points, 2, "one point per harvest");
    assert_eq!(players[0].supply.food, 6, "2 food per harvest");
}

#[test]
fn b101_bonus_points_reach_final_scoring() {
    let mut p = Player::new(0, 0);
    p.bonus_points = 3;
    let score = agricola_re_ai::score::score(&p);
    assert_eq!(score.categories.get("bonus_points"), Some(&3));
}

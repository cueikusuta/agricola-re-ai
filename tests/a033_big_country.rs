//! Tests for A033 新しい土地 (Big Country): on play, 1 bonus point and 2 food
//! for each round that has not started yet.
//!
//! Printed prerequisite: every farmyard space is used. Cost none, 0 printed
//! points, available at 2/3/4 players.
//!
//! The count is the shared `cards::remaining_rounds` (14 - round): the BGA
//! wiki's own comment says playing in round 12 gives 2 points / 4 food, i.e.
//! rounds 13 and 14 are the two rounds not started yet. The effect is modelled
//! as one `CardEffect::OnPlayGainPerRemainingRound`; bonus points go to
//! `Player::bonus_points` so `card_points` keeps equalling the printed-points
//! sum of played cards.
//!
//! Covers registry reachability, the card definition, the farmyard-full
//! prerequisite through `cards::can_play`, and the dispatcher route
//! (`card_events::dispatch_play`) for the 1/12/14 boundaries.

use agricola_re_ai::card_events::dispatch_play;
use agricola_re_ai::cards::{
    can_play, verified_band_a_cards, CardDefinition, CardEffect, CardKind, CardRequirement,
    CardSet, PostPlayDestination,
};
use agricola_re_ai::model::{Good, Player};
use agricola_re_ai::registry::build_default_registry;
use std::collections::{BTreeMap, BTreeSet};

fn occ_def(id: &str) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: id.to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

fn a033_card() -> CardDefinition {
    verified_band_a_cards()
        .into_iter()
        .find(|card| card.id == "A033")
        .expect("A033 must be defined in verified_band_a_cards")
}

fn a033_set() -> CardSet {
    CardSet {
        definitions: vec![a033_card(), occ_def("occ1")],
    }
}

fn player_with_full_farm() -> Player {
    let mut player = Player::new(0, 0);
    for cell in &mut player.farm {
        // A stable on an otherwise empty cell counts as a used space (the
        // shared `farmyard_all_used` rule).
        cell.stable = true;
    }
    player
}

fn dispatch_a033(set: &CardSet, player: &mut Player, round: u8) {
    let card = set.definition("A033").expect("A033 missing from test set");
    for (good, amount) in &card.cost {
        player
            .supply
            .pay(*good, *amount)
            .unwrap_or_else(|error| panic!("pay A033 cost: {error}"));
    }

    let mut cards = agricola_re_ai::cards::CardState {
        hands: vec![vec!["A033".to_owned()], vec![]],
        ..Default::default()
    };
    let mut players = vec![player.clone(), Player::new(1, 0)];
    // Caller-side zone move: dispatch_play runs after the new card has entered
    // the player's played area, matching the production play path.
    players[0].played_cards.push("A033".to_owned());
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut budget = 64u32;
    let mut uses = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending = None;
    dispatch_play(
        set,
        0,
        "A033",
        0,
        &mut cards,
        &mut players,
        &mut market,
        &mut well,
        round,
        &BTreeSet::new(),
        &mut budget,
        &mut uses,
        &limits,
        &mut pending,
        true,
    )
    .unwrap_or_else(|error| panic!("dispatch_play A033: {error}"));
    assert!(pending.is_none(), "A033 must not create a pending decision");
    *player = players[0].clone();
}

#[test]
fn a033_reachable_via_default_registry() {
    let registry = build_default_registry().expect("default registry builds");
    let card_id = registry.card_id("A033").expect("A033 must have a CardId");
    let card = registry.get(card_id).expect("A033 must be retrievable");
    assert_eq!(card.external_id, "A033");
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert!(card
        .effects
        .iter()
        .any(|effect| matches!(effect, CardEffect::OnPlayGainPerRemainingRound { .. })));
}

#[test]
fn a033_definition_matches_printed_card() {
    let card = a033_card();
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert_eq!(card.cost, vec![]);
    assert_eq!(card.points, 0);
    assert!(matches!(
        card.effects.first(),
        Some(CardEffect::Prerequisite {
            rule: CardRequirement::FarmyardAllUsed
        })
    ));
    let scaled: Vec<(Vec<(Good, u32)>, u32)> = card
        .effects
        .iter()
        .filter_map(|effect| match effect {
            CardEffect::OnPlayGainPerRemainingRound { goods, points } => {
                assert_eq!(effect.public_tag(), "on_play_gain_per_remaining_round");
                Some((goods.clone(), *points))
            }
            _ => None,
        })
        .collect();
    assert_eq!(scaled, vec![(vec![(Good::Food, 2)], 1)]);
}

#[test]
fn a033_requires_every_farmyard_space_used() {
    let set = a033_set();
    let card = set.definition("A033").expect("A033 missing from test set");

    let full = player_with_full_farm();
    assert!(
        can_play(&set, card, &full, 0),
        "A033 must be playable with a full farmyard"
    );

    let mut partial = player_with_full_farm();
    partial.farm[7].stable = false;
    assert!(
        !can_play(&set, card, &partial, 0),
        "A033 must be unplayable while a farmyard space is unused"
    );
}

#[test]
fn a033_round_12_grants_2_points_and_4_food() {
    let set = a033_set();
    let mut player = player_with_full_farm();
    // Round 12 -> rounds 13 and 14 not started -> 2 points / 4 food.
    dispatch_a033(&set, &mut player, 12);
    assert_eq!(player.bonus_points, 2);
    assert_eq!(player.supply.get(Good::Food), 4);
    assert_eq!(player.card_points, 0, "printed points stay untouched");
}

#[test]
fn a033_round_1_grants_13_points_and_26_food() {
    let set = a033_set();
    let mut player = player_with_full_farm();
    dispatch_a033(&set, &mut player, 1);
    assert_eq!(player.bonus_points, 13);
    assert_eq!(player.supply.get(Good::Food), 26);
}

#[test]
fn a033_round_14_grants_nothing() {
    let set = a033_set();
    let mut player = player_with_full_farm();
    dispatch_a033(&set, &mut player, 14);
    assert_eq!(player.bonus_points, 0);
    assert_eq!(player.supply.get(Good::Food), 0);
}

#[test]
fn a033_uses_the_shared_remaining_rounds_count() {
    assert_eq!(agricola_re_ai::cards::remaining_rounds(12), 2);
    assert_eq!(agricola_re_ai::cards::remaining_rounds(1), 13);
}

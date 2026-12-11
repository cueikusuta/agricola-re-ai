//! Tests for B025 パン焼き棒 (Bread Paddle).
//!
//! Cost 1 wood, 0 VP, Minor Improvement.
//! - On play: gain 1 food.
//! - Each time the owner plays an occupation after this card: grant a Bake
//!   Bread action, exercised immediately (bake 1 grain at the engine's
//!   canonical oven rates) when the owner has a baking improvement and grain
//!   in stock; otherwise the grant is skipped.
//!
//! Note: this repo's "E031" is 室内装飾品 (Upholstery), not "Bake Bread".
//! The Bake Bread integration here is via the engine's built-in `bake_bread`
//! action (oven rates: ClayOven 5 food/grain, StoneOven 4, fireplace 2,
//! hearth 3), which B025's grant exercises.

use agricola_re_ai::card_events::dispatch_play;
use agricola_re_ai::cards::{
    verified_band_b_cards, CardDefinition, CardEffect, CardKind, CardSet, PostPlayDestination,
};
use agricola_re_ai::model::{Good, Improvement, Player};
use agricola_re_ai::registry::build_default_registry;
use std::collections::{BTreeMap, BTreeSet};

fn b025_def() -> CardDefinition {
    CardDefinition {
        id: "B025".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1)],
        points: 0,
        effects: vec![
            CardEffect::OnPlayGain {
                good: Good::Food,
                amount: 1,
            },
            CardEffect::AfterOccupationGrantBakeBread,
        ],
        post_play: PostPlayDestination::PlayedArea,
        use_limit: None,
    }
}

fn occ_def(id: &str) -> CardDefinition {
    CardDefinition {
        id: id.to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
        use_limit: None,
    }
}

fn b025_set() -> CardSet {
    CardSet {
        definitions: vec![b025_def(), occ_def("occ1"), occ_def("occ2")],
    }
}

/// Mirror of tests/ch03_onplay_per_count.rs's dispatcher route: pay the
/// printed cost, run the zone move on the caller's clone, then execute
/// `dispatch_play` (the production play path).
fn dispatch_card(set: &CardSet, player: &mut Player, id: &str) {
    let card = set
        .definition(id)
        .unwrap_or_else(|| panic!("{id} missing from set"));
    for (good, amount) in &card.cost {
        player
            .supply
            .pay(*good, *amount)
            .unwrap_or_else(|e| panic!("pay {id} cost: {e}"));
    }
    let mut cards = agricola_re_ai::cards::CardState {
        hands: vec![vec![id.to_owned()], vec![]],
        ..Default::default()
    };
    let mut players = vec![player.clone(), Player::new(1, 0)];
    // Caller-side zone move: the new card is already in played_cards when
    // dispatch_play runs (see card_events dispatch_play Phase 3 comment).
    players[0].played_cards.push(id.to_owned());
    let mut market = vec![];
    let mut delayed_well = BTreeMap::new();
    let mut budget = 64u32;
    let mut uses = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending = None;
    dispatch_play(
        set,
        0,
        id,
        0,
        &mut cards,
        &mut players,
        &mut market,
        &mut delayed_well,
        1,
        &BTreeSet::new(),
        &mut budget,
        &mut uses,
        &limits,
        &mut pending,
        false,
    )
    .unwrap_or_else(|e| panic!("dispatch_play {id}: {e}"));
    assert!(
        pending.is_none(),
        "{id} must not create a pending decision (no resume/replay grant)"
    );
    *player = players[0].clone();
}

#[test]
fn b025_reachable_via_default_registry() {
    let registry = build_default_registry().expect("default registry builds");
    let card_id = registry
        .card_id("B025")
        .unwrap_or_else(|| panic!("B025 must have a CardId"));
    let card = registry
        .get(card_id)
        .unwrap_or_else(|| panic!("B025 must be retrievable"));
    assert_eq!(card.external_id, "B025");
    assert_eq!(card.kind, CardKind::MinorImprovement);
}

#[test]
fn b025_definition_matches_spec() {
    let card = verified_band_b_cards()
        .into_iter()
        .find(|c| c.id == "B025")
        .expect("B025 must be defined in verified_band_b_cards");
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert_eq!(card.cost, vec![(Good::Wood, 1)]);
    assert_eq!(card.points, 0);
    assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
    assert!(matches!(
        card.effects.first(),
        Some(CardEffect::OnPlayGain {
            good: Good::Food,
            amount: 1
        })
    ));
    assert!(matches!(
        card.effects.last(),
        Some(CardEffect::AfterOccupationGrantBakeBread)
    ));
}

#[test]
fn b025_cost_and_points() {
    let card = b025_def();
    assert_eq!(card.cost, vec![(Good::Wood, 1)]);
    assert_eq!(card.points, 0);
}

#[test]
fn b025_on_play_gains_food_1() {
    let set = b025_set();
    let mut player = Player::new(0, 10);
    player.supply.set(Good::Wood, 1); // pay B025's cost
    dispatch_card(&set, &mut player, "B025");
    assert_eq!(player.supply.get(Good::Food), 11, "on-play gain: +1 food");
}

#[test]
fn b025_occupation_grants_bake_bread() {
    // B025 in play + ClayOven + 1 grain, then play an occupation → Bake Bread
    // granted and exercised: 1 grain baked at ClayOven rate (5 food/grain).
    let set = b025_set();
    let mut player = Player::new(0, 10);
    player.supply.set(Good::Wood, 1); // B025 cost
    player.supply.set(Good::Grain, 1);
    player.improvements.push(Improvement::ClayOven);
    dispatch_card(&set, &mut player, "B025");
    assert_eq!(player.supply.get(Good::Food), 11, "B025 play: +1 food");
    dispatch_card(&set, &mut player, "occ1");
    assert_eq!(
        player.supply.get(Good::Food),
        16,
        "granted bake bread: 1 grain at ClayOven rate = +5 food"
    );
    assert_eq!(
        player.supply.get(Good::Grain),
        0,
        "1 grain consumed by baking"
    );
}

#[test]
fn b025_grant_fires_per_occupation_play() {
    // Two occupation plays after B025 → two grants (one grain each).
    let set = b025_set();
    let mut player = Player::new(0, 10);
    player.supply.set(Good::Wood, 1); // B025 cost
    player.supply.set(Good::Grain, 2);
    player.improvements.push(Improvement::Fireplace2);
    dispatch_card(&set, &mut player, "B025");
    dispatch_card(&set, &mut player, "occ1");
    // First grant: 1 grain at fireplace rate 2 (11 food after B025's +1).
    assert_eq!(player.supply.get(Good::Food), 13, "first grant: +2 food");
    assert_eq!(player.supply.get(Good::Grain), 1, "one grain baked");
    dispatch_card(&set, &mut player, "occ2");
    // Second grant: another 1 grain at fireplace rate 2.
    assert_eq!(player.supply.get(Good::Food), 15, "second grant: +2 food");
    assert_eq!(player.supply.get(Good::Grain), 0, "both grains baked");
}

#[test]
fn b025_occupation_no_grain_skips_bake() {
    // B025 in play + ClayOven but no grain → grant cannot be used, skipped.
    let set = b025_set();
    let mut player = Player::new(0, 10);
    player.supply.set(Good::Wood, 1);
    player.improvements.push(Improvement::ClayOven);
    dispatch_card(&set, &mut player, "B025");
    dispatch_card(&set, &mut player, "occ1");
    assert_eq!(
        player.supply.get(Good::Food),
        11,
        "no grain: no bake, food unchanged"
    );
}

#[test]
fn b025_occupation_no_baking_improvement_skips_bake() {
    // B025 in play + grain but no baking improvement → grant skipped.
    let set = b025_set();
    let mut player = Player::new(0, 10);
    player.supply.set(Good::Wood, 1);
    player.supply.set(Good::Grain, 1);
    dispatch_card(&set, &mut player, "B025");
    dispatch_card(&set, &mut player, "occ1");
    assert_eq!(
        player.supply.get(Good::Food),
        11,
        "no baking improvement: no bake, food unchanged"
    );
    assert_eq!(
        player.supply.get(Good::Grain),
        1,
        "no baking improvement: grain unconsumed"
    );
}

#[test]
fn b025_own_play_is_not_an_occupation() {
    // B025's own play is a minor improvement, not an occupation: no bake
    // grant at B025 play time.
    let set = b025_set();
    let mut player = Player::new(0, 10);
    player.supply.set(Good::Wood, 1);
    player.supply.set(Good::Grain, 1);
    player.improvements.push(Improvement::ClayOven);
    dispatch_card(&set, &mut player, "B025");
    assert_eq!(
        player.supply.get(Good::Food),
        11,
        "B025's own play: +1 food only, no bake"
    );
}

#[test]
fn b025_improvement_play_does_not_fire_grant() {
    // Playing a MINOR improvement (not an occupation) after B025 must not
    // fire the grant: the dedicated scan only covers occupation plays.
    let minor_def = CardDefinition {
        id: "min1".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
        use_limit: None,
    };
    let set = CardSet {
        definitions: vec![b025_def(), occ_def("occ1"), minor_def],
    };
    let mut player = Player::new(0, 10);
    player.supply.set(Good::Wood, 1); // B025 cost
    player.supply.set(Good::Grain, 1);
    player.improvements.push(Improvement::ClayOven);
    dispatch_card(&set, &mut player, "B025");
    dispatch_card(&set, &mut player, "min1");
    assert_eq!(
        player.supply.get(Good::Food),
        11,
        "minor-improvement play: no grant, no bake"
    );
    assert_eq!(player.supply.get(Good::Grain), 1, "grain unconsumed");
}

#[test]
fn b025_occupation_before_b025_does_not_fire_retroactively() {
    // The grant only covers occupations played AFTER B025: an occupation
    // already in play when B025 is played must not fire anything.
    let set = b025_set();
    let mut player = Player::new(0, 10);
    player.supply.set(Good::Wood, 1); // B025 cost
    player.supply.set(Good::Grain, 1);
    player.improvements.push(Improvement::ClayOven);
    dispatch_card(&set, &mut player, "occ1");
    assert_eq!(player.supply.get(Good::Grain), 1, "no grant before B025");
    dispatch_card(&set, &mut player, "B025");
    assert_eq!(
        player.supply.get(Good::Grain),
        1,
        "earlier occupation must not retro-fire the grant"
    );
}

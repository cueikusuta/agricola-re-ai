//! E153 石の彫刻家 (Stone Sculptor): occupation, no cost, 0 printed points.
//! In the feeding phase of every harvest the owner may exchange exactly
//! 1 stone for 1 food and 1 bonus point.
//!
//! Spec: data/bga-card-specs/E153.json (`review.status = bga_checked`).
//! Cases: data/bga-card-tests/E153.json (E153-normal / E153-declined /
//! E153-no-stone).
//!
//! The effect uses only the existing `HarvestFeedingOptionalExchange`
//! vocabulary (`give` = 1 stone, `receive_food` = 1, `receive_points` = 1)
//! and is executed plan-driven by `harvest::execute_harvest_feeding_exchanges`
//! from `FeedingPlan::e153_stone_exchange`. These tests drive the real
//! `Game::apply_with_harvest_policy` harvest path, so they pin the wiring
//! (plan -> execution -> state), not only the card definition.
//!
//! Every scenario compares two committed harvests that differ only in the plan
//! flag (or in whether the card is in play). That isolates E153's own
//! contribution from Day Laborer's 2 food, the feeding cost and the field
//! phase, without hard-coding those numbers and without subtracting unsigned
//! values that could underflow.
//!
//! The bonus point must land on `Player::bonus_points` — the ledger
//! `score.rs` reports as its own `bonus_points` category — and never on
//! `card_points`, the printed-points ledger the validators cross-check
//! against the played-card set.

use agricola_re_ai::cards::{
    verified_band_e_cards, verified_basic_card_set, CardDefinition, CardEffect, CardKind, CardSet,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::harvest::{FeedingPlan, HarvestDetailPolicy};
use agricola_re_ai::model::{Config, Game, Good, Observation, Player, Space};
use std::collections::BTreeSet;

/// The production definition, resolved from `verified_band_e_cards` so this
/// test fails if the card leaves that catalog.
fn e153_definition() -> CardDefinition {
    verified_band_e_cards()
        .into_iter()
        .find(|card| card.id == "E153")
        .expect("E153 must be defined in verified_band_e_cards")
}

/// A two-player base set plus E153. E153 is an E-deck occupation, so it stays
/// out of the built-in A/B preset and is appended explicitly here.
fn e153_set() -> CardSet {
    let mut set = verified_basic_card_set(2).expect("two-player base set");
    set.definitions.push(e153_definition());
    set
}

/// Feeding policy returning one fixed plan for the seat under test and the
/// decline-everything plan for everyone else.
struct FixedFeeding {
    seat: usize,
    plan: FeedingPlan,
}

impl HarvestDetailPolicy for FixedFeeding {
    fn plan_feeding(&self, obs: &Observation) -> FeedingPlan {
        if obs.player_id == self.seat {
            return self.plan.clone();
        }
        FeedingPlan::default()
    }
}

fn plan_for(exchange: bool) -> FeedingPlan {
    FeedingPlan {
        e153_stone_exchange: exchange,
        ..Default::default()
    }
}

/// Round-4 harvest fixture built from the real `start_round` path: one worker
/// short of the quota, so a single Day Laborer placement resolves the whole
/// harvest (field phase + feeding) through the public entry point.
fn harvest_fixture() -> Game {
    let config = Config {
        players: 2,
        seed: 7,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards(config, e153_set()).unwrap();
    while game.public.round < 4 {
        game.start_round().unwrap();
    }
    arm_harvest(&mut game);
    game
}

/// Re-arm the "one placement closes the round's harvest" state.
fn arm_harvest(game: &mut Game) {
    game.public.used = BTreeSet::from([Space::Farmland]);
    game.public.workers_placed = game.public.work_quota.clone();
    game.public.workers_placed[0] -= 1;
    game.public.active_player = 0;
    // Plenty of food so the feeding cost never decides what the exchange can
    // afford.
    game.public.players[0].supply.food = 10;
}

/// Move `card_id` from every other zone into seat 0's played area.
fn play_card(game: &mut Game, card_id: &str) {
    for hand in game.cards.hands.iter_mut() {
        hand.retain(|id| id != card_id);
    }
    game.cards.undealt.retain(|id| id != card_id);
    game.public.players[0].played_cards.push(card_id.to_owned());
}

fn day_laborer() -> Action {
    Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    }
}

/// Seat 0's pre-harvest state: the card may or may not be in play, and the
/// stone pile holds `stone`.
fn prepared(card_in_play: bool, stone: u32) -> Game {
    let mut game = harvest_fixture();
    if card_in_play {
        play_card(&mut game, "E153");
    }
    game.public.players[0].supply.stone = stone;
    game
}

/// Run the committed round-4 harvest for a fresh fixture and return seat 0.
///
/// The committed path is required: `Game::preview_harvest` only runs the field
/// phase plus `feed_after_fields`, so it deliberately skips the whole
/// plan-driven feeding-exchange step (a pre-existing limitation that applies
/// equally to A062/C055/C059/C063/D062/D084).
fn committed_seat0(card_in_play: bool, stone: u32, exchange: bool) -> Player {
    let mut game = prepared(card_in_play, stone);
    let policy = FixedFeeding {
        seat: 0,
        plan: plan_for(exchange),
    };
    game.apply_with_harvest_policy(day_laborer(), &policy)
        .expect("the round-4 harvest must complete");
    game.public.players[0].clone()
}

fn commit(game: &mut Game, exchange: bool) {
    let policy = FixedFeeding {
        seat: 0,
        plan: plan_for(exchange),
    };
    game.apply_with_harvest_policy(day_laborer(), &policy)
        .expect("the harvest must complete");
}

#[test]
fn e153_is_in_the_band_e_catalog_with_the_frozen_exchange_shape() {
    let definition = e153_definition();
    assert_eq!(definition.kind, CardKind::Occupation);
    assert_eq!(definition.cost, vec![]);
    assert_eq!(definition.points, 0);
    assert_eq!(definition.effects.len(), 1);

    let effect = &definition.effects[0];
    let CardEffect::HarvestFeedingOptionalExchange { options } = effect else {
        panic!("E153 must be a harvest feeding optional exchange");
    };
    assert_eq!(options.len(), 1);

    let option = &options[0];
    assert_eq!(option.give, vec![(Good::Stone, 1)]);
    assert_eq!(option.receive_food, 1);
    assert_eq!(option.receive_points, 1);
    assert!(!option.take_field_grain);
    assert!(!option.receive_animal);
}

/// E153-normal: with the card in play and stone available, the harvest pays
/// exactly one stone for 1 food and 1 bonus point, and leaves printed card
/// points untouched.
#[test]
fn e153_normal_exchanges_one_stone_for_food_and_a_bonus_point() {
    let accepted = committed_seat0(true, 2, true);
    let declined = committed_seat0(true, 2, false);

    assert_eq!(accepted.supply.stone, 1);
    assert_eq!(declined.supply.stone, 2);
    assert_eq!(accepted.supply.food, declined.supply.food + 1);
    assert_eq!(accepted.bonus_points, declined.bonus_points + 1);
    assert_eq!(declined.bonus_points, 0);
    assert_eq!(accepted.bonus_points, 1);
    assert_eq!(accepted.card_points, declined.card_points);
    assert_eq!(accepted.card_points, 0);
}

/// E153-declined and E153-no-stone both resolve to nothing: an unaffordable
/// request behaves exactly like declining (no partial exchange, no error).
#[test]
fn e153_declined_and_unaffordable_resolve_to_nothing() {
    let declined = committed_seat0(true, 2, false);
    let broke_request = committed_seat0(true, 0, true);
    let broke_declined = committed_seat0(true, 0, false);

    assert_eq!(declined.supply.stone, 2);
    assert_eq!(declined.bonus_points, 0);
    assert_eq!(broke_request.supply.stone, 0);
    assert_eq!(broke_request.bonus_points, 0);
    assert_eq!(broke_request.supply.food, broke_declined.supply.food);
    assert_eq!(broke_request.bonus_points, broke_declined.bonus_points);
}

/// Owner-only: without the card in play the flag does nothing at all.
#[test]
fn e153_requires_the_card_in_play() {
    let without_card = committed_seat0(false, 2, true);
    assert_eq!(without_card.supply.stone, 2);
    assert_eq!(without_card.bonus_points, 0);
}

/// Committed harvest: the same deltas survive the real (non-preview) path and
/// the granted bonus point is part of the durable public state.
#[test]
fn e153_committed_harvest_grants_the_point() {
    let mut game = prepared(true, 2);
    commit(&mut game, true);

    let p = &game.public.players[0];
    assert_eq!(p.supply.stone, 1);
    assert_eq!(p.bonus_points, 1);
    assert_eq!(p.card_points, 0);
}

/// Once per harvest: each harvest resolves its own single exchange, never more
/// than one stone within one harvest. This pins the exact point that made the
/// spec `needs_resolution` (whether the exchange repeats within a harvest).
#[test]
fn e153_pays_one_stone_per_harvest_across_two_harvests() {
    let mut game = prepared(true, 10);
    commit(&mut game, true);
    assert_eq!(game.public.players[0].supply.stone, 9);
    assert_eq!(game.public.players[0].bonus_points, 1);

    while game.public.round < 7 {
        game.start_round().unwrap();
    }
    arm_harvest(&mut game);
    game.public.players[0].supply.stone = 10;
    commit(&mut game, true);
    assert_eq!(game.public.players[0].supply.stone, 9);
    assert_eq!(game.public.players[0].bonus_points, 2);
}

/// The granted bonus point lives on the public player ledger, and that ledger
/// round-trips through serde. (`bonus_points` skips serialization only while
/// zero, so a granted point always persists; `card_points` stays untouched.)
///
/// A full `Game::load_json` round trip is deliberately NOT used here: this
/// fixture re-arms the harvest by writing public state directly (advancing
/// rounds, teleporting the card into the played area, topping up supply), and
/// `load_json` verifies a save by replaying the recorded action log from the
/// original deal. That check correctly rejects unreplayed state, so it would
/// test the fixture, not E153.
#[test]
fn e153_bonus_point_persists_in_the_public_player_ledger() {
    let accepted = committed_seat0(true, 1, true);
    assert_eq!(accepted.bonus_points, 1);
    assert_eq!(accepted.card_points, 0);

    let text = serde_json::to_string(&accepted).expect("the player ledger serializes");
    assert!(
        text.contains("bonus_points"),
        "a granted bonus point must be present in the serialized ledger"
    );
    let restored: Player = serde_json::from_str(&text).expect("the player ledger deserializes");
    assert_eq!(restored.bonus_points, 1);
    assert_eq!(restored.card_points, 0);
    assert_eq!(restored.supply.stone, 0);
}

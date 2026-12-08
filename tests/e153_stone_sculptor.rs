//! E153 石の彫刻家 (Stone Sculptor): occupation, no cost, 0 printed points.
//! In the feeding phase of every harvest the owner may exchange exactly 1
//! stone for 1 food and 1 bonus point.
//!
//! Spec: data/bga-card-specs/E153.json (`review.status = bga_checked`).
//! Cases: data/bga-card-tests/E153.json (E153-normal / E153-declined /
//! E153-no-stone).
//!
//! The effect is expressed entirely with the existing
//! `HarvestFeedingOptionalExchange` vocabulary (`give` = 1 stone,
//! `receive_food` = 1, `receive_points` = 1) and executed plan-driven by
//! `harvest::execute_harvest_feeding_exchanges` from
//! `FeedingPlan::e153_stone_exchange`. These tests drive the real
//! `Game::apply_with_harvest_policy` harvest path, so they pin the wiring
//! (plan -> execution -> state), not only the card definition.
//!
//! Every scenario is asserted as a difference between two runs that differ
//! only in the plan flag (or in whether the card is in play). That isolates
//! E153's own contribution from the rest of the harvest (Day Laborer's 2
//! food, the feeding cost, the field phase) without hard-coding any of those
//! numbers, and it never subtracts unsigned values that could underflow.
//!
//! The bonus point must land on `Player::bonus_points` — the ledger
//! `score.rs` reports as its own `bonus_points` category — and never on
//! `card_points`, which is the printed-points ledger the validators
//! cross-check against the played-card set.

use agricola_re_ai::cards::{
    verified_band_e_cards, verified_basic_card_set, CardDefinition, CardEffect, CardKind, CardSet,
    FeedingExchangeOption,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::harvest::{FeedingPlan, HarvestDetailPolicy};
use agricola_re_ai::model::{Config, Game, Good, Observation, Player, Space};
use std::collections::BTreeSet;

/// The production definition, resolved from `verified_band_e_cards` so the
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

/// Feeding policy that returns one fixed plan for the seat under test and the
/// default (decline everything) plan for everyone else.
struct FixedFeeding {
    seat: usize,
    plan: FeedingPlan,
}

impl HarvestDetailPolicy for FixedFeeding {
    fn plan_feeding(&self, obs: &Observation) -> FeedingPlan {
        if obs.player_id == self.seat {
            self.plan.clone()
        } else {
            FeedingPlan::default()
        }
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
    // Plenty of food so the feeding cost itself never decides what the
    // exchange can afford.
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

/// Seat 0's pre-harvest state for a run where the card may or may not be in
/// play and the stone pile holds `stone`.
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
/// phase and `feed_after_fields`, so it deliberately skips the whole
/// plan-driven feeding-exchange step (the same pre-existing limitation applies
/// to A062/C055/C059/C063/D062/D084). Comparing two committed runs that differ
/// only in the plan flag is therefore the honest way to isolate E153.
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

#[test]
fn e153_is_in_the_band_e_catalog_with_the_frozen_exchange_shape() {
    let definition = e153_definition();
    assert_eq!(definition.kind, CardKind::Occupation);
    assert_eq!(definition.cost, vec![]);
    assert_eq!(definition.points, 0);
    assert_eq!(definition.effects.len(), 1, "E153 has exactly one effect");
    let CardEffect::HarvestFeedingOptionalExchange { options } = &definition.effects[0] else {
        panic!("E153 must be a harvest feeding optional exchange");
    };
    assert_eq!(options.len(), 1, "E153 prints a single exchange option");
    let option = &options[0];
    assert_eq!(option.give, vec![(Good::Stone, 1)], "the price is 1 stone");
    assert_eq!(option.receive_food, 1, "the exchange grants 1 food");
    assert_eq!(option.receive_points, 1, "the exchange grants 1 point");
    assert!(!option.take_field_grain, "the stone comes from supply");
    assert!(!option.receive_animal, "no animal is involved");
}

/// E153-normal: with the card in play and stone available, the harvest pays
/// exactly one stone for 1 food and 1 bonus point, and leaves printed card
/// points untouched.
#[test]
fn e153_normal_exchanges_one_stone_for_food_and_a_bonus_point() {
    let with_exchange = committed_seat0(true, 2, true);
    let declined = committed_seat0(true, 2, false);

    assert_eq!(
        with_exchange.supply.stone + 1,
        declined.supply.stone,
        "the exchange pays exactly one stone more than declining"
    );
    assert_eq!(
        with_exchange.supply.food,
        declined.supply.food + 1,
        "the exchange grants exactly one food more than declining"
    );
    assert_eq!(
        with_exchange.bonus_points,
        declined.bonus_points + 1,
        "the exchange grants exactly one bonus point more than declining"
    );
    assert_eq!(
        with_exchange.card_points, declined.card_points,
        "bonus points must not be reported as printed card points"
    );
    assert_eq!(with_exchange.supply.stone, 1, "2 stone in, 1 stone left");
    assert_eq!(declined.bonus_points, 0, "declining grants no point");
}

/// E153-declined and E153-no-stone both resolve to nothing: an unaffordable
/// request behaves exactly like declining (no partial exchange, no error).
#[test]
fn e153_declined_and_unaffordable_resolve_to_nothing() {
    let affordable_decline = committed_seat0(true, 2, false);
    let unaffordable_request = committed_seat0(true, 0, true);
    let unaffordable_decline = committed_seat0(true, 0, false);

    assert_eq!(affordable_decline.supply.stone, 2, "declining pays nothing");
    assert_eq!(affordable_decline.bonus_points, 0);
    assert_eq!(
        unaffordable_request.supply.stone, 0,
        "no stone is taken from an empty pile"
    );
    assert_eq!(
        unaffordable_request.bonus_points, 0,
        "no point without the stone"
    );
    assert_eq!(
        unaffordable_request.supply.food,
        unaffordable_decline.supply.food,
        "an unaffordable request must match declining on food"
    );
    assert_eq!(
        unaffordable_request.bonus_points,
        unaffordable_decline.bonus_points,
        "an unaffordable request must match declining on points"
    );
}

/// Owner-only: without the card in play the flag does nothing at all.
#[test]
fn e153_requires_the_card_in_play() {
    let without_card = committed_seat0(false, 2, true);
    assert_eq!(without_card.supply.stone, 2, "no stone is paid");
    assert_eq!(without_card.bonus_points, 0, "no point is granted");
}

/// Committed harvest: the same deltas survive the real (non-preview) path,
/// and the granted bonus point is part of the durable public state.
#[test]
fn e153_committed_harvest_grants_the_point() {
    let mut game = prepared(true, 2);
    let policy = FixedFeeding {
        seat: 0,
        plan: plan_for(true),
    };
    game.apply_with_harvest_policy(day_laborer(), &policy)
        .expect("the round-4 harvest must complete");

    let p = &game.public.players[0];
    assert_eq!(p.supply.stone, 1, "exactly one stone is exchanged");
    assert_eq!(p.bonus_points, 1, "exactly one bonus point is granted");
    assert_eq!(p.card_points, 0, "no printed card points change");
}

/// Once per harvest: each harvest resolves its own single exchange, never
/// more than one stone within a harvest.
#[test]
fn e153_pays_one_stone_per_harvest_across_two_harvests() {
    let mut game = prepared(true, 10);
    let policy = FixedFeeding {
        seat: 0,
        plan: plan_for(true),
    };

    // First harvest (round 4).
    game.apply_with_harvest_policy(day_laborer(), &policy)
        .expect("round-4 harvest must complete");
    assert_eq!(game.public.players[0].supply.stone, 9);
    assert_eq!(game.public.players[0].bonus_points, 1);

    // Second harvest (round 7).
    while game.public.round < 7 {
        game.start_round().unwrap();
    }
    arm_harvest(&mut game);
    game.public.players[0].supply.stone = 10;
    game.apply_with_harvest_policy(day_laborer(), &policy)
        .expect("round-7 harvest must complete");
    assert_eq!(
        game.public.players[0].supply.stone,
        9,
        "each harvest pays exactly one stone"
    );
    assert_eq!(
        game.public.players[0].bonus_points,
        2,
        "two harvests yield two bonus points in total"
    );
}

/// The granted bonus point lives on the public player ledger, so a save/load
/// round trip neither duplicates nor loses it.
#[test]
fn e153_bonus_point_survives_save_load() {
    let mut game = prepared(true, 1);
    let policy = FixedFeeding {
        seat: 0,
        plan: plan_for(true),
    };
    game.apply_with_harvest_policy(day_laborer(), &policy)
        .expect("the harvest must complete");
    assert_eq!(game.public.players[0].bonus_points, 1);

    let saved = game.save_json().expect("save the game");
    let loaded = Game::load_json(&saved).expect("reload the game");
    assert_eq!(loaded.state_hash(), game.state_hash());
    assert_eq!(loaded.public.players[0].bonus_points, 1);
    assert_eq!(loaded.public.players[0].supply.stone, 0);
}

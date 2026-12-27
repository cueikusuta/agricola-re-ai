//! D149 臨時労働者 (Casual Worker) scenario tests for the implemented
//! definition on `main`.
//!
//! `src/cards/band_d.rs` registers the occupation with a single
//! `OtherPlayerInterruptCard { kind: D149CasualWorker }` effect; the
//! implemented handler is `d149_casual_worker` in
//! `src/other_player_interrupt_t3_ops.rs`.
//! In my own words, the printed effect is: each time another player uses the
//! accumulation space Quarry (石切り場), the owner may either gain 1 food or
//! build 1 stable without paying wood (exclusive choice).
//! The printed text itself stays in the ledger transcription
//! (`data/bga-card-base-ledger.csv`, AGENTS §6); the structured contract is
//! `data/bga-card-specs/D149.json`.
//!
//! `tests/` is a protected path in this change, so the scenarios live here.
//! The registry still classifies `OtherPlayerInterruptCard` as not called from
//! live event dispatch (`registry::has_unwired_gameplay_effect`), so D149
//! stays out of the deal pool and no full-turn engine scenario is claimed
//! here. These tests pin the implemented definition, its trigger gate, the
//! exclusive food-or-stable choice, and the no-effect cases.

use crate::cards::{
    verified_band_d_cards, CardDefinition, CardEffect, CardKind, PostPlayDestination,
};
use crate::model::{Good, Player, Space};
use crate::other_player_interrupt_t3_ops::{
    d149_casual_worker, D149Choice, OtherPlayerInterruptCardKind,
};

const SPEC: &str = include_str!("../../data/bga-card-specs/D149.json");

/// The real D149 definition from the band-D catalog.
fn d149() -> CardDefinition {
    verified_band_d_cards()
        .into_iter()
        .find(|card| card.id == "D149")
        .expect("D149 must be defined in verified_band_d_cards")
}

#[test]
fn d149_definition_matches_the_structured_spec() {
    let card = d149();
    assert_eq!(card.kind, CardKind::Occupation, "D149 is an occupation");
    assert!(card.cost.is_empty(), "the printed cost is none");
    assert_eq!(card.points, 0, "the printed points are 0");
    assert_eq!(card.use_limit, None, "no printed use limit");
    assert_eq!(
        card.effects,
        vec![CardEffect::OtherPlayerInterruptCard {
            kind: OtherPlayerInterruptCardKind::D149CasualWorker,
        }],
        "exactly the Casual Worker interrupt effect, and nothing on play"
    );
    assert_eq!(card.post_play, PostPlayDestination::PlayedArea);

    let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D149 specification JSON");
    assert_eq!(spec["identity"]["kind"], "occupation");
    assert_eq!(spec["identity"]["name_ja"], "臨時労働者");
    assert_eq!(spec["identity"]["name_en"], "Casual Worker");
    assert_eq!(spec["play"]["action"], "occupation");
    assert_eq!(spec["play"]["cost"], serde_json::json!([]));
    assert_eq!(spec["play"]["printed_points"], 0);
    assert_eq!(spec["post_play"]["destination"], "played_area");
    assert_eq!(spec["effects"][0]["trigger"], "after_worker_space");
    assert_eq!(
        spec["effects"][0]["conditions"][0]["predicate"],
        "action_space_name"
    );
    assert_eq!(spec["effects"][0]["optional"], true);
    assert_eq!(spec["effects"][0]["decision_owner"], "owner");
}

#[test]
fn d149_choose_food_on_other_quarry() {
    // Seat 0 owns D149; seat 2 uses Quarry. The owner chooses food and gains
    // exactly 1 food.
    let mut owner = Player::new(0, 0);

    d149_casual_worker(&mut owner, 2, 0, Space::WesternQuarry, D149Choice::Food)
        .expect("gain 1 food on another player's Quarry");
    assert_eq!(owner.supply.get(Good::Food), 1, "owner gained 1 food");
}

#[test]
fn d149_choose_stable_builds_free_stable() {
    // Seat 0 owns D149; seat 2 uses Quarry. The owner chooses a stable and
    // builds 1 stable without paying wood.
    let mut owner = Player::new(0, 0);
    // Cell 1 is an empty farm cell (cells 0 and 5 are rooms).
    assert_eq!(owner.farm[1].tile, crate::model::Tile::Empty);
    assert!(!owner.farm[1].stable);

    d149_casual_worker(&mut owner, 2, 0, Space::EasternQuarry, D149Choice::Stable)
        .expect("build 1 stable without paying wood");
    assert!(owner.farm[1].stable, "1 stable built on an empty cell");
}

#[test]
fn d149_rejects_self_use_and_other_action() {
    let mut owner = Player::new(0, 0);

    // Self use never fires (printed text says 他のプレイヤー).
    assert!(
        d149_casual_worker(&mut owner, 0, 0, Space::WesternQuarry, D149Choice::Food).is_err(),
        "owner's own Quarry does not trigger"
    );
    // Wrong space never fires.
    assert!(
        d149_casual_worker(&mut owner, 2, 0, Space::DayLaborer, D149Choice::Food).is_err(),
        "Day Laborer does not trigger D149"
    );
    assert_eq!(
        owner.supply.get(Good::Food),
        0,
        "no gain on rejected trigger"
    );
    assert!(!owner.farm[1].stable, "no stable on rejected trigger");
}

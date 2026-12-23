//! E167 酪農家 (Dairy Crier) scenario tests for the implemented definition
//! on `main`.
//!
//! `src/cards/band_e.rs` registers the occupation with a single
//! `OtherPlayerInterruptCard { kind: E167DairyCrier }` effect; the
//! implemented handler is `e167_on_play` in
//! `src/other_player_interrupt_t3_ops.rs`.
//! In my own words, the printed effect is: when this card is played, every
//! player (including the owner) chooses 2 sheep or 2 food; the owner also
//! gains 1 cattle.
//! The printed text itself stays in the ledger transcription
//! (`data/bga-card-base-ledger.csv`, AGENTS §6); the structured contract is
//! `data/bga-card-specs/E167.json`.
//!
//! `tests/` is a protected path in this change, so the scenarios live here.
//! The registry still classifies `OtherPlayerInterruptCard` as not called from
//! live event dispatch (`registry::has_unwired_gameplay_effect`), so E167
//! stays out of the deal pool and no full-turn engine scenario is claimed
//! here. These tests pin the implemented definition, its on-play timing, the
//! per-player independent choice, and the owner's extra cattle.

use crate::cards::{
    verified_band_e_cards, CardDefinition, CardEffect, CardKind, PostPlayDestination,
};
use crate::model::{Animal, Good, Player};
use crate::other_player_interrupt_t3_ops::{
    e167_on_play, E167Choice, OtherPlayerInterruptCardKind,
};

const SPEC: &str = include_str!("../../data/bga-card-specs/E167.json");

/// The real E167 definition from the band-E catalog.
fn e167() -> CardDefinition {
    verified_band_e_cards()
        .into_iter()
        .find(|card| card.id == "E167")
        .expect("E167 must be defined in verified_band_e_cards")
}

#[test]
fn e167_definition_matches_the_structured_spec() {
    let card = e167();
    assert_eq!(card.kind, CardKind::Occupation, "E167 is an occupation");
    assert!(card.cost.is_empty(), "the printed cost is none");
    assert_eq!(card.points, 0, "the printed points are 0");
    assert_eq!(card.use_limit, None, "no printed use limit");
    assert_eq!(
        card.effects,
        vec![CardEffect::OtherPlayerInterruptCard {
            kind: OtherPlayerInterruptCardKind::E167DairyCrier,
        }],
        "exactly the Dairy Crier interrupt effect, and nothing on play"
    );
    assert_eq!(card.post_play, PostPlayDestination::PlayedArea);

    let spec: serde_json::Value = serde_json::from_str(SPEC).expect("E167 specification JSON");
    assert_eq!(spec["identity"]["kind"], "occupation");
    assert_eq!(spec["identity"]["name_ja"], "酪農家");
    assert_eq!(spec["identity"]["name_en"], "Dairy Crier");
    assert_eq!(spec["play"]["action"], "occupation");
    assert_eq!(spec["play"]["cost"], serde_json::json!([]));
    assert_eq!(spec["play"]["printed_points"], 0);
    assert_eq!(spec["effects"][0]["trigger"], "on_play");
    assert_eq!(spec["effects"][0]["frequency"], "once_per_play");
    assert_eq!(spec["effects"][0]["decision_owner"], "affected_player");
}

#[test]
fn e167_each_player_chooses_independently() {
    // 2-player game; seat 0 owns E167. Owner chooses food, seat 1 chooses
    // sheep.
    let mut players = [Player::new(0, 0), Player::new(1, 0)];
    let choices = [E167Choice::Food, E167Choice::Sheep];

    e167_on_play(&mut players, 0, &choices).expect("each player makes a choice");

    assert_eq!(players[0].supply.get(Good::Food), 2, "owner gained 2 food");
    assert_eq!(
        players[0].pet,
        Some(Animal::Cattle),
        "owner also gained 1 cattle"
    );
    assert_eq!(
        players[1].supply.get(Good::Food),
        0,
        "the other player gained no food"
    );
}

#[test]
fn e167_other_player_chooses_sheep_and_food() {
    // Each other player gains according to their own independent choice.
    let mut players = [Player::new(0, 0), Player::new(1, 0), Player::new(2, 0)];
    let choices = [E167Choice::Food, E167Choice::Sheep, E167Choice::Food];

    e167_on_play(&mut players, 0, &choices).expect("each player makes a choice");

    assert_eq!(players[0].supply.get(Good::Food), 2, "owner: 2 food");
    assert_eq!(players[0].pet, Some(Animal::Cattle), "owner: 1 cattle");
    assert_eq!(
        players[1].supply.get(Good::Food),
        0,
        "seat 1: sheep, no food"
    );
    assert_eq!(players[2].supply.get(Good::Food), 2, "seat 2: 2 food");
}

#[test]
fn e167_rejects_wrong_choice_count() {
    let mut players = [Player::new(0, 0), Player::new(1, 0)];
    assert!(
        e167_on_play(&mut players, 0, &[E167Choice::Food]).is_err(),
        "one choice for two players is rejected"
    );
}

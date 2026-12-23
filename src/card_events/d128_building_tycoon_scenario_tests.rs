//! D128 建設の獅子 (Building Tycoon) scenario tests for the implemented
//! definition on `main`.
//!
//! `src/cards/band_d.rs` registers the occupation with a single
//! `OtherPlayerInterruptCard { kind: D128BuildingTycoon }` effect; the
//! implemented handler is `d128_build_room` in
//! `src/other_player_interrupt_t3_ops.rs`.
//! In my own words, the printed effect is: each time another player builds
//! 1+ rooms, the owner may pay that player 1 food to immediately build
//! exactly 1 room (the normal room construction cost is still paid by the
//! owner).
//! The printed text itself stays in the ledger transcription
//! (`data/bga-card-base-ledger.csv`, AGENTS §6); the structured contract is
//! `data/bga-card-specs/D128.json`.
//!
//! `tests/` is a protected path in this change, so the scenarios live here.
//! The registry still classifies `OtherPlayerInterruptCard` as not called from
//! live event dispatch (`registry::has_unwired_gameplay_effect`), so D128
//! stays out of the deal pool and no full-turn engine scenario is claimed
//! here. These tests pin the implemented definition, its trigger gate, the
//! inter-player food payment, and the exactly-one-room build.

use crate::cards::{
    verified_band_d_cards, CardDefinition, CardEffect, CardKind, PostPlayDestination,
};
use crate::model::{Good, House, Player, Space, Tile};
use crate::other_player_interrupt_t3_ops::{d128_build_room, OtherPlayerInterruptCardKind};

const SPEC: &str = include_str!("../../data/bga-card-specs/D128.json");

/// The real D128 definition from the band-D catalog.
fn d128() -> CardDefinition {
    verified_band_d_cards()
        .into_iter()
        .find(|card| card.id == "D128")
        .expect("D128 must be defined in verified_band_d_cards")
}

#[test]
fn d128_definition_matches_the_structured_spec() {
    let card = d128();
    assert_eq!(card.kind, CardKind::Occupation, "D128 is an occupation");
    assert!(card.cost.is_empty(), "the printed cost is none");
    assert_eq!(card.points, 0, "the printed points are 0");
    assert_eq!(card.use_limit, None, "no printed use limit");
    assert_eq!(
        card.effects,
        vec![CardEffect::OtherPlayerInterruptCard {
            kind: OtherPlayerInterruptCardKind::D128BuildingTycoon,
        }],
        "exactly the Building Tycoon interrupt effect, and nothing on play"
    );
    assert_eq!(card.post_play, PostPlayDestination::PlayedArea);

    let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D128 specification JSON");
    assert_eq!(spec["identity"]["kind"], "occupation");
    assert_eq!(spec["identity"]["name_ja"], "建設の獅子");
    assert_eq!(spec["identity"]["name_en"], "Building Tycoon");
    assert_eq!(spec["play"]["action"], "occupation");
    assert_eq!(spec["play"]["cost"], serde_json::json!([]));
    assert_eq!(spec["play"]["printed_points"], 0);
    assert_eq!(spec["post_play"]["destination"], "played_area");
    assert_eq!(spec["effects"][0]["trigger"], "after_room_construction");
    assert_eq!(
        spec["effects"][0]["conditions"][0]["predicate"],
        "other_player_only"
    );
    assert_eq!(spec["effects"][0]["optional"], true);
    assert_eq!(spec["effects"][0]["decision_owner"], "owner");
}

#[test]
fn d128_pays_food_to_actor_and_builds_exactly_one_room() {
    // Seat 0 owns D128 (wood house); seat 1 builds rooms. The owner pays
    // seat 1 exactly 1 food and builds exactly 1 room at the normal cost
    // (wood house: 5 wood + 2 reed).
    let mut owner = Player::new(0, 1);
    owner.supply.set(Good::Wood, 5);
    owner.supply.set(Good::Reed, 2);
    owner.house = House::Wood;
    // Cells 0 and 5 are rooms; cell 1 is an empty farm cell.
    assert_eq!(owner.farm[1].tile, Tile::Empty);
    assert!(!owner.farm[1].stable);

    let mut actor = Player::new(1, 0);

    let cell = d128_build_room(&mut owner, &mut actor, 0, 1, 1)
        .expect("build exactly 1 room for 1 food paid to the actor");
    assert_eq!(cell, 1);
    assert_eq!(owner.farm[1].tile, Tile::Room, "exactly 1 room built");
    assert_eq!(
        owner.supply.get(Good::Food),
        0,
        "owner paid 1 food to the actor"
    );
    assert_eq!(
        owner.supply.get(Good::Wood),
        0,
        "owner paid the normal wood cost"
    );
    assert_eq!(
        owner.supply.get(Good::Reed),
        0,
        "owner paid the normal reed cost"
    );
    assert_eq!(
        actor.supply.get(Good::Food),
        1,
        "the acting player received 1 food"
    );
}

#[test]
fn d128_rejects_self_use_and_unaffordable() {
    let mut owner = Player::new(0, 1);
    owner.supply.set(Good::Food, 1);
    // Wood 4 is below the 5-wood room cost, so the build is unaffordable.
    owner.supply.set(Good::Wood, 4);
    owner.supply.set(Good::Reed, 2);
    let mut actor = Player::new(1, 0);

    // Self use never fires (printed text says 他のプレイヤー).
    assert!(
        d128_build_room(&mut owner, &mut actor, 0, 0, 1).is_err(),
        "owner's own room build does not trigger"
    );
    assert_eq!(
        actor.supply.get(Good::Food),
        0,
        "no food transfer on self use"
    );

    // Unaffordable room cost is refused atomically: no transfer, no room.
    actor.supply.set(Good::Food, 0);
    assert!(
        d128_build_room(&mut owner, &mut actor, 0, 1, 1).is_err(),
        "owner cannot afford the room cost"
    );
    assert_eq!(
        actor.supply.get(Good::Food),
        0,
        "no payment on unaffordable build"
    );
    assert_eq!(owner.farm[1].tile, Tile::Empty, "no room built on refusal");
}

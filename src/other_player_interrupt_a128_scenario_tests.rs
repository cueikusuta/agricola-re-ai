//! A128 岸辺の建築士 (Riparian Builder) scenario tests for the implemented
//! definition on `main`.
//!
//! `src/cards/band_a.rs` registers the occupation with a single
//! `OtherPlayerInterruptCard { kind: A128ShoreArchitect }` effect; the
//! implemented handler is `a128_build_discounted_room` in
//! `src/other_player_interrupt_t3_ops.rs` (with the shared cost table
//! `riparian_builder_room_cost` in `src/other_player_interrupt_ops.rs`).
//! In my own words, the printed effect is: whenever another player uses the
//! Reed accumulation space, the owner may build one room, paying 1 less clay
//! for a clay room or 2 less stone for a stone room; wood rooms keep the full
//! price. The printed text itself stays in the ledger transcription
//! (`data/bga-card-base-ledger.csv`, AGENTS §6); the structured contract is
//! `data/bga-card-specs/A128.json`.
//!
//! `tests/` is a protected path in this change, so the scenarios live here
//! (placement precedent: A095, `src/card_events/a095_angler_scenario_tests.rs`).
//!
//! The live after-worker optional tail now opens the owner's cell-choice /
//! decline offer when another seat uses Reed Bank
//! (`dispatch_a128_riparian_builder_offer`); the full-turn engine scenarios
//! live in `other_player_interrupt_a128_engine_scenario_tests`. A128 still
//! stays out of every dealt pool: it is deliberately absent from the
//! live-dispatch allowlist in `registry::has_unwired_gameplay_effect`, so
//! pool inclusion remains a separate decision. These tests pin the
//! implemented definition, its trigger gates, the target-scope boundaries,
//! the payment, and the per-use timing of the handler the definition
//! dispatches to.

use crate::cards::{
    verified_band_a_cards, CardDefinition, CardEffect, CardKind, PostPlayDestination,
};
use crate::model::{Good, House, Pasture, Player, Space, Supply, Tile};
use crate::other_player_interrupt_ops::{
    apply_riparian_builder_interrupt, riparian_builder_room_cost, InterruptError, RoomBuildMaterial,
};
use crate::other_player_interrupt_t3_ops::{
    a128_build_discounted_room, OtherPlayerInterruptCardKind,
};

const SPEC: &str = include_str!("../data/bga-card-specs/A128.json");

/// The real A128 definition from the band-A catalog.
fn a128() -> CardDefinition {
    verified_band_a_cards()
        .into_iter()
        .find(|card| card.id == "A128")
        .expect("A128 must be defined in verified_band_a_cards")
}

/// A wooden-house owner with the two starting rooms (cells 0 and 5) and an
/// empty purse.
fn shore_owner() -> Player {
    Player::new(0, 0)
}

fn room_count(player: &Player) -> usize {
    player.farm.iter().filter(|c| c.tile == Tile::Room).count()
}

#[test]
fn a128_definition_matches_the_structured_spec() {
    let card = a128();
    assert_eq!(card.kind, CardKind::Occupation, "A128 is an occupation");
    assert!(card.cost.is_empty(), "the printed cost is none");
    assert_eq!(card.points, 0, "the printed points are 0");
    assert_eq!(card.use_limit, None, "no printed use limit");
    assert!(
        !card
            .effects
            .iter()
            .any(|effect| matches!(effect, CardEffect::Prerequisite { .. })),
        "the spec records no play prerequisite"
    );
    assert_eq!(
        card.effects,
        vec![CardEffect::OtherPlayerInterruptCard {
            kind: OtherPlayerInterruptCardKind::A128ShoreArchitect,
        }],
        "exactly the Reed-Bank interrupt effect, and nothing on play"
    );
    assert_eq!(card.post_play, PostPlayDestination::PlayedArea);

    let spec: serde_json::Value = serde_json::from_str(SPEC).expect("A128 specification JSON");
    assert_eq!(spec["identity"]["kind"], "occupation");
    assert_eq!(spec["play"]["action"], "occupation");
    assert_eq!(spec["play"]["cost"], serde_json::json!([]));
    assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
    assert_eq!(spec["play"]["printed_points"], 0);
    assert_eq!(spec["post_play"]["destination"], "played_area");
    assert_eq!(spec["effects"][0]["trigger"], "after_worker_space");
    assert_eq!(
        spec["effects"][0]["conditions"][0]["params"]["space"],
        "reed_bank"
    );
    assert_eq!(
        spec["effects"][0]["conditions"][1]["predicate"],
        "other_player_only"
    );
    assert_eq!(
        spec["effects"][0]["steps"][0]["params"]["kind"],
        "build_room_with_discount"
    );
    assert_eq!(
        spec["effects"][0]["steps"][0]["params"]["discount"],
        serde_json::json!({"clay": 1, "stone": 2})
    );
    assert!(
        spec["effects"][0]["optional"].as_bool().unwrap_or(false),
        "the interrupt is optional for the owner"
    );
    assert_eq!(spec["effects"][0]["frequency"], "every_use");
    assert_eq!(spec["effects"][0]["decision_owner"], "owner");
    // 2-player ineligibility is pool metadata (`bga.eligibility`), not a play
    // prerequisite: the spec and the definition agree on an empty prerequisite
    // list, and the registry filters the pool by `eligibility_at(players)`.
    assert_eq!(spec["bga"]["eligibility"]["2"], "no");
}

#[test]
fn a128_fires_for_a_clay_house_when_another_player_uses_reed_bank() {
    // Contract `A128-normal`: another player uses Reed Bank.
    let mut owner = shore_owner();
    owner.house = House::Clay;
    owner.supply.set(Good::Clay, 4);
    owner.supply.set(Good::Reed, 2);

    let cell = a128_build_discounted_room(&mut owner, 1, 0, Space::ReedBank)
        .expect("the clay room must be buildable");
    assert_eq!(owner.farm[cell].tile, Tile::Room, "the room was placed");
    assert_eq!(
        room_count(&owner),
        3,
        "one room was added to the two starting rooms"
    );
    assert_eq!(
        owner.supply.get(Good::Clay),
        0,
        "4 clay = the 5-clay price minus the printed 1"
    );
    assert_eq!(
        owner.supply.get(Good::Reed),
        0,
        "the 2 reed are paid in full"
    );
}

#[test]
fn a128_stone_house_pays_three_stone_with_the_two_stone_discount() {
    // Contract `A128-stone-discount`: the printed stone discount is 2.
    let mut owner = shore_owner();
    owner.house = House::Stone;
    owner.supply.set(Good::Stone, 3);
    owner.supply.set(Good::Reed, 2);

    let cell = a128_build_discounted_room(&mut owner, 1, 0, Space::ReedBank)
        .expect("the stone room must be buildable");
    assert_eq!(owner.farm[cell].tile, Tile::Room, "the room was placed");
    assert_eq!(
        owner.supply.get(Good::Stone),
        0,
        "3 stone = the 5-stone price minus the printed 2"
    );
    assert_eq!(
        owner.supply.get(Good::Reed),
        0,
        "the 2 reed are paid in full"
    );
}

#[test]
fn a128_wood_house_pays_the_full_price_without_a_discount() {
    // Contract `A128-wood-no-discount`: the printed discount names clay and
    // stone only, so 4 wood must be refused and 5 wood must be paid.
    let mut owner = shore_owner();
    owner.supply.set(Good::Wood, 4);
    owner.supply.set(Good::Reed, 2);
    assert!(
        a128_build_discounted_room(&mut owner, 1, 0, Space::ReedBank).is_err(),
        "a wood room is never discounted, so 4 wood must be refused"
    );
    assert_eq!(room_count(&owner), 2, "no room was built");
    assert_eq!(owner.supply.get(Good::Wood), 4, "nothing was paid");

    owner.supply.set(Good::Wood, 5);
    let cell = a128_build_discounted_room(&mut owner, 1, 0, Space::ReedBank)
        .expect("the wood room must be buildable at full price");
    assert_eq!(owner.farm[cell].tile, Tile::Room, "the room was placed");
    assert_eq!(
        owner.supply.get(Good::Wood),
        0,
        "wood keeps the full 5-wood price"
    );
    assert_eq!(
        owner.supply.get(Good::Reed),
        0,
        "the 2 reed are paid in full"
    );
}

#[test]
fn a128_does_not_fire_when_the_owner_uses_reed_bank_itself() {
    // Contract `A128-not-triggered`: the printed trigger names other players.
    let mut owner = shore_owner();
    owner.house = House::Clay;
    owner.supply.set(Good::Clay, 4);
    owner.supply.set(Good::Reed, 2);

    assert!(
        a128_build_discounted_room(&mut owner, 0, 0, Space::ReedBank).is_err(),
        "the owner's own Reed Bank use must not trigger the interrupt"
    );
    assert_eq!(room_count(&owner), 2, "no room was built");
    assert_eq!(owner.supply.get(Good::Clay), 4, "nothing was paid");
    assert_eq!(owner.supply.get(Good::Reed), 2, "nothing was paid");
}

#[test]
fn a128_does_not_fire_for_any_space_other_than_reed_bank() {
    for space in [Space::Forest, Space::Farmland, Space::DayLaborer] {
        let mut owner = shore_owner();
        owner.house = House::Clay;
        owner.supply.set(Good::Clay, 4);
        owner.supply.set(Good::Reed, 2);

        assert!(
            a128_build_discounted_room(&mut owner, 1, 0, space).is_err(),
            "{space:?} must not trigger the Reed Bank interrupt"
        );
        assert_eq!(room_count(&owner), 2, "{space:?} built no room");
        assert_eq!(owner.supply.get(Good::Clay), 4, "{space:?} paid nothing");
        assert_eq!(owner.supply.get(Good::Reed), 2, "{space:?} paid nothing");
    }
}

#[test]
fn a128_requires_an_orthogonally_adjacent_empty_site_and_pays_nothing_without_one() {
    // No room at all: no farm cell can be orthogonally adjacent to one.
    let mut owner = shore_owner();
    for cell in &mut owner.farm {
        cell.tile = Tile::Empty;
    }
    owner.supply.set(Good::Clay, 4);
    owner.supply.set(Good::Reed, 2);
    assert!(
        a128_build_discounted_room(&mut owner, 1, 0, Space::ReedBank).is_err(),
        "a farm with no rooms has no adjacent build site"
    );
    assert_eq!(
        owner.supply.get(Good::Clay),
        4,
        "no payment before placement"
    );
    assert_eq!(
        owner.supply.get(Good::Reed),
        2,
        "no payment before placement"
    );

    // Rooms exist, but every orthogonally adjacent empty cell (1, 6 and 10)
    // carries a stable, so no legal site remains.
    let mut owner = shore_owner();
    for idx in [1usize, 6, 10] {
        owner.farm[idx].stable = true;
    }
    owner.supply.set(Good::Clay, 4);
    owner.supply.set(Good::Reed, 2);
    assert!(
        a128_build_discounted_room(&mut owner, 1, 0, Space::ReedBank).is_err(),
        "stable-occupied neighbours are not build sites"
    );
    assert_eq!(room_count(&owner), 2, "no room was built");
    assert_eq!(
        owner.supply.get(Good::Clay),
        4,
        "no payment before placement"
    );
    assert_eq!(
        owner.supply.get(Good::Reed),
        2,
        "no payment before placement"
    );
}

#[test]
fn a128_skips_stable_and_pasture_blocked_sites_and_still_builds() {
    // The first site (cell 1, right of the starting room) carries a stable,
    // the second (cell 6) sits inside a pasture, so the room lands on cell 10
    // below the starting room.
    let mut owner = shore_owner();
    owner.house = House::Clay;
    owner.farm[1].stable = true;
    owner.pastures.push(Pasture {
        id: 0,
        cells: vec![6],
        animal: None,
        quantity: 0,
    });
    owner.supply.set(Good::Clay, 4);
    owner.supply.set(Good::Reed, 2);

    let cell = a128_build_discounted_room(&mut owner, 1, 0, Space::ReedBank)
        .expect("a valid site remains further down");
    assert_eq!(cell, 10, "blocked sites are skipped in scan order");
    assert_eq!(owner.farm[cell].tile, Tile::Room, "the room was placed");
    assert_eq!(owner.supply.get(Good::Clay), 0, "the clay was paid");
    assert_eq!(owner.supply.get(Good::Reed), 0, "the reed were paid");
}

#[test]
fn a128_payment_is_atomic_when_one_resource_is_missing() {
    // Contract `A128-insufficient-resource`: enough clay, one reed short.
    let mut owner = shore_owner();
    owner.house = House::Clay;
    owner.supply.set(Good::Clay, 4);
    owner.supply.set(Good::Reed, 1);
    assert!(
        a128_build_discounted_room(&mut owner, 1, 0, Space::ReedBank).is_err(),
        "a short reed payment must refuse the whole build"
    );
    assert_eq!(room_count(&owner), 2, "no room was built");
    assert_eq!(
        owner.supply.get(Good::Clay),
        4,
        "the clay was not partially paid"
    );
    assert_eq!(owner.supply.get(Good::Reed), 1, "no reed was consumed");

    // One clay short with both reed present: the reed must not be consumed.
    let mut owner = shore_owner();
    owner.house = House::Clay;
    owner.supply.set(Good::Clay, 3);
    owner.supply.set(Good::Reed, 2);
    assert!(a128_build_discounted_room(&mut owner, 1, 0, Space::ReedBank).is_err());
    assert_eq!(room_count(&owner), 2, "no room was built");
    assert_eq!(owner.supply.get(Good::Clay), 3, "no clay was consumed");
    assert_eq!(
        owner.supply.get(Good::Reed),
        2,
        "the reed was not partially paid"
    );

    // Stone house one stone short: same atomic refusal.
    let mut owner = shore_owner();
    owner.house = House::Stone;
    owner.supply.set(Good::Stone, 2);
    owner.supply.set(Good::Reed, 2);
    assert!(a128_build_discounted_room(&mut owner, 1, 0, Space::ReedBank).is_err());
    assert_eq!(room_count(&owner), 2, "no room was built");
    assert_eq!(owner.supply.get(Good::Stone), 2, "no stone was consumed");
    assert_eq!(owner.supply.get(Good::Reed), 2, "no reed was consumed");
}

#[test]
fn a128_builds_one_room_on_each_later_use_at_the_price_of_that_moment() {
    // Contract `A128-every-use-repeat`: the printed "each time" frequency has
    // no once-per-game cap, and the discount is evaluated against the house
    // at each trigger, not against the house when the card was played.
    let mut owner = shore_owner();
    owner.house = House::Clay;
    owner.supply.set(Good::Clay, 4);
    owner.supply.set(Good::Reed, 4);

    let first = a128_build_discounted_room(&mut owner, 1, 0, Space::ReedBank)
        .expect("the first use builds a discounted clay room");
    assert_eq!(first, 1, "the room lands next to the starting room");
    assert_eq!(
        owner.supply.get(Good::Clay),
        0,
        "the clay house paid 4 clay"
    );
    assert_eq!(owner.supply.get(Good::Reed), 2, "and 2 of the 4 reed");

    // The owner renovates to stone between two other-player uses.
    owner.house = House::Stone;
    owner.supply.set(Good::Stone, 3);

    let second = a128_build_discounted_room(&mut owner, 1, 0, Space::ReedBank)
        .expect("the second use builds a discounted stone room");
    assert_eq!(second, 2, "the new room is adjacent to the first one");
    assert_eq!(room_count(&owner), 4, "each use adds exactly one room");
    assert_eq!(
        owner.supply.get(Good::Stone),
        0,
        "the stone house paid 3 stone"
    );
    assert_eq!(owner.supply.get(Good::Reed), 0, "and 2 more reed");
}

#[test]
fn a128_shared_cost_table_keeps_wood_at_full_price_and_refuses_short_payments() {
    // The shared domain primitive carries the same material table the
    // definition's handler uses (already asserted for clay/stone in the
    // protected `tests/other_player_interrupt_ops.rs`; wood was not).
    assert_eq!(
        riparian_builder_room_cost(RoomBuildMaterial::Wood),
        vec![(Good::Wood, 5), (Good::Reed, 2)],
        "wood rooms get no discount in the shared cost table either"
    );
    assert_eq!(
        riparian_builder_room_cost(RoomBuildMaterial::Clay),
        vec![(Good::Clay, 4), (Good::Reed, 2)]
    );
    assert_eq!(
        riparian_builder_room_cost(RoomBuildMaterial::Stone),
        vec![(Good::Stone, 3), (Good::Reed, 2)]
    );

    // One reed short: the bundle payment must consume nothing at all.
    let mut supply = Supply::default();
    supply.set(Good::Clay, 4);
    supply.set(Good::Reed, 1);
    assert_eq!(
        apply_riparian_builder_interrupt(&mut supply, 1, 0, RoomBuildMaterial::Clay),
        Err(InterruptError::InsufficientResource {
            good: Good::Reed,
            required: 2,
            available: 1,
        })
    );
    assert_eq!(supply.get(Good::Clay), 4, "the clay was not partially paid");
    assert_eq!(supply.get(Good::Reed), 1, "no reed was consumed");
}

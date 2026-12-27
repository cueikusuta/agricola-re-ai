//! C167 家畜買い取り人 (Cattle Buyer) scenario tests for the implemented
//! definition on `main`.
//!
//! `src/cards/band_c.rs` registers the occupation with a single
//! `OtherPlayerInterruptCard { kind: C167CattleBuyer }` effect; the
//! implemented handler is `c167_buy_animal` in
//! `src/other_player_interrupt_t3_ops.rs`.
//! In my own words, the printed effect is: whenever another player uses the
//! action space Fencing (柵の建設), the owner may buy exactly 1 animal
//! (sheep/boar/cattle) from the common stock for 1/2/2 food. The animal is
//! housed through the standard placement path (pastures, stables, pet slot;
//! overflow discarded).
//! The printed text itself stays in the ledger transcription
//! (`data/bga-card-base-ledger.csv`, AGENTS §6); the structured contract is
//! `data/bga-card-specs/C167.json`.
//!
//! `tests/` is a protected path in this change, so the scenarios live here.
//! The registry still classifies `OtherPlayerInterruptCard` as not called from
//! live event dispatch (`registry::has_unwired_gameplay_effect`), so C167
//! stays out of the deal pool and no full-turn engine scenario is claimed
//! here. These tests pin the implemented definition, its trigger gates, the
//! per-animal food cost, and the atomic refusal when the owner cannot pay.

use crate::cards::{
    verified_band_c_cards, CardDefinition, CardEffect, CardKind, PostPlayDestination,
};
use crate::model::{Animal, Good, Player, Space};
use crate::other_player_interrupt_t3_ops::{c167_buy_animal, OtherPlayerInterruptCardKind};

const SPEC: &str = include_str!("../../data/bga-card-specs/C167.json");

/// The real C167 definition from the band-C catalog.
fn c167() -> CardDefinition {
    verified_band_c_cards()
        .into_iter()
        .find(|card| card.id == "C167")
        .expect("C167 must be defined in verified_band_c_cards")
}

#[test]
fn c167_definition_matches_the_structured_spec() {
    let card = c167();
    assert_eq!(card.kind, CardKind::Occupation, "C167 is an occupation");
    assert!(card.cost.is_empty(), "the printed cost is none");
    assert_eq!(card.points, 0, "the printed points are 0");
    assert_eq!(card.use_limit, None, "no printed use limit");
    assert_eq!(
        card.effects,
        vec![CardEffect::OtherPlayerInterruptCard {
            kind: OtherPlayerInterruptCardKind::C167CattleBuyer,
        }],
        "exactly the Cattle Buyer interrupt effect, and nothing on play"
    );
    assert_eq!(card.post_play, PostPlayDestination::PlayedArea);

    let spec: serde_json::Value = serde_json::from_str(SPEC).expect("C167 specification JSON");
    assert_eq!(spec["identity"]["kind"], "occupation");
    assert_eq!(spec["identity"]["name_ja"], "家畜買い取り人");
    assert_eq!(spec["identity"]["name_en"], "Cattle Buyer");
    assert_eq!(spec["play"]["action"], "occupation");
    assert_eq!(spec["play"]["cost"], serde_json::json!([]));
    assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
    assert_eq!(spec["play"]["printed_points"], 0);
    assert_eq!(spec["post_play"]["destination"], "played_area");
    assert_eq!(spec["effects"][0]["trigger"], "after_worker_space");
    assert_eq!(
        spec["effects"][0]["conditions"][0]["predicate"],
        "action_space_name"
    );
    assert_eq!(
        spec["effects"][0]["conditions"][0]["params"]["space"],
        "fencing"
    );
    assert_eq!(
        spec["effects"][0]["conditions"][1]["predicate"],
        "other_player_only"
    );
    assert_eq!(spec["effects"][0]["optional"], true);
    assert_eq!(spec["effects"][0]["decision_owner"], "owner");
}

#[test]
fn c167_buys_sheep_for_one_food_on_other_fencing() {
    // Seat 0 owns C167; seat 1 uses Fencing. The owner buys exactly 1 sheep
    // for 1 food from the common stock.
    let mut owner = Player::new(0, 1);
    owner.supply.set(Good::Food, 1);

    let gained = c167_buy_animal(&mut owner, 1, 0, Space::Fencing, Animal::Sheep)
        .expect("buy 1 sheep for 1 food on another player's Fencing");
    assert_eq!(gained, Animal::Sheep);
    assert_eq!(owner.supply.get(Good::Food), 0, "owner paid 1 food");
    assert_eq!(
        owner.pet,
        Some(Animal::Sheep),
        "the sheep is housed in the pet slot"
    );
}

#[test]
fn c167_boar_and_cattle_cost_two_food_each() {
    for (animal, cost) in [(Animal::Boar, 2u32), (Animal::Cattle, 2)] {
        let mut owner = Player::new(0, cost);
        c167_buy_animal(&mut owner, 1, 0, Space::Fencing, animal)
            .unwrap_or_else(|e| panic!("buy {animal:?} for {cost} food: {e}"));
        assert_eq!(
            owner.supply.get(Good::Food),
            0,
            "owner paid {cost} food for {animal:?}"
        );
    }
}

#[test]
fn c167_rejects_self_use_wrong_space_and_unaffordable() {
    let mut owner = Player::new(0, 1);
    owner.supply.set(Good::Food, 1);

    // Self use never fires (printed text says ほかのプレイヤー).
    assert!(
        c167_buy_animal(&mut owner, 0, 0, Space::Fencing, Animal::Sheep).is_err(),
        "owner's own Fencing does not trigger"
    );
    assert_eq!(
        owner.supply.get(Good::Food),
        1,
        "no payment on rejected trigger"
    );

    // Wrong space never fires, no payment.
    assert!(
        c167_buy_animal(&mut owner, 1, 0, Space::WesternQuarry, Animal::Sheep).is_err(),
        "Quarry does not trigger C167"
    );
    assert_eq!(owner.supply.get(Good::Food), 1, "no payment on wrong space");

    // Unaffordable purchase is atomically refused: no payment, no animal.
    assert!(
        c167_buy_animal(&mut owner, 1, 0, Space::Fencing, Animal::Cattle).is_err(),
        "2 cattle food is unaffordable with 1 food"
    );
    assert_eq!(owner.supply.get(Good::Food), 1, "no partial purchase");
}

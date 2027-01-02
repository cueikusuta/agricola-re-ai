//! D161 キャベツ買い (Cabbage Buyer) scenario tests for the implemented
//! definition on `main`.
//!
//! `src/cards/band_d.rs` registers the occupation with a single
//! `OtherPlayerInterruptCard { kind: D161CabbageBuyer }` effect; the
//! implemented handler is `d161_buy_vegetable` in
//! `src/other_player_interrupt_t3_ops.rs`.
//! In my own words, the printed effect is: whenever any player (including the
//! owner) renovates and then builds an improvement, the owner may buy 1
//! vegetable for 3 food (no improvement), 2 food (small improvement) or 1
//! food (major improvement).
//! The printed text itself stays in the ledger transcription
//! (`data/bga-card-base-ledger.csv`, AGENTS §6); the structured contract is
//! `data/bga-card-specs/D161.json`.
//!
//! `tests/` is a protected path in this change, so the scenarios live here.
//! D161 has a live path: the renovation owner-choice scan opens the owner's
//! optional purchase after every completed renovation
//! (`dispatch_other_player_renovation_cabbage_buyer`). It is deliberately still
//! held out of the shared deal pools (`registry::has_unwired_gameplay_effect`),
//! so existing pool holds are unchanged. The full-turn engine, Web and
//! save/replay scenarios live in `tests/d161_cabbage_buyer_verification.rs` and
//! `src/web/tests/d161.rs`. These unit tests pin the definition and the
//! improvement-size-based food price; receipt classification lives in
//! `d161_receipt_tests` in the construction dispatch module.

use crate::cards::{
    verified_band_d_cards, CardDefinition, CardEffect, CardKind, PostPlayDestination,
};
use crate::model::{Good, Player};
use crate::other_player_interrupt_t3_ops::{
    d161_buy_vegetable, D161ImprovementSize, OtherPlayerInterruptCardKind,
};

const SPEC: &str = include_str!("../../data/bga-card-specs/D161.json");

/// The real D161 definition from the band-D catalog.
fn d161() -> CardDefinition {
    verified_band_d_cards()
        .into_iter()
        .find(|card| card.id == "D161")
        .expect("D161 must be defined in verified_band_d_cards")
}

#[test]
fn d161_definition_matches_the_structured_spec() {
    let card = d161();
    assert_eq!(card.kind, CardKind::Occupation, "D161 is an occupation");
    assert!(card.cost.is_empty(), "the printed cost is none");
    assert_eq!(card.points, 0, "the printed points are 0");
    assert_eq!(card.use_limit, None, "no printed use limit");
    assert_eq!(
        card.effects,
        vec![CardEffect::OtherPlayerInterruptCard {
            kind: OtherPlayerInterruptCardKind::D161CabbageBuyer,
        }],
        "exactly the Cabbage Buyer interrupt effect, and nothing on play"
    );
    assert_eq!(card.post_play, PostPlayDestination::PlayedArea);

    let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D161 specification JSON");
    assert_eq!(spec["identity"]["kind"], "occupation");
    assert_eq!(spec["identity"]["name_ja"], "キャベツ買い");
    assert_eq!(spec["identity"]["name_en"], "Cabbage Buyer");
    assert_eq!(spec["play"]["action"], "occupation");
    assert_eq!(spec["play"]["cost"], serde_json::json!([]));
    assert_eq!(spec["play"]["printed_points"], 0);
    assert_eq!(spec["post_play"]["destination"], "played_area");
    assert_eq!(spec["effects"][0]["trigger"], "after_renovation");
    assert_eq!(spec["effects"][0]["optional"], true);
    assert_eq!(spec["effects"][0]["decision_owner"], "owner");
}

#[test]
fn d161_buy_vegetable_prices_by_improvement_size() {
    for (size, price) in [
        (D161ImprovementSize::None, 3u32),
        (D161ImprovementSize::Minor, 2),
        (D161ImprovementSize::Major, 1),
    ] {
        let mut owner = Player::new(0, price);
        d161_buy_vegetable(&mut owner, size)
            .unwrap_or_else(|e| panic!("buy vegetable for {price} food: {e}"));
        assert_eq!(owner.supply.get(Good::Food), 0, "owner paid {price} food");
        assert_eq!(
            owner.supply.get(Good::Vegetable),
            1,
            "owner gained 1 vegetable"
        );
    }
}

#[test]
fn d161_rejects_unaffordable_purchase() {
    let mut owner = Player::new(0, 2);

    // No improvement (price 3) is unaffordable with 2 food: atomically refused.
    assert!(
        d161_buy_vegetable(&mut owner, D161ImprovementSize::None).is_err(),
        "3 food is unaffordable with 2 food"
    );
    assert_eq!(owner.supply.get(Good::Food), 2, "no partial purchase");
    assert_eq!(
        owner.supply.get(Good::Vegetable),
        0,
        "no vegetable on refusal"
    );
}

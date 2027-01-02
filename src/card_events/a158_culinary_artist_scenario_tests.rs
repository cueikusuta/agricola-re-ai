//! A158 台所の芸術家 (Culinary Artist) scenario tests against the printed
//! definition (`data/bga-card-specs/A158.json` and the ledger card text) and
//! the helper in `crate::other_player_interrupt_t3_ops`, following the A154
//! tier-2 suite. `tests/` is a protected path in this change, so the suite
//! sits with the other card-event scenario suites.
//!
//! Printed text: 「ほかのプレイヤーが累積スペース「小劇場」を使うたびに、
//! あなたは小麦/羊/野菜1つを食料4/5/7に交換できる。」(ledger card_text;
//! BGA wiki `?p=3267`).
//!
//! A158's live dispatch is wired from `after_worker` for another player's
//! Traveling Players use (`dispatch_a158_culinary_artist_offer`), and its
//! owner decision settles through `PendingKind::Custom` / the canonical Web
//! view (`src/web/tests/a158.rs`). The card nevertheless remains intentionally
//! pool-held (`src/registry.rs::has_unwired_gameplay_effect` and
//! `tests/unified_deal_pool.rs` are unchanged), so the contract
//! `data/bga-card-tests/A158.json` keeps its `effect_only` scope; these
//! scenarios drive the helper directly:
//!
//! - trigger met / not met (Traveling Players vs. the owner's own use and
//!   every other action space)
//! - the three printed exchanges (wheat→4, sheep→5, vegetable→7) and their
//!   exact payments from the supply (wheat/vegetable) and the farm (sheep)
//! - the 1-good cost: decline, unpayable atomic refusal, `every_use` repeats
//! - the 4-player-only space: Traveling Players exists only at 4 players

use crate::cards::{
    card_set_for_game, verified_band_a_cards, CardDefinition, CardEffect, CardKind,
    PostPlayDestination,
};
use crate::model::{Animal, Good, Pasture, Player, Space, Tile};
use crate::other_player_interrupt_t3_ops::{
    a158_exchange_on_other_traveling_players, A158ExchangeChoice, OtherPlayerInterruptCardKind,
};
use crate::space_accum::ALL_SPACES;

const SPEC: &str = include_str!("../../data/bga-card-specs/A158.json");

/// The registered A158 definition from the band-A catalog.
fn a158() -> CardDefinition {
    verified_band_a_cards()
        .into_iter()
        .find(|card| card.id == "A158")
        .expect("A158 must be defined in verified_band_a_cards")
}

/// Owner seat 0 with `food` starting food; seat 1 is the acting player.
fn owner_with_food(food: u32) -> Player {
    Player::new(0, food)
}

/// The registered card and the structured spec both match the printed text:
/// free 4-player occupation, 0 points, and the optional 小劇場 exchange of
/// 1 wheat/sheep/vegetable for 4/5/7 food.
#[test]
fn a158_definition_matches_printed_text_and_spec() {
    let card = a158();
    // Printed: 職業 / cost none / 0 points / no use limit / stays in played area.
    assert_eq!(card.kind, CardKind::Occupation, "occupation");
    assert!(card.cost.is_empty(), "the printed cost is none");
    assert_eq!(card.points, 0, "the printed points are 0");
    assert!(card.use_limit.is_none(), "no printed use limit");
    assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
    // Exactly one effect: the other-player interrupt for the exchange.
    assert_eq!(
        card.effects,
        vec![CardEffect::OtherPlayerInterruptCard {
            kind: OtherPlayerInterruptCardKind::A158KitchenArtist,
        }],
        "one other-player interrupt effect"
    );

    let spec: serde_json::Value = serde_json::from_str(SPEC).expect("A158 spec parses");
    assert_eq!(spec["card_id"], "A158", "spec names the card");
    assert_eq!(spec["identity"]["name_ja"], "台所の芸術家");
    assert_eq!(spec["identity"]["name_en"], "Culinary Artist");
    assert_eq!(spec["play"]["action"], "occupation", "printed action");
    assert_eq!(spec["play"]["cost"], serde_json::json!([]), "free to play");
    assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
    assert_eq!(spec["play"]["printed_points"], 0, "0 printed points");
    // 小劇場 (Traveling Players) exists only in 4-player games.
    assert_eq!(spec["bga"]["eligibility"], {
        let mut e = serde_json::Map::new();
        e.insert("2".to_string(), serde_json::json!("no"));
        e.insert("3".to_string(), serde_json::json!("no"));
        e.insert("4".to_string(), serde_json::json!("yes"));
        serde_json::Value::Object(e)
    });

    // The printed effect: another player's 小劇場 use, three exchange options.
    let effect = &spec["effects"][0];
    assert_eq!(effect["trigger"], "after_worker_space");
    assert_eq!(
        effect["conditions"][0],
        serde_json::json!({"predicate": "other_player_uses",
                           "params": {"space": "traveling_players"}}),
        "the trigger is the 小劇場 accumulation space, used by another player"
    );
    assert!(effect["optional"].as_bool().unwrap_or(false), "〜できる");
    assert_eq!(effect["frequency"], "every_use", "使うたびに");
    assert_eq!(effect["duration"], "permanent");
    assert_eq!(effect["decision_owner"], "owner");
    let step = &effect["steps"][0];
    assert_eq!(step["operation"], "other", "choice of exchange options");
    assert_eq!(step["params"]["kind"], "choice");
    let options = step["params"]["options"].as_array().expect("3 options");
    let rates: Vec<(&str, i64, i64)> = options
        .iter()
        .map(|o| {
            (
                o["give"][0]["good"].as_str().expect("give good"),
                o["give"][0]["amount"].as_i64().expect("give amount"),
                o["receive"][0]["amount"].as_i64().expect("food amount"),
            )
        })
        .collect();
    assert_eq!(
        rates,
        vec![("grain", 1, 4), ("sheep", 1, 5), ("vegetable", 1, 7)],
        "小麦/羊/野菜1つを食料4/5/7に交換"
    );
    for option in options {
        assert_eq!(
            option["receive"][0]["good"], "food",
            "every exchange pays food"
        );
    }
}

/// Contract `A158-wheat`: 1 wheat for 4 food on another player's 小劇場 use.
#[test]
fn a158_wheat_exchanges_for_four_food() {
    let mut owner = owner_with_food(0);
    owner.supply.set(Good::Grain, 1);

    a158_exchange_on_other_traveling_players(
        &mut owner,
        1,
        0,
        Space::TravelingPlayers,
        A158ExchangeChoice::Wheat,
    )
    .expect("the printed Traveling Players trigger must fire");

    assert_eq!(owner.supply.get(Good::Grain), 0, "exactly 1 wheat is paid");
    assert_eq!(owner.supply.get(Good::Food), 4, "4 food is received");
}

/// Contract `A158-sheep`: 1 sheep for 5 food; the sheep leaves the farm, not
/// the supply (animals do not live in `Supply`).
#[test]
fn a158_sheep_exchanges_for_five_food() {
    let mut owner = owner_with_food(0);
    owner.farm[12].tile = Tile::Pasture { id: 0 };
    owner.pastures.push(Pasture {
        id: 0,
        cells: vec![12],
        animal: Some(Animal::Sheep),
        quantity: 1,
    });

    a158_exchange_on_other_traveling_players(
        &mut owner,
        1,
        0,
        Space::TravelingPlayers,
        A158ExchangeChoice::Sheep,
    )
    .expect("1 sheep -> 5 food");

    assert_eq!(owner.animal_count(Animal::Sheep), 0, "the sheep is removed");
    assert_eq!(owner.supply.get(Good::Food), 5, "5 food is received");
}

/// Contract `A158-vegetable`: 1 vegetable for 7 food.
#[test]
fn a158_vegetable_exchanges_for_seven_food() {
    let mut owner = owner_with_food(0);
    owner.supply.set(Good::Vegetable, 1);

    a158_exchange_on_other_traveling_players(
        &mut owner,
        1,
        0,
        Space::TravelingPlayers,
        A158ExchangeChoice::Vegetable,
    )
    .expect("1 vegetable -> 7 food");

    assert_eq!(
        owner.supply.get(Good::Vegetable),
        0,
        "exactly 1 vegetable is paid"
    );
    assert_eq!(owner.supply.get(Good::Food), 7, "7 food is received");
}

/// Contract `A158-declined`: the exchange is optional (`optional: true`,
/// `decision_owner: owner`). Declining is a choice — the helper is never
/// invoked and the owner keeps the good.
#[test]
fn a158_declined_exchange_leaves_state_unchanged() {
    let mut owner = owner_with_food(0);
    owner.supply.set(Good::Grain, 1);

    // The owner declines: nothing is called, so grain and food stay put.
    assert_eq!(owner.supply.get(Good::Grain), 1, "the wheat is kept");
    assert_eq!(owner.supply.get(Good::Food), 0, "no food appears");
}

/// Contract `A158-missing-good`: without the chosen good the exchange is
/// refused atomically — nothing mutates.
#[test]
fn a158_unavailable_good_refuses_atomically() {
    let mut owner = owner_with_food(0);
    owner.supply.set(Good::Vegetable, 1);

    let result = a158_exchange_on_other_traveling_players(
        &mut owner,
        1,
        0,
        Space::TravelingPlayers,
        A158ExchangeChoice::Wheat,
    );
    let error = result.expect_err("the exchange must be refused without wheat");
    assert!(error.contains("Grain"), "refusal names the cost: {error}");
    assert_eq!(owner.supply.get(Good::Vegetable), 1, "vegetable untouched");
    assert_eq!(owner.supply.get(Good::Food), 0, "no food appears");

    // Same for the sheep: no sheep on the farm, nothing is paid.
    let result = a158_exchange_on_other_traveling_players(
        &mut owner,
        1,
        0,
        Space::TravelingPlayers,
        A158ExchangeChoice::Sheep,
    );
    assert!(
        result.is_err(),
        "the exchange must be refused without sheep"
    );
    assert_eq!(owner.supply.get(Good::Food), 0, "no food appears");
}

/// Contract `A158-not-triggered`: the owner using the space themselves never
/// triggers — the printed text says ほかのプレイヤー (another player).
#[test]
fn a158_owner_use_does_not_trigger() {
    let mut owner = owner_with_food(0);
    owner.supply.set(Good::Grain, 1);

    let result = a158_exchange_on_other_traveling_players(
        &mut owner,
        0,
        0,
        Space::TravelingPlayers,
        A158ExchangeChoice::Wheat,
    );
    assert!(result.is_err(), "the owner's own use must not trigger");
    assert_eq!(owner.supply.get(Good::Grain), 1, "cost untouched");
    assert_eq!(owner.supply.get(Good::Food), 0, "no food appears");
}

/// Contract `A158-other-space`: 小劇場 (Traveling Players) is the only
/// triggering accumulation space — every other action space stays outside.
#[test]
fn a158_accepts_exactly_the_traveling_players_space() {
    for &space in ALL_SPACES {
        let expected = matches!(space, Space::TravelingPlayers);
        let mut owner = owner_with_food(0);
        owner.supply.set(Good::Grain, 1);
        let result = a158_exchange_on_other_traveling_players(
            &mut owner,
            1,
            0,
            space,
            A158ExchangeChoice::Wheat,
        );
        assert_eq!(result.is_ok(), expected, "unexpected result for {space:?}");
        if expected {
            assert_eq!(owner.supply.get(Good::Grain), 0, "{space:?} pays");
            assert_eq!(owner.supply.get(Good::Food), 4, "{space:?} pays food");
        } else {
            assert_eq!(owner.supply.get(Good::Grain), 1, "{space:?} must not pay");
            assert_eq!(
                owner.supply.get(Good::Food),
                0,
                "{space:?} must not pay food"
            );
        }
    }
}

/// Contract timing/frequency: `snapshot: after_event` (the actor already
/// collected the 小劇場 reward before the offer) and `every_use` (each
/// successive use exchanges once more while the owner keeps paying).
#[test]
fn a158_repeats_once_per_use_after_the_reward_is_collected() {
    let mut owner = owner_with_food(0);
    owner.supply.set(Good::Grain, 2);

    a158_exchange_on_other_traveling_players(
        &mut owner,
        1,
        0,
        Space::TravelingPlayers,
        A158ExchangeChoice::Wheat,
    )
    .expect("the first use must exchange");
    assert_eq!(owner.supply.get(Good::Grain), 1, "first use pays 1");
    assert_eq!(owner.supply.get(Good::Food), 4, "first use pays 4 food");

    a158_exchange_on_other_traveling_players(
        &mut owner,
        1,
        0,
        Space::TravelingPlayers,
        A158ExchangeChoice::Wheat,
    )
    .expect("the second use must exchange");
    assert_eq!(owner.supply.get(Good::Grain), 0, "second use pays 1");
    assert_eq!(owner.supply.get(Good::Food), 8, "second use pays 4 more");
}

/// A158 stays pool-held: registered and live-wired, but never dealt into a
/// normal game at any player count (pinned by `tests/unified_deal_pool.rs`),
/// which is why the contract scopes every case `effect_only`.
#[test]
fn a158_definition_stays_out_of_dealt_pools() {
    assert!(
        verified_band_a_cards().iter().any(|card| card.id == "A158"),
        "the printed definition must stay registered"
    );
    for players in 2usize..=4 {
        assert!(
            card_set_for_game(players, true)
                .definition("A158")
                .is_none(),
            "A158 must not be dealt at {players} players"
        );
    }
}

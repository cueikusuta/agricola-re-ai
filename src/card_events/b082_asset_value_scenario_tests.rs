//! B082 資産価値 (Asset Value) scenario tests against the printed definition
//! (`data/bga-card-specs/B082.json`, spec review notes) and the
//! 収穫後任意購入トリガー vocabulary (`crate::harvest_and_trigger_ops`).
//! `tests/` is a protected path in this change, so the suite sits with the
//! other card-event scenario suites.
//!
//! Printed text (BGA reference ?p=3175, summarised): after each harvest, you
//! may buy exactly one building resource — 1 food -> 1 wood, 1 food -> 1 clay,
//! 2 food -> 1 reed, or 2 food -> 1 stone.
//!
//! - definition/spec: minor improvement, cost none, 0 points, played area
//! - the harvest-tail dispatcher (`dispatch_after_harvest_complete`, the same
//!   `EventKind::AfterHarvestComplete` site as C113 冬場の管理人) resolves the
//!   purchase with the fixed engine policy (first affordable printed option in
//!   printed order; B009 むち / C103 青果商 / E102 獲得者 lineage), because the
//!   harvest tail cannot carry a player decision (`pause_permitted: false`,
//!   PR #385 review finding (c))
//! - the payment and gain run through the vocabulary
//!   (`apply_asset_value_purchase`), so the contract cases of
//!   `data/bga-card-tests/B082.json` (already pinned in
//!   `harvest_and_trigger_ops.rs`) and the engine path share one rule source
//! - 0 food declines: nothing is spent and nothing is gained
//! - once per harvest: the engine fires the tail dispatch once per harvest per
//!   player (src/harvest.rs), so one dispatch resolves exactly one purchase;
//!   the next harvest (fresh dispatch) may buy again
//! - non-harvest rounds never fire (condition gate: HARVEST_ROUNDS)

use super::*;
use crate::cards::{verified_band_b_cards, CardKind, CardSet};
use crate::harvest_and_trigger_ops::{AssetValuePurchase, PostHarvestPurchaseChoice};
use crate::model::{Good, Player};
use std::collections::{BTreeMap, BTreeSet};

const SPEC: &str = include_str!("../../data/bga-card-specs/B082.json");

/// The registered B082 definition from the band-B catalog.
fn b082() -> crate::cards::CardDefinition {
    verified_band_b_cards()
        .into_iter()
        .find(|card| card.id == "B082")
        .expect("B082 must be defined in verified_band_b_cards")
}

/// One seat holding B082 with `food` food, and the dispatcher storages.
struct Tail {
    set: CardSet,
    players: Vec<Player>,
    cards: crate::cards::CardState,
    budget: u32,
    uses: BTreeMap<String, u32>,
    limits: BTreeMap<String, u32>,
}

impl Tail {
    fn new(food: u32) -> Self {
        let mut player = Player::new(0, food);
        player.played_cards = vec!["B082".into()];
        Self {
            set: CardSet {
                definitions: verified_band_b_cards(),
            },
            players: vec![player],
            cards: crate::cards::CardState::default(),
            budget: 64,
            uses: BTreeMap::new(),
            limits: BTreeMap::new(),
        }
    }

    /// Fire the harvest-tail dispatcher for the owner at `round`.
    fn fire(&mut self, round: u8) {
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_harvest_complete(
            &self.set,
            0,
            &mut self.cards,
            &mut self.players,
            &mut market,
            &mut well,
            round,
            &BTreeSet::new(),
            &mut self.budget,
            &mut self.uses,
            &self.limits,
            &mut pending,
            false,
        )
        .expect("harvest-tail dispatch resolves");
        assert!(pending.is_none(), "the harvest tail never pauses");
    }

    fn supply(&self) -> &crate::model::Supply {
        &self.players[0].supply
    }
}

/// The registered card and the structured spec both match the printed text:
/// minor improvement, cost none, 0 points, no use limit, stays in the played
/// area, and carries exactly the after-harvest optional purchase effect.
#[test]
fn b082_definition_matches_printed_text_and_spec() {
    let card = b082();
    assert_eq!(card.kind, CardKind::MinorImprovement, "minor improvement");
    assert!(card.cost.is_empty(), "the printed cost is none");
    assert_eq!(card.points, 0, "the printed points are 0");
    assert!(card.use_limit.is_none(), "no printed use limit");
    assert_eq!(
        card.post_play,
        crate::cards::PostPlayDestination::PlayedArea,
        "the card stays in the played area"
    );
    assert_eq!(
        card.effects,
        vec![CardEffect::AfterHarvestOptionalPurchase],
        "exactly one after-harvest optional purchase effect"
    );

    let spec: serde_json::Value = serde_json::from_str(SPEC).expect("B082 spec parses");
    assert_eq!(spec["card_id"], "B082", "spec names the card");
    assert_eq!(
        spec["identity"]["name_ja"], "資産価値",
        "spec keeps the printed name"
    );
    assert_eq!(
        spec["play"]["cost"].as_array().map(Vec::len),
        Some(0),
        "spec records no play cost"
    );
    assert_eq!(
        spec["play"]["printed_points"], 0,
        "spec records 0 printed points"
    );
    assert_eq!(
        spec["effects"][0]["trigger"], "harvest_end",
        "spec trigger is the end of each harvest"
    );
    assert_eq!(
        spec["effects"][0]["steps"][0]["params"]["max_total"], 1,
        "spec allows at most one purchase per harvest"
    );
    assert_eq!(
        spec["effects"][0]["steps"][0]["params"]["offers"]
            .as_array()
            .map(Vec::len),
        Some(4),
        "spec records the four printed purchase options"
    );
    assert_eq!(
        spec["post_play"]["destination"], "played_area",
        "spec destination is the played area"
    );
}

/// The dispatcher's purchase rules and the vocabulary agree on the printed
/// table: the first affordable printed option is wood (1 food), and the
/// engine-side choice values match `AssetValuePurchase` exactly.
#[test]
fn b082_engine_policy_matches_vocabulary_purchase_table() {
    for (choice, food_cost, good) in [
        (AssetValuePurchase::Wood, 1u32, Good::Wood),
        (AssetValuePurchase::Clay, 1u32, Good::Clay),
        (AssetValuePurchase::Reed, 2u32, Good::Reed),
        (AssetValuePurchase::Stone, 2u32, Good::Stone),
    ] {
        assert_eq!(
            choice.food_cost(),
            food_cost,
            "vocabulary food cost matches the printed table"
        );
        assert_eq!(choice.good(), good, "vocabulary gain matches the table");
    }
    // Printed order: wood, clay, reed, stone — the engine buys the first
    // affordable one, so 1 food must always resolve to wood.
    let mut tail = Tail::new(1);
    tail.fire(4);
    assert_eq!(tail.supply().get(Good::Wood), 1, "1 food buys wood");
    assert_eq!(tail.supply().get(Good::Food), 0, "wood costs 1 food");
    assert_eq!(tail.supply().get(Good::Clay), 0, "clay is not bought first");
}

/// At the harvest tail the owner buys the first affordable printed option,
/// exactly once per harvest dispatch: 5 food buys 1 wood (1 food), leaving
/// clay, reed and stone untouched.
#[test]
fn b082_buys_first_affordable_option_once_per_harvest() {
    let mut tail = Tail::new(5);
    tail.fire(4);
    assert_eq!(tail.supply().get(Good::Wood), 1, "wood is bought");
    assert_eq!(tail.supply().get(Good::Food), 4, "wood costs 1 food");
    assert_eq!(tail.supply().get(Good::Clay), 0, "exactly one purchase");
    assert_eq!(tail.supply().get(Good::Reed), 0, "exactly one purchase");
    assert_eq!(tail.supply().get(Good::Stone), 0, "exactly one purchase");
}

/// With food 3 the first affordable option is still wood (1 food); reed and
/// stone (2 food) stay unpurchased even though they are affordable.
#[test]
fn b082_printed_order_beats_more_expensive_options() {
    let mut tail = Tail::new(3);
    tail.fire(7);
    assert_eq!(tail.supply().get(Good::Wood), 1, "wood first");
    assert_eq!(tail.supply().get(Good::Food), 2, "only wood is paid");
    assert_eq!(tail.supply().get(Good::Reed), 0, "reed is not bought");
    assert_eq!(tail.supply().get(Good::Stone), 0, "stone is not bought");
}

/// 0 food declines the purchase window: nothing is spent, nothing is gained,
/// and the dispatch still completes normally (the printed decline).
#[test]
fn b082_declines_without_food_and_buys_on_the_next_harvest() {
    let mut tail = Tail::new(0);
    tail.fire(4);
    assert_eq!(tail.supply().get(Good::Wood), 0, "decline gains nothing");
    assert_eq!(tail.supply().get(Good::Food), 0, "decline spends nothing");
    assert_eq!(tail.supply().get(Good::Clay), 0, "decline gains nothing");
    assert_eq!(tail.supply().get(Good::Reed), 0, "decline gains nothing");
    assert_eq!(tail.supply().get(Good::Stone), 0, "decline gains nothing");

    // The next harvest (fresh dispatch) presents the window again.
    tail.players[0].supply.set(Good::Food, 2);
    tail.fire(7);
    assert_eq!(
        tail.supply().get(Good::Wood),
        1,
        "the next harvest buys again"
    );
    assert_eq!(tail.supply().get(Good::Food), 1, "1 food paid for wood");
}

/// Non-harvest rounds never fire the purchase (the condition gate pins the
/// printed "after each harvest" to the harvest tail only).
#[test]
fn b082_does_not_fire_outside_harvest_rounds() {
    let mut tail = Tail::new(5);
    tail.fire(5);
    assert_eq!(tail.supply().get(Good::Wood), 0, "round 5 has no harvest");
    assert_eq!(tail.supply().get(Good::Food), 5, "nothing is spent");
    tail.fire(6);
    assert_eq!(tail.supply().get(Good::Clay), 0, "round 6 has no harvest");
    assert_eq!(tail.supply().get(Good::Food), 5, "nothing is spent");
}

/// The B082 owner without the played card is never touched by another
/// player's harvest tail (owner-scope: the dispatch only reads played cards).
#[test]
fn b082_requires_the_card_in_play() {
    let mut tail = Tail::new(5);
    tail.players[0].played_cards.clear();
    tail.fire(4);
    assert_eq!(tail.supply().get(Good::Wood), 0, "no card, no purchase");
    assert_eq!(tail.supply().get(Good::Food), 5, "nothing is spent");
}

/// The interactive owner decision of the 収穫後任意購入トリガー vocabulary
/// stays available beside the engine's fixed policy: buying clay explicitly
/// pays 1 food for 1 clay, and declining changes nothing.
#[test]
fn b082_vocabulary_keeps_the_explicit_owner_decision() {
    use crate::harvest_and_trigger_ops::PostHarvestPurchaseTrigger;
    let mut supply = crate::model::Supply::default();
    supply.set(Good::Food, 4);
    let mut trigger = PostHarvestPurchaseTrigger::new();
    let bought = trigger
        .offer(
            &mut supply,
            PostHarvestPurchaseChoice::Buy(AssetValuePurchase::Clay),
        )
        .expect("purchase resolves")
        .expect("purchase gains");
    assert_eq!(bought, Good::Clay);
    assert_eq!(supply.get(Good::Food), 3, "clay costs 1 food");
    assert_eq!(supply.get(Good::Clay), 1, "clay is gained");
}

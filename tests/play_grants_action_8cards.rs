//! Contract tests for 8 cards that grant an immediate action when played.
//!
//! Cards covered:
//! - A013 改築事業所 (Renovation Company): on_play gain 3 clay, then optional free renovation
//! - A027 窯置き場 (Oven Site): on_play gain 2 wood, then optional build Clay Oven/Stone Oven for 1 clay + 1 stone
//! - B001 裕福な生活 (Upscale Lifestyle): on_play gain 5 clay, then mandatory renovation (must pay cost), passes left
//! - B088 成功者 (Established Person): if exactly 2 rooms, free renovation then optional Build Fences
//! - C016 畑の柵 (Field Fences): on_play optional Build Fences with free segments adjacent to fields
//! - C095 カゴ編み (Basket Weaver): on_play mandatory build Basketmaker's Workshop for 1 stone + 1 reed
//! - E094 預言者 (Prophet): on_play mandatory renovation (normal cost), then optional Build Fences (normal cost)
//! - E097 受益者 (Beneficiary): if 3rd occupation, optional play another occupation for 1 food AND/OR play minor improvement at normal cost
//!
//! These tests verify the contract checklist from the Compose Phase 2 specification.
//! Tests marked with #[ignore] require implementation (Phase 3):
//! - Registry/construction path reachability (cards must be added to registry)
//! - Legal-play / prerequisite gating via `cards::play`/`cards::can_play` (requires new CardRequirement variants)
//! - Full dispatcher route tests for action-granting effects (requires new CardEffect variants)

use agricola_re_ai::card_events::dispatch_play;
use agricola_re_ai::cards::{
    apply_on_play_effects, CardDefinition, CardEffect, CardKind, CardSet, PostPlayDestination,
};
use agricola_re_ai::model::{Good, Player};
use agricola_re_ai::registry::build_default_registry;

fn new_set(defs: Vec<CardDefinition>) -> CardSet {
    CardSet { definitions: defs }
}

/// Dispatcher route: pay the printed cost manually (dispatch_play does not
/// validate cost), then run `dispatch_play` for card `id`.
/// Returns both hands so callers can assert left-neighbor reachability
/// for pass-left cards (B001).
fn dispatch_card(
    set: &CardSet,
    player: &mut Player,
    hand: &mut [String],
    id: &str,
    is_improvement_action: bool,
) -> (Vec<String>, Vec<String>) {
    let card = set
        .definition(id)
        .unwrap_or_else(|| panic!("{id} missing from set"));
    for (good, amount) in &card.cost {
        player
            .supply
            .pay(*good, *amount)
            .unwrap_or_else(|e| panic!("pay {id} cost: {e}"));
    }
    let mut cards = agricola_re_ai::cards::CardState {
        hands: vec![hand.to_vec(), vec![]],
        ..Default::default()
    };
    let mut players = vec![player.clone(), Player::new(1, 0)];
    // Caller-side zone move: the new card is already in played_cards when
    // dispatch_play runs (see card_events dispatch_play Phase 3 comment).
    players[0].played_cards.push(id.to_owned());
    let mut market = vec![];
    let mut well = std::collections::BTreeMap::new();
    let mut budget = 64u32;
    let mut uses = std::collections::BTreeMap::new();
    let limits = std::collections::BTreeMap::new();
    let mut pending = None;
    dispatch_play(
        set,
        0,
        id,
        0,
        &mut cards,
        &mut players,
        &mut market,
        &mut well,
        1,
        &std::collections::BTreeSet::new(),
        &mut budget,
        &mut uses,
        &limits,
        &mut pending,
        is_improvement_action,
    )
    .unwrap_or_else(|e| panic!("dispatch_play {id}: {e}"));
    *player = players[0].clone();
    (cards.hands[0].clone(), cards.hands[1].clone())
}

// ============================================================
// Spec JSON verification tests (source of truth)
// ============================================================

fn load_spec(id: &str) -> serde_json::Value {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let path = root
        .join("data")
        .join("bga-card-specs")
        .join(format!("{id}.json"));
    let text =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    serde_json::from_str(&text).unwrap()
}

#[test]
fn spec_a013_structure() {
    let spec = load_spec("A013");
    assert_eq!(spec["card_id"], "A013");
    assert_eq!(spec["identity"]["kind"], "minor_improvement");
    assert_eq!(spec["play"]["action"], "minor_improvement");
    assert_eq!(
        spec["play"]["cost"],
        serde_json::json!([{"good": "wood", "amount": 4}])
    );
    assert_eq!(spec["play"]["printed_points"], 0);
    assert_eq!(spec["post_play"]["destination"], "played_area");
    // Prerequisites
    let prereqs = spec["play"]["prerequisites"].as_array().unwrap();
    assert_eq!(prereqs.len(), 2);
    assert!(prereqs
        .iter()
        .any(|p| p["predicate"] == "house_is" && p["params"]["house"] == "wood"));
    assert!(prereqs
        .iter()
        .any(|p| p["predicate"] == "room_count" && p["params"]["n"] == 2));
    // Effects
    let effects = spec["effects"].as_array().unwrap();
    assert_eq!(effects.len(), 2);
    // Effect 0: gain 3 clay
    assert_eq!(effects[0]["trigger"], "on_play");
    assert_eq!(effects[0]["steps"][0]["operation"], "gain_resource");
    assert_eq!(effects[0]["steps"][0]["params"]["good"], "clay");
    assert_eq!(effects[0]["steps"][0]["params"]["amount"], 3);
    assert_eq!(effects[0]["order"], 0);
    assert_eq!(effects[0]["optional"], false);
    // Effect 1: renovate (free)
    assert_eq!(effects[1]["trigger"], "on_play");
    assert_eq!(effects[1]["steps"][0]["operation"], "renovate");
    assert_eq!(
        effects[1]["steps"][0]["params"]["free_building_resources"],
        true
    );
    assert_eq!(effects[1]["order"], 1);
    assert_eq!(effects[1]["optional"], true);
}

#[test]
fn spec_a027_structure() {
    let spec = load_spec("A027");
    assert_eq!(spec["card_id"], "A027");
    assert_eq!(spec["identity"]["kind"], "minor_improvement");
    assert_eq!(spec["play"]["cost"], serde_json::json!([]));
    assert_eq!(spec["post_play"]["destination"], "played_area");
    // Prerequisites: fireplace AND cooking_hearth
    let prereqs = spec["play"]["prerequisites"].as_array().unwrap();
    assert_eq!(prereqs.len(), 2);
    assert!(prereqs
        .iter()
        .any(|p| p["predicate"] == "has_improvement" && p["params"]["kind"] == "fireplace"));
    assert!(prereqs
        .iter()
        .any(|p| p["predicate"] == "has_improvement" && p["params"]["kind"] == "cooking_hearth"));
    // Effects
    let effects = spec["effects"].as_array().unwrap();
    assert_eq!(effects.len(), 2);
    // Effect 0: gain 2 wood
    assert_eq!(effects[0]["steps"][0]["operation"], "gain_resource");
    assert_eq!(effects[0]["steps"][0]["params"]["good"], "wood");
    assert_eq!(effects[0]["steps"][0]["params"]["amount"], 2);
    assert_eq!(effects[0]["order"], 0);
    // Effect 1: build Clay Oven or Stone Oven for 1 clay + 1 stone
    assert_eq!(effects[1]["steps"][0]["operation"], "other");
    assert_eq!(
        effects[1]["steps"][0]["params"]["kind"],
        "build_improvement"
    );
    let options = effects[1]["steps"][0]["params"]["options"]
        .as_array()
        .unwrap();
    assert!(options.iter().any(|o| o == "clay_oven"));
    assert!(options.iter().any(|o| o == "stone_oven"));
    let cost = effects[1]["steps"][0]["params"]["cost"].as_array().unwrap();
    assert!(cost.iter().any(|c| c["good"] == "clay" && c["amount"] == 1));
    assert!(cost
        .iter()
        .any(|c| c["good"] == "stone" && c["amount"] == 1));
    assert_eq!(effects[1]["order"], 1);
    assert_eq!(effects[1]["optional"], true);
}

#[test]
fn spec_b001_structure() {
    let spec = load_spec("B001");
    assert_eq!(spec["card_id"], "B001");
    assert_eq!(spec["identity"]["kind"], "minor_improvement");
    assert_eq!(
        spec["play"]["cost"],
        serde_json::json!([{"good": "wood", "amount": 3}])
    );
    assert_eq!(spec["post_play"]["destination"], "left_neighbor_hand");
    // Effects
    let effects = spec["effects"].as_array().unwrap();
    assert_eq!(effects.len(), 1);
    // Effect 0: gain 5 clay AND grant renovation action (must pay cost)
    let steps = effects[0]["steps"].as_array().unwrap();
    assert_eq!(steps.len(), 2);
    assert_eq!(steps[0]["operation"], "gain_resource");
    assert_eq!(steps[0]["params"]["good"], "clay");
    assert_eq!(steps[0]["params"]["amount"], 5);
    assert_eq!(steps[1]["operation"], "grant_action");
    assert_eq!(steps[1]["params"]["action"], "renovation");
    assert_eq!(steps[1]["params"]["must_pay_cost"], true);
    assert_eq!(effects[0]["order"], 0);
    assert_eq!(effects[0]["optional"], false);
}

#[test]
fn spec_b088_structure() {
    let spec = load_spec("B088");
    assert_eq!(spec["card_id"], "B088");
    assert_eq!(spec["identity"]["kind"], "occupation");
    assert_eq!(spec["play"]["cost"], serde_json::json!([]));
    assert_eq!(spec["post_play"]["destination"], "played_area");
    // Prerequisites: none (condition is in effect)
    let prereqs = spec["play"]["prerequisites"].as_array().unwrap();
    assert_eq!(prereqs.len(), 0);
    // Effects
    let effects = spec["effects"].as_array().unwrap();
    assert_eq!(effects.len(), 1);
    // Effect 0 has condition: room_count == 2
    let conditions = effects[0]["conditions"].as_array().unwrap();
    assert_eq!(conditions.len(), 1);
    assert_eq!(conditions[0]["predicate"], "room_count");
    assert_eq!(conditions[0]["params"]["n"], 2);
    let steps = effects[0]["steps"].as_array().unwrap();
    assert_eq!(steps.len(), 2);
    // Step 0: free renovation
    assert_eq!(steps[0]["operation"], "renovate");
    assert_eq!(steps[0]["params"]["free_building_resources"], true);
    // Step 1: grant build_fences action
    assert_eq!(steps[1]["operation"], "grant_action");
    assert_eq!(steps[1]["params"]["action"], "build_fences");
    assert_eq!(effects[0]["order"], 0);
    assert_eq!(effects[0]["optional"], true);
}

#[test]
fn spec_c016_structure() {
    let spec = load_spec("C016");
    assert_eq!(spec["card_id"], "C016");
    assert_eq!(spec["identity"]["kind"], "minor_improvement");
    assert_eq!(
        spec["play"]["cost"],
        serde_json::json!([{"good": "food", "amount": 2}])
    );
    assert_eq!(spec["post_play"]["destination"], "played_area");
    // Effects
    let effects = spec["effects"].as_array().unwrap();
    assert_eq!(effects.len(), 1);
    let steps = effects[0]["steps"].as_array().unwrap();
    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0]["operation"], "other");
    assert_eq!(steps[0]["params"]["kind"], "build_fences_now");
    assert_eq!(steps[0]["params"]["free_fences_adjacent_to_fields"], true);
    assert_eq!(
        steps[0]["params"]["wood_cost"],
        "normal_except_adjacent_fields"
    );
    assert_eq!(effects[0]["order"], 0);
    assert_eq!(effects[0]["optional"], true);
}

#[test]
fn spec_c095_structure() {
    let spec = load_spec("C095");
    assert_eq!(spec["card_id"], "C095");
    assert_eq!(spec["identity"]["kind"], "occupation");
    assert_eq!(spec["play"]["cost"], serde_json::json!([]));
    assert_eq!(spec["post_play"]["destination"], "played_area");
    // Effects
    let effects = spec["effects"].as_array().unwrap();
    assert_eq!(effects.len(), 1);
    let steps = effects[0]["steps"].as_array().unwrap();
    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0]["operation"], "other");
    assert_eq!(steps[0]["params"]["kind"], "build_improvement");
    let options = steps[0]["params"]["options"].as_array().unwrap();
    assert_eq!(options.len(), 1);
    assert_eq!(options[0], "basketmakers_workshop");
    let cost = steps[0]["params"]["cost"].as_array().unwrap();
    assert!(cost
        .iter()
        .any(|c| c["good"] == "stone" && c["amount"] == 1));
    assert!(cost.iter().any(|c| c["good"] == "reed" && c["amount"] == 1));
    assert_eq!(effects[0]["order"], 0);
    assert_eq!(effects[0]["optional"], false);
}

#[test]
fn spec_e094_structure() {
    let spec = load_spec("E094");
    assert_eq!(spec["card_id"], "E094");
    assert_eq!(spec["identity"]["kind"], "occupation");
    assert_eq!(spec["play"]["cost"], serde_json::json!([]));
    assert_eq!(spec["post_play"]["destination"], "played_area");
    // Effects
    let effects = spec["effects"].as_array().unwrap();
    assert_eq!(effects.len(), 2);
    // Effect 0: mandatory renovation (normal cost)
    assert_eq!(effects[0]["steps"][0]["operation"], "renovate");
    assert_eq!(effects[0]["steps"][0]["params"]["normal_cost"], true);
    assert_eq!(effects[0]["order"], 0);
    assert_eq!(effects[0]["optional"], false);
    // Effect 1: optional build_fences (normal cost)
    assert_eq!(effects[1]["steps"][0]["operation"], "other");
    assert_eq!(
        effects[1]["steps"][0]["params"]["action"],
        "build_fences_at_normal_cost"
    );
    assert_eq!(effects[1]["order"], 1);
    assert_eq!(effects[1]["optional"], true);
}

#[test]
fn spec_e097_structure() {
    let spec = load_spec("E097");
    assert_eq!(spec["card_id"], "E097");
    assert_eq!(spec["identity"]["kind"], "occupation");
    assert_eq!(spec["play"]["cost"], serde_json::json!([]));
    assert_eq!(spec["post_play"]["destination"], "played_area");
    // Prerequisites: none (condition is in effect)
    let prereqs = spec["play"]["prerequisites"].as_array().unwrap();
    assert_eq!(prereqs.len(), 0);
    // Effects
    let effects = spec["effects"].as_array().unwrap();
    assert_eq!(effects.len(), 1);
    // Effect 0 has condition: occupation_count_is == 3
    let conditions = effects[0]["conditions"].as_array().unwrap();
    assert_eq!(conditions.len(), 1);
    assert_eq!(conditions[0]["predicate"], "occupation_count_is");
    assert_eq!(conditions[0]["params"]["n"], 3);
    let steps = effects[0]["steps"].as_array().unwrap();
    assert_eq!(steps.len(), 2);
    // Step 0: play another occupation for 1 food
    assert_eq!(steps[0]["operation"], "other");
    assert_eq!(
        steps[0]["params"]["action"],
        "play_another_occupation_for_1_food"
    );
    // Step 1: play minor improvement paying normal cost
    assert_eq!(steps[1]["operation"], "other");
    assert_eq!(
        steps[1]["params"]["action"],
        "play_minor_improvement_paying_normal_cost"
    );
    assert_eq!(effects[0]["order"], 0);
    assert_eq!(effects[0]["optional"], true);
}

// ============================================================
// Local on_play effect tests (work with local CardSet definitions)
// ============================================================

#[test]
fn a013_on_play_gains_3_clay() {
    let set = new_set(vec![CardDefinition {
        use_limit: None,
        id: "A013".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 4)],
        points: 0,
        effects: vec![CardEffect::OnPlayGain {
            good: Good::Clay,
            amount: 3,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }]);
    let mut player = Player::new(0, 0);
    player.supply.wood = 4;
    player.supply.pay(Good::Wood, 4).unwrap();
    apply_on_play_effects(&set, &mut player, "A013").expect("apply A013");
    assert_eq!(player.supply.clay, 3, "on_play: gain 3 clay");
}

#[test]
fn a027_on_play_gains_2_wood() {
    let set = new_set(vec![CardDefinition {
        use_limit: None,
        id: "A027".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::OnPlayGain {
            good: Good::Wood,
            amount: 2,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }]);
    let mut player = Player::new(0, 0);
    apply_on_play_effects(&set, &mut player, "A027").expect("apply A027");
    assert_eq!(player.supply.wood, 2, "on_play: gain 2 wood");
}

#[test]
fn b001_on_play_gains_5_clay() {
    let set = new_set(vec![CardDefinition {
        use_limit: None,
        id: "B001".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 3)],
        points: 0,
        effects: vec![CardEffect::OnPlayGain {
            good: Good::Clay,
            amount: 5,
        }],
        post_play: PostPlayDestination::LeftNeighborHand,
    }]);
    let mut player = Player::new(0, 0);
    player.supply.wood = 3;
    player.supply.pay(Good::Wood, 3).unwrap();
    apply_on_play_effects(&set, &mut player, "B001").expect("apply B001");
    assert_eq!(player.supply.clay, 5, "on_play: gain 5 clay");
}

#[test]
fn b001_pass_left_post_play() {
    // B001 passes to left neighbor - verify the post_play destination
    // dispatch_card pays the cost internally, so don't pre-pay
    let set = new_set(vec![CardDefinition {
        use_limit: None,
        id: "B001".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 3)],
        points: 0,
        effects: vec![CardEffect::OnPlayGain {
            good: Good::Clay,
            amount: 5,
        }],
        post_play: PostPlayDestination::LeftNeighborHand,
    }]);
    let mut player = Player::new(0, 0);
    player.supply.wood = 3; // Player has wood for dispatch_card to pay
    let mut hand = vec!["B001".to_owned()];
    let (_hand, left) = dispatch_card(&set, &mut player, &mut hand, "B001", true);
    // B001 should reach left neighbor's hand (not stay in player 0's hand)
    assert!(!player.played_cards.contains(&"B001".to_string()));
    assert!(
        left.contains(&"B001".to_string()),
        "B001 must reach left neighbor's hand"
    );
}

#[test]
fn c016_play_cost_is_2_food() {
    let set = new_set(vec![CardDefinition {
        use_limit: None,
        id: "C016".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Food, 2)],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }]);
    let mut player = Player::new(0, 0);
    player.supply.food = 2;
    player.supply.pay(Good::Food, 2).unwrap();
    apply_on_play_effects(&set, &mut player, "C016").expect("apply C016");
    assert_eq!(player.supply.food, 0, "play cost 2 food paid");
}

// ============================================================
// Registry reachability tests (require implementation - marked #[ignore])
// ============================================================

/// These tests require the cards to be added to the registry (band_a.rs, band_b.rs, band_c.rs, band_e.rs)
/// and will pass once implementation (Phase 3) is complete.
#[ignore]
#[test]
fn a013_card_reachable_via_default_registry() {
    let registry = build_default_registry().expect("default registry builds");
    let card_id = registry
        .card_id("A013")
        .unwrap_or_else(|| panic!("A013 must have a CardId"));
    let card = registry
        .get(card_id)
        .unwrap_or_else(|| panic!("A013 must be retrievable"));
    assert_eq!(card.external_id, "A013");
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
    assert_eq!(card.cost, vec![(Good::Wood, 4)]);
    assert_eq!(card.points, 0);
}

#[ignore]
#[test]
fn a027_card_reachable_via_default_registry() {
    let registry = build_default_registry().expect("default registry builds");
    let card_id = registry
        .card_id("A027")
        .unwrap_or_else(|| panic!("A027 must have a CardId"));
    let card = registry
        .get(card_id)
        .unwrap_or_else(|| panic!("A027 must be retrievable"));
    assert_eq!(card.external_id, "A027");
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
    assert!(card.cost.is_empty());
    assert_eq!(card.points, 0);
}

#[ignore]
#[test]
fn b001_card_reachable_via_default_registry() {
    let registry = build_default_registry().expect("default registry builds");
    let card_id = registry
        .card_id("B001")
        .unwrap_or_else(|| panic!("B001 must have a CardId"));
    let card = registry
        .get(card_id)
        .unwrap_or_else(|| panic!("B001 must be retrievable"));
    assert_eq!(card.external_id, "B001");
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert_eq!(card.post_play, PostPlayDestination::LeftNeighborHand);
    assert_eq!(card.cost, vec![(Good::Wood, 3)]);
    assert_eq!(card.points, 0);
}

#[ignore]
#[test]
fn b088_card_reachable_via_default_registry() {
    let registry = build_default_registry().expect("default registry builds");
    let card_id = registry
        .card_id("B088")
        .unwrap_or_else(|| panic!("B088 must have a CardId"));
    let card = registry
        .get(card_id)
        .unwrap_or_else(|| panic!("B088 must be retrievable"));
    assert_eq!(card.external_id, "B088");
    assert_eq!(card.kind, CardKind::Occupation);
    assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
    assert!(card.cost.is_empty());
    assert_eq!(card.points, 0);
}

#[ignore]
#[test]
fn c016_card_reachable_via_default_registry() {
    let registry = build_default_registry().expect("default registry builds");
    let card_id = registry
        .card_id("C016")
        .unwrap_or_else(|| panic!("C016 must have a CardId"));
    let card = registry
        .get(card_id)
        .unwrap_or_else(|| panic!("C016 must be retrievable"));
    assert_eq!(card.external_id, "C016");
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
    assert_eq!(card.cost, vec![(Good::Food, 2)]);
    assert_eq!(card.points, 0);
}

#[ignore]
#[test]
fn c095_card_reachable_via_default_registry() {
    let registry = build_default_registry().expect("default registry builds");
    let card_id = registry
        .card_id("C095")
        .unwrap_or_else(|| panic!("C095 must have a CardId"));
    let card = registry
        .get(card_id)
        .unwrap_or_else(|| panic!("C095 must be retrievable"));
    assert_eq!(card.external_id, "C095");
    assert_eq!(card.kind, CardKind::Occupation);
    assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
    assert!(card.cost.is_empty());
    assert_eq!(card.points, 0);
}

#[ignore]
#[test]
fn e094_card_reachable_via_default_registry() {
    let registry = build_default_registry().expect("default registry builds");
    let card_id = registry
        .card_id("E094")
        .unwrap_or_else(|| panic!("E094 must have a CardId"));
    let card = registry
        .get(card_id)
        .unwrap_or_else(|| panic!("E094 must be retrievable"));
    assert_eq!(card.external_id, "E094");
    assert_eq!(card.kind, CardKind::Occupation);
    assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
    assert!(card.cost.is_empty());
    assert_eq!(card.points, 0);
}

#[ignore]
#[test]
fn e097_card_reachable_via_default_registry() {
    let registry = build_default_registry().expect("default registry builds");
    let card_id = registry
        .card_id("E097")
        .unwrap_or_else(|| panic!("E097 must have a CardId"));
    let card = registry
        .get(card_id)
        .unwrap_or_else(|| panic!("E097 must be retrievable"));
    assert_eq!(card.external_id, "E097");
    assert_eq!(card.kind, CardKind::Occupation);
    assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
    assert!(card.cost.is_empty());
    assert_eq!(card.points, 0);
}

// ============================================================
// Spec parity tests (require registry - marked #[ignore])
// ============================================================

#[ignore]
#[test]
fn spec_cost_parity_with_verified_cards() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    for id in [
        "A013", "A027", "B001", "B088", "C016", "C095", "E094", "E097",
    ] {
        let path = root
            .join("data")
            .join("bga-card-specs")
            .join(format!("{id}.json"));
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        let spec: serde_json::Value = serde_json::from_str(&text).unwrap();
        let registry = build_default_registry().unwrap();
        let card_id = registry.card_id(id).unwrap();
        let card = registry.get(card_id).unwrap();

        let mut spec_cost: Vec<(String, u64)> = spec["play"]["cost"]
            .as_array()
            .unwrap_or_else(|| panic!("{id} spec cost must be an array"))
            .iter()
            .map(|e| {
                (
                    e["good"].as_str().unwrap().to_string(),
                    e["amount"].as_u64().unwrap(),
                )
            })
            .collect();
        spec_cost.sort();
        let mut impl_cost: Vec<(String, u64)> = card
            .cost
            .iter()
            .map(|(good, amount)| (format!("{good:?}").to_lowercase(), u64::from(*amount)))
            .collect();
        impl_cost.sort();
        assert_eq!(
            impl_cost, spec_cost,
            "{id}: cost parity spec vs implementation"
        );
    }
}

#[ignore]
#[test]
fn spec_post_play_parity_with_verified_cards() {
    let registry = build_default_registry().unwrap();
    for (id, expected_dest) in [
        ("A013", PostPlayDestination::PlayedArea),
        ("A027", PostPlayDestination::PlayedArea),
        ("B001", PostPlayDestination::LeftNeighborHand),
        ("B088", PostPlayDestination::PlayedArea),
        ("C016", PostPlayDestination::PlayedArea),
        ("C095", PostPlayDestination::PlayedArea),
        ("E094", PostPlayDestination::PlayedArea),
        ("E097", PostPlayDestination::PlayedArea),
    ] {
        let card_id = registry.card_id(id).unwrap();
        let card = registry.get(card_id).unwrap();
        assert_eq!(
            card.post_play, expected_dest,
            "{id}: post_play destination must match spec"
        );
    }
}

#[ignore]
#[test]
fn spec_kind_parity_with_verified_cards() {
    let registry = build_default_registry().unwrap();
    for (id, expected_kind) in [
        ("A013", CardKind::MinorImprovement),
        ("A027", CardKind::MinorImprovement),
        ("B001", CardKind::MinorImprovement),
        ("B088", CardKind::Occupation),
        ("C016", CardKind::MinorImprovement),
        ("C095", CardKind::Occupation),
        ("E094", CardKind::Occupation),
        ("E097", CardKind::Occupation),
    ] {
        let card_id = registry.card_id(id).unwrap();
        let card = registry.get(card_id).unwrap();
        assert_eq!(card.kind, expected_kind, "{id}: card kind must match spec");
    }
}

#[ignore]
#[test]
fn spec_points_parity_with_verified_cards() {
    let registry = build_default_registry().unwrap();
    for id in [
        "A013", "A027", "B001", "B088", "C016", "C095", "E094", "E097",
    ] {
        let card_id = registry.card_id(id).unwrap();
        let card = registry.get(card_id).unwrap();
        assert_eq!(card.points, 0, "{id}: printed points must be 0");
    }
}

// ============================================================
// Prerequisite and action-granting tests (require new CardRequirement/CardEffect variants - marked #[ignore])
// ============================================================

#[ignore]
#[test]
fn a013_prerequisite_wood_house_2_rooms() {
    // Requires CardRequirement::HouseIs and CardRequirement::RoomCount
}

#[ignore]
#[test]
fn a013_optional_free_renovation() {
    // Requires CardEffect::OnPlayRenovate with free_building_resources
}

#[ignore]
#[test]
fn a027_prerequisite_requires_both_fireplace_and_cooking_hearth() {
    // Requires CardRequirement::HasImprovement
}

#[ignore]
#[test]
fn a027_optional_build_oven() {
    // Requires CardEffect::OnPlayBuildMajorImprovement
}

#[ignore]
#[test]
fn b001_mandatory_renovation_must_pay_cost() {
    // Requires CardEffect::OnPlayRenovate with normal cost
}

#[ignore]
#[test]
fn b088_conditional_on_exactly_2_rooms() {
    // Requires CardRequirement::RoomCount (or effect condition handling)
}

#[ignore]
#[test]
fn b088_free_renovation_then_optional_build_fences() {
    // Requires CardEffect::OnPlayRenovate (free) + CardEffect::OnPlayBuildFences
}

#[ignore]
#[test]
fn c016_optional_build_fences_free_adjacent_to_fields() {
    // Requires CardEffect::OnPlayBuildFences with free_fences_adjacent_to_fields
}

#[ignore]
#[test]
fn c095_mandatory_build_basketmakers_workshop() {
    // Requires CardEffect::OnPlayBuildMajorImprovement
}

#[ignore]
#[test]
fn e094_mandatory_renovate_then_optional_build_fences() {
    // Requires CardEffect::OnPlayRenovate (normal cost) + CardEffect::OnPlayBuildFences (normal cost)
}

#[ignore]
#[test]
fn e097_conditional_on_3rd_occupation() {
    // Requires CardRequirement::OccupationCountIs (or effect condition handling)
}

#[ignore]
#[test]
fn e097_optional_play_occupation_and_minor_improvement() {
    // Requires CardEffect::OnPlayPlayOccupation + CardEffect::OnPlayPlayMinorImprovement
}

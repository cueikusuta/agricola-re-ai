//! Compose Phase 2 (契約テスト先行コミット, t_85a3bee7) for the special-field
//! batch: B072 農業愛, B113 苗床の管理人, B141 畑の世話人, D025 魔女の踊り場,
//! D075 樹木畑, E068 サクランボ果樹園, E069 スイカ畑, E070 輪作畑,
//! E072 アーティチョーク畑, E080 石の庭.
//!
//! Phase 2 pins the CONTRACT layer only (no engine implementation):
//! 1. every batch card has `data/bga-card-tests/{id}.json` whose cases carry
//!    the integrated compose checklist numbers (trigger / frequency /
//!    min_players / owner_scope / expected.optional / expected.decision_owner
//!    are encoded inside setup/expected because the test schema allows only
//!    id/scope/setup/action/expected/notes per case);
//! 2. spec `review.test_case_ids` == contract case ids (mirrors the Python
//!    gate `scripts/validate_bga_card_specs.py`, set semantics);
//! 3. spec facts true TODAY (wiki cardlist_579/742/744/752, base ledger);
//! 4. existing-engine invariants the batch builds on: `Player::fields()`,
//!    `Player::total_crop()`, `Player::pasture_capacity()`, and a stable
//!    `CardSet::content_hash` slice over existing registry definitions.
//!
//! `scope=legal_play` cases are pinned as data only here; they are executed by
//! Phase 3 integration tests once the behavior exists.
//!
//! Phase 3 debts owed on this same branch (contract files become
//! edit-forbidden after this commit):
//! - implement `Player.card_fields` (grid-independent card fields; FARM_CELLS
//!   stays 15) for the 9 non-B072 cards, and `SowableGood::initial_stack()` ×
//!   `CardField.multiplier` placement: D075 wood 3×2=6, E080 stone 2×3=6,
//!   E068 wood 3×1=3, grain 3 / vegetable 2 elsewhere;
//! - B072 lives on the pasture side: sow into 1–2 space pastures only and
//!   reduce `Player::pasture_capacity()` by 1/2 so validate, breeding and
//!   B098 scoring share one value; sown pasture crops must decrement in the
//!   field phase (no infinite accumulation);
//! - field scoring via the single `Player::fields()` implementation
//!   (grid `Tile::Field` + card_fields `counts_as_field`); each of the 9
//!   "このカードは畑1となる" cards is exactly +1, B072 +1 per sown pasture;
//!   wood/stone never enter `total_crop` scoring and return to supply as
//!   `Good::Wood`/`Good::Stone`;
//! - harvest phase: `harvest_fields()` processes card fields after grid
//!   fields, exactly 1 harvest per card field; E068/E069/E070 hooks fire only
//!   when that harvest empties `remaining`; E070's rotate sow (new
//!   `sow_on_card_field` effect) must not re-fire the hook; E072 grants at
//!   most 1 food per card field per harvest field phase (fallow = 0);
//! - E069 plow and B072 use the engine `fn plow` legality (empty tile, not a
//!   stable, adjacency when fields>0) and are optional decisions
//!   (decision_owner=owner, decline = no-op, no hard error without space);
//! - rebuild `CardField.on_last_harvest` / `on_any_harvest` hooks from card
//!   definitions after save/load (fields are `#[serde(skip)]`);
//! - fix `card_events::handle_add_card_field` to set the actually played card
//!   id as `source_card_id` (currently a `definitions[0]` placeholder) and key
//!   card fields by source card id (duplicate add = hard error);
//! - extend the sow action (`engine::sow` is grid-only `Plant{cell, crop}`)
//!   to card fields and pastures without breaking existing
//!   `Detail::Sow`/`SowDetailed` serialization; wood/stone sowing pays
//!   `Good::Wood`/`Good::Stone` from supply;
//! - B113/B141 purchase/decide flows need a PendingKind (optional
//!   decision_owner=owner); B113 purchases go to supply (spec effects layer);
//!   B141 needs engine `MinimumPlayers(3)` + spec/builder table alignment
//!   (spec eligible_2=no already matches the base ledger);
//! - D025: remove the `PassiveRule::HousingSpace(1)` placeholder, make the
//!   card count +1 occupation, behave as a no-effect Fireplace2 (animal
//!   cooking, vegetable cooking value 2, bread baking, is_cooking, A101 bonus)
//!   without consuming a market Improvement entity or double counting in
//!   A133, reject the occupation action, and forbid oven upgrades; whether
//!   D025 satisfies "前提: 職業N" prerequisites is decided with the virtual
//!   Fireplace2 composition order;
//! - D025 promotion back to bga_checked requires settling the base ledger row
//!   (printed_points "unknown", source=unimplemented_page_only) — the design
//!   decision "0 points" needs ledger/owner confirmation first;
//! - E070/E072/E080 eligibility stays unknown at spec level; the engine
//!   convention applies MinimumPlayers(4);
//! - registering the 10 cards in the pool moves `m6_verified_pool` counts and
//!   the MCTS sample-game digest (AGENTS §18) in the same change.

use agricola_re_ai::cards::CardSet;
use agricola_re_ai::model::{Animal, Cell, Crop, Pasture, Player, Tile};
use agricola_re_ai::registry::{build_default_registry, card_set_from_registry};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

fn data_dir(sub: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("data").join(sub)
}

fn read_json(path: &Path) -> Value {
    let text = fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("parse {}: {e}", path.display()))
}

fn contract(card: &str) -> Value {
    read_json(&data_dir("bga-card-tests").join(format!("{card}.json")))
}

fn spec(card: &str) -> Value {
    read_json(&data_dir("bga-card-specs").join(format!("{card}.json")))
}

/// Required case ids per batch card (Phase 2 integrated checklist).
const BATCH: &[(&str, &[&str])] = &[
    (
        "B072",
        &[
            "B072-sow-on-1-pasture",
            "B072-sow-on-2-pasture",
            "B072-sow-on-3-pasture-denied",
            "B072-animal-capacity-enforced",
            "B072-harvest-reduces-pasture-crop",
            "B072-counts-as-field-and-pasture",
        ],
    ),
    (
        "B113",
        &[
            "B113-on-play-buy-grain",
            "B113-on-play-buy-vegetable",
            "B113-counts-as-field",
            "B113-buy-decline",
            "B113-insufficient-food-cheapest-only",
        ],
    ),
    ("B141", &["B141-normal", "B141-free", "B141-not-triggered"]),
    (
        "D025",
        &[
            "D025-multi-role",
            "D025-multi-role-field",
            "D025-multi-role-occupation",
            "D025-multi-role-oven",
            "D025-playable-only-via-minor-improvement",
        ],
    ),
    ("D075", &["D075-plant-harvest-wood", "D075-counts-as-field"]),
    (
        "E068",
        &[
            "E068-plant-harvest",
            "E068-plant-harvest-wood",
            "E068-last-wood-gains-veg",
        ],
    ),
    (
        "E069",
        &[
            "E069-plant-harvest",
            "E069-plant-harvest-veg",
            "E069-last-veg-plows-field",
        ],
    ),
    (
        "E070",
        &[
            "E070-rotate-grain-to-veg",
            "E070-rotate-veg-to-grain",
            "E070-rotate-decline-idle",
        ],
    ),
    ("E072", &["E072-harvest-gain-food", "E072-fallow-no-food"]),
    (
        "E080",
        &["E080-plant-harvest-stone", "E080-counts-as-field"],
    ),
];

const SCOPES: &[&str] = &[
    "effect_only",
    "legal_play",
    "integration",
    "saved_replay",
    "privacy",
];

fn case<'v>(contract_json: &'v Value, card: &str, id: &str) -> &'v Value {
    contract_json["cases"]
        .as_array()
        .unwrap_or_else(|| panic!("{card}: cases must be an array"))
        .iter()
        .find(|c| c["id"].as_str() == Some(id))
        .unwrap_or_else(|| panic!("{card}: contract case {id} missing"))
}

fn expect_num(case_json: &Value, card: &str, id: &str, key: &str) -> i64 {
    case_json["expected"][key]
        .as_i64()
        .unwrap_or_else(|| panic!("{card}/{id}: expected.{key} must be a number"))
}

fn expect_flag(case_json: &Value, card: &str, id: &str, key: &str) -> bool {
    case_json["expected"][key]
        .as_bool()
        .unwrap_or_else(|| panic!("{card}/{id}: expected.{key} must be a bool"))
}

fn expect_str<'v>(case_json: &'v Value, card: &str, id: &str, key: &str) -> &'v str {
    case_json["expected"][key]
        .as_str()
        .unwrap_or_else(|| panic!("{card}/{id}: expected.{key} must be a string"))
}

// ------------------------------------------------ 1. contract JSON layer

#[test]
fn contract_files_carry_required_cases_with_unique_valid_ids() {
    for (card, required) in BATCH {
        let c = contract(card);
        assert_eq!(
            c["schema_version"].as_i64(),
            Some(1),
            "{card}: schema_version must be 1"
        );
        assert_eq!(c["card_id"].as_str(), Some(*card), "{card}: card_id");
        let ids: Vec<&str> = c["cases"]
            .as_array()
            .expect("cases array")
            .iter()
            .map(|c| c["id"].as_str().expect("case id string"))
            .collect();
        for r in *required {
            assert!(ids.contains(r), "{card}: missing required case {r}");
        }
        let mut sorted = ids.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), ids.len(), "{card}: duplicate case ids");
        for case_json in c["cases"].as_array().unwrap() {
            let scope = case_json["scope"].as_str().expect("scope string");
            assert!(SCOPES.contains(&scope), "{card}: unknown scope {scope}");
            assert!(
                case_json["setup"].is_object() && case_json["expected"].is_object(),
                "{card}: setup/expected must be objects"
            );
            // effect_only cases carry the full trigger contract metadata;
            // legal_play cases are data-only pins executed by Phase 3 tests.
            if scope == "effect_only" {
                for key in ["trigger", "frequency", "min_players"] {
                    assert!(
                        !case_json["setup"][key].is_null(),
                        "{card}/{}: setup.{key} contract metadata missing",
                        case_json["id"].as_str().unwrap()
                    );
                }
            }
        }
    }
}

#[test]
fn checklist_numbers_are_pinned_in_contract_cases() {
    // B072 牧場兼畑: capacity reduction 1 / 2, 3+ spaces denied, harvest decrement.
    let c = contract("B072");
    let one = case(&c, "B072", "B072-sow-on-1-pasture");
    assert_eq!(
        expect_num(one, "B072", "B072-sow-on-1-pasture", "fields_added"),
        1
    );
    assert_eq!(
        expect_num(
            one,
            "B072",
            "B072-sow-on-1-pasture",
            "pasture_capacity_reduction"
        ),
        1
    );
    let two = case(&c, "B072", "B072-sow-on-2-pasture");
    assert_eq!(
        expect_num(
            two,
            "B072",
            "B072-sow-on-2-pasture",
            "pasture_capacity_reduction"
        ),
        2
    );
    let denied = case(&c, "B072", "B072-sow-on-3-pasture-denied");
    assert!(!expect_flag(
        denied,
        "B072",
        "B072-sow-on-3-pasture-denied",
        "sow_allowed"
    ));
    let animals = case(&c, "B072", "B072-animal-capacity-enforced");
    assert_eq!(
        expect_num(
            animals,
            "B072",
            "B072-animal-capacity-enforced",
            "capacity_1_space_after_sow"
        ),
        1
    );
    assert_eq!(
        expect_num(
            animals,
            "B072",
            "B072-animal-capacity-enforced",
            "capacity_2_space_after_sow"
        ),
        2
    );
    assert!(expect_flag(
        animals,
        "B072",
        "B072-animal-capacity-enforced",
        "over_capacity_rejected"
    ));
    let crop = case(&c, "B072", "B072-harvest-reduces-pasture-crop");
    assert_eq!(
        expect_num(
            crop,
            "B072",
            "B072-harvest-reduces-pasture-crop",
            "pasture_crop_delta"
        ),
        -1
    );

    // B113 購入: 1food->grain, 3food->vegetable, decline, insufficient food.
    let c = contract("B113");
    let grain = case(&c, "B113", "B113-on-play-buy-grain");
    assert_eq!(
        expect_num(grain, "B113", "B113-on-play-buy-grain", "food_spent"),
        1
    );
    assert_eq!(
        expect_num(grain, "B113", "B113-on-play-buy-grain", "grain_gained"),
        1
    );
    let veg = case(&c, "B113", "B113-on-play-buy-vegetable");
    assert_eq!(
        expect_num(veg, "B113", "B113-on-play-buy-vegetable", "food_spent"),
        3
    );
    assert!(expect_flag(
        veg,
        "B113",
        "B113-on-play-buy-vegetable",
        "optional"
    ));
    let decline = case(&c, "B113", "B113-buy-decline");
    assert_eq!(
        expect_num(decline, "B113", "B113-buy-decline", "grain_delta"),
        0
    );
    assert_eq!(
        expect_num(decline, "B113", "B113-buy-decline", "vegetable_delta"),
        0
    );
    let poor = case(&c, "B113", "B113-insufficient-food-cheapest-only");
    assert!(!expect_flag(
        poor,
        "B113",
        "B113-insufficient-food-cheapest-only",
        "vegetable_option_available"
    ));

    // B141 交換: 0/1/3 clay -> 1/2/3 grain + decline; min_players 3.
    let c = contract("B141");
    for (id, clay, grain) in [
        ("B141-normal", -3, 3),
        ("B141-free", 0, 1),
        ("B141-not-triggered", 0, 0),
    ] {
        let cj = case(&c, "B141", id);
        assert_eq!(expect_num(cj, "B141", id, "clay_delta"), clay, "{id}");
        assert_eq!(expect_num(cj, "B141", id, "grain_delta"), grain, "{id}");
        assert_eq!(
            cj["setup"]["min_players"].as_i64(),
            Some(3),
            "{id}: B141 is 3+ players only (eligible_2=no)"
        );
    }

    // D025 複合種別.
    let c = contract("D025");
    let field = case(&c, "D025", "D025-multi-role-field");
    assert_eq!(
        field["expected"]["initial_stack_by_crop"]["grain"].as_i64(),
        Some(3),
        "D025 grain stack 3"
    );
    assert_eq!(
        field["expected"]["initial_stack_by_crop"]["vegetable"].as_i64(),
        Some(2),
        "D025 vegetable stack 2"
    );
    assert_eq!(
        expect_num(field, "D025", "D025-multi-role-field", "field_count_bonus"),
        1
    );
    let occ = case(&c, "D025", "D025-multi-role-occupation");
    assert_eq!(
        expect_num(
            occ,
            "D025",
            "D025-multi-role-occupation",
            "occupation_count_delta"
        ),
        1
    );
    let oven = case(&c, "D025", "D025-multi-role-oven");
    assert_eq!(
        expect_str(oven, "D025", "D025-multi-role-oven", "virtual_improvement"),
        "Fireplace2"
    );
    assert!(!expect_flag(
        oven,
        "D025",
        "D025-multi-role-oven",
        "has_effect"
    ));
    assert!(!expect_flag(
        oven,
        "D025",
        "D025-multi-role-oven",
        "consumes_market_improvement"
    ));
    assert!(!expect_flag(
        oven,
        "D025",
        "D025-multi-role-oven",
        "upgrade_to_better_oven"
    ));
    assert!(!expect_flag(
        oven,
        "D025",
        "D025-multi-role-oven",
        "housing_granted"
    ));
    let only_minor = case(&c, "D025", "D025-playable-only-via-minor-improvement");
    assert!(!expect_flag(
        only_minor,
        "D025",
        "D025-playable-only-via-minor-improvement",
        "occupation_action_allowed"
    ));

    // D075 樹木畑: 3*2=6 wood.
    let c = contract("D075");
    let plant = case(&c, "D075", "D075-plant-harvest-wood");
    assert_eq!(
        expect_num(
            plant,
            "D075",
            "D075-plant-harvest-wood",
            "wood_remaining_after_sow"
        ),
        6
    );
    assert_eq!(
        expect_num(plant, "D075", "D075-plant-harvest-wood", "initial_stack"),
        3
    );
    assert_eq!(
        expect_num(plant, "D075", "D075-plant-harvest-wood", "multiplier"),
        2
    );
    assert!(expect_flag(
        plant,
        "D075",
        "D075-plant-harvest-wood",
        "grain_vegetable_denied"
    ));
    let count = case(&c, "D075", "D075-counts-as-field");
    assert_eq!(
        expect_num(count, "D075", "D075-counts-as-field", "field_count_bonus"),
        1
    );
    assert!(expect_flag(
        count,
        "D075",
        "D075-counts-as-field",
        "wood_not_in_crop_scoring"
    ));

    // E068 サクランボ果樹園: 3*1=3 wood, vegetable on the last harvest only.
    let c = contract("E068");
    let plant = case(&c, "E068", "E068-plant-harvest-wood");
    assert_eq!(
        expect_num(
            plant,
            "E068",
            "E068-plant-harvest-wood",
            "wood_remaining_after_sow"
        ),
        3
    );
    assert_eq!(
        expect_num(plant, "E068", "E068-plant-harvest-wood", "multiplier"),
        1
    );
    let last = case(&c, "E068", "E068-last-wood-gains-veg");
    assert_eq!(
        expect_num(
            last,
            "E068",
            "E068-last-wood-gains-veg",
            "vegetable_gained_on_last_harvest"
        ),
        1
    );
    assert!(expect_flag(
        last,
        "E068",
        "E068-last-wood-gains-veg",
        "fires_only_when_remaining_zero"
    ));
    assert!(expect_flag(
        last,
        "E068",
        "E068-last-wood-gains-veg",
        "re_sow_allowed_after_empty"
    ));

    // E069 スイカ畑: vegetables only, plow hook optional under engine plow legality.
    let c = contract("E069");
    let plant = case(&c, "E069", "E069-plant-harvest-veg");
    assert!(expect_flag(
        plant,
        "E069",
        "E069-plant-harvest-veg",
        "vegetable_only"
    ));
    assert_eq!(
        expect_num(
            plant,
            "E069",
            "E069-plant-harvest-veg",
            "vegetable_remaining_after_sow"
        ),
        2
    );
    assert!(expect_flag(
        plant,
        "E069",
        "E069-plant-harvest-veg",
        "can_play_requires_2_occupations"
    ));
    let plow = case(&c, "E069", "E069-last-veg-plows-field");
    assert!(expect_flag(
        plow,
        "E069",
        "E069-last-veg-plows-field",
        "decline_allowed"
    ));
    assert!(expect_flag(
        plow,
        "E069",
        "E069-last-veg-plows-field",
        "no_empty_cell_no_error"
    ));
    assert!(expect_flag(
        plow,
        "E069",
        "E069-last-veg-plows-field",
        "plow_legality_matches_engine_plow"
    ));

    // E070 輪作畑: rotate sow without refiring, decline leaves it empty.
    let c = contract("E070");
    let to_veg = case(&c, "E070", "E070-rotate-grain-to-veg");
    assert_eq!(
        expect_num(
            to_veg,
            "E070",
            "E070-rotate-grain-to-veg",
            "vegetable_remaining_after_rotate"
        ),
        2
    );
    assert!(expect_flag(
        to_veg,
        "E070",
        "E070-rotate-grain-to-veg",
        "rotate_does_not_refire_hook"
    ));
    let to_grain = case(&c, "E070", "E070-rotate-veg-to-grain");
    assert_eq!(
        expect_num(
            to_grain,
            "E070",
            "E070-rotate-veg-to-grain",
            "grain_remaining_after_rotate"
        ),
        3
    );
    let idle = case(&c, "E070", "E070-rotate-decline-idle");
    assert!(expect_flag(
        idle,
        "E070",
        "E070-rotate-decline-idle",
        "no_late_regeneration"
    ));

    // E072 アーティチョーク畑: +1 food per harvest with >=1 good, fallow = 0.
    let c = contract("E072");
    let gain = case(&c, "E072", "E072-harvest-gain-food");
    assert_eq!(
        expect_num(gain, "E072", "E072-harvest-gain-food", "food_gained"),
        1
    );
    assert_eq!(
        gain["setup"]["max_once_per_field_per_harvest"].as_bool(),
        Some(true)
    );
    let fallow = case(&c, "E072", "E072-fallow-no-food");
    assert_eq!(
        expect_num(fallow, "E072", "E072-fallow-no-food", "food_gained"),
        0
    );

    // E080 石の庭: 2*3=6 stone, stone only.
    let c = contract("E080");
    let plant = case(&c, "E080", "E080-plant-harvest-stone");
    assert_eq!(
        expect_num(
            plant,
            "E080",
            "E080-plant-harvest-stone",
            "stone_remaining_after_sow"
        ),
        6
    );
    assert_eq!(
        expect_num(plant, "E080", "E080-plant-harvest-stone", "initial_stack"),
        2
    );
    assert_eq!(
        expect_num(plant, "E080", "E080-plant-harvest-stone", "multiplier"),
        3
    );
    assert!(expect_flag(
        plant,
        "E080",
        "E080-plant-harvest-stone",
        "stone_not_in_crop_scoring"
    ));
    let count = case(&c, "E080", "E080-counts-as-field");
    assert_eq!(
        expect_num(count, "E080", "E080-counts-as-field", "field_count_bonus"),
        1
    );
}

// ------------------------------------------------ 2. spec/contract alignment

#[test]
fn spec_test_case_ids_match_contract_cases_exactly() {
    for (card, _) in BATCH {
        let s = spec(card);
        let spec_ids: Vec<String> = s["review"]["test_case_ids"]
            .as_array()
            .unwrap_or_else(|| panic!("{card}: review.test_case_ids array"))
            .iter()
            .map(|v| v.as_str().expect("id string").to_owned())
            .collect();
        let c = contract(card);
        let case_ids: Vec<String> = c["cases"]
            .as_array()
            .expect("cases array")
            .iter()
            .map(|v| v["id"].as_str().expect("id string").to_owned())
            .collect();
        let mut a = spec_ids.clone();
        a.sort();
        let mut b = case_ids.clone();
        b.sort();
        assert_eq!(
            a, b,
            "{card}: spec.test_case_ids must equal contract cases (set)"
        );
    }
}

// ------------------------------------------------ 3. spec facts true today

#[test]
fn wiki_resolved_play_facts_are_pinned() {
    // D075 樹木畑: wiki cardlist_579 / ledger: food:1, 職業1, 1 point.
    let s = spec("D075");
    assert_eq!(s["play"]["cost"][0]["good"].as_str(), Some("food"));
    assert_eq!(s["play"]["cost"][0]["amount"].as_i64(), Some(1));
    assert_eq!(
        s["play"]["prerequisites"][0]["predicate"].as_str(),
        Some("occupation_count")
    );
    assert_eq!(
        s["play"]["prerequisites"][0]["params"]["n"].as_i64(),
        Some(1)
    );
    assert_eq!(s["play"]["printed_points"].as_i64(), Some(1));
    assert_eq!(s["review"]["status"].as_str(), Some("bga_checked"));
    assert_eq!(s["identity"]["kind"].as_str(), Some("minor_improvement"));
    assert_eq!(
        s["effects"][0]["steps"][0]["params"]["multiplier"].as_i64(),
        Some(2)
    );
    assert_eq!(
        s["effects"][0]["steps"][0]["params"]["sowable"][0].as_str(),
        Some("wood")
    );
    assert_eq!(
        s["effects"][0]["steps"][0]["params"]["sow_like"].as_str(),
        Some("grain")
    );
    assert!(
        s["bga"]["references"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["url"].as_str().unwrap_or_default().contains("?p=2846")),
        "D075 must reference the wiki card page ?p=2846"
    );

    // E072 アーティチョーク畑: wiki cardlist_744: wood:1, 職業2, 1 point.
    let s = spec("E072");
    assert_eq!(s["play"]["cost"][0]["good"].as_str(), Some("wood"));
    assert_eq!(s["play"]["cost"][0]["amount"].as_i64(), Some(1));
    assert_eq!(
        s["play"]["prerequisites"][0]["params"]["n"].as_i64(),
        Some(2)
    );
    assert_eq!(s["play"]["printed_points"].as_i64(), Some(1));
    assert_eq!(s["review"]["status"].as_str(), Some("bga_checked"));
    assert!(
        s["bga"]["references"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["url"].as_str().unwrap_or_default().contains("?p=2681")),
        "E072 must reference the wiki card page ?p=2681"
    );

    // E070 輪作畑: wiki cardlist_742: free, 職業1, 0 points.
    let s = spec("E070");
    assert_eq!(s["play"]["cost"].as_array().map(Vec::len), Some(0));
    assert_eq!(
        s["play"]["prerequisites"][0]["params"]["n"].as_i64(),
        Some(1)
    );
    assert_eq!(s["play"]["printed_points"].as_i64(), Some(0));
    assert_eq!(s["review"]["status"].as_str(), Some("bga_checked"));
    let ops: Vec<&str> = s["effects"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|e| e["steps"].as_array().unwrap())
        .filter_map(|st| st["operation"].as_str())
        .collect();
    assert!(
        ops.contains(&"sow_on_card_field"),
        "E070 rotate uses sow_on_card_field"
    );

    // E080 石の庭: wiki cardlist_752: free, no prerequisite, 0 points.
    let s = spec("E080");
    assert_eq!(s["play"]["cost"].as_array().map(Vec::len), Some(0));
    assert_eq!(s["play"]["prerequisites"].as_array().map(Vec::len), Some(0));
    assert_eq!(s["play"]["printed_points"].as_i64(), Some(0));
    assert_eq!(s["review"]["status"].as_str(), Some("bga_checked"));
    assert_eq!(
        s["effects"][0]["steps"][0]["params"]["multiplier"].as_i64(),
        Some(3)
    );
    assert_eq!(
        s["effects"][0]["steps"][0]["params"]["sowable"][0].as_str(),
        Some("stone")
    );
    assert_eq!(
        s["effects"][0]["steps"][0]["params"]["sow_like"].as_str(),
        Some("vegetable")
    );
}

#[test]
fn identity_kinds_and_eligibility_match_the_base_ledger() {
    // Base ledger kinds (data/bga-card-base-ledger.csv).
    for (card, kind) in [
        ("B072", "minor_improvement"),
        ("B113", "occupation"),
        ("B141", "occupation"),
        ("D025", "multi_type"),
        ("D075", "minor_improvement"),
        ("E068", "minor_improvement"),
        ("E069", "minor_improvement"),
        ("E070", "minor_improvement"),
        ("E072", "minor_improvement"),
        ("E080", "minor_improvement"),
    ] {
        assert_eq!(
            spec(card)["identity"]["kind"].as_str(),
            Some(kind),
            "{card}: identity.kind"
        );
    }
    // B141 is 3+ players only (ledger eligible_2=no) — the spec layer already
    // agrees; the engine MinimumPlayers(3) is a Phase 3 debt.
    let b141 = spec("B141")["bga"]["eligibility"].clone();
    assert_eq!(b141["2"].as_str(), Some("no"));
    assert_eq!(b141["3"].as_str(), Some("yes"));
    assert_eq!(b141["4"].as_str(), Some("yes"));
    // E068/E069/E070/E072/E080 keep spec-level unknown: the base ledger
    // records eligibility_basis=unknown with no official source for these
    // cards, so the spec must not claim a player-count eligibility the
    // ledger does not carry (spec == ledger gate). E068/E069 previously
    // asserted yes/yes/yes without an official basis; aligned to the
    // ledger here. Engine convention unknown -> MinimumPlayers(4) is a
    // Phase 3 decision.
    for card in ["E068", "E069", "E070", "E072", "E080"] {
        let elig = spec(card)["bga"]["eligibility"].clone();
        for n in ["2", "3", "4"] {
            assert_eq!(elig[n].as_str(), Some("unknown"), "{card}: eligibility {n}");
        }
    }
}

// ------------------------------------------------ 4. existing engine invariants

#[test]
fn grid_field_scoring_and_crop_totals_the_batch_extends() {
    let mut p = Player::new(0, 10);
    assert_eq!(p.fields(), 0, "a fresh farm has no fields");
    p.farm[2] = Cell {
        tile: Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3,
        },
        stable: false,
        stable_animal: None,
        clay_tokens: 0,
        wood_on_room: 0,
        // main merge (C006 石取り作業): the field became required; these pinned
        // grid fields carry no stones.
        field_stones: 0,
        stable_extra: 0,
    };
    p.farm[7] = Cell {
        tile: Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 2,
        },
        stable: false,
        stable_animal: None,
        clay_tokens: 0,
        wood_on_room: 0,
        field_stones: 0,
        stable_extra: 0,
    };
    assert_eq!(p.fields(), 2, "fields() counts grid Tile::Field cells");
    assert_eq!(
        p.total_crop(Crop::Grain),
        3,
        "supply grain + grid field grain"
    );
    assert_eq!(p.total_crop(Crop::Vegetable), 2);
    // Phase 3: fields() and total_crop() gain card_fields contributions without
    // changing these grid-only results.
}

#[test]
fn pasture_capacity_formula_the_b072_reduction_builds_on() {
    let mut p = Player::new(0, 0);
    p.farm[0].tile = Tile::Pasture { id: 0 };
    p.farm[1].tile = Tile::Pasture { id: 1 };
    let one_cell = Pasture {
        id: 0,
        cells: vec![0],
        animal: Some(Animal::Sheep),
        quantity: 2,
    };
    assert_eq!(
        p.pasture_capacity(&one_cell),
        2,
        "1 cell, no stable: 2 slots"
    );
    p.farm[0].stable = true;
    assert_eq!(p.pasture_capacity(&one_cell), 4, "1 cell + stable: 4 slots");
    p.pasture_capacity_bonus = 3;
    assert_eq!(p.pasture_capacity(&one_cell), 7, "bonus adds after stables");
    let two_cells = Pasture {
        id: 1,
        cells: vec![0, 1],
        animal: Some(Animal::Cattle),
        quantity: 4,
    };
    assert_eq!(
        p.pasture_capacity(&two_cells),
        11,
        "2 cells + stable: 8 + bonus 3"
    );
    // Phase 3: B072 sow reduces these by 1 (1-space) / 2 (2-space) inside
    // pasture_capacity() so validate/breeding/scoring share one value.
}

/// Stable slice over EXISTING registry definitions: Phase 3 may append
/// CardEffect variants and new cards, but must not move these bytes
/// (content_hash protection, compose Phase 3 rule).
fn existing_definitions_slice_hash() -> String {
    let registry = build_default_registry().expect("default registry builds");
    let set = card_set_from_registry(&registry);
    let keep = ["C004", "C005", "D005", "B006", "B007"];
    let defs: Vec<_> = set
        .definitions
        .iter()
        .filter(|d| keep.contains(&d.id.as_str()))
        .cloned()
        .collect();
    assert_eq!(
        defs.len(),
        keep.len(),
        "pinned cards must exist in the registry"
    );
    CardSet { definitions: defs }.content_hash()
}

#[test]
fn existing_definition_slice_content_hash_is_stable() {
    assert_eq!(
        existing_definitions_slice_hash(),
        "9ab511425686dc3bd939873209efbc312c35c9feb30c2ad2d070339bf5b08bfb",
        "existing card definitions must keep their serialized bytes"
    );
}

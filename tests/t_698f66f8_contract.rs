//! Integration contract tests for Kanban card t_698f66f8
//! (アクションスペース使用時トリガー（追加コストによる購入・交換）18枚).
//!
//! Phase 2 (contract-test-first commit): these tests pin the machine-checkable
//! part of the integration contract against `data/bga-card-specs/*.json` and
//! `data/bga-card-tests/*.json`.  The engine-level behaviour itself is
//! implemented in the follow-up phase and is verified via the engine/dispatch
//! path (ch03_afterworker_space_cards.rs pattern) plus the expectations
//! recorded here.
//!
//! Contract invariants pinned here (from the card's Phase 2 checklist):
//! 1. Timing split: C112/D119 are Before (snapshot before_event); the other 16
//!    cards are After (snapshot after_event).
//! 2. Optional purchases are decline-able (`optional: true` with
//!    `decision_owner: owner`) and a complete no-op when unaffordable.
//! 3. Space names resolve to real engine `Space` variants (serde snake_case);
//!    legacy spec spellings map onto the contract sets below.
//! 4. Player-count gates follow the spec eligibility (2:no -> 3, 3:no -> 4,
//!    otherwise ungated); E075/E082 stay ungated with unknown eligibility.
//!    NOTE: the Phase 2 checklist lists D137 as MinimumPlayers(4) while the
//!    committed spec (deck-numbering rule) says 3p-eligible; the discrepancy
//!    is reported on the card instead of guessed away here.
//! 5. needs_resolution cards stay fail-closed (C168 effects empty, D039
//!    effects null, unresolved_fields non-empty).
//! 6. Every card's test contract carries the mandatory decline / no-op /
//!    non-target / exclusivity / boundary cases.

use agricola_re_ai::model::Space;
use serde_json::Value;

const IDS: [&str; 18] = [
    "A138", "A147", "A168", "B146", "B147", "B166", "C082", "C112", "C126", "C138", "C168", "D039",
    "D073", "D119", "D125", "D137", "E075", "E082",
];

const NEEDS_RESOLUTION: [&str; 8] = [
    "C126", "C168", "D039", "D073", "D119", "D125", "D137", "E075",
];

/// Space ids as serialized by `serde` (snake_case) for the variants the
/// contract uses.  Asserted against the real enum below.
const ALL_SPACE_NAMES: [&str; 32] = [
    "forest",
    "clay_pit",
    "reed_bank",
    "fishing",
    "day_laborer",
    "grain_seeds",
    "farmland",
    "farm_expansion",
    "meeting_place",
    "lessons",
    "extra_lessons",
    "major_improvement",
    "fencing",
    "grain_utilization",
    "sheep_market",
    "family_growth_with_room",
    "house_redevelopment",
    "western_quarry",
    "vegetable_seeds",
    "pig_market",
    "cattle_market",
    "eastern_quarry",
    "family_growth_no_room",
    "cultivation",
    "farm_redevelopment",
    "copse",
    "resource_market",
    "animal_market",
    "modest_family_growth",
    "grove",
    "hollow",
    "traveling_players",
];

/// Wood accumulation spaces (「木材の累積スペース」).
const WOOD_SPACES: [&str; 4] = ["forest", "copse", "grove", "hollow"];
/// Building-material accumulation spaces (「建設資材の累積スペース」).
const BUILDING_MATERIAL_SPACES: [&str; 8] = [
    "forest",
    "clay_pit",
    "reed_bank",
    "western_quarry",
    "eastern_quarry",
    "copse",
    "grove",
    "hollow",
];
/// Spaces with a fence- or room-building action (「柵の建設」「部屋の建設」).
const FENCE_ROOM_SPACES: [&str; 2] = ["fencing", "farm_expansion"];

/// Legacy spec spellings -> contract space sets (Phase 3 normalizes the spec
/// JSON to the real Space ids; until then both spellings are accepted).
fn legacy_resolution(id: &str) -> Option<Vec<&'static str>> {
    match id {
        "cumulative_wood" | "wood_accumulation" => Some(WOOD_SPACES.to_vec()),
        "cumulative_resources" => Some(BUILDING_MATERIAL_SPACES.to_vec()),
        "fence_build" | "build_room" => Some(FENCE_ROOM_SPACES.to_vec()),
        "lesson" => Some(vec!["lessons"]),
        _ => None,
    }
}

/// (is_before_card, contract space set with real Space serde names)
type CardContract = (bool, Vec<&'static str>);

fn contract(id: &'static str) -> CardContract {
    let (before, spaces): (bool, Vec<&'static str>) = match id {
        "A138" => (false, vec!["fishing"]),
        "A147" => (false, vec!["sheep_market", "pig_market", "cattle_market"]),
        "A168" => (false, vec!["lessons"]),
        "B146" => (false, BUILDING_MATERIAL_SPACES.to_vec()),
        "B147" => (false, WOOD_SPACES.to_vec()),
        "B166" => (false, vec!["grain_seeds"]),
        "C082" => (false, vec!["day_laborer"]),
        "C112" => (true, vec!["grain_utilization", "farmland", "cultivation"]),
        "C126" => (false, vec!["day_laborer"]),
        "C138" => (false, vec!["day_laborer"]),
        "C168" => (false, vec!["day_laborer"]),
        "D039" => (false, WOOD_SPACES.to_vec()),
        "D073" => (false, vec!["fishing"]),
        "D119" => (true, FENCE_ROOM_SPACES.to_vec()),
        "D125" => {
            let mut v = WOOD_SPACES.to_vec();
            v.push("clay_pit");
            (false, v)
        }
        "D137" => (false, vec!["lessons"]),
        "E075" => (false, WOOD_SPACES.to_vec()),
        "E082" => (false, vec!["day_laborer"]),
        other => panic!("unknown contract card {other}"),
    };
    (before, spaces)
}

/// Mandatory case ids per card (checklist-critical categories).
fn required_cases(id: &str) -> Vec<&'static str> {
    match id {
        "A138" => vec![
            "A138-normal",
            "A138-declined",
            "A138-insufficient-wood",
            "A138-not-triggered",
        ],
        "A147" => vec![
            "A147-sheep",
            "A147-declined",
            "A147-insufficient-food",
            "A147-not-triggered",
            "A147-one-market-per-use",
            "A147-overflow-discards-when-full",
        ],
        "A168" => vec![
            "A168-sheep",
            "A168-declined",
            "A168-max-one-animal",
            "A168-insufficient-food",
            "A168-not-triggered",
        ],
        "B146" => vec![
            "B146-normal",
            "B146-not-triggered",
            "B146-no-hand",
            "B146-c035-conflict",
            "B146-non-accumulation-space",
        ],
        "B147" => vec![
            "B147-normal",
            "B147-not-triggered",
            "B147-insufficient-grain",
            "B147-non-wood-space",
        ],
        "B166" => vec![
            "B166-normal",
            "B166-not-triggered",
            "B166-insufficient-food",
            "B166-not-triggered-other-space",
        ],
        "C082" => vec![
            "C082-normal",
            "C082-not-enough",
            "C082-declined",
            "C082-other-space",
        ],
        "C112" => vec![
            "C112-normal",
            "C112-edge",
            "C112-declined",
            "C112-insufficient-food",
            "C112-bought-grain-sow-integration",
        ],
        "C126" => vec![
            "C126-day-laborer",
            "C126-day-laborer-with-stone",
            "C126-declined-stone",
            "C126-insufficient-food",
            "C126-not-triggered-other-space",
        ],
        "C138" => vec![
            "C138-sheep",
            "C138-grain",
            "C138-buy-boar",
            "C138-buy-cattle",
            "C138-not-triggered",
            "C138-declined",
            "C138-requires-capacity",
        ],
        "C168" => vec![
            "C168-normal",
            "C168-decline-pays-normal-food",
            "C168-pay-remaining-harvests-round4",
            "C168-insufficient-food-for-harvest-cost",
        ],
        "D039" => vec![
            "D039-buy-bonus-with-boar",
            "D039-declined",
            "D039-no-boar-no-offer",
            "D039-insufficient-food",
        ],
        "D073" => vec![
            "D073-fishing-buy-grain",
            "D073-fishing-decline",
            "D073-insufficient-food",
            "D073-not-triggered-other-space",
            "D073-exclusive-one-purchase",
        ],
        "D119" => vec![
            "D119-choose-wood",
            "D119-choose-exchange-2-wood",
            "D119-no-wood-to-exchange",
            "D119-declined",
            "D119-exchange-capped-at-2",
            "D119-reed-usable-for-fence-integration",
        ],
        "D125" => vec![
            "D125-wood-space-buy-reed",
            "D125-clay-space-buy-stone",
            "D125-declined",
            "D125-insufficient-food",
            "D125-exactly-one-per-use",
            "D125-not-triggered-other-space",
        ],
        "D137" => vec![
            "D137-lesson-buy-materials",
            "D137-lesson-no-buy",
            "D137-same-type-two-forbidden",
            "D137-cattle-costs-2",
        ],
        "E075" => vec![
            "E075-use-space-pay-stone",
            "E075-use-space-no-stone",
            "E075-declined",
            "E075-not-triggered-other-space",
            "E075-stone-returns-to-common-supply",
        ],
        "E082" => vec![
            "E082-on-play-food",
            "E082-exchange-on-day-laborer",
            "E082-declined",
            "E082-no-resource-no-offer",
            "E082-same-type-forbidden",
        ],
        other => panic!("unknown required cases for {other}"),
    }
}

fn root() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

fn load_json(path: std::path::PathBuf) -> Value {
    let text =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("parse {}: {e}", path.display()))
}

fn spec_path(id: &str) -> std::path::PathBuf {
    root()
        .join("data")
        .join("bga-card-specs")
        .join(format!("{id}.json"))
}

fn test_path(id: &str) -> std::path::PathBuf {
    root()
        .join("data")
        .join("bga-card-tests")
        .join(format!("{id}.json"))
}

/// Trigger spellings that mean "worker used a space".
fn is_worker_space_trigger(trigger: &str) -> bool {
    matches!(
        trigger,
        "after_worker_space" | "before_worker_space" | "on_use_day_laborer" | "on_action_use"
    )
}

/// The serde name of a Space variant, asserting our table stays in sync with
/// the real engine enum.
fn serde_space_name(space: Space) -> String {
    let v = serde_json::to_value(space).expect("Space serializes");
    match v {
        Value::String(s) => s,
        other => panic!("unexpected Space serialization: {other}"),
    }
}

#[test]
fn space_name_table_is_grounded_in_the_engine_space_enum() {
    let variants = [
        Space::Forest,
        Space::ClayPit,
        Space::ReedBank,
        Space::Fishing,
        Space::DayLaborer,
        Space::GrainSeeds,
        Space::Farmland,
        Space::FarmExpansion,
        Space::MeetingPlace,
        Space::Lessons,
        Space::ExtraLessons,
        Space::MajorImprovement,
        Space::Fencing,
        Space::GrainUtilization,
        Space::SheepMarket,
        Space::FamilyGrowthWithRoom,
        Space::HouseRedevelopment,
        Space::WesternQuarry,
        Space::VegetableSeeds,
        Space::PigMarket,
        Space::CattleMarket,
        Space::EasternQuarry,
        Space::FamilyGrowthNoRoom,
        Space::Cultivation,
        Space::FarmRedevelopment,
        Space::Copse,
        Space::ResourceMarket,
        Space::AnimalMarket,
        Space::ModestFamilyGrowth,
        Space::Grove,
        Space::Hollow,
        Space::TravelingPlayers,
    ];
    let actual: Vec<String> = variants.iter().map(|s| serde_space_name(*s)).collect();
    for name in ALL_SPACE_NAMES {
        assert!(
            actual.iter().any(|a| a == name),
            "engine Space enum no longer serializes to {name:?}; update the contract table"
        );
    }
    for id in IDS {
        let (_, spaces) = contract(id);
        for space in &spaces {
            assert!(
                ALL_SPACE_NAMES.contains(space),
                "{id}: contract space {space:?} is not a real Space variant"
            );
        }
    }
}

#[test]
fn before_after_timing_split_matches_the_contract() {
    for id in IDS {
        let (before, spaces) = contract(id);
        let spec = load_json(spec_path(id));
        let effects = match spec.get("effects") {
            Some(Value::Array(e)) => e.clone(),
            Some(Value::Null) | None => {
                assert!(
                    NEEDS_RESOLUTION.contains(&id),
                    "{id}: effects missing but card is not fail-closed"
                );
                continue;
            }
            other => panic!("{id}: unexpected effects {other:?}"),
        };
        if effects.is_empty() {
            assert!(
                NEEDS_RESOLUTION.contains(&id),
                "{id}: empty effects but card is not fail-closed"
            );
            continue;
        }
        let mut saw_worker_space_effect = false;
        for e in &effects {
            let trigger = e["trigger"].as_str().unwrap_or_default();
            if !is_worker_space_trigger(trigger) {
                continue;
            }
            saw_worker_space_effect = true;
            let snapshot = e["snapshot"].as_str().unwrap_or_default();
            if before {
                assert_eq!(
                    trigger, "before_worker_space",
                    "{id}: must be a Before card"
                );
                assert_eq!(
                    snapshot, "before_event",
                    "{id}: Before card must snapshot before_event"
                );
            } else {
                assert_ne!(
                    trigger, "before_worker_space",
                    "{id}: must be an After card"
                );
                assert_eq!(
                    snapshot, "after_event",
                    "{id}: After card must snapshot after_event"
                );
            }
            // conditions must resolve into the contract space set
            let conditions = e["conditions"].as_array().cloned().unwrap_or_default();
            if conditions.is_empty() {
                // e.g. C138's on_use_day_laborer trigger carries the space itself
                assert_eq!(
                    trigger, "on_use_day_laborer",
                    "{id}: worker-space effect without conditions must encode the space in the trigger"
                );
                assert!(
                    spaces.contains(&"day_laborer"),
                    "{id}: on_use_day_laborer must map into the contract set"
                );
                continue;
            }
            for cond in &conditions {
                let predicate = cond["predicate"].as_str().unwrap_or_default();
                let params = &cond["params"];
                let ids_in_condition: Vec<String> = if let Some(s) = params["space"].as_str() {
                    vec![s.to_string()]
                } else if let Some(list) = params["spaces"].as_array() {
                    list.iter()
                        .filter_map(|v| v.as_str().map(str::to_string))
                        .collect()
                } else if let Some(s) = params["name"].as_str() {
                    vec![s.to_string()]
                } else {
                    Vec::new()
                };
                if predicate == "worker_space_used" || predicate == "action_space_used" {
                    assert!(
                        !ids_in_condition.is_empty(),
                        "{id}: {predicate} carries no space id"
                    );
                }
                for space_id in ids_in_condition {
                    let allowed: Vec<&str> =
                        legacy_resolution(&space_id).unwrap_or_else(|| vec![space_id.as_str()]);
                    for allowed_space in allowed {
                        assert!(
                            spaces.contains(&allowed_space),
                            "{id}: condition space {space_id:?} resolves to {allowed_space:?} which is outside the contract set {:?}",
                            spaces
                        );
                    }
                }
            }
        }
        assert!(
            saw_worker_space_effect || NEEDS_RESOLUTION.contains(&id),
            "{id}: no worker-space trigger found even though the card is resolved"
        );
    }
}

#[test]
fn optional_purchases_are_declineable_and_fail_closed_cards_stay_unresolved() {
    for id in IDS {
        let spec = load_json(spec_path(id));
        let review = &spec["review"];
        if NEEDS_RESOLUTION.contains(&id) {
            assert_eq!(
                review["status"].as_str(),
                Some("needs_resolution"),
                "{id}: must stay fail-closed until resolved"
            );
            let unresolved = review["unresolved_fields"]
                .as_array()
                .expect("unresolved list");
            assert!(
                !unresolved.is_empty(),
                "{id}: needs_resolution requires non-empty unresolved_fields"
            );
            if id == "C168" {
                assert!(
                    spec["effects"]
                        .as_array()
                        .map(|e| e.is_empty())
                        .unwrap_or(true),
                    "{id}: C168 effects must stay empty until the semantics are resolved"
                );
            }
            if id == "D039" {
                assert!(
                    spec["effects"].is_null(),
                    "{id}: D039 effects must stay null until the full text is resolved"
                );
            }
            continue;
        }
        assert_eq!(
            review["status"].as_str(),
            Some("bga_checked"),
            "{id}: resolved card must be bga_checked"
        );
        let effects = spec["effects"].as_array().expect("effects array");
        for e in effects {
            let trigger = e["trigger"].as_str().unwrap_or_default();
            if !is_worker_space_trigger(trigger) {
                continue;
            }
            // purchase-type worker-space effects are optional and owner-decided
            if e["optional"].as_bool() == Some(true) {
                assert_eq!(
                    e["decision_owner"].as_str(),
                    Some("owner"),
                    "{id}: optional effect must be decided by the owner"
                );
                assert_eq!(
                    e["frequency"].as_str(),
                    Some("every_use"),
                    "{id}: per-use card must fire every_use"
                );
            }
        }
        // card-specific structure pins
        match id {
            "A138" => {
                let step = &effects[0]["steps"][1];
                assert_eq!(step["params"]["good"], "food");
                assert_eq!(step["params"]["amount"]["op"], "per");
                assert_eq!(step["params"]["amount"]["args"][0]["args"][0], "person");
                assert_eq!(step["params"]["amount"]["args"][1], 1);
            }
            "A147" => {
                let gain = &effects[0]["steps"][1];
                let table = &gain["params"]["good"]["args"][1];
                assert_eq!(table["pig_market"], "wild_boar", "pig market -> wild boar");
                assert_eq!(table["sheep_market"], "sheep");
                assert_eq!(table["cattle_market"], "cattle");
            }
            "B146" => {
                let give = &effects[0]["steps"][0]["params"]["options"][0]["give"][0];
                assert_eq!(give["good"], "card", "B146 pays with one hand card");
            }
            "C138" => {
                assert_eq!(effects[0]["decision_owner"].as_str(), Some("owner"));
                let options = effects[0]["steps"][0]["params"]["options"]
                    .as_array()
                    .expect("C138 exclusive options");
                assert_eq!(options.len(), 4, "C138 offers exactly 4 exclusive options");
                assert_eq!(effects[0]["steps"][0]["params"]["exclusive"], true);
                let buy_boar = &options[2];
                let buy_cattle = &options[3];
                assert_eq!(buy_boar["requires_capacity"], true);
                assert_eq!(buy_cattle["requires_capacity"], true);
            }
            "E075" => {
                let step = &effects[0]["steps"][0]["params"];
                assert_eq!(step["give_target"], "general_supply");
                assert_eq!(step["receive_amount"], 3);
            }
            _ => {}
        }
    }
}

#[test]
fn player_count_gates_follow_the_eligibility_contract() {
    for id in IDS {
        let spec = load_json(spec_path(id));
        let eligibility = &spec["bga"]["eligibility"];
        let two = eligibility["2"].as_str().unwrap_or_default();
        let three = eligibility["3"].as_str().unwrap_or_default();
        if id == "E075" || id == "E082" {
            assert_eq!(
                two, "unknown",
                "{id}: E-deck eligibility stays unknown (no gate)"
            );
            assert_eq!(
                three, "unknown",
                "{id}: E-deck eligibility stays unknown (no gate)"
            );
            assert_eq!(
                eligibility["4"].as_str(),
                Some("unknown"),
                "{id}: E-deck eligibility stays unknown (no gate)"
            );
            continue;
        }
        // The engine-side Prerequisite must mirror the spec eligibility:
        // 2:no + 3:no -> MinimumPlayers(4); 2:no + 3:yes -> MinimumPlayers(3);
        // otherwise no player-count gate.
        let expected_gate: Option<u32> = match (two, three) {
            ("no", "no") => Some(4),
            ("no", "yes") => Some(3),
            _ => None,
        };
        match expected_gate {
            Some(4) => {
                assert_eq!(
                    eligibility["4"].as_str(),
                    Some("yes"),
                    "{id}: playable with 4"
                );
            }
            Some(3) => {
                assert_eq!(
                    eligibility["3"].as_str(),
                    Some("yes"),
                    "{id}: playable with 3"
                );
            }
            None => {}
            other => panic!("{id}: unexpected gate {other:?}"),
        }
    }
}

/// Space ids that may appear inside test-contract actions.
fn collect_action_space_ids(action: &Value, out: &mut Vec<(String, String)>) {
    let obj = match action.as_object() {
        Some(o) => o,
        None => return,
    };
    for (key, value) in obj {
        if matches!(key.as_str(), "space" | "use_space" | "use" | "name") {
            if let Some(s) = value.as_str() {
                out.push((key.clone(), s.to_string()));
            }
        }
        if key == "use_action_space" {
            collect_action_space_ids(value, out);
        }
        if key == "then_use_action" {
            if let Some(s) = value.as_str() {
                out.push((key.clone(), s.to_string()));
            }
        }
    }
}

#[test]
fn test_contracts_carry_the_mandatory_checklist_cases() {
    for id in IDS {
        let (before, _) = contract(id);
        let spec = load_json(spec_path(id));
        let test = load_json(test_path(id));
        let cases = test["cases"].as_array().expect("cases array");
        assert!(!cases.is_empty(), "{id}: no test cases");

        // review.test_case_ids and the case list stay in exact parity
        let spec_ids: Vec<&str> = spec["review"]["test_case_ids"]
            .as_array()
            .expect("test_case_ids")
            .iter()
            .filter_map(|v| v.as_str())
            .collect();
        let case_ids: Vec<&str> = cases.iter().filter_map(|c| c["id"].as_str()).collect();
        for required in &spec_ids {
            assert!(
                case_ids.contains(required),
                "{id}: spec references missing case {required}"
            );
        }
        for case_id in &case_ids {
            assert!(
                spec_ids.contains(case_id),
                "{id}: case {case_id} is not referenced by the spec"
            );
        }

        // mandatory checklist cases
        for required in required_cases(id) {
            assert!(
                case_ids.contains(&required),
                "{id}: mandatory contract case {required} missing"
            );
        }

        // decline/no-op coverage on every card
        let has_decline = cases.iter().any(|case| {
            let action = &case["action"];
            let serialized = serde_json::to_string(action).unwrap_or_default();
            serialized.contains("declin")
                || serialized.contains("\"buy_materials\":[]")
                || [
                    "pay",
                    "buy",
                    "pay_food",
                    "pay_grain",
                    "discard_card",
                    "choose_pay_food_for_stone",
                ]
                .iter()
                .any(|k| action.get(*k).and_then(Value::as_bool) == Some(false))
                || ["exchange", "buy"]
                    .iter()
                    .any(|k| action.get(*k).map(Value::is_null).unwrap_or(false))
                || action
                    .get("buy_materials")
                    .and_then(Value::as_array)
                    .map(|a| a.is_empty())
                    .unwrap_or(false)
                || action.get("return_stone").and_then(Value::as_i64) == Some(0)
        });
        assert!(has_decline, "{id}: no decline case found");

        // all action space ids must be real Space variants
        for case in cases {
            let mut found = Vec::new();
            collect_action_space_ids(&case["action"], &mut found);
            for (key, space_id) in found {
                if key == "then_use_action" {
                    // C126's prose marker ("forest") is descriptive, not an engine id
                    continue;
                }
                let allowed = legacy_resolution(&space_id);
                let grounded = allowed.is_some() || ALL_SPACE_NAMES.contains(&space_id.as_str());
                assert!(
                    grounded,
                    "{id}: case {} uses {key}={space_id:?} which is not a real Space id",
                    case["id"].as_str().unwrap_or("?")
                );
            }
        }

        // trigger spellings inside actions match the card's phase
        for case in cases {
            if let Some(trigger) = case["action"]["trigger"].as_str() {
                if trigger == "before_worker_space" || trigger == "after_worker_space" {
                    let expect = if before {
                        "before_worker_space"
                    } else {
                        "after_worker_space"
                    };
                    assert_eq!(
                        trigger,
                        expect,
                        "{id}: case {} trigger contradicts the card's phase",
                        case["id"].as_str().unwrap_or("?")
                    );
                }
            }
        }
    }
}

#[test]
fn integration_cases_connect_purchases_to_the_following_core_action() {
    // C112: the bought grain is available to the sow that follows (Before).
    let cases = load_json(test_path("C112"))["cases"]
        .as_array()
        .unwrap()
        .clone();
    let sow = cases
        .iter()
        .find(|c| c["id"] == "C112-bought-grain-sow-integration")
        .expect("C112 sow integration case");
    assert_eq!(sow["scope"], "integration");
    assert_eq!(sow["action"]["pay"], true);
    assert_eq!(sow["action"]["then"], "sow");
    assert_eq!(sow["expected"]["grain_bought"], 1);
    assert_eq!(sow["expected"]["sown"], 1);

    // D119: the exchanged reeds pay the fence/room construction (Before).
    let cases = load_json(test_path("D119"))["cases"]
        .as_array()
        .unwrap()
        .clone();
    let fence = cases
        .iter()
        .find(|c| c["id"] == "D119-reed-usable-for-fence-integration")
        .expect("D119 fence integration case");
    assert_eq!(fence["scope"], "integration");
    assert_eq!(fence["expected"]["reed_used_for_fence"], 1);

    // C138: acquired animals enter the breeding/cooking flow and the
    // acquisition-bonus hook fires.
    let cases = load_json(test_path("C138"))["cases"]
        .as_array()
        .unwrap()
        .clone();
    let breeds = cases
        .iter()
        .find(|c| c["id"] == "C138-acquired-animal-breeds")
        .expect("C138 breeding integration case");
    assert_eq!(breeds["scope"], "integration");
    assert_eq!(breeds["expected"]["sheep_delta"], 2);
    let bonus = cases
        .iter()
        .find(|c| c["id"] == "C138-acquisition-bonus-connection")
        .expect("C138 bonus connection case");
    assert_eq!(bonus["expected"]["animal_acquisition_bonuses_called"], true);
}

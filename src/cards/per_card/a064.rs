// A064 大麦製粉機 (Barley Mill) - per-card definition (Issue #3107, wave 2).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Migrated from band_a.rs. Keeping both a band literal and this file would
// be a duplicate definition site that scripts/audit_card_reachability.py
// --check rejects.

use crate::cards::{CardDefinition, CardEffect, CardKind, HarvestFieldRule, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for A064 大麦製粉機 (Barley Mill).
///
/// Minor improvement, 1 printed point, no prerequisites (ledger
/// `data/bga-card-base-ledger.csv` row A064; spec
/// `data/bga-card-specs/A064.json`). Printed text (ledger `card_text`, in our
/// own words): during each harvest's field phase, gain 1 food for each grain
/// field harvested this phase.
///
/// Cost: the printed line (ledger alternative 「1 木,4 レンガ/2 石」) follows
/// the comma/slash convention the spec records from the wiki transcription
/// (compare the verified A055 and C044 cost lines): 1 wood is always paid,
/// and on top of it the player chooses 4 clay or 2 stone. The always-paid
/// wood therefore sits in `cost` and the choice rides the existing
/// `CardEffect::OnPlayPayAlternativeCost` vocabulary (the C044 shape); no
/// new effect variant is needed.
///
/// Effect: `CardEffect::HarvestFieldGain` with the shared
/// `HarvestFieldRule::GrainFieldsGrowing` count (the same count A112 rides),
/// granting `Good::Food` 1 per counted field, every harvest. The field-phase
/// dispatcher runs before the fields' own yield is taken, and each growing
/// grain field yields in this phase, so the growing-grain count equals the
/// number of grain fields harvested this phase (spec step token
/// `harvested_grain_field`). Vegetable fields, supply grain, and fields with
/// nothing growing never count.
///
/// Reached through the build.rs per-card collector: `verified_band_a_cards`
/// appends every non-C per-card definition (excluding only D009/A036 by id),
/// so the default registry keeps registering A064 exactly once, at the same
/// external id and with the same definition it had as the band literal.
/// Test contract: `data/bga-card-tests/A064.json`
/// (`A064-normal` / `A064-zero`).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A064".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1)],
        points: 1,
        effects: vec![
            CardEffect::OnPlayPayAlternativeCost {
                options: vec![vec![(Good::Clay, 4)], vec![(Good::Stone, 2)]],
            },
            CardEffect::HarvestFieldGain {
                rule: HarvestFieldRule::GrainFieldsGrowing,
                good: Good::Food,
                amount: 1,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, apply_minor_choice, can_play, card_set_for_game,
        harvest_field_rewards, validate_minor_choice, CardEffect, CardKind, CardSet,
        HarvestFieldRule, PostPlayDestination,
    };
    use crate::model::{Crop, Good, Player, Tile};

    const ID: &str = "A064";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/A064.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/A064.json"
    ));

    fn set_with_a064() -> CardSet {
        CardSet {
            definitions: vec![card_definition()],
        }
    }

    /// Definition parity with the printed card (ledger row A064), the spec
    /// JSON (`data/bga-card-specs/A064.json`) and the test contract
    /// (`data/bga-card-tests/A064.json` cases `A064-normal` / `A064-zero`).
    #[test]
    fn a064_definition_matches_the_printed_card_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, ID);
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Wood, 1)]);
        assert_eq!(definition.points, 1);
        assert_eq!(definition.use_limit, None);
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![
                // 「1 木,4 レンガ/2 石」: 1 wood always, plus the chosen
                // alternative of 4 clay or 2 stone.
                CardEffect::OnPlayPayAlternativeCost {
                    options: vec![vec![(Good::Clay, 4)], vec![(Good::Stone, 2)]],
                },
                // 「毎収穫の畑フェイズに収穫した小麦畑1つにつき食料1」.
                CardEffect::HarvestFieldGain {
                    rule: HarvestFieldRule::GrainFieldsGrowing,
                    good: Good::Food,
                    amount: 1,
                },
            ]
        );
        assert!(
            !definition
                .effects
                .iter()
                .any(|effect| matches!(effect, CardEffect::Prerequisite { .. })),
            "A064 prints no prerequisites"
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("A064 spec JSON");
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(spec["play"]["printed_points"], 1);
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        // cost_expr: all_of(1 wood, one_of(4 clay, 2 stone)).
        let cost_expr = &spec["play"]["cost_expr"];
        assert_eq!(cost_expr["type"], "all_of");
        assert_eq!(cost_expr["items"][0]["item"]["kind"], "good");
        assert_eq!(cost_expr["items"][0]["item"]["good"], "wood");
        assert_eq!(cost_expr["items"][0]["item"]["amount"], 1);
        let choice = &cost_expr["items"][1];
        assert_eq!(choice["type"], "one_of");
        assert_eq!(choice["options"][0]["item"]["good"], "clay");
        assert_eq!(choice["options"][0]["item"]["amount"], 4);
        assert_eq!(choice["options"][1]["item"]["good"], "stone");
        assert_eq!(choice["options"][1]["item"]["amount"], 2);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["review"]["implementation_status"], "tested");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));

        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "harvest_field_phase");
        assert_eq!(effect["optional"], serde_json::json!(false));
        assert_eq!(effect["frequency"], "every_harvest");
        assert_eq!(effect["duration"], "permanent");
        assert_eq!(effect["decision_owner"], "none");
        let step = &effect["steps"][0];
        assert_eq!(step["operation"], "gain_resource");
        assert_eq!(step["target"], "owner");
        assert_eq!(step["params"]["good"], "food");
        // amount = per(count(harvested_grain_field), 1).
        assert_eq!(step["params"]["amount"]["op"], "per");
        assert_eq!(step["params"]["amount"]["args"][0]["op"], "count");
        assert_eq!(
            step["params"]["amount"]["args"][0]["args"][0],
            "harvested_grain_field"
        );
        assert_eq!(step["params"]["amount"]["args"][1], 1);

        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("A064 contract JSON");
        let cases = contract["cases"].as_array().expect("contract cases");
        let case_ids: Vec<&str> = cases
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        assert_eq!(case_ids, vec!["A064-normal", "A064-zero"]);
        assert_eq!(cases[0]["setup"]["harvested_grain_fields"], 2);
        assert_eq!(cases[0]["expected"]["food_delta"], 2);
        assert_eq!(cases[1]["setup"]["harvested_grain_fields"], 0);
        assert_eq!(cases[1]["expected"]["food_delta"], 0);
        let spec_ids: Vec<&str> = spec["review"]["test_case_ids"]
            .as_array()
            .expect("spec test_case_ids")
            .iter()
            .map(|id| id.as_str().expect("spec case id"))
            .collect();
        assert_eq!(case_ids, spec_ids, "spec ids must match the contract");
    }

    /// Issue #3107 completion condition: build.rs collects the definition
    /// exactly once (the band literal is gone), and the band-A chain keeps
    /// the card registered and dealt at every eligible player count (spec
    /// eligibility 2/3/4 = yes).
    #[test]
    fn a064_is_collected_exactly_once_and_dealt_at_every_player_count() {
        let collected: Vec<_> = all_per_card_definitions()
            .into_iter()
            .filter(|definition| definition.id == ID)
            .collect();
        assert_eq!(collected.len(), 1);
        assert_eq!(collected[0], card_definition());

        let registry = crate::registry::build_default_registry().expect("default registry");
        let card = registry
            .get_by_external(ID)
            .expect("A064 must stay catalogued in the default registry");
        assert_eq!(
            card.to_card_definition(),
            card_definition(),
            "registry projection keeps the printed definition"
        );
        for players in 2..=4 {
            assert!(
                card_set_for_game(players, true).definition(ID).is_some(),
                "A064 is dealt at {players} players"
            );
        }
    }

    /// Affordability gates: the base wood is always required, plus at least
    /// one whole alternative (4 clay or 2 stone).
    #[test]
    fn a064_cost_gates_require_the_wood_and_one_whole_alternative() {
        let set = set_with_a064();
        let card = set.definition(ID).expect("A064 in the local set");
        let mut p = Player::new(0, 0);
        assert!(!can_play(&set, card, &p, 1, 0), "no wood at all");
        p.supply.wood = 1;
        assert!(
            !can_play(&set, card, &p, 1, 0),
            "wood alone pays neither alternative"
        );
        p.supply.stone = 2;
        assert!(can_play(&set, card, &p, 1, 0));
        p.supply.stone = 0;
        p.supply.clay = 4;
        assert!(can_play(&set, card, &p, 1, 0));
        p.supply.clay = 3;
        assert!(!can_play(&set, card, &p, 1, 0), "3 clay is not 4 clay");
    }

    /// The engine's explicit alternative-cost choice: option 0 (4 clay)
    /// validates and option 1 (2 stone) is rejected without the stone; the
    /// chosen option is paid without ever touching the base wood.
    #[test]
    fn a064_alternative_cost_choice_validates_and_pays_one_option() {
        let set = set_with_a064();
        let card = set.definition(ID).expect("A064 in the local set");
        let mut p = Player::new(0, 0);
        p.supply.wood = 1;
        p.supply.clay = 4;
        validate_minor_choice(card, &p, 0).expect("4 clay covers option 0");
        assert!(
            validate_minor_choice(card, &p, 1).is_err(),
            "2 stone is not available for option 1"
        );
        p.supply.stone = 2;
        validate_minor_choice(card, &p, 1).expect("2 stone covers option 1");
        apply_minor_choice(&set.definitions, card, &mut p, 1).expect("pay the stone option");
        assert_eq!(p.supply.stone, 0);
        assert_eq!(p.supply.wood, 1, "the choice never touches the base wood");
        assert_eq!(p.supply.clay, 4);
    }

    /// A064 dispatcher contract (A064-normal / A064-zero in
    /// data/bga-card-tests/A064.json): two growing grain fields are both
    /// harvested this field phase -> exactly 2 food; no growing grain field
    /// -> nothing. Vegetable fields and grain in the supply never count, and
    /// the dispatcher grants only the card bonus (the fields' own yield
    /// happens in harvest_fields afterwards), so the card fires again every
    /// harvest.
    #[test]
    fn a064_food_per_harvested_grain_field_via_dispatcher() {
        use crate::card_events::dispatch_harvest_field;
        use crate::cards::CardState;
        use std::collections::BTreeMap;

        let set = set_with_a064();
        let mut cards = CardState::default();
        let mut players = vec![Player::new(0, 0)];
        players[0].played_cards.push(ID.into());
        let used_spaces = std::collections::BTreeSet::new();
        let mut event_budget = 100;
        let mut card_uses = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;

        // A064-normal: remaining 2 and remaining 1 are both harvested fields.
        players[0].farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        players[0].farm[3].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        players[0].farm[4].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 2,
        };
        players[0].supply.grain = 3;
        dispatch_harvest_field(
            &set,
            0,
            &mut cards,
            &mut players,
            &mut vec![],
            &mut BTreeMap::new(),
            4,
            &used_spaces,
            &BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &card_use_limits,
            &mut pending,
        )
        .unwrap();
        assert_eq!(
            players[0].supply.food, 2,
            "two harvested grain fields -> exactly 2 food"
        );
        assert_eq!(
            players[0].supply.grain, 3,
            "the fields' own yield is not part of the dispatcher"
        );

        // A064-zero: no growing grain field -> nothing (every_harvest).
        players[0].farm[2].tile = Tile::Empty;
        players[0].farm[3].tile = Tile::Empty;
        dispatch_harvest_field(
            &set,
            0,
            &mut cards,
            &mut players,
            &mut vec![],
            &mut BTreeMap::new(),
            4,
            &used_spaces,
            &BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &card_use_limits,
            &mut pending,
        )
        .unwrap();
        assert_eq!(
            players[0].supply.food, 2,
            "a growing vegetable field pays nothing"
        );
    }

    /// The legacy `harvest_field_rewards` differential path keeps the same
    /// per-field equivalence for A064.
    #[test]
    fn a064_legacy_harvest_field_rewards_match_the_dispatcher() {
        let set = set_with_a064();
        let mut p = Player::new(0, 0);
        p.played_cards.push(ID.into());
        p.farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3,
        };
        harvest_field_rewards(&set, &mut p).unwrap();
        assert_eq!(p.supply.food, 1, "one harvested grain field -> 1 food");
        p.farm[3].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        harvest_field_rewards(&set, &mut p).unwrap();
        assert_eq!(p.supply.food, 3, "a second field adds exactly 1 food");
        p.farm[2].tile = Tile::Empty;
        p.farm[3].tile = Tile::Empty;
        harvest_field_rewards(&set, &mut p).unwrap();
        assert_eq!(p.supply.food, 3, "no growing grain field -> nothing");
    }
}

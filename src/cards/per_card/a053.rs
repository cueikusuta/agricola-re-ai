// A053 陶器パイプ (Claypipe) - per-card definition (Issue #2825, wave 1a).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::Good;
use crate::returning_home::ReturningHomeGainCondition;

/// Returns the CardDefinition for A053 陶器パイプ (Claypipe).
///
/// Minor improvement, cost 1 clay, 0 printed points (ledger
/// `data/bga-card-base-ledger.csv` row A053; printed body:
/// 「毎ラウンド、帰宅フェイズのたびに、このラウンドの労働フェイズで資材を
/// 7つ以上手に入れていれば、食料2を得る。」).
///
/// 「資材」 is the building resources (wood, clay, reed, stone) only. The
/// English rendering of the same clause reads "In the returning home phase of
/// each round, if you gained at least 7 building resources in the preceding
/// work phase, you get 2 food" (BGA card info wiki EN list,
/// agricola.cloudfree.jp/cardlist_en/), and the official Consul Dirigens
/// rules insert uses "building resource" as its own gain category next to
/// food and crops (shop.asmodee.ca EN-AGRICOLA-CONSUL_DIRIGENS-RULES.pdf).
/// Food, crops and animals therefore never count toward the 7.
///
/// The count is the gross amount gained during that round's work phase —
/// a resource spent within the same action still counts — and gains outside
/// the work phase (start-of-round deliveries, after-work gains) never count.
/// The shared vocabulary lives in `returning_home`:
/// `ReturningHomeGainCondition::WorkPhaseBuildingResourcesGained` reads
/// `Supply::work_phase_building_resources_gained`, which counts
/// `BUILDING_RESOURCES` (wood/clay/reed/stone) via `Supply::set` while the
/// work-phase count is open, and is rebuilt by save replay
/// (docs/returning-home-foundation.md). The effect fires at the
/// `DuringReturningHome` stage, so it pays in time for the same round's
/// harvest feeding.
///
/// Behavioural coverage lives in the integration target
/// `tests/a053_claypipe.rs` (threshold, spent-in-same-action, resource
/// market, card gains, work-phase boundaries, save/replay); this file pins
/// the definition, the spec contract and the automatic per-card
/// registration.
///
/// Spec: data/bga-card-specs/A053.json, test contract:
/// data/bga-card-tests/A053.json. The ledger keeps
/// `implementation_status: tested` for this card and the spec JSON must
/// match the ledger (`scripts/validate_bga_card_specs.py`).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A053".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Clay, 1)],
        points: 0,
        effects: vec![CardEffect::ReturningHomeGainIf {
            condition: ReturningHomeGainCondition::WorkPhaseBuildingResourcesGained { at_least: 7 },
            good: Good::Food,
            amount: 2,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{card_set_for_game, CardEffect, CardKind, PostPlayDestination};
    use crate::model::Good;
    use crate::returning_home::ReturningHomeGainCondition;

    const CARD: &str = "A053";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/A053.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/A053.json"
    ));

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn a053_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, "A053");
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Clay, 1)]);
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        match definition.effects.as_slice() {
            [CardEffect::ReturningHomeGainIf {
                condition: ReturningHomeGainCondition::WorkPhaseBuildingResourcesGained { at_least },
                good,
                amount,
            }] => {
                assert_eq!(
                    *at_least, 7,
                    "the printed threshold is 7 building resources"
                );
                assert_eq!(*good, Good::Food);
                assert_eq!(*amount, 2, "the printed payout is 2 food");
            }
            other => panic!("unexpected A053 effects: {other:?}"),
        }

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("A053 spec JSON");
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(
            spec["play"]["cost"],
            serde_json::json!([{ "good": "clay", "amount": 1 }])
        );
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "returning_home_phase");
        assert_eq!(
            effect["conditions"][0]["predicate"],
            "resources_gained_in_work_phase_at_least"
        );
        assert_eq!(effect["conditions"][0]["params"]["n"], 7);
        assert_eq!(effect["steps"][0]["operation"], "gain_resource");
        assert_eq!(effect["steps"][0]["target"], "owner");
        assert_eq!(
            effect["steps"][0]["params"],
            serde_json::json!({ "good": "food", "amount": 2 })
        );
        assert_eq!(effect["optional"], false);
        assert_eq!(effect["frequency"], "every_round");
        assert_eq!(effect["duration"], "permanent");
        assert_eq!(effect["decision_owner"], "none");
        assert_eq!(spec["review"]["implementation_status"], "tested");

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("A053 contract");
        let contract: Vec<&str> = tests["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        let spec_ids: Vec<&str> = spec["review"]["test_case_ids"]
            .as_array()
            .expect("ids")
            .iter()
            .map(|id| id.as_str().expect("case id"))
            .collect();
        assert_eq!(contract, spec_ids, "spec ids must match the contract");
        for required in ["A053-normal", "A053-boundary", "A053-spent-in-same-action"] {
            assert!(contract.contains(&required), "{required} must stay");
        }
    }

    #[test]
    fn a053_is_collected_into_the_game_card_set() {
        // build.rs collects src/cards/per_card/*.rs into
        // all_per_card_definitions(), which verified_band_a_cards() chains:
        // the registered game set must therefore contain A053 at every count.
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .expect("A053 must join the collected per-card pool");
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert_eq!(card.cost, vec![(Good::Clay, 1)]);
            assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
            match card.effects.as_slice() {
                [CardEffect::ReturningHomeGainIf {
                    condition:
                        ReturningHomeGainCondition::WorkPhaseBuildingResourcesGained { at_least },
                    good,
                    amount,
                }] => {
                    assert_eq!(*at_least, 7);
                    assert_eq!(*good, Good::Food);
                    assert_eq!(*amount, 2);
                }
                other => panic!("unexpected registered A053 effects: {other:?}"),
            }
        }
    }
}

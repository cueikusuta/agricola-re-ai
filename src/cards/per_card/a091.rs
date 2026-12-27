// A091 焼畑農家 (Shifting Cultivator) - per-card definition (Issue #3116).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Migrated from band_a.rs, where the same literal already rode the shared
// `CardEffect::PlowField` + `PendingKind::PlowFields` route. Keeping both
// a band literal and this file would register A091 twice, so the band
// entry was replaced by a pointer comment (the D027/A053 migration shape).
//
// Printed text (authoritative source for this issue: the ledger
// `card_text` in data/bga-card-base-ledger.csv row A091):
//   「木材の累積スペースを使うたびに、追加で食料3を払えば畑1を耕せる。」
// That is: each time a wood accumulation space is used, paying an
// additional 3 food plows 1 field. The wood accumulation spaces are
// Forest, Copse, and Grove (Grove exists only on the 3/4-player boards,
// so a 2-player game can never trigger through it) -- the same space set
// the spec JSON records. Accepting the offered plow is optional and the
// 3 food is charged only on acceptance; declining pays nothing.
// Occupation, no play cost, no prerequisite, 0 printed points.
// Spec: data/bga-card-specs/A091.json; contract cases:
// data/bga-card-tests/A091.json. Behavioural coverage (normal paid plow,
// 2-food boundary, decline, no legal site, non-trigger spaces, and the
// Copse/Grove dispatch offers pinned for Issue #3545) stays in
// src/cards/band_a_tests.rs (`a091_*`), which reaches this definition
// through verified_band_a_cards(); this file pins the definition, the
// spec contract and the automatic per-card registration. The ledger and
// the spec JSON both already carry `tested` for this card, so neither
// needs a status flip.

use crate::cards::{CardDefinition, CardEffect, CardKind, PlowFieldTrigger, PostPlayDestination};
use crate::model::{Good, Space};

/// Returns the CardDefinition for A091 焼畑農家 (Shifting Cultivator).
///
/// Occupation, no cost, no prerequisite, 0 printed points. Every use of a
/// wood accumulation space (Forest / Copse / Grove) optionally offers the
/// owner one extra plow for 3 food through the shared `PlowField`
/// mechanism (the same family as B090/B091/C020); the food is charged
/// only when the player accepts the plow decision, and declining or
/// lacking a legal field site leaves the food unspent. Reached through
/// the build.rs per-card collector: `verified_band_a_cards` appends every
/// non-C per-card definition, so the default registry keeps registering
/// A091 exactly once at the same external id as before the migration.
/// Spec: data/bga-card-specs/A091.json; contract cases:
/// data/bga-card-tests/A091.json (`A091-normal`, `A091-not-triggered`,
/// `A091-boundary`, `A091-decline`, `A091-no-site`).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A091".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::PlowField {
            trigger: PlowFieldTrigger::AfterWorkerSpaces {
                spaces: vec![Space::Forest, Space::Copse, Space::Grove],
            },
            amount: 1,
            optional: true,
            once_per_game: false,
            cost: Some((Good::Food, 3)),
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, CardEffect, CardKind, PlowFieldTrigger,
        PostPlayDestination,
    };
    use crate::model::{Good, Space};

    const CARD: &str = "A091";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/A091.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/A091.json"
    ));

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn a091_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty());
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        match definition.effects.as_slice() {
            [CardEffect::PlowField {
                trigger: PlowFieldTrigger::AfterWorkerSpaces { spaces },
                amount,
                optional,
                once_per_game,
                cost,
            }] => {
                assert_eq!(
                    *spaces,
                    vec![Space::Forest, Space::Copse, Space::Grove],
                    "Forest / Copse / Grove are the wood accumulation spaces"
                );
                assert_eq!(*amount, 1, "the printed payout is 1 plowed field");
                assert!(*optional, "the extra plow is an optional offer");
                assert!(!*once_per_game, "it triggers on every wood-space use");
                assert_eq!(*cost, Some((Good::Food, 3)));
            }
            other => panic!("unexpected A091 effects: {other:?}"),
        }

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("A091 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        for players in ["2", "3", "4"] {
            assert_eq!(spec["bga"]["eligibility"][players], "yes");
        }
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "after_worker_space");
        assert_eq!(effect["conditions"][0]["predicate"], "worker_space_used");
        assert_eq!(
            effect["conditions"][0]["params"]["spaces"],
            serde_json::json!(["forest", "copse", "grove"])
        );
        assert_eq!(effect["steps"][0]["operation"], "spend_resource");
        assert_eq!(effect["steps"][0]["target"], "owner");
        assert_eq!(
            effect["steps"][0]["params"],
            serde_json::json!({ "good": "food", "amount": 3 })
        );
        assert_eq!(effect["steps"][1]["operation"], "plow_field");
        assert_eq!(effect["steps"][1]["target"], "board");
        assert_eq!(effect["steps"][1]["params"]["amount"], 1);
        assert_eq!(effect["optional"], true);
        assert_eq!(effect["frequency"], "every_use");
        assert_eq!(effect["duration"], "permanent");
        assert_eq!(effect["decision_owner"], "owner");
        assert_eq!(spec["review"]["implementation_status"], "tested");

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("A091 contract");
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
        for required in [
            "A091-normal",
            "A091-not-triggered",
            "A091-boundary",
            "A091-decline",
            "A091-no-site",
        ] {
            assert!(contract.contains(&required), "{required} must stay");
        }
    }

    // Issue #3116 completion condition: the definition is auto-collected by
    // build.rs and registered exactly once.
    #[test]
    fn a091_is_collected_exactly_once_by_the_per_card_registry() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1
        );
    }

    #[test]
    fn a091_is_collected_into_the_game_card_set() {
        // build.rs collects src/cards/per_card/*.rs into
        // all_per_card_definitions(), which verified_band_a_cards() chains:
        // the registered game set must therefore contain A091 at every count.
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .expect("A091 must join the collected per-card pool");
            assert_eq!(card.kind, CardKind::Occupation);
            assert!(card.cost.is_empty());
            assert_eq!(card.points, 0);
            assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
            match card.effects.as_slice() {
                [CardEffect::PlowField {
                    trigger: PlowFieldTrigger::AfterWorkerSpaces { spaces },
                    amount,
                    optional,
                    once_per_game,
                    cost,
                }] => {
                    assert_eq!(*spaces, vec![Space::Forest, Space::Copse, Space::Grove]);
                    assert_eq!(*amount, 1);
                    assert!(*optional);
                    assert!(!*once_per_game);
                    assert_eq!(*cost, Some((Good::Food, 3)));
                }
                other => panic!("unexpected registered A091 effects: {other:?}"),
            }
        }
    }
}

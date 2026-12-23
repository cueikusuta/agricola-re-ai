// E142 密輸業者 (Smuggler) - per-card definition (Issue #2860, wave 1a).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};

/// Returns the CardDefinition for E142 密輸業者 (Smuggler).
///
/// One effect:
/// During each harvest feeding phase, the owner may perform up to 2 exchanges:
/// - 1 wood -> 1 grain, and/or
/// - 1 grain -> 1 stone.
///
/// Chaining 1 wood -> 1 grain -> 1 stone counts as 2 exchanges.
/// The 3rd exchange is prohibited, resource shortage stops the exchange,
/// and the exchange counter resets at the start of the next harvest.
///
/// Executed plan-driven by `harvest::execute_harvest_feeding_exchanges` from
/// `FeedingPlan::e142_exchanges` (validated against
/// `harvest::E142_MAX_EXCHANGES`); the two printed rates run in order, each at
/// most once per harvest, skipping a rate whose resource is unavailable.
///
/// Spec: data/bga-card-specs/E142.json, test contract:
/// data/bga-card-tests/E142.json. The ledger keeps
/// `implementation_status: not_started` for this wave and the spec JSON must
/// match the ledger (`scripts/validate_bga_card_specs.py`), so the status
/// flip is left to the batch step that owns the ledger CSV.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E142".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::HarvestFeedingExchange],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{card_set_for_game, CardEffect, CardKind, PostPlayDestination};

    const CARD: &str = "E142";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/E142.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/E142.json"
    ));

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn e142_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, "E142");
        assert_eq!(definition.kind, CardKind::Occupation);
        assert_eq!(definition.cost, vec![]);
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        match definition.effects.as_slice() {
            [CardEffect::HarvestFeedingExchange] => {}
            other => panic!("unexpected E142 effects: {other:?}"),
        }

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("E142 spec JSON");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "密輸業者");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let effects = &spec["effects"];
        assert_eq!(
            effects.as_array().map(|a| a.len()),
            Some(1),
            "E142 should have 1 effect"
        );
        assert_eq!(effects[0]["trigger"], "harvest_feeding_phase");
        assert_eq!(effects[0]["optional"], true);
        assert_eq!(effects[0]["frequency"], "once_per_round");
        assert_eq!(spec["review"]["implementation_status"], "not_started");

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("E142 contract");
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
        assert!(contract.contains(&"E142-play"), "E142-play must stay");
    }

    #[test]
    fn e142_is_collected_into_the_game_card_set() {
        // build.rs collects src/cards/per_card/*.rs into
        // all_per_card_definitions(), which verified_band_a_cards() chains:
        // the registered game set must therefore contain E142 at every count.
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .expect("E142 must join the collected per-card pool");
            assert_eq!(card.kind, CardKind::Occupation);
            assert_eq!(card.cost, vec![]);
            assert_eq!(card.points, 0);
            assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
            match card.effects.as_slice() {
                [CardEffect::HarvestFeedingExchange] => {}
                other => panic!("unexpected registered E142 effects: {other:?}"),
            }
        }
    }
}

// B023 最終章 (Final Scenario) - per-card definition (Issue #3461).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{
    CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination, RoundFilter,
};
use crate::model::Good;

/// Returns the CardDefinition for B023 最終章 (Final Scenario).
///
/// Minor improvement, no cost, 0 printed points.
/// Playable only in rounds 1-13 (round_lte 13).
/// On play, reveals the round 14 action space card early, making it available
/// to the owner only until it is placed on the game board.
///
/// Spec: data/bga-card-specs/B023.json
/// Test contract: data/bga-card-tests/B023.json
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B023".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::RoundIn(RoundFilter::range(1, 13)),
            },
            CardEffect::OnPlayGainIfRound {
                round: 14,
                good: Good::Food,
                amount: 0,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, CardEffect, CardKind, CardRequirement,
        CardSet, PostPlayDestination, RoundFilter,
    };
    use crate::model::{Config, Game, Good, Player, Space};

    const ID: &str = "B023";

    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/B023.json"
    ));

    #[test]
    fn b023_definition_matches_the_printed_spec_and_contract() {
        let contract: serde_json::Value = serde_json::from_str(CONTRACT).expect("B023 contract JSON");
        assert_eq!(
            contract["cases"][0]["id"],
            "B023-early-reveal"
        );

        let definition = card_definition();
        assert_eq!(definition.id, "B023");
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert!(definition.cost.is_empty(), "no printed cost");
        assert_eq!(definition.points, 0);
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects.len(),
            2,
            "B023 should have 2 effects: prerequisite + on_play_gain_if_round"
        );

        // Check prerequisite restricts to rounds 1-13
        match &definition.effects[0] {
            CardEffect::Prerequisite { rule: CardRequirement::RoundIn(range) } => {
                // RoundFilter::range(1, 13) creates rounds 1..=13
                assert_eq!(range.rounds.len(), 13, "prerequisite should have 13 rounds (1-13)");
                assert!(
                    range.rounds.iter().all(|&r| r >= 1 && r <= 13),
                    "all rounds should be in range 1-13"
                );
            }
            other => panic!("unexpected B023 effect[0]: {other:?}"),
        }

        // Check on_play_gain_if_round effect
        match &definition.effects[1] {
            CardEffect::OnPlayGainIfRound { round, good, amount } => {
                assert_eq!(*round, 14, "on_play should trigger on round 14 condition");
                assert_eq!(*good, Good::Food, "good should be food");
                assert_eq!(*amount, 0, "amount should be 0 (just a trigger marker)");
            }
            other => panic!("unexpected B023 effect[1]: {other:?}"),
        }

        // Verify contract test case ids match spec
        let cases: Vec<&str> = contract
            ["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        assert!(
            cases.contains(&"B023-early-reveal"),
            "B023-early-reveal must be in contract cases"
        );
    }
}

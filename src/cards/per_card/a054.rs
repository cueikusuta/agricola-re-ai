// A054 信用貸し (Credit) - per-card definition (Issue #3104, wave 2).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{
    CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination,
};
use crate::model::Good;

/// Returns the CardDefinition for A054 信用貸し (Credit).
///
/// Minor improvement with no purchase cost and 0 printed points. It requires
/// at most three played occupations, grants five food immediately, and
/// settles one food (or a begging marker) after each round without a harvest.
/// Source: ledger row A054 in `data/bga-card-base-ledger.csv` and the
/// structured spec/test contract below.
///
/// Spec: `data/bga-card-specs/A054.json`, test contract:
/// `data/bga-card-tests/A054.json`.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A054".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MaximumOccupations(3),
            },
            CardEffect::OnPlayGain {
                good: Good::Food,
                amount: 5,
            },
            CardEffect::NonHarvestRoundEndFoodDebt,
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, CardEffect, CardKind, CardRequirement,
        PostPlayDestination,
    };
    use crate::model::Good;

    const CARD: &str = "A054";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/A054.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/A054.json"
    ));

    #[test]
    fn a054_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert!(definition.cost.is_empty());
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        match definition.effects.as_slice() {
            [CardEffect::Prerequisite {
                rule: CardRequirement::MaximumOccupations(3),
            }, CardEffect::OnPlayGain {
                good: Good::Food,
                amount: 5,
            }, CardEffect::NonHarvestRoundEndFoodDebt] => {}
            other => panic!("unexpected A054 effects: {other:?}"),
        }

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("valid A054 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["play"]["printed_points"], 0);

        let tests: serde_json::Value =
            serde_json::from_str(TESTS).expect("valid A054 test contract JSON");
        assert_eq!(tests["card_id"], CARD);
        let case_ids: Vec<&str> = tests["cases"]
            .as_array()
            .expect("cases array")
            .iter()
            .map(|c| c["id"].as_str().expect("case id"))
            .collect();
        for required in ["A054-normal", "A054-pay", "A054-cannot-pay"] {
            assert!(case_ids.contains(&required), "{required} must stay");
        }
    }

    #[test]
    fn a054_is_collected_into_the_game_card_set() {
        let collected = all_per_card_definitions();
        assert_eq!(
            collected.iter().filter(|c| c.id.as_str() == CARD).count(),
            1,
            "A054 must be collected exactly once by build.rs"
        );
        let band = crate::cards::verified_band_a_cards();
        assert_eq!(
            band.iter().filter(|c| c.id.as_str() == CARD).count(),
            1,
            "A054 must have exactly one band-A registration"
        );

        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .expect("A054 must be present in card_set_for_game");
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert!(card.cost.is_empty());
            assert_eq!(card.points, 0);
            assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        }
    }

    /// Regression guard for the band/per-card duplicate registration that broke
    /// the original migration PRs: the game dealing pool must carry the
    /// per-card definition once and exactly as declared here for every player
    /// count, with no leftover literal in `verified_band_a_cards`.
    #[test]
    fn a054_game_card_set_matches_the_per_card_definition_exactly_once() {
        let expected = card_definition();
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let matches: Vec<&crate::cards::CardDefinition> = set
                .definitions
                .iter()
                .filter(|card| card.id.as_str() == CARD)
                .collect();
            assert_eq!(
                matches.len(),
                1,
                "A054 must be registered exactly once for {players} players"
            );
            assert_eq!(
                matches[0], &expected,
                "A054 in the {players}-player card set must match the per-card definition"
            );
        }
    }
}

// A054 信用貸し (Credit) - per-card definition (Issue #3104, wave 2).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{
    CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination,
};
use crate::model::Good;

/// Returns the CardDefinition for A054 信用貸し (Credit).
///
/// Minor improvement, no cost, 0 printed points, prerequisite: at most 3
/// played occupations (ledger `data/bga-card-base-ledger.csv` row A054;
/// printed body: 「このカードを出したとき、すぐに食料5を得る。収穫のない各
/// ラウンドの終わりに、食料1を払うか物乞いマーカー1を受け取らなければなら
/// ない。」).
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
        assert!(
            all_per_card_definitions().iter().any(|c| c.id == CARD),
            "A054 must be collected by build.rs into all_per_card_definitions()"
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
}

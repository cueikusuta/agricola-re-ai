// C099 ガーデンデザイナー (Garden Designer) - per-card definition.
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed effect (ledger card_text, data/bga-card-base-ledger.csv, C099; in
// my own words): at the start of scoring the owner may put any number of
// food tokens onto their own empty fields, distributed as they like, and
// each field then holding exactly 1 / 4 / 7 food scores 1 / 2 / 3 bonus
// points (any other count scores nothing; declining is always legal).
// Occupation, no cost, no prerequisite, 0 printed points, played area.
//
// Mechanism:
// - The definition carries only the scoring hook
//   `CardEffect::EndGameBonus { ScoreBonusRule::GardenDesignerEmptyFieldFood }`.
//   The hook itself scores 0: the placement is a real owner decision that
//   opens at the round-14 EndOfHarvest window (the same final-harvest
//   decision point D132 隠れ農夫 uses), where the owner submits an explicit
//   per-field food allocation. Resolution validates the allocation against
//   the live empty fields and food supply, spends the food, records the
//   placed amounts on `Player::garden_designer_food_on_fields`, and adds
//   the earned points to `Player::bonus_points` exactly once. Declining
//   (the headless default) spends nothing.
// - Lookout erratum: "This food is considered planted." The placed fields
//   therefore leave `bonus_scoring_ops::empty_field_indices`, so e.g.
//   C033 緑化計画 no longer counts them as empty fields. Reported by the
//   Lookout Games representative on BoardGameGeek (thread 2326571,
//   2019-12-09) after discussion with Uwe Rosenberg; see the spec JSON
//   `review.notes` for the source distinction.
// - Each field is scored independently (an allocation of 4+4+4+1 across
//   four fields pays 2+2+2+1); the slash table is not a single amount
//   chosen for every field. BoardGameGeek thread 2616661 (unofficial)
//   agrees, and Issue #345 already fixed this reading from the English
//   card list before this implementation.
//
// Spec: data/bga-card-specs/C099.json, contract:
// data/bga-card-tests/C099.json. Full-game scenario coverage lives in
// src/card_events/c099_garden_designer_scenario_tests.rs.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination, ScoreBonusRule};

/// Returns the CardDefinition for C099 ガーデンデザイナー (Garden Designer).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C099".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::EndGameBonus {
            rule: ScoreBonusRule::GardenDesignerEmptyFieldFood,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, CardEffect, CardKind, PostPlayDestination,
        ScoreBonusRule,
    };

    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/C099.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/C099.json"
    ));

    #[test]
    fn c099_definition_matches_the_printed_card() {
        let definition = card_definition();
        assert_eq!(definition.id, "C099");
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty(), "no cost");
        assert_eq!(definition.points, 0, "no printed points");
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![CardEffect::EndGameBonus {
                rule: ScoreBonusRule::GardenDesignerEmptyFieldFood,
            }]
        );
    }

    #[test]
    fn c099_spec_and_contract_ids_align() {
        let spec: serde_json::Value =
            serde_json::from_str(SPEC).expect("C099 spec JSON");
        assert_eq!(spec["card_id"], "C099");
        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("C099 test contract JSON");
        assert_eq!(contract["card_id"], "C099");
        let contract_ids: Vec<&str> = contract["cases"]
            .as_array()
            .expect("C099 cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        let spec_ids: Vec<&str> = spec["review"]["test_case_ids"]
            .as_array()
            .expect("spec test ids")
            .iter()
            .map(|id| id.as_str().expect("case id"))
            .collect();
        assert_eq!(contract_ids, spec_ids);
        assert_eq!(contract_ids.len(), 7);
    }

    #[test]
    fn c099_is_collected_once_and_available_to_the_game_card_sets() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == "C099")
                .count(),
            1,
            "build.rs auto-collects exactly one C099 definition"
        );
        assert_eq!(
            crate::cards::verified_band_c_cards()
                .iter()
                .filter(|card| card.id == "C099")
                .count(),
            1,
            "the band-C chain carries the per-card definition exactly once"
        );
        assert!(
            crate::cards::verified_basic_card_set(2)
                .expect("two-player base set")
                .definition("C099")
                .is_none(),
            "C099 stays out of the verified A/B two-player preset"
        );
        assert!(crate::registry::build_default_registry()
            .expect("default registry builds")
            .get_by_external("C099")
            .is_some());
        for players in 2..=4 {
            assert_eq!(
                card_set_for_game(players, true).definition("C099"),
                Some(&card_definition()),
                "C099 must join the {players}-player pool"
            );
        }
    }
}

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

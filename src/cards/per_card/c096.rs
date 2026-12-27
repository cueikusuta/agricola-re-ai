// C096 販売人 (Merchant) - per-card definition (Issue #3720).
// Plain line comments only: this file is pulled in via include! inside a generated mod block.
//
// Printed text (ledger card_text, authoritative, read in own words): occupation,
// no cost, no prerequisite, 0 points. After the Major-or-Minor or Minor
// Improvement action, immediately pay 1 food to take the same action a second
// time. Spec (data/bga-card-specs/C096.json, bga_checked) models the two board
// spaces: MajorImprovement (major-or-minor scope) and MeetingPlace (minor scope).
// The repeat rides AfterWorkerSpacePayFoodRepeatImprovementAction ->
// PendingKind::MajorOrMinorImprovementAction (declinable); acceptance pays the
// printed 1 food at resolution, then plays one candidate at its normal cost.
// Card-granted variants of these actions (A095-style) are source-silent per the
// spec notes and are not modelled here. Stays in the played area.
use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::Space;
pub fn card_definition() -> CardDefinition {
    CardDefinition { use_limit: None, id: "C096".to_owned(), kind: CardKind::Occupation, cost: vec![], points: 0,
        effects: vec![CardEffect::AfterWorkerSpacePayFoodRepeatImprovementAction { spaces: vec![Space::MajorImprovement, Space::MeetingPlace], food_cost: 1 }],
        post_play: PostPlayDestination::PlayedArea }
}
#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{all_per_card_definitions, card_set_for_game, verified_band_a_cards, CardEffect, CardKind, PostPlayDestination};
    const ID: &str = "C096";
    const SPEC: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/data/bga-card-specs/C096.json"));
    const CONTRACT: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/data/bga-card-tests/C096.json"));
    #[test]
    fn c096_definition_matches_spec_and_contract() {
        let card = card_definition();
        assert_eq!(card.id, ID); assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty()); assert_eq!(card.points, 0); assert!(card.use_limit.is_none());
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(card.effects.len(), 1);
        match &card.effects[0] {
            CardEffect::AfterWorkerSpacePayFoodRepeatImprovementAction { spaces, food_cost } => {
                assert_eq!(*food_cost, 1);
                assert!(spaces.contains(&crate::model::Space::MajorImprovement));
                assert!(spaces.contains(&crate::model::Space::MeetingPlace));
            }
            other => panic!("expected repeat effect, got {}", other.public_tag()),
        }
        assert_eq!(card.effects[0].public_tag(), "after_worker_space_pay_food_repeat_improvement_action");
        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("C096 spec");
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));
        assert_eq!(spec["review"]["implementation_status"], "implemented");
        let contract: serde_json::Value = serde_json::from_str(CONTRACT).expect("C096 contract");
        let cases: Vec<&str> = contract["cases"].as_array().expect("cases").iter().map(|c| c["id"].as_str().expect("id")).collect();
        assert_eq!(cases, vec!["C096-major-or-minor-repeat", "C096-minor-repeat", "C096-not-triggered", "C096-decline-repeat"]);
    }
    #[test]
    fn c096_is_collected_and_dealt() {
        assert_eq!(all_per_card_definitions().iter().filter(|c| c.id == ID).count(), 1);
        assert_eq!(all_per_card_definitions().iter().find(|c| c.id == ID), Some(&card_definition()));
        assert!(verified_band_a_cards().iter().any(|c| c.id == ID));
        for players in 2..=4 {
            assert!(card_set_for_game(players, true).definition(ID).is_some(), "C096 dealt at {players}");
        }
    }
}

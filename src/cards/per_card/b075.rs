// B075 木工作業場 (Wood Workshop) - per-card definition (Issue #3227).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv card_text, the authoritative
// source for this card):
//   「小さい進歩を出すか大きい進歩を建設するたびに、その前に木材1を得る。」
// ("Each time you play a minor improvement or build a major improvement, gain
// 1 wood beforehand.")
//
// Cost: 1 clay (ledger `cost = clay:1`, spec `play.cost = [{"good": "clay",
// "amount": 1}]`), prerequisite: at least 1 occupation (ledger
// `prerequisite = 職業1`, spec `play.prerequisites = [{"predicate":
// "occupation_count", "params": {"min": 1}}]`), 0 printed points, and
// `post_play.destination = played_area` (docs/rule-decisions.md 2026-12-04
// B075 correction from left_neighbor_hand; Compendium v4.1 / BGA wiki
// ?p=3182).
//
// Vocabulary: the entire effect rides existing vocabulary, so no new
// CardEffect/PassiveRule variant or engine mechanism is needed —
// `CardEffect::Prerequisite(CardRequirement::MinimumOccupations(1))` guards
// the play and `CardEffect::Passive(PassiveRule::BeforeImprovementCostGain {
// good: Wood, amount: 1 })` is projected by
// `crate::cards::play_cost::payer_before_improvement_cost` before the cost of
// a minor improvement play or a major improvement build is paid. The credit
// is mandatory, owner-only, applies to every later improvement commitment,
// and never credits the Workshop's own play (it is not in `played_cards` yet).
//
// Spec: data/bga-card-specs/B075.json (review.status `bga_checked`,
// unresolved_fields [], trigger `before_play_improvement`, step
// `gain_resource` wood 1, frequency `every_use`, optional false).
// Test contract: data/bga-card-tests/B075.json (`B075-play-minor`,
// `B075-build-major`).
//
// Moved from src/cards/band_b.rs (`verified_band_b_cards`) into this file per
// Issue #3227's one-card-one-file rule: a second id literal there would be a
// duplicate definition site that scripts/audit_card_reachability.py --check
// rejects. Registered through build.rs's per-card collector:
// `verified_band_a_cards` appends `all_per_card_definitions()`, so B075 keeps
// reaching the default registry and 2-4 player deal pools without any
// band-file entry.

use crate::cards::{
    CardDefinition, CardEffect, CardKind, CardRequirement, PassiveRule, PostPlayDestination,
};
use crate::model::Good;

/// Returns the CardDefinition for B075 木工作業場 (Wood Workshop).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B075".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Clay, 1)],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumOccupations(1),
            },
            CardEffect::Passive {
                rule: PassiveRule::BeforeImprovementCostGain {
                    good: Good::Wood,
                    amount: 1,
                },
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, verified_band_a_cards, verified_band_b_cards,
        CardDefinition, CardEffect, CardKind, CardRequirement, Good, PassiveRule,
        PostPlayDestination,
    };
    use crate::registry::build_default_registry;

    use super::card_definition;

    const ID: &str = "B075";

    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/B075.json"
    ));

    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/B075.json"
    ));

    /// Definition parity with the printed card, the spec and the test
    /// contract: minor improvement, 1 clay cost, occupation-1 prerequisite,
    /// 0 printed points, played_area post-play, and the mandatory wood-1
    /// credit before improvement costs.
    #[test]
    fn b075_definition_matches_the_printed_card() {
        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("B075 contract JSON");
        assert_eq!(contract["card_id"], ID);
        assert_eq!(contract["cases"][0]["id"], "B075-play-minor");
        assert_eq!(contract["cases"][1]["id"], "B075-build-major");
        assert_eq!(
            contract["cases"][0]["expected"]["wood_delta"],
            serde_json::json!(1)
        );
        assert_eq!(
            contract["cases"][1]["expected"]["wood_delta"],
            serde_json::json!(1)
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("B075 spec JSON");
        assert_eq!(spec["identity"]["name_ja"], "木工作業場");
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(spec["play"]["cost"], serde_json::json!([{"good": "clay", "amount": 1}]));
        assert_eq!(
            spec["play"]["prerequisites"],
            serde_json::json!([{"predicate": "occupation_count", "params": {"min": 1}}])
        );
        assert_eq!(spec["play"]["printed_points"], serde_json::json!(0));
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "before_play_improvement");
        assert_eq!(effect["optional"], serde_json::json!(false));
        assert_eq!(effect["frequency"], "every_use");
        assert_eq!(effect["steps"][0]["operation"], "gain_resource");
        assert_eq!(
            effect["steps"][0]["params"],
            serde_json::json!({"good": "wood", "amount": 1})
        );

        let card = card_definition();
        assert_eq!(card.id, ID);
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Clay, 1)]);
        assert_eq!(card.points, 0);
        assert_eq!(card.use_limit, None);
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            card.effects,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(1),
                },
                CardEffect::Passive {
                    rule: PassiveRule::BeforeImprovementCostGain {
                        good: Good::Wood,
                        amount: 1,
                    },
                },
            ]
        );
    }

    /// The per-card wiring: build.rs collects this file exactly once into
    /// `all_per_card_definitions()`, which `verified_band_a_cards` appends so
    /// B075 keeps reaching the default registry and every 2-4 player deal
    /// pool. The band-B pool chains no per-card definitions, so no band
    /// collector may re-define B075 (a second site would be a duplicate the
    /// reachability audit rejects).
    #[test]
    fn b075_is_auto_collected_once_and_registered() {
        let collected: Vec<CardDefinition> = all_per_card_definitions()
            .into_iter()
            .filter(|card| card.id == ID)
            .collect();
        assert_eq!(collected.len(), 1);
        assert_eq!(collected[0], card_definition());
        assert!(
            verified_band_a_cards().iter().any(|card| card.id == ID),
            "B075 must be collected into verified_band_a_cards"
        );
        assert!(
            !verified_band_b_cards().iter().any(|card| card.id == ID),
            "verified_band_b_cards must not re-define B075"
        );
        for players in 2..=4 {
            assert!(
                card_set_for_game(players, true).definition(ID).is_some(),
                "B075 must be dealt at {players} players"
            );
            assert!(
                card_set_for_game(players, false).definition(ID).is_none(),
                "B075 must be absent when cards are disabled"
            );
        }
        let registry = build_default_registry().expect("default registry must build");
        let card = registry
            .get_by_external(ID)
            .expect("B075 must stay catalogued in the default registry");
        assert_eq!(card.to_card_definition(), card_definition());
    }
}

// E054 密輸品 (Contraband) - per-card definition (Issue #3602).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv row E054 `card_text`, the
// authoritative transcription the Issue names):
//   このカードの後に進歩を出すか建設するたび、（新しく出したカードに)
//   記載されたコストに含まれる種類の建築資材を1つ追加で支払うことで、
//   食料3を得ることができる。
// Each time you play a minor improvement or build a major improvement after
// this card, you may pay 1 additional building resource of a type listed in
// that improvement's printed cost to gain 3 food.
//
// Cost: 1 food (ledger `cost` = food:1). Points: 0. Minor improvement,
// post-play destination: played_area. Ledger eligibility is `unknown` at
// 2/3/4 players, so nothing about player-count eligibility is asserted here
// beyond joining the default pool through the per-card chain.
//
// Sources checked (own words; no rulebook PDF or card image is added):
// - Printed ledger text above and data/bga-card-specs/E054.json, which
//   records the third-party BGA wiki card page (agricola.cloudfree.jp/?p=2699,
//   language ja, checked 2026-12-14), the Agricola Revised Edition Unofficial
//   Compendium v4.1 (Scribd copy), BGA bug #168281 (exact English text) and
//   BGA forum t=39634. All are UNOFFICIAL community references; they agree
//   with the printed text on the trigger (both minor plays and major builds,
//   after this card), the payment (1 additional building resource of a type
//   in the printed cost) and the gain (3 food). No official Lookout/BGA
//   ruling specific to E054 timing was found; the implementation stays within
//   the printed text and the D080 レンガハンマー printed-cost precedent
//   (docs/rule-decisions.md 2026-12-22).
//
// Mechanism:
// - The typed effect `CardEffect::AfterImprovementPayPrintedCostBuilding-
//   ResourceForFood { food: 3 }` carries only the food amount; the offered
//   resources are derived at trigger time from the printed cost.
// - Minor-improvement plays are offered by the engine's post-work hook
//   (`engine::apply_post_work_card_effects`, src/engine/card_hooks.rs) and
//   its `AfterMinorFromHand` resume path (src/model/pending_resume/
//   post_work.rs), mirroring E146 転売人. Major builds are offered by the
//   `EventKind::ClayConstruction` After scan (src/card_events/conditions.rs
//   + resolve/misc_effects.rs).
// - The decision rides the shared `PendingKind::SpendResource` carrier: one
//   option per qualifying building resource (wood/clay/reed/stone listed in
//   the printed cost with a positive amount that the owner can still pay 1
//   of), each paying 1 for 3 food, optional (declining changes nothing).
//   `apply_resolved_spend_option` pays and grants atomically. The one-shot
//   headless path declines optional spends (the shared SpendResource
//   convention), so MCTS/headless simulations never spend resources
//   unexpectedly.
// - The Fireplace-to-Cooking-Hearth exchange counts as a build (the D080
//   2026-12-22 ruling recorded in docs/rule-decisions.md), so the Hearth's
//   printed clay is a qualifying payment.
// - Registration: build.rs auto-collects this file into
//   `all_per_card_definitions()`, which `verified_band_a_cards()` chains.
// Spec: data/bga-card-specs/E054.json; contract:
// data/bga-card-tests/E054.json (E054-pay-wood / E054-decline /
// E054-major-improvement-choice / E054-no-building-resource-cost).

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for E054 密輸品 (Contraband).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E054".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Food, 1)],
        points: 0,
        effects: vec![
            CardEffect::AfterImprovementPayPrintedCostBuildingResourceForFood { food: 3 },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{all_per_card_definitions, CardEffect, CardKind, CardSet};
    use crate::card_events::{
        build_after_improvement_pay_printed_cost_pending, e054_payable_building_resources,
    };
    use crate::model::{Good, Player};
    use crate::pending::PendingKind;
    use crate::registry::build_default_registry;

    const ID: &str = "E054";

    fn e054_set() -> CardSet {
        CardSet {
            definitions: vec![card_definition()],
        }
    }

    /// A player who already owns E054, with the four building resources.
    fn owner_with(wood: u32, clay: u32, stone: u32, reed: u32) -> Player {
        let mut p = Player::new(0, 0);
        p.played_cards.push(ID.to_owned());
        p.supply.wood = wood;
        p.supply.clay = clay;
        p.supply.stone = stone;
        p.supply.reed = reed;
        p
    }

    /// The printed definition: 1 food cost, 0 points, the pay-1-building-
    /// resource-for-3-food effect, played-area destination.
    #[test]
    fn e054_definition_matches_the_printed_card() {
        let def = card_definition();
        assert_eq!(def.id, ID);
        assert_eq!(def.kind, CardKind::MinorImprovement);
        assert_eq!(def.cost, vec![(Good::Food, 1)]);
        assert_eq!(def.points, 0);
        assert_eq!(
            def.effects,
            vec![CardEffect::AfterImprovementPayPrintedCostBuildingResourceForFood { food: 3 }]
        );
    }

    /// build.rs auto-collects this file into `all_per_card_definitions()`,
    /// which the default registry chains.
    #[test]
    fn e054_is_collected_by_the_generated_per_card_registration() {
        assert!(all_per_card_definitions().iter().any(|c| c.id == ID));
        let registry = build_default_registry().expect("default registry must build");
        assert!(
            registry.card_id(ID).is_some(),
            "E054 must be registered in the default registry"
        );
    }

    /// The offered resources are exactly the building resources listed in the
    /// printed cost (positive amount) that the owner can still pay 1 of.
    #[test]
    fn e054_payable_building_resources_follow_the_printed_cost() {
        let owner = owner_with(2, 0, 1, 0);
        assert_eq!(
            e054_payable_building_resources(&owner, &[(Good::Wood, 1), (Good::Stone, 1)]),
            vec![Good::Wood, Good::Stone]
        );
        // A listed building resource the owner cannot pay is not offered.
        assert_eq!(
            e054_payable_building_resources(&owner, &[(Good::Clay, 2)]),
            Vec::<Good>::new()
        );
        // Non-building cost components never qualify.
        assert_eq!(
            e054_payable_building_resources(&owner, &[(Good::Food, 2), (Good::Grain, 1)]),
            Vec::<Good>::new()
        );
        // Zero-amount entries never qualify.
        assert_eq!(
            e054_payable_building_resources(&owner, &[(Good::Wood, 0)]),
            Vec::<Good>::new()
        );
    }

    /// A payable printed building resource opens the optional
    /// `PendingKind::SpendResource` decision (pay 1 for 3 food). The owner
    /// plays E054 first and then the improvement whose printed cost names a
    /// building resource, so `skip_last` excludes only that newer copy.
    #[test]
    fn e054_offer_opens_an_optional_spend_resource_pending() {
        let mut owner = owner_with(2, 0, 0, 0);
        owner.played_cards.push("A015".to_owned());
        let decision = build_after_improvement_pay_printed_cost_pending(
            &owner,
            &e054_set(),
            0,
            5,
            "A015",
            &[(Good::Wood, 1)],
            true,
        )
        .expect("offer builder succeeds")
        .expect("a payable printed wood cost offers the decision");
        match &decision.kind {
            PendingKind::SpendResource {
                source_card,
                options,
                optional,
            } => {
                assert_eq!(source_card, ID);
                assert!(optional, "the printed 「得ることができる」 is optional");
                assert_eq!(options.len(), 1);
                assert_eq!(options[0].costs, vec![(Good::Wood, 1)]);
                assert_eq!(options[0].gain_goods, vec![(Good::Food, 3)]);
            }
            other => panic!("expected SpendResource, got {other:?}"),
        }
    }

    /// A printed cost with no building resource (or none the owner can pay)
    /// never opens the offer.
    #[test]
    fn e054_no_offer_without_a_qualifying_resource() {
        let mut owner = owner_with(0, 0, 0, 0);
        owner.played_cards.push("A015".to_owned());
        let decision = build_after_improvement_pay_printed_cost_pending(
            &owner,
            &e054_set(),
            0,
            5,
            "A015",
            &[(Good::Food, 2)],
            true,
        )
        .expect("offer builder succeeds");
        assert!(decision.is_none(), "a food-only printed cost cannot offer");
    }

    /// The trigger is "after this card": the copy that just entered play is
    /// skipped, so playing E054 itself never offers.
    #[test]
    fn e054_does_not_fire_for_the_card_that_just_entered_play() {
        let owner = owner_with(2, 0, 0, 0);
        let decision = build_after_improvement_pay_printed_cost_pending(
            &owner,
            &e054_set(),
            0,
            5,
            ID,
            &[(Good::Wood, 1)],
            true,
        )
        .expect("offer builder succeeds");
        assert!(decision.is_none(), "E054 does not trigger on its own play");
    }

    /// An earlier E054 copy still offers when a later minor improvement is
    /// played (the new card is skipped, the earlier copy is not).
    #[test]
    fn e054_fires_for_an_earlier_copy_when_another_minor_is_played() {
        let mut owner = owner_with(2, 0, 0, 0);
        owner.played_cards.push("A015".to_owned());
        let decision = build_after_improvement_pay_printed_cost_pending(
            &owner,
            &e054_set(),
            0,
            5,
            "A015",
            &[(Good::Wood, 1)],
            true,
        )
        .expect("offer builder succeeds")
        .expect("the earlier E054 copy offers");
        assert!(matches!(decision.kind, PendingKind::SpendResource { .. }));
    }
}

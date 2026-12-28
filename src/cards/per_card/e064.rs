// E064 printed minor-oven capability. The typed registry carries the slot
// definition, the quote path and the granted on-play bake route, and Issue
// #4150 released the normal-distribution hold (see src/registry.rs).
use crate::baking_capability::MinorBakingSlot;
use crate::cards::{CardDefinition, CardEffect, CardKind, PassiveRule, PostPlayDestination};
use crate::model::Good;

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        id: "E064".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Clay, 2)],
        points: 1,
        effects: vec![CardEffect::Passive {
            rule: PassiveRule::MinorBakingSlot(MinorBakingSlot::SimpleOven),
        }],
        use_limit: None,
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::baking_capability::{quote_baking, BakingSource, MinorBakingSlot};
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, default_registry, CardEffect, CardKind,
        PassiveRule, PostPlayDestination,
    };
    use crate::model::Good;

    const CARD: &str = "E064";

    #[test]
    fn e064_definition_matches_the_ledger_and_the_spec() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Clay, 2)]);
        assert_eq!(definition.points, 1);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(definition.effects.len(), 1);
        match &definition.effects[0] {
            CardEffect::Passive {
                rule: PassiveRule::MinorBakingSlot(slot),
            } => {
                assert_eq!(*slot, MinorBakingSlot::SimpleOven);
                assert_eq!(slot.external_id(), CARD);
            }
            other => panic!("unexpected E064 effect: {other:?}"),
        }
    }

    #[test]
    fn e064_is_collected_and_dealt_through_the_normal_pool() {
        // build.rs collects src/cards/per_card/*.rs into
        // all_per_card_definitions(), which the default registry chains.
        let collected = all_per_card_definitions();
        assert_eq!(
            collected.iter().find(|card| card.id == CARD),
            Some(&card_definition())
        );

        // Issue #4150: the registry no longer holds MinorBakingSlot cards back,
        // so E064 returns to the normal deal pool for every player count.
        let registry = default_registry();
        assert!(registry.get_by_external(CARD).is_some());
        for players in 2..=4usize {
            let set = card_set_for_game(players, true);
            let dealt = set.definition(CARD).expect("E064 is dealt");
            assert_eq!(dealt.kind, CardKind::MinorImprovement);
        }
    }

    #[test]
    fn e064_quote_baking_caps_one_grain_per_action() {
        let slot = BakingSource::Minor(MinorBakingSlot::SimpleOven);
        let owns = |source: BakingSource| source == slot;
        let quote = quote_baking([(slot, 1)], owns).expect("one grain is quoted");
        assert_eq!(quote.grain, 1);
        assert_eq!(quote.food, 3);
        assert!(
            quote_baking([(slot, 2)], owns).is_err(),
            "the Simple Oven slot converts at most 1 grain per Bake Bread action"
        );
        assert!(
            quote_baking([(slot, 1), (slot, 1)], owns).is_err(),
            "a repeated source is rejected"
        );
    }
}

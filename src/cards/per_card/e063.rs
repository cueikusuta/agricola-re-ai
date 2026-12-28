// E063 printed minor-oven capability. The typed registry carries the slot
// definition, the quote path and the granted on-play bake route, and Issue
// #4150 released the normal-distribution hold (see src/registry.rs).
use crate::baking_capability::MinorBakingSlot;
use crate::cards::{CardDefinition, CardEffect, CardKind, PassiveRule, PostPlayDestination};
use crate::model::Good;

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        id: "E063".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Stone, 3)],
        points: 2,
        effects: vec![CardEffect::Passive {
            rule: PassiveRule::MinorBakingSlot(MinorBakingSlot::IronOven),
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

    const CARD: &str = "E063";

    #[test]
    fn e063_definition_matches_the_ledger_and_the_spec() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Stone, 3)]);
        assert_eq!(definition.points, 2);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(definition.effects.len(), 1);
        match &definition.effects[0] {
            CardEffect::Passive {
                rule: PassiveRule::MinorBakingSlot(slot),
            } => {
                assert_eq!(*slot, MinorBakingSlot::IronOven);
                assert_eq!(slot.external_id(), CARD);
            }
            other => panic!("unexpected E063 effect: {other:?}"),
        }
    }

    #[test]
    fn e063_is_collected_and_dealt_through_the_normal_pool() {
        // build.rs collects src/cards/per_card/*.rs into
        // all_per_card_definitions(), which the default registry chains.
        let collected = all_per_card_definitions();
        assert_eq!(
            collected.iter().find(|card| card.id == CARD),
            Some(&card_definition())
        );

        // Issue #4150: the registry no longer holds MinorBakingSlot cards back,
        // so E063 returns to the normal deal pool for every player count.
        let registry = default_registry();
        assert!(registry.get_by_external(CARD).is_some());
        for players in 2..=4usize {
            let set = card_set_for_game(players, true);
            let dealt = set.definition(CARD).expect("E063 is dealt");
            assert_eq!(dealt.kind, CardKind::MinorImprovement);
        }
    }

    #[test]
    fn e063_quote_baking_caps_one_grain_per_action() {
        let slot = BakingSource::Minor(MinorBakingSlot::IronOven);
        let owns = |source: BakingSource| source == slot;
        let quote = quote_baking([(slot, 1)], owns).expect("one grain is quoted");
        assert_eq!(quote.grain, 1);
        assert_eq!(quote.food, 6);
        assert!(
            quote_baking([(slot, 2)], owns).is_err(),
            "the Iron Oven slot converts at most 1 grain per Bake Bread action"
        );
        assert!(
            quote_baking([(slot, 1), (slot, 1)], owns).is_err(),
            "a repeated source is rejected"
        );
    }
}

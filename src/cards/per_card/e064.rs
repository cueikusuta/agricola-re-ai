// E064 printed minor-oven capability. The current typed registry
// deliberately withholds normal distribution until the on-play grant and all
// ordinary baking action routes can carry an explicit minor-source allocation.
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
    use crate::baking_capability::{
        quote_baking, BakingSource, MinorBakingSlot,
    };
    use crate::cards::{
        all_per_card_definitions, CardEffect, CardKind, PassiveRule, PostPlayDestination,
    };

    const CARD: &str = "E064";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/E064.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/E064.json"
    ));

    #[test]
    fn e064_definition_matches_the_spec() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.points, 1);
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(definition.effects, vec![CardEffect::Passive {
            rule: PassiveRule::MinorBakingSlot(MinorBakingSlot::SimpleOven),
        }]);

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("spec JSON");
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));
        let contract: serde_json::Value = serde_json::from_str(CONTRACT).expect("contract JSON");
        let ids: Vec<&str> = contract["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        for required in ["E064-on-play-bake", "E064-normal-bake", "E064-cap-one-grain-per-action"] {
            assert!(ids.contains(&required), "{required} must stay");
        }
    }

    #[test]
    fn e064_is_collected_and_dealt_normally() {
        assert!(all_per_card_definitions().iter().any(|card| card.id == CARD));
        let set = crate::cards::card_set_for_game(2, true);
        assert!(set.definition(CARD).is_some(), "the registry no longer holds the card out of deals");
    }

    #[test]
    fn e064_slot_quotes_at_most_one_grain_for_3_food() {
        let source = BakingSource::Minor(MinorBakingSlot::SimpleOven);
        let owned = |candidate| candidate == source;
        let quote = quote_baking([(source, 1)], owned).expect("the minor slot bakes once");
        assert_eq!(quote.food, 3);
        assert!(quote_baking([(source, 2)], owned).is_err(), "one grain per Bake Bread action");
    }
}

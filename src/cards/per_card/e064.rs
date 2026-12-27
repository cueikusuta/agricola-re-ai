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

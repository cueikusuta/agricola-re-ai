// E063 printed minor-oven capability. The current typed registry
// deliberately withholds normal distribution until the on-play grant and all
// ordinary baking action routes can carry an explicit minor-source allocation.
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

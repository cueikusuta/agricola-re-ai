use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};
use crate::model::Good;

/// A029 Ale-Benches: the owner may pay one grain during returning home.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A029".into(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1)],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumOccupations(2),
            },
            CardEffect::ReturningHomeAleBenches,
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

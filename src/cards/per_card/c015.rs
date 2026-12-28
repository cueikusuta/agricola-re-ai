// C015 猟師の囲い (Trellis) — Issue #2255.
use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};
use crate::model::Space;

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        id: "C015".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite { rule: CardRequirement::MinimumOccupations(2) },
            CardEffect::BeforeWorkerSpaceBuildFences { space: Space::PigMarket },
        ],
        post_play: PostPlayDestination::PlayedArea,
        use_limit: None,
    }
}


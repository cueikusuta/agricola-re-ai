// A043 堆肥 — data/bga-card-base-ledger.csv
use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A043".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::AfterStableBuildPlaceFoodOnRoundSpaces {
                amount: 1,
                rounds: 3,
            },
            CardEffect::StartRoundCollectOwnRoundSpace,
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

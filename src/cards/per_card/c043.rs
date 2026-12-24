// C043 農舎 — data/bga-card-base-ledger.csv
use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::Good;

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C043".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Clay, 1), (Good::Reed, 1)],
        points: 1,
        effects: vec![
            CardEffect::AfterMajorImprovementPlaceOnRoundSpaces {
                good: Good::Food,
                amount: 1,
                rounds: 3,
            },
            CardEffect::StartRoundCollectOwnRoundSpace,
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

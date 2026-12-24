// A046 蹄ナイフ — data/bga-card-base-ledger.csv
use crate::cards::{
    CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination, RoundSpaceTargets,
};
use crate::model::{Good, RoundSpacePayload, Space};

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A046".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1)],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::ExactPastureCount(1),
            },
            CardEffect::AfterWorkerSpacePlaceOnRoundSpaces {
                spaces: vec![Space::SheepMarket],
                targets: RoundSpaceTargets::Offsets(vec![1, 2]),
                payloads: vec![RoundSpacePayload::Good {
                    good: Good::Food,
                    amount: 1,
                }],
            },
            CardEffect::StartRoundCollectOwnRoundSpace,
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

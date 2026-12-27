// C045 シチュー — data/bga-card-base-ledger.csv
use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination, RoundSpaceTargets};
use crate::model::{Good, RoundSpacePayload, Space};

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C045".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Clay, 1)],
        points: 0,
        effects: vec![
            CardEffect::AfterWorkerSpacePlaceOnRoundSpaces {
                spaces: vec![Space::DayLaborer],
                targets: RoundSpaceTargets::Offsets(vec![1, 2, 3, 4]),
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

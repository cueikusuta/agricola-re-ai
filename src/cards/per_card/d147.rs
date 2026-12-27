// D147 罠づくり — data/bga-card-base-ledger.csv
use crate::cards::{
    CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination, RoundSpaceTargets,
};
use crate::model::{Animal, Good, RoundSpacePayload, Space};

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D147".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::AfterWorkerSpacePlaceOnRoundSpaces {
                spaces: vec![Space::DayLaborer],
                targets: RoundSpaceTargets::Offsets(vec![1, 2, 3]),
                payloads: vec![
                    RoundSpacePayload::Good {
                        good: Good::Food,
                        amount: 1,
                    },
                    RoundSpacePayload::Good {
                        good: Good::Food,
                        amount: 1,
                    },
                    RoundSpacePayload::Animal {
                        animal: Animal::Boar,
                        amount: 1,
                    },
                ],
            },
            CardEffect::StartRoundCollectOwnRoundSpace,
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(3),
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

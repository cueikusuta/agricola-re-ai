// B157 — see data/bga-card-base-ledger.csv, row B157.
use crate::cards::*;

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B157".into(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite { rule: CardRequirement::MinimumPlayers(4) },
            CardEffect::Anytime(AnytimeSpec {
                allowed_windows: vec![
                    AnytimeWindowKind::OwnTurnBeforeWork,
                    AnytimeWindowKind::OwnTurnAfterWork,
                ],
                frequency: AnytimeFrequency::Unlimited,
                commit_boundary: CommitBoundary::HardCommitImmediate,
                triggers_downstream: false,
                action: AnytimeActionKind::PlaceOnFutureRoundSpacesAnimalCost {
                    animal_choices: vec![Animal::Sheep],
                    payload: RoundSpacePayload::Good { good: Good::Food, amount: 1 },
                    targets: RoundSpaceTargets::NextN(3),
                    allow_batch_quantity: false,
                },
            }),
            CardEffect::Anytime(AnytimeSpec {
                allowed_windows: vec![
                    AnytimeWindowKind::OwnTurnBeforeWork,
                    AnytimeWindowKind::OwnTurnAfterWork,
                ],
                frequency: AnytimeFrequency::Unlimited,
                commit_boundary: CommitBoundary::HardCommitImmediate,
                triggers_downstream: false,
                action: AnytimeActionKind::PlaceOnFutureRoundSpacesAnimalCost {
                    animal_choices: vec![Animal::Boar],
                    payload: RoundSpacePayload::Good { good: Good::Food, amount: 1 },
                    targets: RoundSpaceTargets::NextN(5),
                    allow_batch_quantity: false,
                },
            }),
            CardEffect::Anytime(AnytimeSpec {
                allowed_windows: vec![
                    AnytimeWindowKind::OwnTurnBeforeWork,
                    AnytimeWindowKind::OwnTurnAfterWork,
                ],
                frequency: AnytimeFrequency::Unlimited,
                commit_boundary: CommitBoundary::HardCommitImmediate,
                triggers_downstream: false,
                action: AnytimeActionKind::PlaceOnFutureRoundSpacesAnimalCost {
                    animal_choices: vec![Animal::Cattle],
                    payload: RoundSpacePayload::Good { good: Good::Food, amount: 1 },
                    targets: RoundSpaceTargets::NextN(7),
                    allow_batch_quantity: false,
                },
            }),
            CardEffect::StartRoundCollectOwnRoundSpace,
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

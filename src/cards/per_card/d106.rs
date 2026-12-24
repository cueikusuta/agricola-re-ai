// D106 — see data/bga-card-base-ledger.csv, row D106.
use crate::cards::*;

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D106".into(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Anytime(AnytimeSpec {
                allowed_windows: vec![
                    AnytimeWindowKind::OwnTurnBeforeWork,
                    AnytimeWindowKind::OwnTurnAfterWork,
                ],
                frequency: AnytimeFrequency::Unlimited,
                commit_boundary: CommitBoundary::HardCommitImmediate,
                triggers_downstream: false,
                action: AnytimeActionKind::PlaceOnFutureRoundSpaces {
                    cost: vec![(Good::Grain, 1)],
                    payload: RoundSpacePayload::Good { good: Good::Food, amount: 4 },
                    targets: RoundSpaceTargets::Offsets(vec![2]),
                    allow_batch_quantity: false,
                },
            }),
            CardEffect::StartRoundCollectOwnRoundSpace,
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

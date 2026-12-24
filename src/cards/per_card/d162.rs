// D162 — see data/bga-card-base-ledger.csv, row D162.
use crate::cards::*;

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D162".into(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(4),
            },
            CardEffect::OnPlayGain {
                good: Good::Clay,
                amount: 2,
            },
            CardEffect::Anytime(AnytimeSpec {
                allowed_windows: vec![
                    AnytimeWindowKind::OwnTurnBeforeWork,
                    AnytimeWindowKind::OwnTurnAfterWork,
                ],
                frequency: AnytimeFrequency::Unlimited,
                commit_boundary: CommitBoundary::ReversibleUntilBarrier,
                triggers_downstream: false,
                action: AnytimeActionKind::Exchange {
                    rates: vec![
                        AnytimeExchangeRate {
                            cost: vec![(Good::Clay, 2)],
                            gain: vec![(Good::Stone, 1)],
                        },
                        AnytimeExchangeRate {
                            cost: vec![(Good::Clay, 3)],
                            gain: vec![(Good::Stone, 2)],
                        },
                    ],
                    allow_batch_quantity: true,
                },
            }),
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

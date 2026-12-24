// C139 — see data/bga-card-base-ledger.csv, row C139.
use crate::cards::*;

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C139".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(3),
            },
            CardEffect::OnPlayGain {
                good: Good::Reed,
                amount: 1,
            },
            CardEffect::OnPlayGain {
                good: Good::Food,
                amount: 1,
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
                    rates: vec![AnytimeExchangeRate {
                        cost: vec![(Good::Reed, 1)],
                        gain: vec![(Good::Food, 2)],
                    }],
                    allow_batch_quantity: false,
                },
            }),
            CardEffect::HarvestFeedingOptionalExchange {
                options: vec![FeedingExchangeOption {
                    give: vec![(Good::Reed, 1)],
                    take_field_grain: false,
                    receive_food: 2,
                    receive_points: 0,
                    receive_animal: false,
                }],
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

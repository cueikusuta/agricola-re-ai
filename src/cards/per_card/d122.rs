// D122 — see data/bga-card-base-ledger.csv, row D122.
use crate::cards::*;

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D122".into(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::OnPlayGain { good: Good::Clay, amount: 2 },
            CardEffect::Anytime(AnytimeSpec {
                allowed_windows: vec![
                    AnytimeWindowKind::OwnTurnBeforeWork,
                    AnytimeWindowKind::OwnTurnAfterWork,
                ],
                frequency: AnytimeFrequency::OncePerRound,
                commit_boundary: CommitBoundary::ReversibleUntilBarrier,
                triggers_downstream: false,
                action: AnytimeActionKind::Exchange {
                    rates: vec![AnytimeExchangeRate {
                        cost: vec![(Good::Food, 2)],
                        gain: vec![(Good::Clay, 2)],
                    }],
                    allow_batch_quantity: false,
                },
            }),
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

// C143 — see data/bga-card-base-ledger.csv, row C143.
use crate::cards::*;

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C143".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(3),
            },
            CardEffect::OnPlayExchangeGain {
                give: Good::Food,
                give_amount: 1,
                receive: Good::Stone,
                receive_amount: 2,
            },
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
                        gain: vec![(Good::Stone, 1)],
                    }],
                    allow_batch_quantity: false,
                },
            }),
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

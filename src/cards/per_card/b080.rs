// B080 — see data/bga-card-base-ledger.csv, row B080.
use crate::cards::*;

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B080".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Clay, 1)],
        points: 0,
        effects: vec![CardEffect::Anytime(AnytimeSpec {
            allowed_windows: vec![
                AnytimeWindowKind::OwnTurnBeforeWork,
                AnytimeWindowKind::OwnTurnAfterWork,
            ],
            frequency: AnytimeFrequency::Unlimited,
            commit_boundary: CommitBoundary::ReversibleUntilBarrier,
            triggers_downstream: false,
            action: AnytimeActionKind::Exchange {
                rates: crate::action_timing_ops::TieredAnytimeExchangeRule::b080_hard_porcelain()
                    .rates
                    .into_iter()
                    .map(|r| AnytimeExchangeRate {
                        cost: vec![(r.give_good, r.give_amount)],
                        gain: vec![(r.receive_good, r.receive_amount)],
                    })
                    .collect(),
                allow_batch_quantity: false,
            },
        })],
        post_play: PostPlayDestination::PlayedArea,
    }
}

// D060 — see data/bga-card-base-ledger.csv, row D060.
use crate::cards::*;

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D060".into(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Clay, 1), (Good::Stone, 1)],
        points: 3,
        effects: vec![
            CardEffect::Prerequisite { rule: CardRequirement::HasImprovement(Improvement::Pottery) },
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
                        cost: vec![(Good::Clay, 1)],
                        gain: vec![(Good::Food, 2)],
                    }],
                    allow_batch_quantity: false,
                },
            }),
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

pub(crate) fn bonus(clay: u32) -> i32 {
    (3..=clay.min(7))
        .filter_map(crate::anytime_free_action_ops::large_pottery_endgame_bonus_vp)
        .max()
        .unwrap_or(0) as i32
}

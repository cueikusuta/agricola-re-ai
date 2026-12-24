// D060 — see data/bga-card-base-ledger.csv, row D060.
use crate::cards::*;

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D060".into(),
        kind: CardKind::MultiType,
        cost: vec![(Good::Clay, 1), (Good::Stone, 1)],
        points: 3,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::HasImprovement(Improvement::Pottery),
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
                        cost: vec![(Good::Clay, 1)],
                        gain: vec![(Good::Food, 2)],
                    }],
                    allow_batch_quantity: true,
                },
            }),
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

// Choose disjoint clay payments. On a points tie keep the most clay.
pub(crate) fn allocate(clay: u32, pottery: bool) -> (i32, u32) {
    let mut best = (0, clay);
    for large in [0, 3, 5, 6, 7] {
        let points = crate::anytime_free_action_ops::large_pottery_endgame_bonus_vp(large)
            .unwrap_or(0) as i32;
        for (ordinary_points, cost) in [0, 3, 5, 7].into_iter().enumerate() {
            if cost > 0 && !pottery {
                continue;
            }
            if let Some(left) = clay.checked_sub(large + cost) {
                best = best.max((points + ordinary_points as i32, left));
            }
        }
    }
    best
}

#[test]
fn pottery_never_scores_the_same_clay_twice() {
    assert_eq!(allocate(7, true), (4, 0));
    assert_eq!(allocate(10, true), (5, 0));
    assert_eq!(allocate(14, true), (7, 0));
    assert_eq!(allocate(4, false), (1, 1));
}

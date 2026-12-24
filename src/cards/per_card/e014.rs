// E014 — see data/bga-card-base-ledger.csv, row E014.
use crate::cards::*;

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E014".into(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1)],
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
                action: AnytimeActionKind::BuildRoomWithoutPerson {
                    minimum_rooms: 0,
                    stone_only: false,
                    pay_if_smallest_family: true,
                },
            }),
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

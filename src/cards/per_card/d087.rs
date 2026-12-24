// D087 — see data/bga-card-base-ledger.csv, row D087.
use crate::cards::*;

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D087".into(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Anytime(AnytimeSpec {
                allowed_windows: vec![
                    AnytimeWindowKind::OwnTurnBeforeWork,
                    AnytimeWindowKind::OwnTurnAfterWork,
                ],
                frequency: AnytimeFrequency::OncePerGame,
                commit_boundary: CommitBoundary::HardCommitImmediate,
                triggers_downstream: false,
                action: AnytimeActionKind::BuildRoomWithoutPerson {
                    minimum_rooms: 5,
                    stone_only: false,
                    pay_if_smallest_family: false,
                },
            }),
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

// E013 — see data/bga-card-base-ledger.csv, row E013.
use crate::cards::*;

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E013".into(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Stone, 1)],
        points: 1,
        effects: vec![CardEffect::Anytime(AnytimeSpec {
            allowed_windows: vec![
                AnytimeWindowKind::OwnTurnBeforeWork,
                AnytimeWindowKind::OwnTurnAfterWork,
            ],
            frequency: AnytimeFrequency::Unlimited,
            commit_boundary: CommitBoundary::HardCommitImmediate,
            triggers_downstream: true,
            action: AnytimeActionKind::RenovateClayToStone,
        })],
        post_play: PostPlayDestination::PlayedArea,
    }
}

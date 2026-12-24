// C094 — see data/bga-card-base-ledger.csv, row C094.
use crate::cards::*;

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C094".into(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::Anytime(AnytimeSpec {
            allowed_windows: vec![
                AnytimeWindowKind::OwnTurnBeforeWork,
                AnytimeWindowKind::OwnTurnAfterWork,
            ],
            frequency: AnytimeFrequency::Unlimited,
            commit_boundary: CommitBoundary::HardCommitImmediate,
            triggers_downstream: true,
            action: AnytimeActionKind::BuildStablesWithoutPerson {
                cost_per_stable: vec![(Good::Wood, 1), (Good::Food, 1)],
                max_stables_per_use: 4,
            },
        })],
        post_play: PostPlayDestination::PlayedArea,
    }
}

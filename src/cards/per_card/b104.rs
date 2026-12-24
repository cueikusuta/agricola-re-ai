// B104 — see data/bga-card-base-ledger.csv, row B104.
use crate::cards::*;

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B104".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::Anytime(AnytimeSpec {
            allowed_windows: vec![
                AnytimeWindowKind::OwnTurnBeforeWork,
                AnytimeWindowKind::OwnTurnAfterWork,
            ],
            frequency: AnytimeFrequency::Unlimited,
            commit_boundary: CommitBoundary::ReversibleUntilBarrier,
            triggers_downstream: false,
            action: AnytimeActionKind::ExchangeFarmAnimal(
                crate::action_timing_ops::FarmAnimalExchangeRule::b104_sheep_exchange(),
            ),
        })],
        post_play: PostPlayDestination::PlayedArea,
    }
}

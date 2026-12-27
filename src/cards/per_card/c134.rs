// C134 牛の王子 — data/bga-card-base-ledger.csv
use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C134".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::EndGameBonus {
            rule: crate::cards::ScoreBonusRule::CattleOnFarmSpaceWithCattle,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

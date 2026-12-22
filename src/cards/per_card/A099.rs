//! A099 放牧人 (Fellow Grazer) - per-card definition.
//! Generated as part of the per-card migration (Issue #2772).

use crate::cards::{CardDefinition, CardEffect, CardKind, ScoreBonusRule};

/// Returns the CardDefinition for A099 放牧人 (Fellow Grazer).
/// 2 bonus points per pasture covering at least 3 farm cells at scoring time.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A099".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::EndGameBonus {
            rule: ScoreBonusRule::LargePastures,
        }],
        post_play: crate::cards::PostPlayDestination::PlayedArea,
    }
}

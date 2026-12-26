// A115 森林官 (Chief Forester) - per-card definition (Issue #3461)
// Each time the owner uses a wood accumulation space (Forest / Copse / Grove),
// they get ONE additional "Sow" action for exactly 1 field.

use crate::cards::{
    CardDefinition, CardEffect, CardKind, PostPlayDestination,
};
use crate::model::Space;

/// Returns the CardDefinition for A115 森林官 (Chief Forester).
/// Occupation, no cost, 0 printed points.
/// After using EACH wood accumulation space (Forest / Copse / Grove),
/// the owner gets ONE additional "Sow" action for exactly 1 field.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A115".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::AfterWorkerSpaceSowOneField {
            spaces: vec![Space::Forest, Space::Copse, Space::Grove],
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}
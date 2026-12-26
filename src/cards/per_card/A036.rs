/// A036 ファサード彫刻 (Facades Carving) - per-card definition.
/// Migrated from presets.rs::verified_exchange_cards as part of the per-card
/// migration (Issue #2792). Plain line comments only: this file is pulled in
/// via `include!` inside a generated `mod` block, where inner doc comments
/// (`//!`) fail with E0753.

use crate::cards::{CardDefinition, CardEffect, CardKind, ExchangeResource, Good};

/// Returns the CardDefinition for A036 ファサード彫刻 (Facades Carving).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A036".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Clay, 2)],
        points: 0,
        effects: vec![CardEffect::OnPlayExchange {
            give: vec![ExchangeResource::Good(Good::Food)],
            receive: vec![ExchangeResource::Points],
            give_is_cost: false,
            optional: true,
            cap: None,
        }],
        post_play: crate::cards::PostPlayDestination::PlayedArea,
    }
}

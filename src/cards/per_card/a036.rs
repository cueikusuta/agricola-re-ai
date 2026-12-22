// A036 ファサード彫刻 (Facades Carving) - per-card definition.
// Migrated from presets.rs::verified_exchange_cards as part of the per-card
// migration (Issue #2792). Plain line comments only: this file is pulled in
// via `include!` inside a generated `mod` block, where inner doc comments
// (`//!`) fail with E0753.
//
// Printed body (source of truth: data/bga-card-base-ledger.csv card_text,
// data/bga-card-specs/A036.json): on play, exchange any number of food for
// 1 bonus point each, capped at the number of completed harvests.
//
// build.rs collects this file into all_per_card_definitions(), which joins
// every band-A pool through verified_band_a_cards() and therefore the
// default registry and the deal pools (OnPlayExchange is a live dispatch
// effect, so the pool filter keeps it). The cap is dynamic (completed
// harvests at play time), so it stays None here: the handler derives it
// from DispatchContext.round + model::HARVEST_ROUNDS in
// card_events::handle_on_play_exchange — no new saved field.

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

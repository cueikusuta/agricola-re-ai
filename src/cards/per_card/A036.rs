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
// build.rs collects this file into all_per_card_definitions(); like D009
// (Issue #2798) the band-A chain excludes this exchange card by exact id, so
// it reaches only its own consumer pool verified_exchange_cards() and stays
// out of the default registry, the deal pools, and the two-player preset —
// the same reachability its pre-migration presets-only definition had
// (registering it reshuffled the seeded ch03 test deals and broke protected
// fixtures). The cap is dynamic (completed harvests at play time), so it
// stays None here: the handler derives it from
// DispatchContext.round + model::HARVEST_ROUNDS in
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

#[cfg(test)]
mod tests {
    use crate::cards::{all_per_card_definitions, verified_band_a_cards, verified_basic_card_set};

    // Issue #2792 completion condition: the definition is auto-collected by
    // build.rs and registered exactly once.
    #[test]
    fn a036_is_collected_exactly_once_by_the_per_card_registry() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == "A036")
                .count(),
            1
        );
    }

    // The band-A per-card chain excludes A036 by exact id (like D009 since
    // Issue #2798), so the exchange definition must not leak into the band-A
    // pool (and from there into the default registry deal pool) — registering
    // it reshuffles the seeded ch03 test deals and breaks protected fixtures.
    #[test]
    fn a036_stays_out_of_the_band_a_pool() {
        assert!(verified_band_a_cards().iter().all(|card| card.id != "A036"));
    }

    // Task constraint carried over from the verified_exchange_cards pool: the
    // exchange cards stay OUT of `verified_basic_card_set` (the 2-player
    // preset), so the preset card count and the MCTS content-hash digest are
    // unchanged.
    #[test]
    fn a036_is_absent_from_the_two_player_preset() {
        let preset = verified_basic_card_set(2).unwrap();
        assert!(preset.definition("A036").is_none());
        assert!(verified_basic_card_set(3).is_err());
    }
}

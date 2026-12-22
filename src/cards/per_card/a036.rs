// A036 ファサード彫刻 (Facades Carving) - per-card definition (Issue #2792).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// build.rs collects this file into `all_per_card_definitions()`, which
// `verified_band_a_cards()` chains into every band-A pool, the default
// registry and the deal pools (OnPlayExchange is a live dispatch effect, so
// the pool filter keeps it; the ledger marks A036 eligible at 2/3/4 players).
//
// The completed-harvest cap is dynamic (the number of harvests that have
// already ended at play time), so it stays None here: the handler derives it
// from DispatchContext.round + model::HARVEST_ROUNDS in
// card_events::handle_on_play_exchange — no new saved field.
//
// History: the definition used to live in
// `presets.rs::verified_exchange_cards` (PR #464 wave). The protected `tests/`
// exchange-dispatcher sets are still built from that function, so it keeps
// carrying a value-identical mirror (equality-pinned in src/cards/presets.rs);
// this file is the registration source.

use crate::cards::{CardDefinition, CardEffect, CardKind, ExchangeResource, Good};

/// Returns the CardDefinition for A036 ファサード彫刻 (Facades Carving).
///
/// Minor improvement, cost 2 clay, 0 printed points. On play, optionally
/// exchange any number of food for 1 bonus point each, capped at the number
/// of completed harvests. Spec: data/bga-card-specs/A036.json.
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
    use super::card_definition;
    use crate::cards::{
        card_set_for_game, verified_basic_card_set, CardEffect, ExchangeResource, Good,
    };
    use crate::registry::build_default_registry;

    /// Declaration test: the definition spells exactly the printed card
    /// (cost 2 clay, optional food -> 1-point exchange, dynamic cap left to
    /// the dispatcher, card stays in the played area).
    #[test]
    fn a036_declares_the_printed_exchange() {
        let definition = card_definition();
        assert_eq!(definition.id, "A036");
        assert_eq!(definition.cost, vec![(Good::Clay, 2)]);
        assert_eq!(definition.points, 0);
        assert_eq!(
            definition.effects,
            vec![CardEffect::OnPlayExchange {
                give: vec![ExchangeResource::Good(Good::Food)],
                receive: vec![ExchangeResource::Points],
                give_is_cost: false,
                optional: true,
                cap: None,
            }]
        );
    }

    /// A036 enters the default registry and every deal pool through the
    /// per-card collection (band-A chain). This is the registration the
    /// card's audits asked for: before the per-card migration A036 was
    /// defined but reachable only from tests.
    #[test]
    fn a036_is_registered_and_dealt_at_every_player_count() {
        let registry = build_default_registry().unwrap();
        let registered = registry
            .get_by_external("A036")
            .expect("A036 registered in the default registry");
        assert_eq!(registered.cost, vec![(Good::Clay, 2)]);
        assert_eq!(registered.points, 0);
        assert!(registered.effects.iter().any(|effect| matches!(
            effect,
            CardEffect::OnPlayExchange {
                give_is_cost: false,
                optional: true,
                ..
            }
        )));
        for players in [2usize, 3, 4] {
            let set = card_set_for_game(players, true);
            let dealt = set
                .definition("A036")
                .unwrap_or_else(|| panic!("A036 must be dealt at {players} players"));
            assert_eq!(dealt.cost, vec![(Good::Clay, 2)]);
            assert_eq!(
                dealt.effects,
                vec![CardEffect::OnPlayExchange {
                    give: vec![ExchangeResource::Good(Good::Food)],
                    receive: vec![ExchangeResource::Points],
                    give_is_cost: false,
                    optional: true,
                    cap: None,
                }],
                "the pool projection keeps the full exchange effect at {players} players"
            );
        }
    }

    /// Task constraint: A036 stays OUT of the two-player A/B preset (the
    /// preset card count and the MCTS content-hash digest are unchanged).
    #[test]
    fn a036_stays_out_of_the_two_player_ab_preset() {
        let preset = verified_basic_card_set(2).expect("two-player base set");
        assert!(preset.definition("A036").is_none());
    }
}

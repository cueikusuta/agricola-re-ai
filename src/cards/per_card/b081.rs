// B081 手引き車 (Handcart) - per-card definition (Issue #2313).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv card_text):
//   各労働フェイズの前に、同じ建設資材が6/5/4/4以上置かれている木材/レンガ/
//   葦/石材の累積スペース最大1か所から建設資材を1つ取れる。
// Before each work phase, you may take 1 building resource from at most 1
// wood/clay/reed/stone accumulation space that holds at least 6 wood, 5 clay,
// 4 reed or 4 stone respectively.
//
// Cost: 1 wood (ledger `wood:1`, spec play.cost), no prerequisite
// (ledger prerequisite `none`, spec prerequisites []). Points: 0.
//
// Timing/mechanism: spec trigger `work_phase_start`, optional (decision owner
// = owner), once_per_round, max_spaces 1, take_amount 1 (data/bga-card-specs/
// B081.json). The work-phase-start dispatch has no player-decision channel, so
// the optional choice uses the fixed deterministic policy documented on
// `CardEffect::WorkPhaseStartTakeFromAccumulationThreshold` (stone > reed >
// clay > wood priority, then highest stock, then canonical space order). The
// dedicated pass in `dispatch_work_phase_start_with_accumulations` reads both
// `PublicState::accumulations` and `PublicState::space_extra_goods` through
// `src/space_accum.rs` and `src/accum_hetero_ops.rs`, counting same-good extra
// goods toward the threshold and draining native stock before extras.
// Test contract: data/bga-card-tests/B081.json (B081-take-wood,
// B081-take-clay, B081-threshold-not-met).

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for B081 手引き車 (Handcart).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B081".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1)],
        points: 0,
        effects: vec![CardEffect::WorkPhaseStartTakeFromAccumulationThreshold {
            wood_min: 6,
            clay_min: 5,
            reed_min: 4,
            stone_min: 4,
            take_amount: 1,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, verified_band_a_cards, CardEffect, CardKind, CardSet,
        PostPlayDestination,
    };
    use crate::model::{Config, Game, Good, Space};
    use crate::registry::{build_default_registry, EventKind};
    use std::collections::BTreeMap;

    fn b081_set() -> CardSet {
        let mut set = crate::cards::verified_basic_card_set(2).expect("verified 2-player set");
        set.definitions.push(card_definition());
        set
    }

    fn b081_game(seed: u64) -> Game {
        let set = b081_set();
        let mut game = Game::with_cards(
            Config {
                players: 2,
                seed,
                additional_action_space_enabled: false,
            },
            set,
        )
        .expect("B081 scenario game setup");
        own(&mut game, 0, "B081");
        game
    }

    fn own(game: &mut Game, player: usize, card_id: &str) {
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != card_id);
        }
        game.cards.undealt.retain(|id| id != card_id);
        game.public.players[player]
            .played_cards
            .push(card_id.to_owned());
    }

    #[test]
    fn b081_definition_matches_the_printed_card() {
        let definition = card_definition();
        assert_eq!(definition.id, "B081");
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Wood, 1)]);
        assert_eq!(definition.points, 0);
        assert_eq!(
            definition.effects,
            vec![CardEffect::WorkPhaseStartTakeFromAccumulationThreshold {
                wood_min: 6,
                clay_min: 5,
                reed_min: 4,
                stone_min: 4,
                take_amount: 1,
            }]
        );
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
    }

    #[test]
    fn b081_is_collected_by_the_generated_per_card_registration() {
        assert!(all_per_card_definitions()
            .iter()
            .any(|card| card.id == "B081"));
        assert!(verified_band_a_cards().iter().any(|card| card.id == "B081"));
        assert!(crate::cards::card_set_for_game(2, true)
            .definition("B081")
            .is_some());
        let registry = build_default_registry().expect("default registry must build");
        let card_id = registry
            .card_id("B081")
            .expect("B081 must be registered in the default registry");
        assert!(registry
            .event_candidates(EventKind::WorkPhaseStart)
            .contains(&card_id));
    }

    /// Drive the real round start and resolve the resumable B081 offer with
    /// its deterministic default (the legacy headless auto-take).
    fn start_round_resolving(game: &mut Game) {
        game.start_round().expect("round 1 start");
        while let Some(pending) = game.pending().cloned() {
            let answer = pending
                .headless_default_resolution()
                .expect("B081 offer has a deterministic default");
            game.resolve_pending_and_resume(answer)
                .expect("resolve B081 take");
        }
    }

    /// B081-take-wood: Forest starts at 3 wood, the round-1 refill adds 3
    /// (total 6 >= 6), and the work-phase-start take grants 1 wood and leaves
    /// 5 on Forest.
    #[test]
    fn b081_takes_wood_when_the_threshold_is_met() {
        let mut game = b081_game(2313);
        game.public.accumulations.insert(Space::Forest, 3);

        start_round_resolving(&mut game);
        assert_eq!(game.public.players[0].supply.wood, 1);
        assert_eq!(
            game.public.accumulations.get(&Space::Forest).copied(),
            Some(5)
        );
        assert_eq!(game.public.players[1].supply.wood, 0);
    }

    /// B081-take-clay: Clay Pit starts at 4 clay, the round-1 refill adds 1
    /// (total 5 >= 5), and the take grants 1 clay and leaves 4.
    #[test]
    fn b081_takes_clay_when_the_threshold_is_met() {
        let mut game = b081_game(2314);
        game.public.accumulations.insert(Space::ClayPit, 4);

        start_round_resolving(&mut game);
        assert_eq!(game.public.players[0].supply.clay, 1);
        assert_eq!(
            game.public.accumulations.get(&Space::ClayPit).copied(),
            Some(4)
        );
        assert_eq!(game.public.players[0].supply.wood, 0);
    }

    /// B081-threshold-not-met: Forest reaches only 5 wood, so nothing is taken.
    #[test]
    fn b081_does_nothing_when_the_threshold_is_not_met() {
        let mut game = b081_game(2315);
        game.public.accumulations.insert(Space::Forest, 2);

        start_round_resolving(&mut game);
        assert_eq!(game.public.players[0].supply.wood, 0);
        assert_eq!(
            game.public.accumulations.get(&Space::Forest).copied(),
            Some(5)
        );
    }

    /// Reed Bank at 4 reed qualifies and the take leaves 3.
    #[test]
    fn b081_takes_reed_when_the_threshold_is_met() {
        let mut game = b081_game(2316);
        game.public.accumulations.insert(Space::ReedBank, 3);

        start_round_resolving(&mut game);
        assert_eq!(game.public.players[0].supply.reed, 1);
        assert_eq!(
            game.public.accumulations.get(&Space::ReedBank).copied(),
            Some(3)
        );
    }

    /// Stone threshold 4: a stone accumulation space with 4 stone qualifies.
    #[test]
    fn b081_takes_stone_when_the_threshold_is_met() {
        let mut game = b081_game(2317);
        game.public.accumulations.insert(Space::WesternQuarry, 4);

        start_round_resolving(&mut game);
        assert_eq!(game.public.players[0].supply.stone, 1);
        assert_eq!(
            game.public
                .accumulations
                .get(&Space::WesternQuarry)
                .copied(),
            Some(3)
        );
    }

    /// The threshold counts same-good entries in `space_extra_goods`, and the
    /// take drains native stock before the extra goods.
    #[test]
    fn b081_counts_space_extra_goods_toward_the_threshold() {
        let mut game = b081_game(2318);
        // Forest: 2 native + 1 extra before the refill; +3 native -> 5 native
        // + 1 extra = 6, so the threshold is met. The take drains native first.
        game.public.accumulations.insert(Space::Forest, 2);
        game.public
            .space_extra_goods
            .insert(Space::Forest, BTreeMap::from([(Good::Wood, 1)]));

        start_round_resolving(&mut game);
        assert_eq!(game.public.players[0].supply.wood, 1);
        assert_eq!(
            game.public.accumulations.get(&Space::Forest).copied(),
            Some(4)
        );
        assert_eq!(
            game.public.space_extra_goods.get(&Space::Forest),
            Some(&BTreeMap::from([(Good::Wood, 1)]))
        );
    }

    /// Extra goods alone can satisfy the threshold and are drained when the
    /// native stock is empty.
    #[test]
    fn b081_drains_space_extra_goods_when_native_stock_is_empty() {
        let mut game = b081_game(2319);
        // Keep Forest below its threshold (round-2 refill: 0 + 3 = 3) so
        // Copse's extra wood is the only qualifying space.
        game.public.accumulations.insert(Space::Forest, 0);
        game.public
            .space_extra_goods
            .insert(Space::Copse, BTreeMap::from([(Good::Wood, 6)]));

        start_round_resolving(&mut game);
        assert_eq!(game.public.players[0].supply.wood, 1);
        assert_eq!(
            game.public.space_extra_goods.get(&Space::Copse),
            Some(&BTreeMap::from([(Good::Wood, 5)]))
        );
        assert!(!game.public.accumulations.contains_key(&Space::Copse));
    }

    /// At most one space is used, with the fixed priority stone > reed >
    /// clay > wood: when both Forest and Reed Bank qualify, Reed Bank wins.
    #[test]
    fn b081_takes_from_at_most_one_space_with_fixed_priority() {
        let mut game = b081_game(2320);
        game.public.accumulations.insert(Space::Forest, 3);
        game.public.accumulations.insert(Space::ReedBank, 3);

        start_round_resolving(&mut game);
        assert_eq!(game.public.players[0].supply.reed, 1);
        assert_eq!(game.public.players[0].supply.wood, 0);
        assert_eq!(
            game.public.accumulations.get(&Space::Forest).copied(),
            Some(6)
        );
        assert_eq!(
            game.public.accumulations.get(&Space::ReedBank).copied(),
            Some(3)
        );
    }
}

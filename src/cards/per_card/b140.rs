// B140 農場労働者 (Farmyard Worker) - per-card definition (Issue #3713).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv card_text, row 309):
//   各労働フェイズで、農場スペースのいずれかに新たな品物（あなたのストックや農場
//   以外から取ったもの）を1つ以上新たに置いたら、そのフェイズの終わりに食料2を得る。
//   （家畜の移動などは含まない）
// Each work phase, if you place at least 1 new good (taken from your supply or
// from outside your farm) on one of your farmyard spaces, you get 2 food at the
// end of that phase. (Animal moves do not count.)
//
// Cost: none (ledger cost none). Points: 0. Occupation, no player-count guard.
//
// Rules ruling (spec `review.status: needs_resolution`, because the spec
// predicate `farmyard_goods_placed_this_phase` is not in the engine vocabulary).
// Sources, all UNOFFICIAL community references, cross-checked against the
// printed ledger text above:
//   - Unofficial Compendium v4.1 (Agricola card compendium, scribd)
//   - PlayAgricola card id 8093
//   - BoardGameGeek thread 2938744 "Difference between farm and farmyard"
// English working text used: "At the end of each work phase in which you placed
// at least 1 good on 1 of your farmyard spaces, you get 2 food."
// Implementation decision: a "good" placed on the farmyard means a crop sown
// on a farm field, or an animal newly placed from supply / acquired by a
// worker action onto a pasture, stable or the house pet slot. Animal moves
// between farmyard spaces, tiles, stables, fences and card-local zones do not
// count. The engine counts these in `engine::record_work_phase_commit` as a
// before/after diff of `Player::farmyard_goods_count` over each worker-action
// commit, so harvest-time and round-event placements are never counted.
//
// Timing: spec trigger `after_work_phase`, fired from `EventKind::WorkPhaseEnd`
// (before the harvest). The gain is `EndOfWorkPhaseGainIfFarmyardGoodPlaced`,
// gated by `Player::work_phase_farmyard_goods_placed >= 1`, which is cleared at
// every round start.
//
// Test contract: the `tests` module below (B140 scenario tests).

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for B140 農場労働者 (Farmyard Worker).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B140".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::EndOfWorkPhaseGainIfFarmyardGoodPlaced {
            good: Good::Food,
            amount: 2,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{all_per_card_definitions, verified_basic_card_set, CardEffect, CardKind};
    use crate::engine::{sow, Plant};
    use crate::model::{Animal, Config, Crop, Game, Good, Space, Tile};
    use crate::registry::{build_default_registry, EventKind};

    fn b140_game() -> Game {
        // The B140 test set: the verified 2-player set plus B140. B140 is not
        // in the deal pool (its review is `needs_resolution`), so it is added
        // explicitly, as the B081 scenario tests do.
        let mut set = verified_basic_card_set(2).expect("verified 2-player set");
        set.definitions.push(card_definition());
        let config = Config {
            players: 2,
            seed: 140,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(config, set).expect("B140 scenario game setup");
        game.start_round().expect("round 1 start");
        game
    }

    #[test]
    fn b140_definition_matches_the_printed_card() {
        let card = card_definition();
        assert_eq!(card.id, "B140");
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert_eq!(card.effects.len(), 1);
        let effect = &card.effects[0];
        assert!(matches!(
            effect,
            CardEffect::EndOfWorkPhaseGainIfFarmyardGoodPlaced { good: Good::Food, amount: 2 }
        ));
    }

    #[test]
    fn b140_is_collected_by_the_generated_per_card_registration() {
        assert!(all_per_card_definitions()
            .iter()
            .any(|card| card.id == "B140"));
        let registry = build_default_registry().expect("default registry must build");
        let card_id = registry
            .card_id("B140")
            .expect("B140 must be registered in the default registry");
        assert!(registry
            .event_candidates(EventKind::WorkPhaseEnd)
            .contains(&card_id));
    }

    /// A worker action that sows one grain on a plowed field places a farmyard
    /// good, so the per-phase counter that gates B140's gain goes to 1.
    #[test]
    fn b140_counts_a_crop_sown_by_a_worker_action() {
        let mut game = b140_game();
        game.public.players[0].supply.grain = 1;
        game.public.players[0]
            .plow_field()
            .expect("plow a field for the sow");
        let cell = game.public.players[0]
            .farm
            .iter()
            .position(|c| matches!(c.tile, Tile::Field { .. }))
            .expect("plowed field present");
        let before = game.public.players[0].clone();
        let planting = Plant {
            cell,
            crop: Crop::Grain,
            extra: false,
        };
        sow(&mut game.public.players[0], &[planting]).expect("sow one grain");
        game.record_work_phase_commit(0, Space::GrainUtilization, &before);
        assert_eq!(game.public.players[0].work_phase_farmyard_goods_placed, 1);
        assert_eq!(game.public.players[1].work_phase_farmyard_goods_placed, 0);
    }

    /// An animal newly placed in the house (a farmyard space) counts once.
    #[test]
    fn b140_counts_an_animal_placed_on_the_farmyard() {
        let mut game = b140_game();
        let before = game.public.players[0].clone();
        game.public.players[0].pet = Some(Animal::Sheep);
        game.record_work_phase_commit(0, Space::SheepMarket, &before);
        assert_eq!(game.public.players[0].work_phase_farmyard_goods_placed, 1);
    }

    /// Grain taken from the general supply is not a farmyard placement, so the
    /// counter stays at 0 and the B140 gain does not fire.
    #[test]
    fn b140_ignores_a_gain_that_stays_off_the_farmyard() {
        let mut game = b140_game();
        let before = game.public.players[0].clone();
        game.public.players[0].supply.grain += 1;
        game.record_work_phase_commit(0, Space::GrainSeeds, &before);
        assert_eq!(game.public.players[0].work_phase_farmyard_goods_placed, 0);
    }
}

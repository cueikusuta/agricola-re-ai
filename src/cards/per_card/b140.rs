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
    use crate::engine::{Action, Detail, Plant};
    use crate::harvest::SimpleHarvestDetails;
    use crate::model::{Config, Crop, Game, Good, RoundCard, Space, Tile};
    use crate::registry::{build_default_registry, EventKind};

    /// The B140 test set: the verified 2-player set plus B140. B140 is not in
    /// the deal pool (its review is `needs_resolution`, so it is not eligible),
    /// so it is added explicitly, as the B081 scenario tests do.
    fn b140_set() -> crate::cards::CardSet {
        let mut set = verified_basic_card_set(2).expect("verified 2-player set");
        set.definitions.push(card_definition());
        set
    }

    /// Grain Utilization is a round-card space, so it is only a legal action
    /// when the round deck reveals it. Pick the first seed whose round 1
    /// reveals it, as the B021 scenario tests do, so the sow is always legal.
    fn b140_game() -> Game {
        for seed in 1..=512 {
            let mut game = Game::with_cards(
                Config {
                    players: 2,
                    seed,
                    additional_action_space_enabled: false,
                },
                b140_set(),
            )
            .expect("B140 scenario game setup");
            game.start_round().expect("round 1 start");
            if game.public.revealed.contains(&RoundCard::GrainUtilization) {
                own(&mut game, 0, "B140");
                return game;
            }
        }
        panic!("no seed in 1..=512 reveals Grain Utilization in round 1");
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

    /// Make player 0 the active player with exactly one worker left, so the
    /// next committed action fills the round's worker quota and dispatches
    /// the work-phase end (round 1 is not a harvest round).
    fn leave_one_worker_for_player0(game: &mut Game) {
        game.public.workers_placed = game.public.work_quota.clone();
        game.public.workers_placed[0] -= 1;
        game.public.active_player = 0;
    }

    /// Plow the first empty farm tile and return its cell index.
    fn plow_one_field(game: &mut Game) -> usize {
        game.public.players[0]
            .plow_field()
            .expect("plow a field for the sow");
        game.public.players[0]
            .farm
            .iter()
            .position(|c| matches!(c.tile, Tile::Field { .. }))
            .expect("plowed field present")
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

    /// B140-gain: the last worker sows one grain on a plowed field (a farmyard
    /// good placed by a worker action). The work-phase end pays 2 food, and the
    /// per-phase counter clears when round 2 starts.
    #[test]
    fn b140_gains_two_food_after_a_worker_action_places_a_farmyard_good() {
        let mut game = b140_game();
        let cell = plow_one_field(&mut game);
        game.public.players[0].supply.grain = 1;
        game.public.players[0].supply.food = 0;
        leave_one_worker_for_player0(&mut game);

        let sow = Action {
            space: Space::GrainUtilization,
            detail: Detail::Sow {
                plantings: vec![Plant {
                    cell,
                    crop: Crop::Grain,
                    extra: false,
                }],
                bake: 0,
            },
        };
        game.apply_with_harvest_policy(sow, &SimpleHarvestDetails)
            .expect("sow on Grain Utilization");

        assert_eq!(game.public.round, 2, "work phase ended and round 2 started");
        assert_eq!(game.public.players[0].supply.food, 2);
        assert_eq!(game.public.players[1].supply.food, 0);
        assert_eq!(
            game.public.players[0].work_phase_farmyard_goods_placed, 0,
            "the per-phase counter clears at round start"
        );
    }

    /// B140-no-farmyard-good: Grain Seeds only adds grain to the supply, which
    /// is not a farmyard placement, so no food is gained at the work-phase end.
    #[test]
    fn b140_gains_nothing_when_no_farmyard_good_is_placed() {
        let mut game = b140_game();
        game.public.players[0].supply.food = 0;
        leave_one_worker_for_player0(&mut game);

        let grain_seeds = Action {
            space: Space::GrainSeeds,
            detail: Detail::None,
        };
        game.apply_with_harvest_policy(grain_seeds, &SimpleHarvestDetails)
            .expect("grain seeds action");

        assert_eq!(game.public.round, 2);
        assert_eq!(game.public.players[0].supply.grain, 1);
        assert_eq!(game.public.players[0].supply.food, 0);
    }
}

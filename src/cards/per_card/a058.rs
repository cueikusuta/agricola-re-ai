// A058 アスパラガスナイフ (Asparagus Knife) - per-card definition (Issue #2826).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (ledger card_text, data/bga-card-base-ledger.csv):
// 「ラウンド8、10、12の帰宅フェイズに、野菜畑1つだけから野菜を1つ取れる。
//   それをすぐに食料3とボーナス1点に交換できる。」
// Spec: data/bga-card-specs/A058.json, test contract:
// data/bga-card-tests/A058.json (A058-normal / A058-not-triggered).

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for A058 アスパラガスナイフ (Asparagus Knife).
///
/// Minor improvement, cost 1 wood, 0 printed points. At the return-home phase
/// of rounds 8, 10 and 12 the owner may take 1 vegetable from one planted
/// vegetable field and immediately exchange it for 3 food and 1 bonus point.
/// The take/exchange resolution lives in the round-end dispatcher via
/// [`CardEffect::NonHarvestRoundEndTakeVegetableFromFieldExchange`] and the
/// shared `crate::field_crop_ops::apply_a058_asparagus_knife` helper; the
/// trigger rounds are `crate::field_crop_ops::A058_ROUNDS`.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A058".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1)],
        points: 0,
        effects: vec![CardEffect::NonHarvestRoundEndTakeVegetableFromFieldExchange],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{card_set_for_game, CardEffect, CardKind};
    use crate::model::{Config, Crop, Game, Good, Tile};

    fn game_with_a058(round: u8) -> Game {
        let mut game = Game::with_cards(
            Config {
                players: 2,
                seed: 0xA058,
                additional_action_space_enabled: false,
            },
            card_set_for_game(2, true),
        )
        .expect("A058 test game");
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != "A058");
        }
        game.cards.undealt.retain(|id| id != "A058");
        game.public.players[0].played_cards.push("A058".into());
        game.public.round = round;
        game
    }

    fn set_field(game: &mut Game, player: usize, cell: usize, remaining: u8) {
        game.public.players[player].farm[cell].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining,
        };
    }

    fn field_remaining(game: &Game, player: usize, cell: usize) -> u8 {
        match game.public.players[player].farm[cell].tile {
            Tile::Field { remaining, .. } => remaining,
            _ => panic!("cell {cell} of player {player} is not a field"),
        }
    }

    /// Run the RoundEnd queue; when A058's optional exchange is offered,
    /// resolve it with `index` (`None` declines).
    fn round_end_choice(game: &mut Game, index: Option<usize>) {
        let transition = game
            .run_post_harvest_round_end_stage()
            .expect("round-end stage");
        if matches!(transition, crate::pending::Transition::Paused(_)) {
            let resolution = match index {
                Some(index) => {
                    crate::returning_home::ReturningHomeResolution::ChooseOption { index }
                }
                None => crate::returning_home::ReturningHomeResolution::Decline,
            };
            game.resolve_pending_and_resume(crate::pending::PendingResolution::Custom {
                payload: serde_json::to_value(resolution).expect("resolution payload"),
            })
            .expect("returning-home choice resolves");
        }
    }

    #[test]
    fn a058_definition_matches_the_ledger_and_spec() {
        let card = card_definition();
        assert_eq!(card.id, "A058");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 1)]);
        assert_eq!(card.points, 0);
        assert_eq!(
            card.effects,
            vec![CardEffect::NonHarvestRoundEndTakeVegetableFromFieldExchange]
        );
        // The per-card file is auto-collected by build.rs: the registered
        // two-player set must contain exactly one A058 definition.
        let set = card_set_for_game(2, true);
        assert_eq!(
            set.definitions
                .iter()
                .filter(|card| card.id == "A058")
                .count(),
            1
        );
    }

    // A058-normal (data/bga-card-tests/A058.json): round 8, one vegetable
    // field — food +3, bonus points +1, the field loses 1 vegetable.
    #[test]
    fn a058_exchanges_one_field_vegetable_at_round_8() {
        let mut game = game_with_a058(8);
        set_field(&mut game, 0, 2, 2);
        let food_before = game.public.players[0].supply.food;
        assert_eq!(game.public.players[0].bonus_points, 0);

        round_end_choice(&mut game, Some(0));

        let player = &game.public.players[0];
        assert_eq!(player.supply.food, food_before + 3, "food +3");
        assert_eq!(player.bonus_points, 1, "bonus point +1");
        assert_eq!(field_remaining(&game, 0, 2), 1, "the field loses 1");
    }

    // A058-not-triggered (data/bga-card-tests/A058.json): round 9 is a
    // harvest round outside A058_ROUNDS — nothing changes.
    #[test]
    fn a058_does_not_trigger_outside_rounds_8_10_12() {
        for round in [1u8, 7, 9, 11, 13, 14] {
            let mut game = game_with_a058(round);
            set_field(&mut game, 0, 2, 2);
            let food_before = game.public.players[0].supply.food;
            round_end_choice(&mut game, None);
            let player = &game.public.players[0];
            assert_eq!(
                player.supply.food, food_before,
                "round {round} must not exchange"
            );
            assert_eq!(player.bonus_points, 0, "round {round}");
            assert_eq!(field_remaining(&game, 0, 2), 2, "round {round}");
        }
    }

    // The printed offer opens again on rounds 10 and 12 (frequency:
    // every_round) and once per round only.
    #[test]
    fn a058_fires_once_per_qualifying_round_10_and_12() {
        let mut game = game_with_a058(10);
        set_field(&mut game, 0, 2, 3);
        let mut food_before = game.public.players[0].supply.food;
        round_end_choice(&mut game, Some(0));
        assert_eq!(game.public.players[0].supply.food, food_before + 3);
        assert_eq!(game.public.players[0].bonus_points, 1);
        assert_eq!(field_remaining(&game, 0, 2), 2);

        game.public.round = 11;
        game.public.returning_home = Default::default();
        food_before = game.public.players[0].supply.food;
        round_end_choice(&mut game, None);
        assert_eq!(
            game.public.players[0].supply.food, food_before,
            "round 11 is quiet"
        );

        game.public.round = 12;
        game.public.returning_home = Default::default();
        food_before = game.public.players[0].supply.food;
        round_end_choice(&mut game, Some(0));
        assert_eq!(game.public.players[0].supply.food, food_before + 3);
        assert_eq!(game.public.players[0].bonus_points, 2);
        assert_eq!(field_remaining(&game, 0, 2), 1);
    }

    // Without a planted vegetable field the optional offer declines instead
    // of erroring.
    #[test]
    fn a058_declines_without_a_planted_vegetable_field() {
        for round in [8u8, 10, 12] {
            let mut game = game_with_a058(round);
            game.public.players[0].farm[2].tile = Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 2,
            };
            let food_before = game.public.players[0].supply.food;
            round_end_choice(&mut game, None);
            let player = &game.public.players[0];
            assert_eq!(
                player.supply.food, food_before,
                "round {round} must not exchange"
            );
            assert_eq!(player.bonus_points, 0, "round {round}");
        }
    }

    // The optional offer lists each planted vegetable field so the owner
    // chooses the source field; the field left unchosen stays planted.
    #[test]
    fn a058_offers_each_planted_vegetable_field_and_takes_the_chosen_one() {
        let mut game = game_with_a058(8);
        set_field(&mut game, 0, 1, 1);
        set_field(&mut game, 0, 4, 3);
        let food_before = game.public.players[0].supply.food;
        let transition = game
            .run_post_harvest_round_end_stage()
            .expect("round-end stage");
        let crate::pending::Transition::Paused(pending) = transition else {
            panic!("A058 must offer the optional field choice");
        };
        let effect = crate::returning_home::returning_home_effect(&pending)
            .expect("A058 offer effect");
        let crate::returning_home::ReturningHomeOp::Choice { options, .. } = effect.op else {
            panic!("A058 offer must be a choice");
        };
        assert_eq!(options.len(), 2, "one option per planted vegetable field");
        game.resolve_pending_and_resume(crate::pending::PendingResolution::Custom {
            payload: serde_json::to_value(
                crate::returning_home::ReturningHomeResolution::ChooseOption { index: 1 },
            )
            .expect("resolution payload"),
        })
        .expect("A058 choice resolves");
        let player = &game.public.players[0];
        assert_eq!(field_remaining(&game, 0, 1), 1, "the small field is kept");
        assert_eq!(field_remaining(&game, 0, 4), 2, "the chosen field paid");
        assert_eq!(player.supply.food, food_before + 3);
        assert_eq!(player.bonus_points, 1);
    }

    // Declining the printed optional exchange changes nothing.
    #[test]
    fn a058_declines_without_exchanging() {
        let mut game = game_with_a058(8);
        set_field(&mut game, 0, 2, 2);
        let food_before = game.public.players[0].supply.food;
        round_end_choice(&mut game, None);
        let player = &game.public.players[0];
        assert_eq!(player.supply.food, food_before, "no food on decline");
        assert_eq!(player.bonus_points, 0, "no point on decline");
        assert_eq!(field_remaining(&game, 0, 2), 2, "the field is untouched");
    }

    // Only the owner's own round-end dispatch pays for the card.
    #[test]
    fn a058_fires_only_for_the_owner() {
        let mut game = game_with_a058(8);
        set_field(&mut game, 1, 2, 2);
        let food_before = game.public.players[1].supply.food;
        round_end_choice(&mut game, Some(0));
        let other = &game.public.players[1];
        assert_eq!(other.supply.food, food_before);
        assert_eq!(other.bonus_points, 0);
        assert_eq!(field_remaining(&game, 1, 2), 2);
    }
}

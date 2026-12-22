// A071 掘り返しシャベル (Clearing Spade) - per-card definition (Issue #2774).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{
    AnytimeActionKind, AnytimeFrequency, AnytimeSpec, AnytimeWindowKind, CardDefinition,
    CardEffect, CardKind, CommitBoundary, PostPlayDestination,
};
use crate::model::Good;

/// Returns the CardDefinition for A071 掘り返しシャベル (Clearing Spade).
///
/// Minor improvement, cost 1 wood, 0 printed points. Free action: move 1 crop
/// from a field with at least 2 crops onto an empty field; the move counts as
/// neither sowing nor harvesting.
///
/// The four own-turn windows of Issue #2774 are declared here. The engine
/// (`Game::current_action_window`) currently reports only
/// `OwnTurnBeforeWork`, so the other three do not open in a running game until
/// the shared window wiring exists. The printed "anytime" timing on other
/// players' turns is likewise unsupported.
/// Spec: data/bga-card-specs/A071.json.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A071".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1)],
        points: 0,
        effects: vec![CardEffect::Anytime(AnytimeSpec {
            allowed_windows: vec![
                AnytimeWindowKind::OwnTurnBeforeWork,
                AnytimeWindowKind::OwnTurnAfterWork,
                AnytimeWindowKind::HarvestFeeding,
                AnytimeWindowKind::HarvestBeforeBreeding,
            ],
            frequency: AnytimeFrequency::Unlimited,
            commit_boundary: CommitBoundary::HardCommitImmediate,
            triggers_downstream: false,
            action: AnytimeActionKind::MoveCropBetweenFields {
                min_source_crops: 2,
            },
        })],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{verified_basic_card_set, CardEffect};
    use crate::engine::{Action, ActionWindow, AnytimePayload, Detail, FreeAction};
    use crate::model::{Config, Crop, Game, Space, Tile};
    use crate::pending::{PendingDecision, PendingKind};

    fn game_with_a071() -> Game {
        let mut set = verified_basic_card_set(2).expect("two-player base set");
        set.definitions.push(card_definition());
        let config = Config {
            players: 2,
            seed: 71,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(config, set).expect("game setup");
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != "A071");
        }
        game.cards.undealt.retain(|id| id != "A071");
        game.public.players[0].played_cards.push("A071".to_owned());
        game.public.active_player = 0;
        game.public.players[0].farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3,
        };
        game.public.players[0].farm[3].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        game
    }

    fn move_crop() -> FreeAction {
        FreeAction::CardAnytime {
            card_id: "A071".to_owned(),
            effect_index: 0,
            payload: AnytimePayload::MoveCrop {
                from_field: 2,
                to_field: 3,
            },
        }
    }

    fn assert_moved(game: &Game) {
        assert_eq!(
            game.public.players[0].farm[2].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 2,
            }
        );
        assert_eq!(
            game.public.players[0].farm[3].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 1,
            }
        );
    }

    fn assert_rejected(game: &mut Game) {
        assert!(!game.legal_anytime_actions(0).contains(&move_crop()));
        let farm = game.public.players[0].farm.clone();
        assert!(game.apply_free(0, move_crop()).is_err());
        assert_eq!(game.public.players[0].farm, farm);
    }

    // Spec-level only for three of the windows: the engine does not open them
    // yet, so they cannot be exercised through `apply_free`.
    #[test]
    fn a071_declares_exactly_the_four_own_turn_windows() {
        let definition = card_definition();
        let Some(CardEffect::Anytime(spec)) = definition.effects.first() else {
            panic!("A071 must declare an anytime effect");
        };
        let accepts = |window: ActionWindow| {
            spec.allowed_windows
                .iter()
                .any(|kind| window.matches_spec(*kind))
        };
        assert!(accepts(ActionWindow::OwnTurnBeforeWork));
        assert!(accepts(ActionWindow::OwnTurnAfterWork));
        assert!(accepts(ActionWindow::HarvestFeeding { player: 0 }));
        assert!(accepts(ActionWindow::HarvestBeforeBreeding { player: 0 }));
        assert!(!accepts(ActionWindow::RoundStartAfterSetup));
        assert!(!accepts(ActionWindow::Closed));
    }

    #[test]
    fn a071_moves_crop_at_own_turn_start() {
        let mut game = game_with_a071();
        assert!(game.legal_anytime_actions(0).contains(&move_crop()));
        game.apply_free(0, move_crop())
            .expect("A071 move should succeed");
        assert_moved(&game);
    }

    #[test]
    fn a071_is_rejected_after_placement_until_own_turn_returns() {
        let mut game = game_with_a071();
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("player 0 places a worker");
        assert_eq!(game.public.active_player, 1);
        assert_rejected(&mut game);

        game.apply(Action {
            space: Space::GrainSeeds,
            detail: Detail::None,
        })
        .expect("player 1 places a worker");
        assert_eq!(game.public.active_player, 0);
        game.apply_free(0, move_crop())
            .expect("A071 move should succeed on the next own turn");
        assert_moved(&game);
    }

    #[test]
    fn a071_is_rejected_on_another_players_turn() {
        let mut game = game_with_a071();
        game.public.active_player = 1;
        assert_rejected(&mut game);
    }

    #[test]
    fn a071_is_rejected_while_a_decision_is_pending() {
        let mut game = game_with_a071();
        game.pending = Some(PendingDecision::new(
            1,
            0,
            PendingKind::HarvestFeedingPlans,
            game.state_hash(),
            serde_json::Value::Null,
        ));
        assert_rejected(&mut game);
    }
}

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
/// (`Game::current_action_window`) opens the turn-start window
/// (`OwnTurnBeforeWork`) and, once the player has placed a worker this round
/// while still holding the turn, the after-placement window
/// (`OwnTurnAfterWork`); the latter is reached by mid-turn continuations
/// (B094 confirmed fencing follow-up, extra-action returns). The two harvest
/// sub-windows and the printed "anytime" timing on other players' turns stay
/// unsupported until the V10 boundary wiring lands (Issue #2636).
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
    use crate::cards::{verified_band_b_cards, verified_basic_card_set, CardEffect};
    use crate::engine::{Action, ActionWindow, AnytimePayload, Detail, FreeAction};
    use crate::model::{Config, Crop, Game, RoundCard, Space, Tile};
    use crate::pending::{PendingDecision, PendingKind, PendingResolution, Transition};

    /// Two-player game where seat 0 owns A071 (plus `extra_cards`) and holds
    /// a 3-crop field (2) next to an empty field (3).
    fn game_with_a071_and(extra_cards: &[&str]) -> Game {
        let mut set = verified_basic_card_set(2).expect("two-player base set");
        set.definitions.push(card_definition());
        let extras: Vec<String> = extra_cards.iter().map(|id| (*id).to_owned()).collect();
        if extras.iter().any(|id| id == "B094") {
            set.definitions.extend(
                verified_band_b_cards()
                    .into_iter()
                    .filter(|card| extras.contains(&card.id)),
            );
        }
        let config = Config {
            players: 2,
            seed: 71,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(config, set).expect("game setup");
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != "A071" && !extras.contains(id));
        }
        game.cards
            .undealt
            .retain(|id| id != "A071" && !extras.contains(id));
        game.public.players[0].played_cards.push("A071".to_owned());
        for id in &extras {
            game.public.players[0].played_cards.push(id.clone());
        }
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

    fn game_with_a071() -> Game {
        game_with_a071_and(&[])
    }

    /// Seat 0 owns A071 and B094 with a 3-crop field beside an empty one, and
    /// room for a second placement this round.
    fn game_with_a071_and_b094() -> Game {
        let mut game = game_with_a071_and(&["B094"]);
        // B094's follow-up offer only opens while quota remains, and the
        // confirmed continuation keeps the turn for a second placement.
        game.public.work_quota[0] = 2;
        game.public.players[0].supply.wood = 4;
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

    // Spec-level only for the two harvest sub-windows: the engine does not
    // open them yet, so they cannot be exercised through `apply_free`.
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
        assert_eq!(
            game.current_action_window(0),
            ActionWindow::OwnTurnBeforeWork
        );
        assert!(game.legal_anytime_actions(0).contains(&move_crop()));
        game.apply_free(0, move_crop())
            .expect("A071 move should succeed");
        assert_moved(&game);
    }

    #[test]
    fn a071_moves_one_crop_in_own_turn_after_work_state() {
        let mut game = game_with_a071();
        // Mid-turn continuation state: the player already placed a worker
        // this round (B094 confirmed follow-up / extra-action return) and
        // still owns the turn without an open decision.
        game.public.work_quota[0] = 2;
        game.public.workers_placed[0] = 1;
        // A placement already committed this round must leave its used-space
        // record behind, or the placements invariant inside `apply_free`'s
        // check_full rejects the crafted mid-turn state ("worker placements
        // do not match used spaces"). DayLaborer is always available, so the
        // used-set subset check stays satisfied.
        game.public.used.insert(Space::DayLaborer);
        assert_eq!(
            game.current_action_window(0),
            ActionWindow::OwnTurnAfterWork
        );
        assert!(game.legal_anytime_actions(0).contains(&move_crop()));
        game.apply_free(0, move_crop())
            .expect("A071 move should succeed after a worker placement");
        assert_moved(&game);
    }

    #[test]
    fn a071_activates_after_worker_placement_in_b094_followup() {
        let mut game = game_with_a071_and_b094();
        // Reveal Fencing by swapping it with the dealt round card, keeping the
        // round-deck invariants `Game::validate` enforces during the confirmed
        // follow-up resume (`revealed.len() == round` and
        // `revealed ∪ hidden_round_deck == RoundCard::ALL`). A blind overwrite
        // drops the dealt card from both piles and fails validation with
        // "round deck contains duplicate or missing cards".
        if !game.public.revealed.contains(&RoundCard::Fencing) {
            if let Some(pos) = game
                .hidden_round_deck
                .iter()
                .position(|card| *card == RoundCard::Fencing)
            {
                let displaced = game.public.revealed[0];
                game.public.revealed[0] = RoundCard::Fencing;
                game.hidden_round_deck[pos] = displaced;
            }
        }
        // The B094 fencing follow-up offer pauses the placement decision.
        let step = game
            .apply_with_decisions(Action {
                space: Space::Fencing,
                detail: Detail::Fence {
                    pastures: vec![vec![4]],
                },
            })
            .expect("fencing placement with B094 should pause on the offer");
        assert!(matches!(step, Transition::Paused(_)));
        assert!(game.pending.is_some());
        // While the decision is pending the window is closed.
        assert_eq!(game.current_action_window(0), ActionWindow::Closed);
        assert!(game.legal_anytime_actions(0).is_empty());
        assert!(game.apply_free(0, move_crop()).is_err());
        // Confirming the follow-up keeps the turn: the placement is applied
        // and the state is "worker placed, next placement still owed".
        let transition = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({"confirmed": true}),
            })
            .expect("confirmed B094 follow-up should keep the turn");
        assert!(matches!(transition, Transition::Completed));
        assert!(game.pending.is_none());
        assert_eq!(game.public.active_player, 0);
        assert_eq!(game.public.workers_placed[0], 1);
        assert_eq!(
            game.current_action_window(0),
            ActionWindow::OwnTurnAfterWork
        );
        game.apply_free(0, move_crop())
            .expect("A071 move should succeed in the after-placement window");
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
        // The rotation returning for player 0's second placement of the round
        // is a fresh turn start, not an after-placement continuation: the
        // pre-work window applies (B080 Hard Porcelain relies on the same
        // distinction in tests/b080_hard_porcelain.rs).
        assert_eq!(
            game.current_action_window(0),
            ActionWindow::OwnTurnBeforeWork
        );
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

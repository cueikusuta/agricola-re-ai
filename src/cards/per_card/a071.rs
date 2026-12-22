// A071 掘り返しシャベル (Clearing Spade) - per-card definition.
// Generated as part of the per-card migration (Issue #2772); moved from
// `band_a.rs` by Issue #2774.
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{CardDefinition, CardEffect, CardKind};

/// Returns the CardDefinition for A071 掘り返しシャベル (Clearing Spade).
///
/// Minor improvement, cost 1 wood, 0 printed points (ledger row 72; spec
/// `data/bga-card-specs/A071.json`; BGA wiki agricola.cloudfree.jp ?p=3354).
/// Anytime free action: move 1 crop from a field holding at least 2 crops
/// onto an empty field; the move counts as neither sowing nor harvesting.
///
/// Declared windows are the owner's own-turn four windows
/// (`docs/vocab-design/anytime-free-actions.md` §6.1): turn start
/// (`OwnTurnBeforeWork`), after a worker placement
/// (`OwnTurnAfterWork`), before the harvest feeding
/// (`HarvestFeeding`), and before breeding (`HarvestBeforeBreeding`).
/// Reachability on the current engine: turn start is the always-open
/// window; the after-placement window opens in mid-turn continuation
/// states (B094 confirmed fencing follow-up, extra-action returns) via
/// `Game::current_action_window`. The two harvest sub-windows stay
/// declared but need the harvest-stage sub-window wiring tracked by the
/// V10 boundary issue, so this record keeps `needs_resolution` /
/// `in_progress` in the spec. Opponent turns and unresolved decisions
/// stay rejected (`ActionWindow::Closed`).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A071".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(crate::model::Good::Wood, 1)],
        points: 0,
        effects: vec![CardEffect::Anytime(crate::cards::AnytimeSpec {
            allowed_windows: vec![
                crate::cards::AnytimeWindowKind::OwnTurnBeforeWork,
                crate::cards::AnytimeWindowKind::OwnTurnAfterWork,
                crate::cards::AnytimeWindowKind::HarvestFeeding,
                crate::cards::AnytimeWindowKind::HarvestBeforeBreeding,
            ],
            frequency: crate::cards::AnytimeFrequency::Unlimited,
            commit_boundary: crate::cards::CommitBoundary::HardCommitImmediate,
            triggers_downstream: false,
            action: crate::cards::AnytimeActionKind::MoveCropBetweenFields {
                min_source_crops: 2,
            },
        })],
        post_play: crate::cards::PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use crate::cards::{verified_band_a_cards, verified_band_b_cards, verified_basic_card_set};
    use crate::engine::{Action, ActionWindow, AnytimePayload, Detail, FreeAction};
    use crate::model::{Config, Crop, Game, RoundCard, Space, Tile};
    use crate::pending::{PendingResolution, Transition};

    fn a071_definition() -> crate::cards::CardDefinition {
        verified_band_a_cards()
            .into_iter()
            .find(|card| card.id == "A071")
            .expect("A071 must be collected from src/cards/per_card/a071.rs")
    }

    fn a071_move(from_field: usize, to_field: usize) -> FreeAction {
        FreeAction::CardAnytime {
            card_id: "A071".to_owned(),
            effect_index: 0,
            payload: AnytimePayload::MoveCrop {
                from_field,
                to_field,
            },
        }
    }

    /// Two-player game where seat 0 owns A071 (plus `extra_cards`) and holds
    /// a 2-crop field (2) next to an empty field (3).
    fn game_with_a071_and(extra_cards: &[&str]) -> Game {
        let mut set = verified_basic_card_set(2).expect("two-player base set");
        set.definitions.extend(
            verified_band_a_cards()
                .into_iter()
                .filter(|card| card.id == "A071"),
        );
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
            remaining: 2,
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

    /// Seat 0 owns A071 and B094 (fencing follow-up) with a 2-crop field
    /// beside an empty one, and room for a second placement this round.
    fn game_with_a071_and_b094() -> Game {
        let mut game = game_with_a071_and(&["B094"]);
        // B094's follow-up offer only opens while quota remains, and the
        // confirmed continuation keeps the turn for a second placement.
        game.public.work_quota[0] = 2;
        game.public.players[0].supply.wood = 4;
        game
    }

    #[test]
    fn declared_windows_are_the_four_own_turn_windows() {
        let def = a071_definition();
        assert_eq!(def.kind, crate::cards::CardKind::MinorImprovement);
        assert_eq!(def.cost, vec![(crate::model::Good::Wood, 1)]);
        assert_eq!(def.points, 0);
        let windows = match &def.effects[0] {
            crate::cards::CardEffect::Anytime(spec) => spec.allowed_windows.clone(),
            other => panic!("A071 must declare an anytime effect, got {other:?}"),
        };
        use crate::cards::AnytimeWindowKind as W;
        assert_eq!(
            windows,
            vec![
                W::OwnTurnBeforeWork,
                W::OwnTurnAfterWork,
                W::HarvestFeeding,
                W::HarvestBeforeBreeding,
            ]
        );
    }

    #[test]
    fn a071_moves_one_crop_at_turn_start() {
        let mut game = game_with_a071();
        assert_eq!(
            game.current_action_window(0),
            ActionWindow::OwnTurnBeforeWork
        );
        let action = a071_move(2, 3);
        assert!(game.legal_anytime_actions(0).contains(&action));
        game.apply_free(0, action)
            .expect("A071 move should succeed at turn start");
        assert_eq!(
            game.public.players[0].farm[2].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 1,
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

    #[test]
    fn a071_moves_one_crop_in_own_turn_after_work_state() {
        let mut game = game_with_a071();
        // Mid-turn continuation state: the player already placed a worker
        // this round (B094 confirmed follow-up / extra-action return) and
        // still owns the turn without an open decision.
        game.public.work_quota[0] = 2;
        game.public.workers_placed[0] = 1;
        assert_eq!(
            game.current_action_window(0),
            ActionWindow::OwnTurnAfterWork
        );
        let action = a071_move(2, 3);
        assert!(game.legal_anytime_actions(0).contains(&action));
        game.apply_free(0, action)
            .expect("A071 move should succeed after a worker placement");
        assert_eq!(
            game.public.players[0].farm[2].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 1,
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

    #[test]
    fn a071_rejects_non_active_player() {
        let mut game = game_with_a071();
        game.public.active_player = 1;
        assert_eq!(game.current_action_window(0), ActionWindow::Closed);
        assert!(game.legal_anytime_actions(0).is_empty());
        assert!(game.apply_free(0, a071_move(2, 3)).is_err());
        // The rejected attempt must not touch the farm.
        assert_eq!(
            game.public.players[0].farm[2].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 2,
            }
        );
    }

    #[test]
    fn a071_rejects_while_a_decision_is_pending() {
        let mut game = game_with_a071();
        // The owner's own decision-waiting must close their window even
        // though the state would otherwise be their turn start.
        game.pending = Some(crate::pending::PendingDecision::new(
            1,
            0,
            crate::pending::PendingKind::Custom {
                source_card: "test".to_owned(),
                payload: serde_json::json!({"type": "a071_pending_guard"}),
            },
            game.state_hash(),
            serde_json::Value::Null,
        ));
        assert_eq!(game.current_action_window(0), ActionWindow::Closed);
        assert!(game.legal_anytime_actions(0).is_empty());
        assert!(game.apply_free(0, a071_move(2, 3)).is_err());
        // The rejected attempt must not touch the farm.
        assert_eq!(
            game.public.players[0].farm[2].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 2,
            }
        );
    }

    #[test]
    fn a071_activates_after_worker_placement_in_b094_followup() {
        let mut game = game_with_a071_and_b094();
        game.public.revealed = vec![RoundCard::Fencing];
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
        assert!(game.apply_free(0, a071_move(2, 3)).is_err());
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
        game.apply_free(0, a071_move(2, 3))
            .expect("A071 move should succeed in the after-placement window");
        assert_eq!(
            game.public.players[0].farm[2].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 1,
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
}

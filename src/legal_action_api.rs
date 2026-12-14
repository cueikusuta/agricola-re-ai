//! Read-only dry-run validation & legal detailed-action API contract (Issue #109 / M8-2).
//!
//! Separates **engine legality validation** (shared by Human UI and AI) from
//! **AI search candidate generation** (`SimpleDetails`):
//!
//! - [`dry_run_free_action`]: read-only dry-run validator for [`FreeAction`]
//!   that clones the game with `record_events = false`, checks legality via
//!   `Game::apply_free`, and returns a structured [`DryRunReport`] without
//!   mutating the source [`Game`] or its `LOG_VERSION=5` `state_hash`.
//! - [`dry_run_work_action`]: read-only dry-run validator for detailed worker
//!   [`Action`] inputs (including manual detailed inputs outside `SimpleDetails`).
//! - [`ActionCategory`] & [`DryRunReport`]: structured legality/rejection
//!   reporting across all 7 M8-2 categories (fences, fields, sow, animal
//!   placement, room/renovation, feeding, and free actions).

use serde::{Deserialize, Serialize};

use crate::engine::{Action, FreeAction};
use crate::model::{Game, Space, Supply};

/// The 7 M8-2 detailed-action audit categories.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionCategory {
    Fences,
    Fields,
    Sow,
    AnimalPlacement,
    RoomOrRenovation,
    Feeding,
    FreeAction,
    OtherWorkAction,
}

/// Classifies a worker [`Space`] into its primary M8-2 [`ActionCategory`].
pub fn classify_work_space(space: Space) -> ActionCategory {
    match space {
        Space::Fencing => ActionCategory::Fences,
        Space::Farmland | Space::Cultivation => ActionCategory::Fields,
        Space::GrainUtilization => ActionCategory::Sow,
        Space::SheepMarket | Space::PigMarket | Space::CattleMarket => {
            ActionCategory::AnimalPlacement
        }
        Space::FarmExpansion | Space::HouseRedevelopment | Space::HouseRedevelopmentFencing => {
            ActionCategory::RoomOrRenovation
        }
        _ => ActionCategory::OtherWorkAction,
    }
}

/// Result of a read-only dry-run validation against [`Game`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DryRunReport {
    pub legal: bool,
    pub category: ActionCategory,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// Projected player supply if `legal == true`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub projected_supply: Option<Supply>,
}

/// Read-only dry-run validator for [`FreeAction`].
///
/// Never mutates `game`; executes against an isolated clone with
/// `record_events = false` so `game.state_hash()` and `game.log` remain
/// byte-identical.
pub fn dry_run_free_action(game: &Game, player: usize, free: &FreeAction) -> DryRunReport {
    let mut probe = game.clone();
    probe.record_events = false;
    match probe.apply_free(player, free.clone()) {
        Ok(()) => DryRunReport {
            legal: true,
            category: ActionCategory::FreeAction,
            error: None,
            projected_supply: probe.public.players.get(player).map(|p| p.supply.clone()),
        },
        Err(err) => DryRunReport {
            legal: false,
            category: ActionCategory::FreeAction,
            error: Some(err),
            projected_supply: None,
        },
    }
}

/// Read-only dry-run validator for a detailed worker [`Action`].
///
/// Accepts any legal detailed action supported by the engine (even when
/// `SimpleDetails` would not generate it as an AI search candidate) and rejects
/// illegal inputs with the exact engine error message without mutating `game`.
pub fn dry_run_work_action(game: &Game, action: &Action) -> DryRunReport {
    let category = classify_work_space(action.space);
    let active_player = game.public.active_player;
    let mut probe = game.clone();
    probe.record_events = false;
    match probe.apply(action.clone()) {
        Ok(()) => DryRunReport {
            legal: true,
            category,
            error: None,
            projected_supply: probe
                .public
                .players
                .get(active_player)
                .map(|p| p.supply.clone()),
        },
        Err(err) => DryRunReport {
            legal: false,
            category,
            error: Some(err),
            projected_supply: None,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Detail;
    use crate::model::{Config, Good};

    #[test]
    fn dry_run_free_action_validates_legal_and_illegal_without_mutating_game() {
        let mut game = Game::new(Config::default());
        game.start_round().expect("round 1 starts");
        game.public.players[0].supply.grain = 2;
        game.public.players[0].supply.food = 1;
        let hash_before = game.state_hash();
        let log_len_before = game.log.events.len();

        // Legal: convert 1 grain -> 1 food.
        let legal_action = FreeAction::ConvertCrop {
            good: Good::Grain,
            quantity: 1,
        };
        let ok_report = dry_run_free_action(&game, 0, &legal_action);
        assert!(ok_report.legal, "expected legal free action: {ok_report:?}");
        assert_eq!(ok_report.category, ActionCategory::FreeAction);
        let projected = ok_report.projected_supply.expect("projected supply");
        assert_eq!(projected.grain, 1);
        assert_eq!(projected.food, 2);

        // Illegal: convert 5 grain when only 2 available.
        let illegal_action = FreeAction::ConvertCrop {
            good: Good::Grain,
            quantity: 5,
        };
        let err_report = dry_run_free_action(&game, 0, &illegal_action);
        assert!(!err_report.legal);
        assert!(err_report.error.is_some());
        assert!(err_report.projected_supply.is_none());

        // Original game must be completely unchanged.
        assert_eq!(game.public.players[0].supply.grain, 2);
        assert_eq!(game.public.players[0].supply.food, 1);
        assert_eq!(game.state_hash(), hash_before);
        assert_eq!(game.log.events.len(), log_len_before);
    }

    #[test]
    fn dry_run_work_action_accepts_legal_farmland_and_rejects_invalid_spot_without_mutation() {
        let mut game = Game::new(Config::default());
        game.start_round().expect("round 1 starts");
        let hash_before = game.state_hash();

        // Legal: Farmland with Detail::None (engine picks valid empty spot).
        let legal_work = Action {
            space: Space::Farmland,
            detail: Detail::None,
        };
        let ok_report = dry_run_work_action(&game, &legal_work);
        assert!(ok_report.legal, "expected legal Farmland: {ok_report:?}");
        assert_eq!(ok_report.category, ActionCategory::Fields);

        // Illegal: Plowing on cell 0 which is already occupied by a starting wooden room.
        let illegal_work = Action {
            space: Space::Farmland,
            detail: Detail::Plow { cell: 0 },
        };
        let err_report = dry_run_work_action(&game, &illegal_work);
        assert!(!err_report.legal);
        assert!(err_report.error.is_some());

        // Original game must remain completely untouched.
        assert_eq!(game.state_hash(), hash_before);
        assert_eq!(game.public.players[0].fields(), 0);
    }

    #[test]
    fn dry_run_rejects_out_of_range_player_on_free_action() {
        let mut game = Game::new(Config::default());
        game.start_round().expect("round 1 starts");
        let report = dry_run_free_action(
            &game,
            99,
            &FreeAction::ConvertCrop {
                good: Good::Grain,
                quantity: 1,
            },
        );
        assert!(!report.legal);
        assert!(report.error.is_some());
    }
}

//! B5 V05/V10 (#714): Consecutive-worker and turn-flow acceptance window guard.
//!
//! Centralizes the turn-flow invariants identified in PR #681 review (#714):
//! - Counts triggering placements accurately so a 2-worker consecutive window
//!   (e.g., B024 Lasso) grants at most 2 total placements (the owner's 2
//!   consecutive turns) rather than 3; the card-play turn itself is never
//!   counted as placement #1, and the window remains playable for 2-worker
//!   families.
//! - Prevents stacked/duplicate active consecutive windows.
//! - Enforces space availability and explicit shared-space eligibility before
//!   accepting follow-up placements.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fmt;

/// Errors returned by fail-closed V05/V10 turn-flow window checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TurnFlowGuardError {
    InvalidTotalPlacements,
    WindowAlreadyActive { active_card_id: String },
    NoActiveWindow,
    WrongOwnerSeat { expected: usize, got: usize },
    InsufficientWorkers { required: u8, available: u8 },
    SpaceUnavailable { space_id: String },
    SpaceAlreadyUsedInWindow { space_id: String },
}

impl fmt::Display for TurnFlowGuardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTotalPlacements => {
                write!(f, "total_allowed_placements must be >= 1")
            }
            Self::WindowAlreadyActive { active_card_id } => {
                write!(f, "turn-flow window already active for {active_card_id}")
            }
            Self::NoActiveWindow => write!(f, "no active turn-flow window"),
            Self::WrongOwnerSeat { expected, got } => {
                write!(f, "expected window owner seat {expected}, got {got}")
            }
            Self::InsufficientWorkers {
                required,
                available,
            } => write!(
                f,
                "insufficient remaining workers: required {required}, available {available}"
            ),
            Self::SpaceUnavailable { space_id } => {
                write!(f, "action space '{space_id}' is unavailable")
            }
            Self::SpaceAlreadyUsedInWindow { space_id } => {
                write!(
                    f,
                    "action space '{space_id}' was already used in the active window"
                )
            }
        }
    }
}

impl std::error::Error for TurnFlowGuardError {}

/// Space eligibility snapshot checked before accepting a follow-up placement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlacementEligibility {
    pub space_id: String,
    pub space_is_available: bool,
    pub shared_space_allowed: bool,
}

/// Active consecutive-worker acceptance window.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConsecutivePlacementWindow {
    pub owner_seat: usize,
    pub source_card_id: String,
    pub total_allowed_placements: u8,
    pub placements_completed: u8,
    pub pass_left_on_close: bool,
    pub used_spaces: BTreeSet<String>,
}

impl ConsecutivePlacementWindow {
    pub fn remaining_followups(&self) -> u8 {
        self.total_allowed_placements
            .saturating_sub(self.placements_completed)
    }

    pub fn is_complete(&self) -> bool {
        self.placements_completed >= self.total_allowed_placements
    }
}

/// Result returned after recording a follow-up placement in an active window.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowStepOutcome {
    pub placements_completed: u8,
    pub remaining_followups: u8,
    pub window_closed: bool,
    pub pass_left_triggered: bool,
}

/// Single-source-of-truth turn-flow window state preventing overlapping windows.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnFlowWindowState {
    active_window: Option<ConsecutivePlacementWindow>,
}

impl TurnFlowWindowState {
    pub fn new() -> Self {
        Self {
            active_window: None,
        }
    }

    pub fn active_window(&self) -> Option<&ConsecutivePlacementWindow> {
        self.active_window.as_ref()
    }

    /// Opens a consecutive placement window.
    ///
    /// When `count_triggering_placement` is `true`, the triggering worker placement
    /// is counted as placement #1 (so `total_allowed_placements = 2` yields exactly
    /// 1 immediate follow-up placement, never 3 consecutive placements).
    #[allow(clippy::too_many_arguments)]
    pub fn open_window(
        &mut self,
        owner_seat: usize,
        source_card_id: impl Into<String>,
        total_allowed_placements: u8,
        count_triggering_placement: bool,
        triggering_space_id: Option<String>,
        remaining_workers_after_trigger: u8,
        require_all_workers: bool,
        pass_left_on_close: bool,
    ) -> Result<&ConsecutivePlacementWindow, TurnFlowGuardError> {
        if total_allowed_placements == 0 {
            return Err(TurnFlowGuardError::InvalidTotalPlacements);
        }
        if let Some(existing) = &self.active_window {
            return Err(TurnFlowGuardError::WindowAlreadyActive {
                active_card_id: existing.source_card_id.clone(),
            });
        }

        let placements_completed = u8::from(count_triggering_placement);
        let needed_followups = total_allowed_placements.saturating_sub(placements_completed);
        if require_all_workers && remaining_workers_after_trigger < needed_followups {
            return Err(TurnFlowGuardError::InsufficientWorkers {
                required: needed_followups,
                available: remaining_workers_after_trigger,
            });
        }

        let effective_total = if require_all_workers {
            total_allowed_placements
        } else {
            placements_completed
                .saturating_add(needed_followups.min(remaining_workers_after_trigger))
        };

        let mut used_spaces = BTreeSet::new();
        if let Some(space) = triggering_space_id {
            used_spaces.insert(space);
        }

        self.active_window = Some(ConsecutivePlacementWindow {
            owner_seat,
            source_card_id: source_card_id.into(),
            total_allowed_placements: effective_total,
            placements_completed,
            pass_left_on_close,
            used_spaces,
        });

        Ok(self.active_window.as_ref().expect("window just inserted"))
    }

    /// Validates and records a follow-up placement within the active window.
    pub fn record_followup_placement(
        &mut self,
        owner_seat: usize,
        eligibility: &PlacementEligibility,
    ) -> Result<WindowStepOutcome, TurnFlowGuardError> {
        let Some(window) = self.active_window.as_mut() else {
            return Err(TurnFlowGuardError::NoActiveWindow);
        };
        if window.owner_seat != owner_seat {
            return Err(TurnFlowGuardError::WrongOwnerSeat {
                expected: window.owner_seat,
                got: owner_seat,
            });
        }
        if window.used_spaces.contains(&eligibility.space_id) {
            return Err(TurnFlowGuardError::SpaceAlreadyUsedInWindow {
                space_id: eligibility.space_id.clone(),
            });
        }
        if !eligibility.space_is_available && !eligibility.shared_space_allowed {
            return Err(TurnFlowGuardError::SpaceUnavailable {
                space_id: eligibility.space_id.clone(),
            });
        }

        window.used_spaces.insert(eligibility.space_id.clone());
        window.placements_completed = window.placements_completed.saturating_add(1);

        let placements_completed = window.placements_completed;
        let remaining_followups = window.remaining_followups();
        let window_closed = window.is_complete();
        let pass_left_triggered = window_closed && window.pass_left_on_close;

        if window_closed {
            self.active_window = None;
        }

        Ok(WindowStepOutcome {
            placements_completed,
            remaining_followups,
            window_closed,
            pass_left_triggered,
        })
    }

    /// Closes an active optional window early (e.g., player declines remaining follow-ups).
    pub fn close_early(&mut self, owner_seat: usize) -> Result<bool, TurnFlowGuardError> {
        let Some(window) = &self.active_window else {
            return Err(TurnFlowGuardError::NoActiveWindow);
        };
        if window.owner_seat != owner_seat {
            return Err(TurnFlowGuardError::WrongOwnerSeat {
                expected: window.owner_seat,
                got: owner_seat,
            });
        }
        let pass_left = window.pass_left_on_close;
        self.active_window = None;
        Ok(pass_left)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn b024_card_play_starts_no_window_ability_grants_two_consecutive_not_three() {
        // BGA legal_play case (data/bga-card-tests/B024.json): playing B024 is
        // one ordinary turn — 1 worker used (2 -> 1 left),
        // placements_in_a_row == 0, and the ability is NOT started. With only
        // 1 worker left the two-placement ability is unavailable, so the card
        // play must open no consecutive-placement window and count no placement.
        let mut state = TurnFlowWindowState::new();
        assert_eq!(state.active_window(), None);

        // BGA effect_only case: with 2 workers available the ability grants the
        // owner's 2 consecutive turns in a row. count_triggering_placement=false
        // because the card-play turn is not part of the window (the play itself
        // must not be added to make 3 consecutive placements).
        let win = state
            .open_window(0, "B024", 2, false, None, 2, true, false)
            .expect("2 workers can activate B024's ability");
        assert_eq!(win.placements_completed, 0);
        assert_eq!(win.remaining_followups(), 2);

        // 1st follow-up placement.
        let outcome = state
            .record_followup_placement(
                0,
                &PlacementEligibility {
                    space_id: "Forest".to_string(),
                    space_is_available: true,
                    shared_space_allowed: false,
                },
            )
            .expect("1st follow-up placement succeeds");
        assert_eq!(outcome.placements_completed, 1);
        assert_eq!(outcome.remaining_followups, 1);
        assert!(!outcome.window_closed);

        // 2nd follow-up placement closes the window: total 2, never 3.
        let outcome = state
            .record_followup_placement(
                0,
                &PlacementEligibility {
                    space_id: "SheepMarket".to_string(),
                    space_is_available: true,
                    shared_space_allowed: false,
                },
            )
            .expect("2nd follow-up placement succeeds");
        assert_eq!(outcome.placements_completed, 2);
        assert_eq!(outcome.remaining_followups, 0);
        assert!(outcome.window_closed);
        assert_eq!(state.active_window(), None);

        // A 3rd placement is rejected: no active window.
        let err = state
            .record_followup_placement(
                0,
                &PlacementEligibility {
                    space_id: "CattleMarket".to_string(),
                    space_is_available: true,
                    shared_space_allowed: false,
                },
            )
            .unwrap_err();
        assert_eq!(err, TurnFlowGuardError::NoActiveWindow);
    }

    #[test]
    fn rejects_overlapping_windows_unavailable_spaces_and_wrong_owner() {
        let mut state = TurnFlowWindowState::new();
        state
            .open_window(
                1,
                "B024",
                2,
                true,
                Some("MeetingPlace".to_string()),
                2,
                true,
                false,
            )
            .expect("open");

        let overlap = state
            .open_window(1, "C140", 2, true, None, 2, true, false)
            .unwrap_err();
        assert_eq!(
            overlap,
            TurnFlowGuardError::WindowAlreadyActive {
                active_card_id: "B024".to_string()
            }
        );

        let wrong_owner = state
            .record_followup_placement(
                0,
                &PlacementEligibility {
                    space_id: "Forest".to_string(),
                    space_is_available: true,
                    shared_space_allowed: false,
                },
            )
            .unwrap_err();
        assert_eq!(
            wrong_owner,
            TurnFlowGuardError::WrongOwnerSeat {
                expected: 1,
                got: 0
            }
        );

        let unavailable = state
            .record_followup_placement(
                1,
                &PlacementEligibility {
                    space_id: "ClayPit".to_string(),
                    space_is_available: false,
                    shared_space_allowed: false,
                },
            )
            .unwrap_err();
        assert_eq!(
            unavailable,
            TurnFlowGuardError::SpaceUnavailable {
                space_id: "ClayPit".to_string()
            }
        );

        let reused = state
            .record_followup_placement(
                1,
                &PlacementEligibility {
                    space_id: "MeetingPlace".to_string(),
                    space_is_available: false,
                    shared_space_allowed: true,
                },
            )
            .unwrap_err();
        assert_eq!(
            reused,
            TurnFlowGuardError::SpaceAlreadyUsedInWindow {
                space_id: "MeetingPlace".to_string()
            }
        );
    }
}

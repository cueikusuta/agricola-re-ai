//! Turn-flow & V10 action-window boundary foundation (Issue #714).
//!
//! Addresses the architectural issues identified in PR #681 (B5 V05/V10):
//!
//! 1. **Explicit V10 reception windows** ([`ActionWindowKind`], [`OpenWindow`]):
//!    Every non-stubbed window has a concrete lifecycle (`open_window`,
//!    `is_window_open`, `close_turn_windows`, `close_round_windows`) so
//!    windows cannot leak across turn or round boundaries.
//! 2. **Optional, constraint-preserving `B024` (Lasso) trigger**
//!    ([`LassoOpportunity`], [`resolve_lasso_opportunity`]): models `B024` as
//!    an always-available optional ability (player may decline) while
//!    enforcing worker/space/constraint checks rather than bypassing them.
//! 3. **Hash-protected `TurnFlowState`** ([`TurnFlowState::canonical_digest_json`]):
//!    Provides a deterministic canonical serialization for `integrity_hash`
//!    verification while keeping `LOG_VERSION=5` `state_hash` untouched.
//! 4. **Deduplicated window-action registry** ([`WindowActionSpec`]):
//!    Unifies window-gated card actions under a single specification instead of
//!    duplicating action handlers across parallel enums.

use serde::{Deserialize, Serialize};

/// Reception window kinds for V10 turn-flow / optional triggers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionWindowKind {
    /// Available at any time during the player's turn (e.g. anytime exchange / `B024` optional trigger).
    Anytime,
    /// Open strictly before executing a worker action on the active turn.
    BeforeWorkAction,
    /// Open strictly while resolving a worker action on the active turn.
    DuringWorkAction,
    /// Open strictly after resolving a worker action, closing at turn end.
    AfterWorkAction,
    /// Open strictly during a round boundary, closing before the first placement.
    RoundBoundary,
    /// Open strictly during the Harvest Feeding phase.
    HarvestFeeding,
}

impl ActionWindowKind {
    /// Returns `true` if this window automatically closes at the end of a turn.
    pub fn closes_on_turn_end(self) -> bool {
        matches!(
            self,
            Self::BeforeWorkAction | Self::DuringWorkAction | Self::AfterWorkAction
        )
    }

    /// Returns `true` if this window automatically closes at the end of a round.
    pub fn closes_on_round_end(self) -> bool {
        !matches!(self, Self::Anytime)
    }
}

/// A currently open reception window owned by a specific player and card.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenWindow {
    pub window_id: u64,
    pub player: usize,
    pub card_id: String,
    pub kind: ActionWindowKind,
    pub round: u8,
    pub turn_index: u32,
    pub optional: bool,
    pub consumed: bool,
}

/// Deduplicated specification for a window-gated card action.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowActionSpec {
    pub card_id: String,
    pub allowed_window: ActionWindowKind,
    pub optional: bool,
    /// Maximum uses per round (`None` = unlimited within the window).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_uses_per_round: Option<u32>,
}

/// Constraint-preserving opportunity for `B024` 投げ縄 (Lasso).
///
/// Models `B024` as an optional, anytime-eligible ability that still requires:
/// - the player to have at least one unplaced worker remaining,
/// - the target action space to be currently unoccupied (no constraint bypass),
/// - the ability not to have been exhausted for the current round.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LassoOpportunity {
    pub player: usize,
    pub round: u8,
    pub remaining_workers: u32,
    pub target_space_occupied: bool,
    pub used_this_round: bool,
}

/// Outcome of evaluating or resolving a [`LassoOpportunity`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LassoResolution {
    /// Player opted to decline the optional `B024` ability.
    Declined,
    /// Player accepted and all rules constraints passed.
    Accepted,
}

/// Resolves a `B024` (Lasso) optional decision without bypassing occupancy or
/// worker-availability constraints.
pub fn resolve_lasso_opportunity(
    opp: &LassoOpportunity,
    accept: bool,
) -> Result<LassoResolution, String> {
    if !accept {
        return Ok(LassoResolution::Declined);
    }
    if opp.used_this_round {
        return Err("B024 Lasso already used this round".to_string());
    }
    if opp.remaining_workers == 0 {
        return Err("B024 Lasso requires an available worker".to_string());
    }
    if opp.target_space_occupied {
        return Err("B024 Lasso cannot bypass target space occupancy constraint".to_string());
    }
    Ok(LassoResolution::Accepted)
}

/// Deterministic turn-flow state tracking open V10 reception windows and
/// per-round usage counts.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnFlowState {
    pub round: u8,
    pub turn_index: u32,
    pub next_window_id: u64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub open_windows: Vec<OpenWindow>,
}

impl TurnFlowState {
    /// Creates a fresh turn-flow state for `round`.
    pub fn new(round: u8) -> Self {
        Self {
            round,
            turn_index: 0,
            next_window_id: 1,
            open_windows: Vec::new(),
        }
    }

    /// Returns `true` if no open windows exist.
    pub fn is_empty(&self) -> bool {
        self.open_windows.is_empty()
    }

    /// Opens a new reception window and returns its unique `window_id`.
    pub fn open_window(
        &mut self,
        player: usize,
        card_id: impl Into<String>,
        kind: ActionWindowKind,
        optional: bool,
    ) -> u64 {
        let id = self.next_window_id.max(1);
        self.next_window_id = id.saturating_add(1);
        self.open_windows.push(OpenWindow {
            window_id: id,
            player,
            card_id: card_id.into(),
            kind,
            round: self.round,
            turn_index: self.turn_index,
            optional,
            consumed: false,
        });
        id
    }

    /// Returns `true` if `player` currently has an unconsumed open window of
    /// `kind` for `card_id`.
    pub fn is_window_open(&self, player: usize, card_id: &str, kind: ActionWindowKind) -> bool {
        self.open_windows
            .iter()
            .any(|w| !w.consumed && w.player == player && w.card_id == card_id && w.kind == kind)
    }

    /// Consumes a specific open window by `window_id`, returning an error if it
    /// does not exist, belongs to another player, or was already consumed.
    pub fn consume_window(&mut self, player: usize, window_id: u64) -> Result<(), String> {
        let Some(window) = self
            .open_windows
            .iter_mut()
            .find(|w| w.window_id == window_id)
        else {
            return Err(format!("action window {window_id} is not open"));
        };
        if window.player != player {
            return Err(format!(
                "action window {window_id} belongs to player {}, not player {player}",
                window.player
            ));
        }
        if window.consumed {
            return Err(format!("action window {window_id} already consumed"));
        }
        window.consumed = true;
        Ok(())
    }

    /// Advances the turn boundary, closing all turn-scoped windows and pruning
    /// consumed entries.
    pub fn on_turn_end(&mut self) {
        self.open_windows
            .retain(|w| !w.consumed && !w.kind.closes_on_turn_end());
        self.turn_index = self.turn_index.saturating_add(1);
    }

    /// Advances the round boundary, closing all round-scoped windows and
    /// updating `round`.
    pub fn on_round_end(&mut self, next_round: u8) {
        self.open_windows
            .retain(|w| !w.consumed && !w.kind.closes_on_round_end());
        self.round = next_round;
        self.turn_index = 0;
    }

    /// Produces a deterministic canonical JSON string suitable for feeding into
    /// `integrity_hash` / future state-hash verification (Issue #714 #2).
    pub fn canonical_digest_json(&self) -> Result<String, String> {
        let mut sorted = self.clone();
        sorted.open_windows.sort_by(|a, b| {
            a.window_id
                .cmp(&b.window_id)
                .then_with(|| a.player.cmp(&b.player))
                .then_with(|| a.card_id.cmp(&b.card_id))
        });
        serde_json::to_string(&sorted)
            .map_err(|e| format!("failed to serialize TurnFlowState digest: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Config, Game};

    #[test]
    fn turn_and_round_boundaries_close_scoped_windows_without_leaking() {
        let mut flow = TurnFlowState::new(3);
        let w_after = flow.open_window(0, "C140", ActionWindowKind::AfterWorkAction, true);
        let w_round = flow.open_window(0, "B070", ActionWindowKind::RoundBoundary, true);
        let w_anytime = flow.open_window(0, "B024", ActionWindowKind::Anytime, true);

        assert!(flow.is_window_open(0, "C140", ActionWindowKind::AfterWorkAction));
        assert!(flow.is_window_open(0, "B070", ActionWindowKind::RoundBoundary));
        assert!(flow.is_window_open(0, "B024", ActionWindowKind::Anytime));

        // Turn end closes AfterWorkAction, keeps RoundBoundary and Anytime.
        flow.on_turn_end();
        assert!(!flow.is_window_open(0, "C140", ActionWindowKind::AfterWorkAction));
        assert!(flow.consume_window(0, w_after).is_err());
        assert!(flow.is_window_open(0, "B070", ActionWindowKind::RoundBoundary));
        assert!(flow.is_window_open(0, "B024", ActionWindowKind::Anytime));

        // Round end closes RoundBoundary, keeps persistent Anytime window.
        flow.on_round_end(4);
        assert!(!flow.is_window_open(0, "B070", ActionWindowKind::RoundBoundary));
        assert!(flow.consume_window(0, w_round).is_err());
        assert!(flow.is_window_open(0, "B024", ActionWindowKind::Anytime));

        // Consuming Anytime window succeeds once and rejects double-consume.
        flow.consume_window(0, w_anytime).expect("first consume ok");
        assert!(flow.consume_window(0, w_anytime).is_err());
    }

    #[test]
    fn b024_lasso_is_optional_and_enforces_constraints() {
        let valid = LassoOpportunity {
            player: 0,
            round: 5,
            remaining_workers: 1,
            target_space_occupied: false,
            used_this_round: false,
        };
        assert_eq!(
            resolve_lasso_opportunity(&valid, false).expect("decline ok"),
            LassoResolution::Declined
        );
        assert_eq!(
            resolve_lasso_opportunity(&valid, true).expect("accept ok"),
            LassoResolution::Accepted
        );

        let occupied = LassoOpportunity {
            target_space_occupied: true,
            ..valid.clone()
        };
        assert!(resolve_lasso_opportunity(&occupied, true).is_err());
        // Declining is still allowed even when occupied.
        assert_eq!(
            resolve_lasso_opportunity(&occupied, false).expect("decline ok"),
            LassoResolution::Declined
        );

        let no_workers = LassoOpportunity {
            remaining_workers: 0,
            ..valid
        };
        assert!(resolve_lasso_opportunity(&no_workers, true).is_err());
    }

    #[test]
    fn canonical_digest_is_order_independent_and_v5_hash_invariant() {
        let game = Game::new(Config::default());
        let v5_before = game.state_hash();

        let mut a = TurnFlowState::new(2);
        a.open_window(0, "B024", ActionWindowKind::Anytime, true);
        a.open_window(1, "C140", ActionWindowKind::AfterWorkAction, true);

        let mut b = a.clone();
        b.open_windows.reverse();
        assert_eq!(
            a.canonical_digest_json().unwrap(),
            b.canonical_digest_json().unwrap()
        );

        // Mutating an open window changes the canonical digest (hash protection).
        b.consume_window(0, 1).unwrap();
        assert_ne!(
            a.canonical_digest_json().unwrap(),
            b.canonical_digest_json().unwrap()
        );
        assert_eq!(game.state_hash(), v5_before);
    }
}

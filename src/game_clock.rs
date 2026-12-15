//! Engine-level selectable player match clock foundation (Issue #217).
//!
//! Explicitly separated from per-move AI search budgets (`decision_budget.rs` /
//! Issue #167): this module tracks each player's match clock (initial bank +
//! per-turn Fischer increment + optional bank cap), unlimited mode, pause/resume
//! for save/load & replay consistency, and server-side monotonic timestamp
//! validation to reject client clock tampering.
//!
//! Note: Preset durations provided here are local configurable defaults and do
//! not claim to duplicate any specific external platform's official clock table.

use serde::{Deserialize, Serialize};

/// Timing rule for a match clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClockMode {
    /// No time limit; elapsed time is still tracked for analytics/replay.
    Unlimited,
    /// Per-player initial bank with per-turn increment and optional upper cap.
    FischerIncrement {
        initial_ms: u64,
        increment_ms: u64,
        max_ms: Option<u64>,
    },
}

/// Configurable speed presets selectable at match creation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClockPreset {
    Unlimited,
    Fast,
    Standard,
    Relaxed,
}

impl ClockPreset {
    pub fn to_mode(self) -> ClockMode {
        match self {
            ClockPreset::Unlimited => ClockMode::Unlimited,
            ClockPreset::Fast => ClockMode::FischerIncrement {
                initial_ms: 5 * 60 * 1_000,
                increment_ms: 15 * 1_000,
                max_ms: Some(10 * 60 * 1_000),
            },
            ClockPreset::Standard => ClockMode::FischerIncrement {
                initial_ms: 10 * 60 * 1_000,
                increment_ms: 30 * 1_000,
                max_ms: Some(20 * 60 * 1_000),
            },
            ClockPreset::Relaxed => ClockMode::FischerIncrement {
                initial_ms: 20 * 60 * 1_000,
                increment_ms: 60 * 1_000,
                max_ms: Some(40 * 60 * 1_000),
            },
        }
    }
}

/// Policy applied when a player's clock reaches zero on a timed turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimeoutPolicy {
    /// Record the timeout event and allow the match to continue.
    RecordOnly,
    /// Record the timeout and instruct the caller to play a provisional legal move.
    ProvisionalAutoLegalMove,
    /// Mark the player as expired/forfeited on timeout.
    Forfeit,
}

/// Per-player clock state.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerClock {
    pub remaining_ms: u64,
    pub total_spent_ms: u64,
    pub timeouts: u32,
    pub expired: bool,
}

/// Immutable audit entry recorded when a turn commits against the match clock.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClockEvent {
    pub seq: u64,
    pub player: usize,
    pub elapsed_ms: u64,
    pub remaining_after_ms: u64,
    pub increment_applied_ms: u64,
    pub timed_out: bool,
}

/// Authoritative match clock with monotonic timestamp validation and pause/resume.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameClock {
    pub mode: ClockMode,
    pub timeout_policy: TimeoutPolicy,
    pub players: Vec<PlayerClock>,
    pub active_player: Option<usize>,
    pub turn_started_ms: Option<u64>,
    pub accumulated_turn_ms: u64,
    pub paused: bool,
    pub last_timestamp_ms: u64,
    pub events: Vec<ClockEvent>,
}

impl GameClock {
    /// Creates a new match clock for `player_count` players (1..=4).
    pub fn new(
        player_count: usize,
        mode: ClockMode,
        timeout_policy: TimeoutPolicy,
        start_timestamp_ms: u64,
    ) -> Result<Self, String> {
        if player_count == 0 || player_count > 4 {
            return Err(format!(
                "invalid player_count {player_count}: expected 1..=4"
            ));
        }
        let initial_ms = match mode {
            ClockMode::Unlimited => 0,
            ClockMode::FischerIncrement {
                initial_ms, max_ms, ..
            } => {
                if initial_ms == 0 {
                    return Err("FischerIncrement initial_ms must be > 0".to_string());
                }
                if let Some(cap) = max_ms {
                    if cap < initial_ms {
                        return Err(format!(
                            "FischerIncrement max_ms ({cap}) must be >= initial_ms ({initial_ms})"
                        ));
                    }
                }
                initial_ms
            }
        };

        let players = (0..player_count)
            .map(|_| PlayerClock {
                remaining_ms: initial_ms,
                total_spent_ms: 0,
                timeouts: 0,
                expired: false,
            })
            .collect();

        Ok(Self {
            mode,
            timeout_policy,
            players,
            active_player: None,
            turn_started_ms: None,
            accumulated_turn_ms: 0,
            paused: false,
            last_timestamp_ms: start_timestamp_ms,
            events: Vec::new(),
        })
    }

    pub fn from_preset(
        player_count: usize,
        preset: ClockPreset,
        timeout_policy: TimeoutPolicy,
        start_timestamp_ms: u64,
    ) -> Result<Self, String> {
        Self::new(
            player_count,
            preset.to_mode(),
            timeout_policy,
            start_timestamp_ms,
        )
    }

    fn validate_monotonic(&mut self, now_ms: u64) -> Result<(), String> {
        if now_ms < self.last_timestamp_ms {
            return Err(format!(
                "monotonic clock violation: now_ms ({now_ms}) < last_timestamp_ms ({})",
                self.last_timestamp_ms
            ));
        }
        self.last_timestamp_ms = now_ms;
        Ok(())
    }

    fn validate_player(&self, player: usize) -> Result<(), String> {
        if player >= self.players.len() {
            return Err(format!(
                "player index {player} out of bounds for {} players",
                self.players.len()
            ));
        }
        Ok(())
    }

    /// Starts timing `player`'s turn at authoritative timestamp `now_ms`.
    pub fn start_turn(&mut self, player: usize, now_ms: u64) -> Result<(), String> {
        self.validate_player(player)?;
        self.validate_monotonic(now_ms)?;
        if self.paused {
            return Err("cannot start turn while clock is paused".to_string());
        }
        self.active_player = Some(player);
        self.turn_started_ms = Some(now_ms);
        self.accumulated_turn_ms = 0;
        Ok(())
    }

    /// Pauses the clock at `now_ms`, banking any elapsed time on the current turn.
    pub fn pause(&mut self, now_ms: u64) -> Result<(), String> {
        self.validate_monotonic(now_ms)?;
        if self.paused {
            return Ok(());
        }
        if let Some(started) = self.turn_started_ms.take() {
            self.accumulated_turn_ms = self
                .accumulated_turn_ms
                .saturating_add(now_ms.saturating_sub(started));
        }
        self.paused = true;
        Ok(())
    }

    /// Resumes a paused clock at `now_ms`.
    pub fn resume(&mut self, now_ms: u64) -> Result<(), String> {
        self.validate_monotonic(now_ms)?;
        if !self.paused {
            return Ok(());
        }
        self.paused = false;
        if self.active_player.is_some() {
            self.turn_started_ms = Some(now_ms);
        }
        Ok(())
    }

    /// Computes live remaining milliseconds for `player` at `now_ms` without mutating state.
    pub fn remaining_ms_at(&self, player: usize, now_ms: u64) -> Result<Option<u64>, String> {
        self.validate_player(player)?;
        if now_ms < self.last_timestamp_ms {
            return Err(format!(
                "monotonic clock violation: now_ms ({now_ms}) < last_timestamp_ms ({})",
                self.last_timestamp_ms
            ));
        }
        if matches!(self.mode, ClockMode::Unlimited) {
            return Ok(None);
        }
        let mut remaining = self.players[player].remaining_ms;
        if self.active_player == Some(player) {
            let live_elapsed = self.accumulated_turn_ms.saturating_add(if self.paused {
                0
            } else {
                self.turn_started_ms
                    .map(|s| now_ms.saturating_sub(s))
                    .unwrap_or(0)
            });
            remaining = remaining.saturating_sub(live_elapsed);
        }
        Ok(Some(remaining))
    }

    /// Computes the effective per-turn AI search budget by combining an independent
    /// AI per-move budget (`ai_search_budget_ms`) with the player's remaining match clock.
    pub fn effective_ai_turn_budget_ms(
        &self,
        player: usize,
        now_ms: u64,
        ai_search_budget_ms: u64,
    ) -> Result<u64, String> {
        match self.remaining_ms_at(player, now_ms)? {
            None => Ok(ai_search_budget_ms),
            Some(remaining) => Ok(ai_search_budget_ms.min(remaining)),
        }
    }

    /// Commits `player`'s active turn at `now_ms`, updating remaining bank,
    /// applying Fischer increment (respecting `max_ms`), and recording a `ClockEvent`.
    pub fn commit_turn(&mut self, player: usize, now_ms: u64) -> Result<ClockEvent, String> {
        self.validate_player(player)?;
        self.validate_monotonic(now_ms)?;
        if self.paused {
            return Err("cannot commit turn while clock is paused".to_string());
        }
        if self.active_player != Some(player) {
            return Err(format!(
                "cannot commit turn for player {player}: active_player is {:?}",
                self.active_player
            ));
        }

        let live_segment = self
            .turn_started_ms
            .map(|s| now_ms.saturating_sub(s))
            .unwrap_or(0);
        let elapsed_ms = self.accumulated_turn_ms.saturating_add(live_segment);

        let p = &mut self.players[player];
        p.total_spent_ms = p.total_spent_ms.saturating_add(elapsed_ms);

        let (timed_out, increment_applied_ms, remaining_after_ms) = match self.mode {
            ClockMode::Unlimited => (false, 0, 0),
            ClockMode::FischerIncrement {
                increment_ms,
                max_ms,
                ..
            } => {
                let over = elapsed_ms > p.remaining_ms;
                p.remaining_ms = p.remaining_ms.saturating_sub(elapsed_ms);
                if over {
                    p.timeouts = p.timeouts.saturating_add(1);
                    if self.timeout_policy == TimeoutPolicy::Forfeit {
                        p.expired = true;
                    }
                }
                let applied = if p.expired {
                    0
                } else {
                    let before = p.remaining_ms;
                    let added = before.saturating_add(increment_ms);
                    p.remaining_ms = match max_ms {
                        Some(cap) => added.min(cap),
                        None => added,
                    };
                    p.remaining_ms.saturating_sub(before)
                };
                (over, applied, p.remaining_ms)
            }
        };

        self.active_player = None;
        self.turn_started_ms = None;
        self.accumulated_turn_ms = 0;

        let event = ClockEvent {
            seq: (self.events.len() as u64) + 1,
            player,
            elapsed_ms,
            remaining_after_ms,
            increment_applied_ms,
            timed_out,
        };
        self.events.push(event.clone());
        Ok(event)
    }

    /// Canonical JSON representation for save/load and replay auditing.
    pub fn canonical_digest_json(&self) -> Result<String, String> {
        serde_json::to_string(self).map_err(|e| format!("clock serialize failed: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fischer_increment_respects_max_cap_and_tracks_spent() {
        let mode = ClockMode::FischerIncrement {
            initial_ms: 60_000,
            increment_ms: 15_000,
            max_ms: Some(65_000),
        };
        let mut clock = GameClock::new(2, mode, TimeoutPolicy::ProvisionalAutoLegalMove, 1_000)
            .expect("valid clock");

        clock.start_turn(0, 1_000).expect("start p0");
        // Spend 5s -> 55s remaining -> +15s capped at 65s (+10s effective increment)
        let ev = clock.commit_turn(0, 6_000).expect("commit p0");
        assert_eq!(ev.elapsed_ms, 5_000);
        assert_eq!(ev.remaining_after_ms, 65_000);
        assert_eq!(ev.increment_applied_ms, 10_000);
        assert!(!ev.timed_out);
        assert_eq!(clock.players[0].total_spent_ms, 5_000);
    }

    #[test]
    fn timeout_policies_and_forfeit_disable_increment() {
        let mode = ClockMode::FischerIncrement {
            initial_ms: 10_000,
            increment_ms: 5_000,
            max_ms: Some(20_000),
        };
        let mut clock = GameClock::new(3, mode, TimeoutPolicy::Forfeit, 0).expect("valid 3p clock");
        clock.start_turn(1, 0).expect("start p1");
        let ev = clock.commit_turn(1, 12_000).expect("commit over time");
        assert!(ev.timed_out);
        assert_eq!(ev.remaining_after_ms, 0);
        assert_eq!(ev.increment_applied_ms, 0);
        assert!(clock.players[1].expired);
        assert_eq!(clock.players[1].timeouts, 1);
    }

    #[test]
    fn pause_resume_and_anti_tampering_monotonic_check() {
        let mut clock =
            GameClock::from_preset(4, ClockPreset::Fast, TimeoutPolicy::RecordOnly, 10_000)
                .expect("4p fast preset");
        clock.start_turn(0, 10_000).expect("start");
        // 3 seconds elapsed, then pause for 100 seconds
        clock.pause(13_000).expect("pause");
        assert_eq!(
            clock
                .remaining_ms_at(0, 50_000)
                .expect("remaining while paused"),
            Some(5 * 60 * 1_000 - 3_000)
        );
        // Backwards timestamp must be rejected
        let err = clock
            .resume(12_999)
            .expect_err("backwards timestamp must fail");
        assert!(err.contains("monotonic clock violation"));

        clock.resume(113_000).expect("resume");
        // Spend 2 more seconds -> total 5s elapsed
        let ev = clock.commit_turn(0, 115_000).expect("commit");
        assert_eq!(ev.elapsed_ms, 5_000);
    }

    #[test]
    fn unlimited_mode_and_ai_budget_separation() {
        let mut unlimited =
            GameClock::from_preset(2, ClockPreset::Unlimited, TimeoutPolicy::RecordOnly, 0)
                .expect("unlimited");
        assert_eq!(
            unlimited
                .effective_ai_turn_budget_ms(0, 0, 10_000)
                .expect("budget"),
            10_000
        );
        unlimited.start_turn(0, 0).expect("start");
        let ev = unlimited.commit_turn(0, 45_000).expect("commit");
        assert!(!ev.timed_out);
        assert_eq!(ev.elapsed_ms, 45_000);

        // Timed clock caps AI per-move budget to remaining player bank
        let timed = GameClock::new(
            2,
            ClockMode::FischerIncrement {
                initial_ms: 4_000,
                increment_ms: 2_000,
                max_ms: None,
            },
            TimeoutPolicy::ProvisionalAutoLegalMove,
            0,
        )
        .expect("timed");
        assert_eq!(
            timed
                .effective_ai_turn_budget_ms(0, 0, 10_000)
                .expect("capped budget"),
            4_000
        );
    }

    #[test]
    fn serde_round_trip_preserves_clock_state() {
        let mut clock = GameClock::from_preset(
            2,
            ClockPreset::Standard,
            TimeoutPolicy::ProvisionalAutoLegalMove,
            1_000,
        )
        .expect("standard");
        clock.start_turn(0, 1_000).expect("start");
        clock.commit_turn(0, 4_000).expect("commit");
        let json = clock.canonical_digest_json().expect("serialize");
        let parsed: GameClock = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(parsed, clock);
    }
}

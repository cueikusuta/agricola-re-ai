//! Engine-level selectable player match clock foundation (Issue #217).
//!
//! This is the single canonical clock state contract (consolidated from the
//! former `game_clock.rs` / `game_clock_ops.rs` pair; Issue #610 / #2068).
//!
//! Contract (per the #217 decision of 2026-12-18):
//! - Default is unlimited time (`ClockPreset::default() == Unlimited`);
//!   elapsed time is still tracked for analytics/replay.
//! - On timeout the engine records a warning event and instructs the caller to
//!   play a provisional legal move (`TimeoutPolicy::ProvisionalAutoLegalMove`,
//!   the default). It never forfeits by itself.
//! - The authoritative clock is the server-side monotonic clock. Clients never
//!   supply authoritative timestamps; `now_ms` arguments must come from the
//!   server's monotonic source. Client-reported times are only usable as
//!   untrusted hints outside this module.
//!
//! Explicitly separated from per-move AI search budgets (`decision_budget.rs` /
//! Issue #167): this module tracks each player's match clock (initial bank +
//! per-turn Fischer increment + optional bank cap), unlimited mode, pause/resume
//! for save/load & replay consistency, and server-side monotonic timestamp
//! validation to reject client clock tampering.
//!
//! Save/restore contract:
//! - `canonical_digest_json` / `from_json` round-trip the full clock state.
//! - `ClockEvent::client_turn_id` makes a resent commit idempotent: resending
//!   the same `client_turn_id` returns the recorded event without applying the
//!   move twice.
//! - After restore, call `rebase_after_restore` with the server's current
//!   monotonic time so server downtime is not charged to players and the
//!   monotonic invariant continues from the restored snapshot.
//! - The legacy `game_clock_ops::MatchClockState` JSON format was never
//!   released; it is removed here rather than migrated. Old `GameClock` JSON
//!   (without `client_turn_id`) still deserializes via `#[serde(default)]`.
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

impl Default for ClockPreset {
    /// #217: the default match clock is unlimited time.
    fn default() -> Self {
        ClockPreset::Unlimited
    }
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
    /// This is the #217 default: warn the player and automatically play a legal move.
    ProvisionalAutoLegalMove,
    /// Mark the player as expired/forfeited on timeout. Not the #217 default;
    /// kept for compatibility with existing call sites and saved states.
    Forfeit,
}

impl Default for TimeoutPolicy {
    /// #217: on timeout, warn and automatically play a legal move.
    fn default() -> Self {
        TimeoutPolicy::ProvisionalAutoLegalMove
    }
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
    /// Optional client-supplied idempotency key for the commit request.
    /// `#[serde(default)]` keeps pre-existing saved states readable.
    #[serde(default)]
    pub client_turn_id: Option<String>,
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
        self.commit_turn_with_client_id(player, now_ms, None)
    }

    /// Idempotent variant of [`Self::commit_turn`] for client resends.
    ///
    /// If `client_turn_id` is `Some` and a previously recorded event carries the
    /// same id, the stored event is returned unchanged and no time is charged a
    /// second time. Otherwise the commit proceeds as usual and the id is stored
    /// on the resulting event. `None` behaves exactly like [`Self::commit_turn`].
    pub fn commit_turn_with_client_id(
        &mut self,
        player: usize,
        now_ms: u64,
        client_turn_id: Option<&str>,
    ) -> Result<ClockEvent, String> {
        self.validate_player(player)?;
        // Idempotent resend check happens before monotonic validation so a
        // resent commit with a stale timestamp still returns the recorded event
        // instead of failing.
        if let Some(id) = client_turn_id {
            if let Some(existing) = self
                .events
                .iter()
                .find(|e| e.client_turn_id.as_deref() == Some(id))
            {
                if existing.player != player {
                    return Err(format!(
                        "client_turn_id {id} was already used by player {}",
                        existing.player
                    ));
                }
                return Ok(existing.clone());
            }
        }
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
            client_turn_id: client_turn_id.map(str::to_string),
        };
        self.events.push(event.clone());
        Ok(event)
    }

    /// Canonical JSON representation for save/load and replay auditing.
    pub fn canonical_digest_json(&self) -> Result<String, String> {
        serde_json::to_string(self).map_err(|e| format!("clock serialize failed: {e}"))
    }

    /// Restores a clock from its canonical JSON representation.
    ///
    /// Validates basic structural invariants so a corrupt save is rejected
    /// instead of silently producing an inconsistent clock. The saved
    /// `last_timestamp_ms` is preserved; callers that cannot guarantee the
    /// server's monotonic clock still covers the saved range must call
    /// [`Self::rebase_after_restore`] with the current server time.
    pub fn from_json(json: &str) -> Result<Self, String> {
        let clock: Self =
            serde_json::from_str(json).map_err(|e| format!("clock deserialize failed: {e}"))?;
        if clock.players.is_empty() || clock.players.len() > 4 {
            return Err(format!(
                "restored clock has invalid player count {}",
                clock.players.len()
            ));
        }
        if let Some(active) = clock.active_player {
            if active >= clock.players.len() {
                return Err(format!(
                    "restored clock active_player {active} out of bounds for {} players",
                    clock.players.len()
                ));
            }
        }
        Ok(clock)
    }

    /// Rebases a restored clock onto the server's current monotonic time.
    ///
    /// Server downtime between save and restore must not be charged to players:
    /// this sets `last_timestamp_ms` to `now_ms` and, if a turn is in progress
    /// (and the clock is not paused), restarts the live segment at `now_ms`
    /// while preserving `accumulated_turn_ms`. Paused clocks keep their banked
    /// `accumulated_turn_ms` untouched.
    pub fn rebase_after_restore(&mut self, now_ms: u64) {
        self.last_timestamp_ms = now_ms;
        if !self.paused && self.active_player.is_some() && self.turn_started_ms.is_some() {
            self.turn_started_ms = Some(now_ms);
        }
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
        let parsed = GameClock::from_json(&json).expect("deserialize");
        assert_eq!(parsed, clock);
    }

    #[test]
    fn defaults_match_217_spec() {
        assert_eq!(ClockPreset::default(), ClockPreset::Unlimited);
        assert_eq!(
            TimeoutPolicy::default(),
            TimeoutPolicy::ProvisionalAutoLegalMove
        );
        assert_eq!(ClockPreset::default().to_mode(), ClockMode::Unlimited);
    }

    #[test]
    fn resent_commit_with_client_turn_id_is_idempotent() {
        let mut clock = GameClock::new(
            2,
            ClockMode::FischerIncrement {
                initial_ms: 60_000,
                increment_ms: 5_000,
                max_ms: None,
            },
            TimeoutPolicy::ProvisionalAutoLegalMove,
            0,
        )
        .expect("clock");
        clock.start_turn(0, 1_000).expect("start");
        let first = clock
            .commit_turn_with_client_id(0, 6_000, Some("req-1"))
            .expect("first commit");
        // Resend the exact same request (e.g. client retry after a lost ack).
        let resent = clock
            .commit_turn_with_client_id(0, 6_000, Some("req-1"))
            .expect("resend must succeed");
        assert_eq!(first, resent);
        assert_eq!(clock.events.len(), 1, "resend must not apply twice");
        assert_eq!(clock.players[0].remaining_ms, 60_000);
        assert_eq!(clock.players[0].total_spent_ms, 5_000);
        // A resend with a stale timestamp still returns the recorded event.
        let resent_stale = clock
            .commit_turn_with_client_id(0, 2_000, Some("req-1"))
            .expect("stale resend must succeed");
        assert_eq!(first, resent_stale);
        // Reusing the id for the other player is rejected.
        assert!(clock
            .commit_turn_with_client_id(1, 7_000, Some("req-1"))
            .is_err());
        // A different id commits as a new turn.
        clock.start_turn(0, 7_000).expect("restart");
        let second = clock
            .commit_turn_with_client_id(0, 9_000, Some("req-2"))
            .expect("second commit");
        assert_ne!(first.seq, second.seq);
        assert_eq!(clock.events.len(), 2);
    }

    #[test]
    fn restore_preserves_monotonic_floor_and_rebase_skips_downtime() {
        let mut clock = GameClock::from_preset(
            2,
            ClockPreset::Standard,
            TimeoutPolicy::ProvisionalAutoLegalMove,
            1_000,
        )
        .expect("standard");
        clock.start_turn(0, 1_000).expect("start");
        clock.pause(4_000).expect("pause after 3s");
        let json = clock.canonical_digest_json().expect("serialize");

        // Restore: saved last_timestamp_ms is kept, so pre-save timestamps are rejected.
        let mut restored = GameClock::from_json(&json).expect("restore");
        assert_eq!(restored.last_timestamp_ms, 4_000);
        assert!(restored.resume(3_999).is_err());

        // Simulate server downtime: rebase to the current monotonic clock instead of
        // charging the gap. Paused clock keeps its banked 3s of elapsed time.
        restored.rebase_after_restore(500_000);
        assert_eq!(restored.last_timestamp_ms, 500_000);
        restored.resume(500_000).expect("resume after rebase");
        let ev = restored.commit_turn(0, 503_000).expect("commit");
        assert_eq!(ev.elapsed_ms, 6_000, "3s before pause + 3s after resume");
    }

    #[test]
    fn restore_rejects_structurally_invalid_state() {
        let mut clock =
            GameClock::from_preset(2, ClockPreset::Unlimited, TimeoutPolicy::default(), 0)
                .expect("clock");
        clock.start_turn(0, 0).expect("start");
        let json = clock.canonical_digest_json().expect("serialize");
        let mut value: serde_json::Value = serde_json::from_str(&json).expect("json value");
        value["active_player"] = serde_json::json!(9);
        let tampered = serde_json::to_string(&value).expect("tampered json");
        assert!(GameClock::from_json(&tampered).is_err());
    }

    #[test]
    fn legacy_event_json_without_client_turn_id_still_deserializes() {
        let legacy = r#"{"seq":1,"player":0,"elapsed_ms":1000,"remaining_after_ms":9000,"increment_applied_ms":0,"timed_out":false}"#;
        let event: ClockEvent = serde_json::from_str(legacy).expect("legacy event parses");
        assert_eq!(event.client_turn_id, None);
    }
}

//! BGA-inspired optional per-player game clock engine decoupled from AI search budgets (#217).
//!
//! Provides deterministic, tamper-resistant clock state management:
//! - Optional `Unlimited` mode alongside configurable initial time, per-turn increment,
//!   and maximum bank cap (`ClockConfig` / `ClockPreset`).
//! - Explicit separation from per-move AI search budgets (`effective_ai_move_budget_ms`
//!   caps AI thinking cleanly without mutating the match clock rules).
//! - Monotonic timestamp enforcement rejecting backward clock tampering, pause/resume,
//!   full JSON save/restore roundtrip, and timeout detection.

use serde::{Deserialize, Serialize};

/// Selectable match clock presets (values are project defaults, not claimed to be official BGA rules).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClockPreset {
    Unlimited,
    Fast,
    Standard,
    Relaxed,
    Custom,
}

/// Configuration for a per-player match clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClockConfig {
    pub preset: ClockPreset,
    /// `None` means unlimited (no countdown or timeout).
    pub initial_ms: Option<u64>,
    /// Per-turn increment added upon turn completion.
    pub increment_ms: u64,
    /// Optional ceiling for accumulated remaining time (`None` = uncapped).
    pub max_bank_ms: Option<u64>,
}

impl ClockPreset {
    /// Returns true if this is the default preset (Unlimited).
    pub fn is_default(&self) -> bool {
        matches!(self, ClockPreset::Unlimited)
    }
}

impl ClockConfig {
    pub fn from_preset(preset: ClockPreset) -> Self {
        match preset {
            ClockPreset::Unlimited => Self {
                preset,
                initial_ms: None,
                increment_ms: 0,
                max_bank_ms: None,
            },
            ClockPreset::Fast => Self {
                preset,
                initial_ms: Some(180_000),
                increment_ms: 15_000,
                max_bank_ms: Some(300_000),
            },
            ClockPreset::Standard => Self {
                preset,
                initial_ms: Some(420_000),
                increment_ms: 30_000,
                max_bank_ms: Some(600_000),
            },
            ClockPreset::Relaxed => Self {
                preset,
                initial_ms: Some(900_000),
                increment_ms: 60_000,
                max_bank_ms: Some(1_200_000),
            },
            ClockPreset::Custom => Self {
                preset,
                initial_ms: Some(300_000),
                increment_ms: 20_000,
                max_bank_ms: Some(600_000),
            },
        }
    }

    pub fn is_unlimited(&self) -> bool {
        self.initial_ms.is_none()
    }
}

/// Per-player clock status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct PlayerClock {
    pub remaining_ms: Option<u64>,
    pub timed_out: bool,
    pub turns_completed: u32,
}

/// Serializable match-wide clock state supporting 2-4 players, pause/resume, and tamper checks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct MatchClockState {
    pub config: ClockConfig,
    pub players: Vec<PlayerClock>,
    pub active_seat: Option<usize>,
    pub last_tick_epoch_ms: u64,
    pub paused: bool,
}

impl MatchClockState {
    /// Returns a view-friendly serialization for the web UI.
    /// Does not include internal timestamps or pause state.
    pub fn serialize_for_view(&self) -> serde_json::Value {
        serde_json::json!({
            "preset": self.config.preset,
            "players": self.players.iter().map(|p| {
                serde_json::json!({
                    "remaining_ms": p.remaining_ms,
                    "timed_out": p.timed_out,
                    "turns_completed": p.turns_completed,
                })
            }).collect::<Vec<_>>(),
            "active_seat": self.active_seat,
        })
    }

    /// Returns a full serialization for save/restore.
    pub fn serialize_for_save(&self) -> serde_json::Value {
        serde_json::to_value(self.clone()).unwrap()
    }

    pub fn new(
        player_count: usize,
        config: ClockConfig,
        start_epoch_ms: u64,
    ) -> Result<Self, String> {
        if !(1..=4).contains(&player_count) {
            return Err(format!(
                "player_count must be in 1..=4, got {}",
                player_count
            ));
        }
        if let (Some(init), Some(cap)) = (config.initial_ms, config.max_bank_ms) {
            if init > cap {
                return Err(format!(
                    "initial_ms ({}) exceeds max_bank_ms ({})",
                    init, cap
                ));
            }
        }
        let players = (0..player_count)
            .map(|_| PlayerClock {
                remaining_ms: config.initial_ms,
                timed_out: false,
                turns_completed: 0,
            })
            .collect();
        Ok(Self {
            config,
            players,
            active_seat: None,
            last_tick_epoch_ms: start_epoch_ms,
            paused: false,
        })
    }

    /// Starts or switches the active turn to `seat` at monotonic timestamp `now_epoch_ms`.
    pub fn start_turn(&mut self, seat: usize, now_epoch_ms: u64) -> Result<(), String> {
        self.verify_monotonic(now_epoch_ms)?;
        if seat >= self.players.len() {
            return Err(format!("seat {} out of range", seat));
        }
        self.active_seat = Some(seat);
        self.last_tick_epoch_ms = now_epoch_ms;
        Ok(())
    }

    /// Advances the active player's countdown up to `now_epoch_ms` without ending the turn.
    pub fn tick(&mut self, now_epoch_ms: u64) -> Result<Option<u64>, String> {
        self.verify_monotonic(now_epoch_ms)?;
        let elapsed = now_epoch_ms - self.last_tick_epoch_ms;
        self.last_tick_epoch_ms = now_epoch_ms;

        if self.paused || self.config.is_unlimited() {
            return Ok(self.active_remaining_ms());
        }
        if let Some(seat) = self.active_seat {
            let player = &mut self.players[seat];
            if let Some(rem) = player.remaining_ms {
                let next = rem.saturating_sub(elapsed);
                player.remaining_ms = Some(next);
                if next == 0 {
                    player.timed_out = true;
                }
            }
        }
        Ok(self.active_remaining_ms())
    }

    /// Completes the active player's turn at `now_epoch_ms`, deducting elapsed time and
    /// applying the per-turn increment (clamped to `max_bank_ms`) if not timed out.
    pub fn complete_turn(&mut self, now_epoch_ms: u64) -> Result<PlayerClock, String> {
        let Some(seat) = self.active_seat else {
            return Err("no active seat to complete turn".to_string());
        };
        let _ = self.tick(now_epoch_ms)?;
        let player = &mut self.players[seat];
        player.turns_completed += 1;
        if !player.timed_out {
            if let Some(rem) = player.remaining_ms {
                let incremented = rem.saturating_add(self.config.increment_ms);
                let capped = match self.config.max_bank_ms {
                    Some(cap) => incremented.min(cap),
                    None => incremented,
                };
                player.remaining_ms = Some(capped);
            }
        }
        let snapshot = *player;
        self.active_seat = None;
        Ok(snapshot)
    }

    /// Pauses the clock after settling elapsed time up to `now_epoch_ms`.
    pub fn pause(&mut self, now_epoch_ms: u64) -> Result<(), String> {
        let _ = self.tick(now_epoch_ms)?;
        self.paused = true;
        Ok(())
    }

    /// Resumes a paused clock at `now_epoch_ms` without charging paused duration.
    pub fn resume(&mut self, now_epoch_ms: u64) -> Result<(), String> {
        self.verify_monotonic(now_epoch_ms)?;
        self.last_tick_epoch_ms = now_epoch_ms;
        self.paused = false;
        Ok(())
    }

    /// Returns remaining milliseconds for the active seat (`None` if unlimited or idle).
    pub fn active_remaining_ms(&self) -> Option<u64> {
        let seat = self.active_seat?;
        self.players[seat].remaining_ms
    }

    /// Computes an AI move search budget decoupled from the match clock:
    /// uses `configured_ai_budget_ms`, clamped to leave a safety margin on timed clocks.
    pub fn effective_ai_move_budget_ms(
        &self,
        seat: usize,
        configured_ai_budget_ms: u64,
        safety_reserve_ms: u64,
    ) -> Result<u64, String> {
        let player = self
            .players
            .get(seat)
            .ok_or_else(|| format!("seat {} out of range", seat))?;
        match player.remaining_ms {
            None => Ok(configured_ai_budget_ms),
            Some(rem) => Ok(configured_ai_budget_ms.min(rem.saturating_sub(safety_reserve_ms))),
        }
    }

    fn verify_monotonic(&self, now_epoch_ms: u64) -> Result<(), String> {
        if now_epoch_ms < self.last_tick_epoch_ms {
            return Err(format!(
                "clock tamper detected: timestamp {} precedes last tick {}",
                now_epoch_ms, self.last_tick_epoch_ms
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timed_clock_deducts_increments_caps_and_detects_timeout() {
        let cfg = ClockConfig {
            preset: ClockPreset::Custom,
            initial_ms: Some(10_000),
            increment_ms: 5_000,
            max_bank_ms: Some(12_000),
        };
        let mut clock = MatchClockState::new(2, cfg, 1_000).expect("valid clock");
        clock.start_turn(0, 1_000).expect("start p0");
        // Spend 1s -> 9s left + 5s increment = 14s -> clamped to 12s cap
        let p0 = clock.complete_turn(2_000).expect("end p0");
        assert_eq!(p0.remaining_ms, Some(12_000));
        assert!(!p0.timed_out);

        // Seat 1 runs out of time (spends 15s on 10s bank -> 0ms & timed_out, no increment)
        clock.start_turn(1, 2_000).expect("start p1");
        let p1 = clock.complete_turn(17_000).expect("end p1");
        assert_eq!(p1.remaining_ms, Some(0));
        assert!(p1.timed_out);
    }

    #[test]
    fn unlimited_clock_and_ai_budget_decoupling() {
        let cfg = ClockConfig::from_preset(ClockPreset::Unlimited);
        let mut clock = MatchClockState::new(4, cfg, 5_000).expect("unlimited");
        clock.start_turn(2, 5_000).expect("start p2");
        let p2 = clock.complete_turn(999_000).expect("end p2");
        assert_eq!(p2.remaining_ms, None);
        assert!(!p2.timed_out);
        assert_eq!(
            clock.effective_ai_move_budget_ms(2, 10_000, 1_000),
            Ok(10_000)
        );
    }

    #[test]
    fn pause_resume_tamper_rejection_and_json_roundtrip() {
        let cfg = ClockConfig::from_preset(ClockPreset::Fast);
        let mut clock = MatchClockState::new(3, cfg, 10_000).expect("fast");
        clock.start_turn(0, 10_000).expect("start");
        clock.pause(15_000).expect("pause after 5s");
        assert_eq!(clock.players[0].remaining_ms, Some(175_000));

        // Paused duration (20s) is not charged
        clock.resume(35_000).expect("resume");
        assert_eq!(clock.players[0].remaining_ms, Some(175_000));

        // Backward timestamp tamper is rejected
        assert!(clock.tick(34_999).is_err());

        // JSON save/restore roundtrip preserves exact state
        let json = serde_json::to_string(&clock).expect("serialize");
        let restored: MatchClockState = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(clock, restored);
    }
}

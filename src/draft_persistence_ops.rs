//! Draft state persistence, replay hashing, and zero-leakage seat observations (#104).
//!
//! Supports all five card-setup modes (`NoCards`, `Deal7_7`, `Draft7_7`,
//! `Draft10_7Simultaneous`, `Select10_7NoDraft`) across 2-4 players:
//! - Independent Occupation and Minor Improvement draft phases.
//! - Pool-size validation (including 40+40 minimum for 4-player 10-7).
//! - Explicit configurable pass directions (`Clockwise` / `CounterClockwise`).
//! - Mid-draft JSON checkpoint/resume with deterministic FNV-1a replay log hash.
//! - Zero-leakage `SeatDraftObservation` exposing only the querying seat's own pack and picks.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Supported card distribution / draft modes (#104).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DraftMode {
    NoCards,
    Deal7_7,
    Draft7_7,
    Draft10_7Simultaneous,
    Select10_7NoDraft,
}

impl DraftMode {
    /// Cards dealt per player per deck (Occupation / Minor Improvement).
    pub fn dealt_per_player(self) -> usize {
        match self {
            Self::NoCards => 0,
            Self::Deal7_7 | Self::Draft7_7 => 7,
            Self::Draft10_7Simultaneous | Self::Select10_7NoDraft => 10,
        }
    }

    /// Final hand size kept per player per deck.
    pub fn kept_per_player(self) -> usize {
        match self {
            Self::NoCards => 0,
            Self::Deal7_7
            | Self::Draft7_7
            | Self::Draft10_7Simultaneous
            | Self::Select10_7NoDraft => 7,
        }
    }

    /// Whether remaining packs rotate between players after each pick round.
    pub fn rotates_packs(self) -> bool {
        matches!(self, Self::Draft7_7 | Self::Draft10_7Simultaneous)
    }
}

/// Direction in which remaining draft packs pass between seats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DraftPassDirection {
    Clockwise,
    CounterClockwise,
}

/// Active phase of the draft lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DraftPhase {
    Occupations,
    MinorImprovements,
    Completed,
}

/// Immutable draft configuration recorded in checkpoints and replay logs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DraftConfig {
    pub player_count: usize,
    pub mode: DraftMode,
    pub occ_pass_direction: DraftPassDirection,
    pub minor_pass_direction: DraftPassDirection,
    pub seed: u64,
}

/// Validates that the available Occupation and Minor Improvement pools can start `config`.
pub fn validate_draft_pool_capacity(
    config: &DraftConfig,
    occ_pool_len: usize,
    minor_pool_len: usize,
) -> Result<(), String> {
    if !(2..=4).contains(&config.player_count) {
        return Err(format!(
            "draft player_count must be 2..=4, got {}",
            config.player_count
        ));
    }
    let required = config.player_count * config.mode.dealt_per_player();
    if occ_pool_len < required {
        return Err(format!(
            "occupation pool too small: need {}, have {}",
            required, occ_pool_len
        ));
    }
    if minor_pool_len < required {
        return Err(format!(
            "minor improvement pool too small: need {}, have {}",
            required, minor_pool_len
        ));
    }
    Ok(())
}

/// Zero-leakage draft observation visible to a single seat (human UI or AI).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeatDraftObservation {
    pub seat: usize,
    pub phase: DraftPhase,
    pub current_pack: Vec<String>,
    pub picked_occupations: Vec<String>,
    pub picked_minors: Vec<String>,
    pub picks_completed_in_phase: usize,
    pub picks_remaining_in_phase: usize,
    pub waiting_for_other_seats: bool,
}

/// Full serializable draft session state supporting mid-draft save/restore.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DraftSessionState {
    pub config: DraftConfig,
    pub phase: DraftPhase,
    pub active_packs: Vec<Vec<String>>,
    pub pending_minor_packs: Vec<Vec<String>>,
    pub pending_round_picks: Vec<Option<String>>,
    pub picked_occupations: Vec<Vec<String>>,
    pub picked_minors: Vec<Vec<String>>,
    pub discarded_cards: Vec<String>,
    pub pick_log: Vec<(DraftPhase, usize, String)>,
}

impl DraftSessionState {
    /// Initializes a draft session from pre-dealt per-seat Occupation and Minor packs.
    pub fn new(
        config: DraftConfig,
        occ_packs: Vec<Vec<String>>,
        minor_packs: Vec<Vec<String>>,
    ) -> Result<Self, String> {
        let n = config.player_count;
        if !(2..=4).contains(&n) {
            return Err(format!("player_count must be 2..=4, got {}", n));
        }
        let dealt = config.mode.dealt_per_player();
        if occ_packs.len() != n || minor_packs.len() != n {
            return Err("pack count must match player_count".to_string());
        }
        let mut seen = BTreeSet::new();
        for pack in occ_packs.iter().chain(minor_packs.iter()) {
            if pack.len() != dealt {
                return Err(format!("expected pack size {}, got {}", dealt, pack.len()));
            }
            for card in pack {
                if !seen.insert(card.clone()) {
                    return Err(format!("duplicate card in dealt packs: {}", card));
                }
            }
        }

        if config.mode == DraftMode::NoCards {
            return Ok(Self {
                config,
                phase: DraftPhase::Completed,
                active_packs: vec![Vec::new(); n],
                pending_minor_packs: vec![Vec::new(); n],
                pending_round_picks: vec![None; n],
                picked_occupations: vec![Vec::new(); n],
                picked_minors: vec![Vec::new(); n],
                discarded_cards: Vec::new(),
                pick_log: Vec::new(),
            });
        }

        if config.mode == DraftMode::Deal7_7 {
            return Ok(Self {
                config,
                phase: DraftPhase::Completed,
                active_packs: vec![Vec::new(); n],
                pending_minor_packs: vec![Vec::new(); n],
                pending_round_picks: vec![None; n],
                picked_occupations: occ_packs,
                picked_minors: minor_packs,
                discarded_cards: Vec::new(),
                pick_log: Vec::new(),
            });
        }

        Ok(Self {
            config,
            phase: DraftPhase::Occupations,
            active_packs: occ_packs,
            pending_minor_packs: minor_packs,
            pending_round_picks: vec![None; n],
            picked_occupations: vec![Vec::new(); n],
            picked_minors: vec![Vec::new(); n],
            discarded_cards: Vec::new(),
            pick_log: Vec::new(),
        })
    }

    /// Submits a seat's simultaneous pick for the current draft step.
    /// Once all seats have submitted, resolves the round, rotates (or discards unpicked
    /// leftovers on 10-7), and advances the phase if 7 cards have been kept.
    pub fn submit_pick(&mut self, seat: usize, card_id: &str) -> Result<(), String> {
        if self.phase == DraftPhase::Completed {
            return Err("draft is already completed".to_string());
        }
        if seat >= self.config.player_count {
            return Err(format!("seat {} out of range", seat));
        }
        if self.pending_round_picks[seat].is_some() {
            return Err(format!(
                "seat {} already submitted pick for this step",
                seat
            ));
        }
        if !self.active_packs[seat].iter().any(|c| c == card_id) {
            return Err(format!(
                "card {} is not in seat {}'s current pack",
                card_id, seat
            ));
        }
        self.pending_round_picks[seat] = Some(card_id.to_string());

        if self.pending_round_picks.iter().all(Option::is_some) {
            self.resolve_pick_round();
        }
        Ok(())
    }

    fn resolve_pick_round(&mut self) {
        let n = self.config.player_count;
        let phase = self.phase;
        for seat in 0..n {
            if let Some(card) = self.pending_round_picks[seat].take() {
                if let Some(pos) = self.active_packs[seat].iter().position(|c| c == &card) {
                    self.active_packs[seat].remove(pos);
                }
                match phase {
                    DraftPhase::Occupations => self.picked_occupations[seat].push(card.clone()),
                    DraftPhase::MinorImprovements => self.picked_minors[seat].push(card.clone()),
                    DraftPhase::Completed => {}
                }
                self.pick_log.push((phase, seat, card));
            }
        }

        let target_kept = self.config.mode.kept_per_player();
        let kept_now = match phase {
            DraftPhase::Occupations => self.picked_occupations[0].len(),
            DraftPhase::MinorImprovements => self.picked_minors[0].len(),
            DraftPhase::Completed => target_kept,
        };

        if kept_now >= target_kept {
            // Discard any remaining unpicked cards (e.g. 3 cards per player in 10-7)
            for pack in &mut self.active_packs {
                self.discarded_cards.append(pack);
            }
            match phase {
                DraftPhase::Occupations => {
                    self.phase = DraftPhase::MinorImprovements;
                    self.active_packs =
                        std::mem::replace(&mut self.pending_minor_packs, vec![Vec::new(); n]);
                }
                DraftPhase::MinorImprovements | DraftPhase::Completed => {
                    self.phase = DraftPhase::Completed;
                }
            }
        } else if self.config.mode.rotates_packs() {
            let dir = match phase {
                DraftPhase::Occupations => self.config.occ_pass_direction,
                DraftPhase::MinorImprovements | DraftPhase::Completed => {
                    self.config.minor_pass_direction
                }
            };
            match dir {
                DraftPassDirection::Clockwise => self.active_packs.rotate_right(1),
                DraftPassDirection::CounterClockwise => self.active_packs.rotate_left(1),
            }
        }
    }

    /// Returns a strictly zero-leakage observation for `seat`.
    pub fn observation_for_seat(&self, seat: usize) -> Result<SeatDraftObservation, String> {
        if seat >= self.config.player_count {
            return Err(format!("seat {} out of range", seat));
        }
        let target = self.config.mode.kept_per_player();
        let completed = match self.phase {
            DraftPhase::Occupations => self.picked_occupations[seat].len(),
            DraftPhase::MinorImprovements => self.picked_minors[seat].len(),
            DraftPhase::Completed => target,
        };
        Ok(SeatDraftObservation {
            seat,
            phase: self.phase,
            current_pack: self.active_packs[seat].clone(),
            picked_occupations: self.picked_occupations[seat].clone(),
            picked_minors: self.picked_minors[seat].clone(),
            picks_completed_in_phase: completed,
            picks_remaining_in_phase: target.saturating_sub(completed),
            waiting_for_other_seats: self.pending_round_picks[seat].is_some(),
        })
    }

    /// Serializes the draft state into a JSON checkpoint string.
    pub fn to_json_checkpoint(&self) -> Result<String, String> {
        serde_json::to_string(self).map_err(|e| format!("checkpoint serialize error: {}", e))
    }

    /// Restores a draft state from a JSON checkpoint string.
    pub fn from_json_checkpoint(json: &str) -> Result<Self, String> {
        serde_json::from_str(json).map_err(|e| format!("checkpoint deserialize error: {}", e))
    }

    /// Computes a deterministic 64-bit FNV-1a replay hash over config + pick log.
    pub fn replay_log_hash(&self) -> u64 {
        let mut h: u64 = 0xcbf29ce484222325;
        let mix = |hash: &mut u64, bytes: &[u8]| {
            for &b in bytes {
                *hash ^= u64::from(b);
                *hash = hash.wrapping_mul(0x100000001b3);
            }
        };
        mix(&mut h, &self.config.seed.to_le_bytes());
        mix(&mut h, &(self.config.player_count as u64).to_le_bytes());
        for (phase, seat, card) in &self.pick_log {
            let tag = match phase {
                DraftPhase::Occupations => 1u8,
                DraftPhase::MinorImprovements => 2u8,
                DraftPhase::Completed => 3u8,
            };
            mix(&mut h, &[tag, *seat as u8]);
            mix(&mut h, card.as_bytes());
        }
        h
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_packs(prefix: &str, players: usize, size: usize) -> Vec<Vec<String>> {
        (0..players)
            .map(|p| {
                (0..size)
                    .map(|i| format!("{}_P{}_{:02}", prefix, p, i))
                    .collect()
            })
            .collect()
    }

    #[test]
    fn four_player_10_7_pool_validation_requires_40_plus_40() {
        let cfg = DraftConfig {
            player_count: 4,
            mode: DraftMode::Draft10_7Simultaneous,
            occ_pass_direction: DraftPassDirection::Clockwise,
            minor_pass_direction: DraftPassDirection::CounterClockwise,
            seed: 12345,
        };
        assert!(validate_draft_pool_capacity(&cfg, 39, 40).is_err());
        assert!(validate_draft_pool_capacity(&cfg, 40, 39).is_err());
        assert!(validate_draft_pool_capacity(&cfg, 40, 40).is_ok());
    }

    #[test]
    fn simultaneous_10_7_draft_discards_3_and_survives_mid_draft_checkpoint() {
        let cfg = DraftConfig {
            player_count: 4,
            mode: DraftMode::Draft10_7Simultaneous,
            occ_pass_direction: DraftPassDirection::Clockwise,
            minor_pass_direction: DraftPassDirection::CounterClockwise,
            seed: 99,
        };
        let occ = make_packs("OCC", 4, 10);
        let min = make_packs("MIN", 4, 10);
        let mut draft = DraftSessionState::new(cfg, occ, min).expect("valid 4p 10-7");

        // Run 3 occupation pick rounds, then checkpoint & restore
        for _ in 0..3 {
            for seat in 0..4 {
                let obs = draft.observation_for_seat(seat).expect("obs");
                let pick = obs.current_pack[0].clone();
                draft.submit_pick(seat, &pick).expect("pick");
            }
        }
        let checkpoint = draft.to_json_checkpoint().expect("save");
        let mut restored = DraftSessionState::from_json_checkpoint(&checkpoint).expect("load");
        assert_eq!(draft.replay_log_hash(), restored.replay_log_hash());

        // Finish remaining 4 occupation picks + 7 minor picks
        while restored.phase != DraftPhase::Completed {
            for seat in 0..4 {
                let obs = restored.observation_for_seat(seat).expect("obs");
                let pick = obs.current_pack[0].clone();
                restored.submit_pick(seat, &pick).expect("pick");
            }
        }

        assert_eq!(restored.phase, DraftPhase::Completed);
        for seat in 0..4 {
            assert_eq!(restored.picked_occupations[seat].len(), 7);
            assert_eq!(restored.picked_minors[seat].len(), 7);
        }
        // 4 players * 3 unpicked occupations + 4 players * 3 unpicked minors = 24 discarded
        assert_eq!(restored.discarded_cards.len(), 24);
    }
}

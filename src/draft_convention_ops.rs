//! Draft convention policy, clockwise passing rotation, seeded pre-draft
//! start-player draw, and simultaneous-pick commit barrier (Issue #155).
//!
//! Captures the project-adopted rules (clockwise passing for both occupations
//! and minor improvements, deterministic pre-draft random start-player draw)
//! with explicit defaults for occupation-first 7-7 and simultaneous 10-7 drafts.
//! Custom phase orders and Lookout Appendix variants remain selectable.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Direction in which remaining draft packs are passed after each pick round.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DraftPassDirection {
    /// Project default: seat `i` passes to `(i + 1) % player_count` (1->2->3->4->1).
    Clockwise,
    /// Appendix §7 example: seat `i` passes to `(i + n - 1) % player_count`.
    CounterClockwise,
    /// Non-passing selection mode (e.g. 10 dealt, choose 7 without passing).
    NoPass,
}

/// Phase ordering between occupation and minor-improvement drafting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DraftPhaseOrder {
    /// Draft all occupations first, then all minor improvements.
    OccupationsThenMinors,
    /// Draft all minor improvements first, then all occupations.
    MinorsThenOccupations,
    /// Agricola-app style: pick 1 occupation and 1 minor simultaneously per round.
    SimultaneousOccAndMinor,
}

/// Complete, explicit draft convention configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DraftConventionConfig {
    pub player_count: u8,
    pub deal_count: u8,
    pub keep_count: u8,
    pub occ_pass_direction: DraftPassDirection,
    pub minor_pass_direction: DraftPassDirection,
    pub phase_order: DraftPhaseOrder,
    pub start_player_seed: u64,
}

impl DraftConventionConfig {
    /// Project default 7-7 convention: draft occupations first, then minors,
    /// passing each packet clockwise for every supported player count.
    pub fn project_default_7_7(player_count: u8, start_player_seed: u64) -> Self {
        Self {
            player_count,
            deal_count: 7,
            keep_count: 7,
            occ_pass_direction: DraftPassDirection::Clockwise,
            minor_pass_direction: DraftPassDirection::Clockwise,
            phase_order: DraftPhaseOrder::OccupationsThenMinors,
            start_player_seed,
        }
    }

    /// Project default 10-7 convention: both decks are drafted simultaneously,
    /// with clockwise passing for every supported player count.
    pub fn project_default_10_7_simultaneous(player_count: u8, start_player_seed: u64) -> Self {
        Self::project_default_10_7(
            player_count,
            DraftPhaseOrder::SimultaneousOccAndMinor,
            start_player_seed,
        )
    }

    /// Configurable 10-7 clockwise draft convention (both decks clockwise).
    pub fn project_default_10_7(
        player_count: u8,
        phase_order: DraftPhaseOrder,
        start_player_seed: u64,
    ) -> Self {
        Self {
            player_count,
            deal_count: 10,
            keep_count: 7,
            occ_pass_direction: DraftPassDirection::Clockwise,
            minor_pass_direction: DraftPassDirection::Clockwise,
            phase_order,
            start_player_seed,
        }
    }

    /// Non-passing 10-choose-7 selection mode (`NoPass` on both decks).
    pub fn non_passing_10_7(
        player_count: u8,
        phase_order: DraftPhaseOrder,
        start_player_seed: u64,
    ) -> Self {
        Self {
            player_count,
            deal_count: 10,
            keep_count: 7,
            occ_pass_direction: DraftPassDirection::NoPass,
            minor_pass_direction: DraftPassDirection::NoPass,
            phase_order,
            start_player_seed,
        }
    }

    /// Validates player count, deal/keep counts, and pass-direction consistency.
    pub fn validate(&self) -> Result<(), DraftConventionError> {
        if !(2..=4).contains(&self.player_count) {
            return Err(DraftConventionError::InvalidPlayerCount(self.player_count));
        }
        if self.keep_count == 0 || self.deal_count < self.keep_count {
            return Err(DraftConventionError::InvalidDealKeepCounts {
                deal: self.deal_count,
                keep: self.keep_count,
            });
        }
        let occ_is_nopass = self.occ_pass_direction == DraftPassDirection::NoPass;
        let minor_is_nopass = self.minor_pass_direction == DraftPassDirection::NoPass;
        if occ_is_nopass != minor_is_nopass {
            return Err(DraftConventionError::InconsistentNoPassMode);
        }
        Ok(())
    }

    /// Number of cards discarded per pack at the end of a deck's draft (e.g. 3 in 10-7).
    pub fn discard_per_pack(&self) -> u8 {
        self.deal_count.saturating_sub(self.keep_count)
    }
}

/// Errors produced by draft convention validation or simultaneous-pick commits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DraftConventionError {
    InvalidPlayerCount(u8),
    InvalidDealKeepCounts { deal: u8, keep: u8 },
    InconsistentNoPassMode,
    InvalidSeat { seat: u8, player_count: u8 },
    DuplicateSubmission { seat: u8 },
    CardNotInPack { seat: u8, card_id: String },
    IncompleteRound { submitted: usize, expected: usize },
}

/// Deterministic pre-draft start-player draw record for log/replay verification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PreDraftStartPlayerDraw {
    pub seed: u64,
    pub player_count: u8,
    pub initial_start_player: u8,
}

/// Deterministically draws the pre-draft initial start player in `0..player_count`
/// using a fixed SplitMix64 mixing step so save/load/replay reproduces the exact seat.
pub fn draw_initial_start_player(
    seed: u64,
    player_count: u8,
) -> Result<PreDraftStartPlayerDraw, DraftConventionError> {
    if !(2..=4).contains(&player_count) {
        return Err(DraftConventionError::InvalidPlayerCount(player_count));
    }
    let mut z = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^= z >> 31;
    let initial_start_player = (z % u64::from(player_count)) as u8;
    Ok(PreDraftStartPlayerDraw {
        seed,
        player_count,
        initial_start_player,
    })
}

/// Computes the recipient seat when `from_seat` passes a pack under `direction`.
pub fn next_pass_recipient(
    from_seat: u8,
    player_count: u8,
    direction: DraftPassDirection,
) -> Result<u8, DraftConventionError> {
    if !(2..=4).contains(&player_count) {
        return Err(DraftConventionError::InvalidPlayerCount(player_count));
    }
    if from_seat >= player_count {
        return Err(DraftConventionError::InvalidSeat {
            seat: from_seat,
            player_count,
        });
    }
    let next = match direction {
        DraftPassDirection::Clockwise => (from_seat + 1) % player_count,
        DraftPassDirection::CounterClockwise => (from_seat + player_count - 1) % player_count,
        DraftPassDirection::NoPass => from_seat,
    };
    Ok(next)
}

/// Rotates `packs` (indexed by seat `0..player_count`) according to `direction`.
pub fn rotate_packs<T: Clone>(
    packs: &[Vec<T>],
    direction: DraftPassDirection,
) -> Result<Vec<Vec<T>>, DraftConventionError> {
    let n = packs.len() as u8;
    if !(2..=4).contains(&n) {
        return Err(DraftConventionError::InvalidPlayerCount(n));
    }
    let mut next_packs = vec![Vec::new(); packs.len()];
    for (seat, pack) in packs.iter().enumerate() {
        let recipient = next_pass_recipient(seat as u8, n, direction)?;
        next_packs[usize::from(recipient)] = pack.clone();
    }
    Ok(next_packs)
}

/// Sealed simultaneous-pick barrier for one draft round.
///
/// Collects hidden picks from all `player_count` seats before mutating packs
/// or passing them to the next seat, ensuring zero order-leakage between seats.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SimultaneousPickBarrier {
    pub player_count: u8,
    pub direction: DraftPassDirection,
    pub packs: Vec<Vec<String>>,
    sealed_picks: BTreeMap<u8, String>,
}

/// Result of committing a completed simultaneous-pick round.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommittedPickRound {
    pub picked_by_seat: BTreeMap<u8, String>,
    pub next_packs: Vec<Vec<String>>,
}

impl SimultaneousPickBarrier {
    pub fn new(
        packs: Vec<Vec<String>>,
        direction: DraftPassDirection,
    ) -> Result<Self, DraftConventionError> {
        let player_count = packs.len() as u8;
        if !(2..=4).contains(&player_count) {
            return Err(DraftConventionError::InvalidPlayerCount(player_count));
        }
        Ok(Self {
            player_count,
            direction,
            packs,
            sealed_picks: BTreeMap::new(),
        })
    }

    /// Submits a sealed pick for `seat` without revealing it or mutating packs.
    pub fn submit_pick(
        &mut self,
        seat: u8,
        card_id: impl Into<String>,
    ) -> Result<(), DraftConventionError> {
        if seat >= self.player_count {
            return Err(DraftConventionError::InvalidSeat {
                seat,
                player_count: self.player_count,
            });
        }
        if self.sealed_picks.contains_key(&seat) {
            return Err(DraftConventionError::DuplicateSubmission { seat });
        }
        let card_id = card_id.into();
        let pack = &self.packs[usize::from(seat)];
        if !pack.iter().any(|c| c == &card_id) {
            return Err(DraftConventionError::CardNotInPack { seat, card_id });
        }
        self.sealed_picks.insert(seat, card_id);
        Ok(())
    }

    pub fn is_ready(&self) -> bool {
        self.sealed_picks.len() == usize::from(self.player_count)
    }

    /// Reveals all sealed picks simultaneously, removes picked cards from packs,
    /// and passes remaining packs according to `self.direction`.
    pub fn commit_round(&mut self) -> Result<CommittedPickRound, DraftConventionError> {
        if !self.is_ready() {
            return Err(DraftConventionError::IncompleteRound {
                submitted: self.sealed_picks.len(),
                expected: usize::from(self.player_count),
            });
        }
        let mut remaining = self.packs.clone();
        for (&seat, picked_id) in &self.sealed_picks {
            let pack = &mut remaining[usize::from(seat)];
            if let Some(pos) = pack.iter().position(|c| c == picked_id) {
                pack.remove(pos);
            }
        }
        let next_packs = rotate_packs(&remaining, self.direction)?;
        let picked_by_seat = std::mem::take(&mut self.sealed_picks);
        self.packs = next_packs.clone();
        Ok(CommittedPickRound {
            picked_by_seat,
            next_packs,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_default_10_7_validates_and_passes_clockwise_for_both_decks() {
        let cfg = DraftConventionConfig::project_default_10_7(
            4,
            DraftPhaseOrder::OccupationsThenMinors,
            42,
        );
        cfg.validate().expect("valid 4p 10-7 config");
        assert_eq!(cfg.occ_pass_direction, DraftPassDirection::Clockwise);
        assert_eq!(cfg.minor_pass_direction, DraftPassDirection::Clockwise);
        assert_eq!(cfg.discard_per_pack(), 3);

        // 4p clockwise: 0->1->2->3->0
        assert_eq!(
            next_pass_recipient(0, 4, DraftPassDirection::Clockwise),
            Ok(1)
        );
        assert_eq!(
            next_pass_recipient(1, 4, DraftPassDirection::Clockwise),
            Ok(2)
        );
        assert_eq!(
            next_pass_recipient(2, 4, DraftPassDirection::Clockwise),
            Ok(3)
        );
        assert_eq!(
            next_pass_recipient(3, 4, DraftPassDirection::Clockwise),
            Ok(0)
        );

        // 2p and 3p clockwise wrap identically.
        assert_eq!(
            next_pass_recipient(1, 2, DraftPassDirection::Clockwise),
            Ok(0)
        );
        assert_eq!(
            next_pass_recipient(2, 3, DraftPassDirection::Clockwise),
            Ok(0)
        );
    }

    #[test]
    fn project_defaults_fix_phase_order_and_clockwise_rotation_for_2p_3p_and_4p() {
        for player_count in [2, 3, 4] {
            let seven_seven = DraftConventionConfig::project_default_7_7(player_count, 77);
            seven_seven.validate().expect("valid 7-7 default");
            assert_eq!(seven_seven.deal_count, 7);
            assert_eq!(seven_seven.keep_count, 7);
            assert_eq!(
                seven_seven.phase_order,
                DraftPhaseOrder::OccupationsThenMinors
            );

            let ten_seven =
                DraftConventionConfig::project_default_10_7_simultaneous(player_count, 107);
            ten_seven.validate().expect("valid 10-7 default");
            assert_eq!(ten_seven.deal_count, 10);
            assert_eq!(ten_seven.keep_count, 7);
            assert_eq!(
                ten_seven.phase_order,
                DraftPhaseOrder::SimultaneousOccAndMinor
            );
            assert_eq!(
                next_pass_recipient(player_count - 1, player_count, ten_seven.occ_pass_direction),
                Ok(0)
            );
            assert_eq!(
                next_pass_recipient(
                    player_count - 1,
                    player_count,
                    ten_seven.minor_pass_direction
                ),
                Ok(0)
            );
        }
    }

    #[test]
    fn non_passing_mode_keeps_pack_in_place_and_rejects_mixed_nopass() {
        let mut cfg = DraftConventionConfig::non_passing_10_7(
            4,
            DraftPhaseOrder::SimultaneousOccAndMinor,
            99,
        );
        cfg.validate().expect("consistent NoPass valid");
        assert_eq!(next_pass_recipient(2, 4, DraftPassDirection::NoPass), Ok(2));

        cfg.minor_pass_direction = DraftPassDirection::Clockwise;
        assert_eq!(
            cfg.validate(),
            Err(DraftConventionError::InconsistentNoPassMode)
        );
    }

    #[test]
    fn pre_draft_start_player_draw_is_deterministic_and_in_range() {
        let d1 = draw_initial_start_player(12345, 4).expect("draw 1");
        let d2 = draw_initial_start_player(12345, 4).expect("draw 2");
        assert_eq!(d1, d2);
        assert!(d1.initial_start_player < 4);

        // Across 64 seeds for 4 players, every seat should appear at least once.
        let mut seen = [false; 4];
        for seed in 0..64u64 {
            let d = draw_initial_start_player(seed, 4).expect("valid");
            seen[usize::from(d.initial_start_player)] = true;
        }
        assert!(seen.iter().all(|&s| s));
    }

    #[test]
    fn simultaneous_pick_barrier_commits_and_rotates_clockwise() {
        let packs = vec![
            vec!["A001".to_string(), "A002".to_string()],
            vec!["B001".to_string(), "B002".to_string()],
            vec!["C001".to_string(), "C002".to_string()],
        ];
        let mut barrier =
            SimultaneousPickBarrier::new(packs, DraftPassDirection::Clockwise).expect("barrier");

        barrier.submit_pick(0, "A001").expect("seat 0");
        assert_eq!(
            barrier.submit_pick(0, "A002"),
            Err(DraftConventionError::DuplicateSubmission { seat: 0 })
        );
        assert_eq!(
            barrier.submit_pick(1, "A002"),
            Err(DraftConventionError::CardNotInPack {
                seat: 1,
                card_id: "A002".to_string(),
            })
        );
        assert_eq!(
            barrier.commit_round(),
            Err(DraftConventionError::IncompleteRound {
                submitted: 1,
                expected: 3,
            })
        );

        barrier.submit_pick(1, "B001").expect("seat 1");
        barrier.submit_pick(2, "C001").expect("seat 2");
        assert!(barrier.is_ready());

        let committed = barrier.commit_round().expect("commit");
        assert_eq!(
            committed.picked_by_seat.get(&0).map(String::as_str),
            Some("A001")
        );
        assert_eq!(
            committed.picked_by_seat.get(&1).map(String::as_str),
            Some("B001")
        );
        assert_eq!(
            committed.picked_by_seat.get(&2).map(String::as_str),
            Some("C001")
        );
        // Clockwise pass: seat 0's remaining ["A002"] -> seat 1, seat 1's ["B002"] -> seat 2, seat 2's ["C002"] -> seat 0.
        assert_eq!(committed.next_packs[0], vec!["C002".to_string()]);
        assert_eq!(committed.next_packs[1], vec!["A002".to_string()]);
        assert_eq!(committed.next_packs[2], vec!["B002".to_string()]);
    }

    #[test]
    fn serde_roundtrip_preserves_config_and_draw_record() {
        let cfg = DraftConventionConfig::project_default_10_7(
            4,
            DraftPhaseOrder::SimultaneousOccAndMinor,
            777,
        );
        let draw = draw_initial_start_player(cfg.start_player_seed, cfg.player_count).expect("ok");
        let cfg_json = serde_json::to_string(&cfg).expect("ser cfg");
        let draw_json = serde_json::to_string(&draw).expect("ser draw");
        assert_eq!(
            serde_json::from_str::<DraftConventionConfig>(&cfg_json).expect("de cfg"),
            cfg
        );
        assert_eq!(
            serde_json::from_str::<PreDraftStartPlayerDraw>(&draw_json).expect("de draw"),
            draw
        );
    }
}

//! Formal-scale synthetic 4-player 10-7 PUCT vs strong-reference evaluation
//! manifest, seat-rotation schedule, replay-verified aggregation, saturation
//! guard, and stall diagnostics (Issue #627).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Pre-registered experiment manifest for synthetic 4-player 10-7 evaluation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PuctScaleManifest {
    pub experiment_id: String,
    pub player_count: u8,
    pub draft_format: String,
    /// `prior_temperature` scaled by 1000 (e.g. `6000` == `6.0`) for exact determinism.
    pub prior_temperature_milli: u32,
    pub blocks: u32,
    pub games_per_arm: u32,
    pub per_game_wall_budget_ms: u64,
    /// Basis points threshold (0..=10000) above which the saturation guard triggers.
    pub saturation_guard_bps: u16,
    pub arms: Vec<String>,
}

impl PuctScaleManifest {
    /// Canonical Issue #627 formal-scale manifest: 250 blocks × 4 seats = 1,000 games/arm.
    pub fn canonical_issue_627() -> Self {
        Self {
            experiment_id: "issue-627-4p-10-7-puct-t6".to_string(),
            player_count: 4,
            draft_format: "synthetic-10-7".to_string(),
            prior_temperature_milli: 6000,
            blocks: 250,
            games_per_arm: 1000,
            per_game_wall_budget_ms: 5_000,
            saturation_guard_bps: 9_500,
            arms: vec!["puct_std_t6".to_string(), "strong_reference".to_string()],
        }
    }

    /// Validates pre-registered scale invariants.
    pub fn validate(&self) -> Result<(), PuctEvalError> {
        if self.player_count != 4 {
            return Err(PuctEvalError::InvalidManifest(
                "player_count must be 4 for 4p 10-7 formal evaluation".to_string(),
            ));
        }
        if self.blocks == 0 || self.arms.is_empty() {
            return Err(PuctEvalError::InvalidManifest(
                "blocks and arms must be non-empty".to_string(),
            ));
        }
        let expected_games = self
            .blocks
            .checked_mul(u32::from(self.player_count))
            .ok_or_else(|| PuctEvalError::InvalidManifest("games_per_arm overflow".to_string()))?;
        if self.games_per_arm != expected_games {
            return Err(PuctEvalError::InvalidManifest(format!(
                "games_per_arm ({}) must equal blocks * player_count ({})",
                self.games_per_arm, expected_games
            )));
        }
        if self.prior_temperature_milli == 0 || self.per_game_wall_budget_ms == 0 {
            return Err(PuctEvalError::InvalidManifest(
                "prior_temperature_milli and per_game_wall_budget_ms must be > 0".to_string(),
            ));
        }
        if self.saturation_guard_bps > 10_000 {
            return Err(PuctEvalError::InvalidManifest(
                "saturation_guard_bps must be <= 10000".to_string(),
            ));
        }
        Ok(())
    }
}

/// Errors returned by manifest validation or aggregation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PuctEvalError {
    InvalidManifest(String),
    InvalidSeat(usize),
    EmptyRows,
}

/// One seat-rotated match slot within a block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeatRotationSlot {
    pub block_id: u32,
    pub rotation_index: u8,
    pub candidate_seat: u8,
    pub seat_order: [u8; 4],
}

/// Generates a balanced full seat-rotation schedule for `blocks` 4-player blocks.
pub fn generate_seat_rotation_schedule(blocks: u32) -> Vec<SeatRotationSlot> {
    let mut slots = Vec::with_capacity(blocks as usize * 4);
    for block_id in 0..blocks {
        for rot in 0..4u8 {
            let seat_order = [rot, (rot + 1) % 4, (rot + 2) % 4, (rot + 3) % 4];
            slots.push(SeatRotationSlot {
                block_id,
                rotation_index: rot,
                candidate_seat: rot,
                seat_order,
            });
        }
    }
    slots
}

/// Computes `(expected_rank_milli, first_place_share_milli)` for `candidate_seat`
/// from 4 final player scores, splitting ties evenly.
///
/// Examples:
/// - Solo 1st -> `(1000, 1000)`
/// - 2-way tie for 1st -> `(1500, 500)`
/// - Solo 4th -> `(4000, 0)`
pub fn compute_rank_and_first_share(
    scores: &[i32; 4],
    candidate_seat: usize,
) -> Result<(u32, u32), PuctEvalError> {
    if candidate_seat >= 4 {
        return Err(PuctEvalError::InvalidSeat(candidate_seat));
    }
    let my_score = scores[candidate_seat];
    let strictly_higher = scores.iter().filter(|&&s| s > my_score).count() as u32;
    let tied = scores.iter().filter(|&&s| s == my_score).count() as u32;

    // Average of ranks `(strictly_higher + 1) ..= (strictly_higher + tied)` in milli-units.
    let rank_sum_milli = (0..tied)
        .map(|k| (strictly_higher + 1 + k) * 1000)
        .sum::<u32>();
    let expected_rank_milli = rank_sum_milli / tied;
    let first_share_milli = if strictly_higher == 0 { 1000 / tied } else { 0 };
    Ok((expected_rank_milli, first_share_milli))
}

/// A single persisted match row produced by the evaluation harness.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvalMatchRow {
    pub block_id: u32,
    pub rotation_index: u8,
    pub arm_id: String,
    pub candidate_seat: u8,
    pub scores: [i32; 4],
    pub replay_verified: bool,
    pub elapsed_ms: u64,
    pub saturated: bool,
}

impl EvalMatchRow {
    /// Score margin of the candidate against the mean of the 3 reference seats,
    /// scaled by 1000 (milli-points) for integer determinism.
    pub fn score_diff_vs_opponents_milli(&self) -> Result<i64, PuctEvalError> {
        let seat = usize::from(self.candidate_seat);
        if seat >= 4 {
            return Err(PuctEvalError::InvalidSeat(seat));
        }
        let my_score = i64::from(self.scores[seat]);
        let opp_sum: i64 = self
            .scores
            .iter()
            .enumerate()
            .filter(|&(i, _)| i != seat)
            .map(|(_, &s)| i64::from(s))
            .sum();
        Ok(my_score * 1000 - (opp_sum * 1000) / 3)
    }
}

/// Aggregated evaluation summary for one arm.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArmEvalSummary {
    pub arm_id: String,
    pub completed_games: u32,
    pub replay_verified_games: u32,
    pub all_replays_verified: bool,
    pub seat_counts: [u32; 4],
    pub seat_rotation_balanced: bool,
    pub first_place_rate_milli: u32,
    pub expected_rank_milli: u32,
    pub mean_score_diff_milli: i64,
    pub saturation_rate_bps: u16,
    pub saturation_guard_triggered: bool,
    pub mean_elapsed_ms: u64,
}

/// Aggregates match rows per arm, checking replay verification, seat balance,
/// and the saturation guard threshold from `manifest`.
pub fn aggregate_arm_summaries(
    manifest: &PuctScaleManifest,
    rows: &[EvalMatchRow],
) -> Result<BTreeMap<String, ArmEvalSummary>, PuctEvalError> {
    if rows.is_empty() {
        return Err(PuctEvalError::EmptyRows);
    }
    let mut by_arm: BTreeMap<String, Vec<&EvalMatchRow>> = BTreeMap::new();
    for row in rows {
        by_arm.entry(row.arm_id.clone()).or_default().push(row);
    }

    let mut out = BTreeMap::new();
    for (arm_id, arm_rows) in by_arm {
        let completed = arm_rows.len() as u32;
        let mut verified = 0u32;
        let mut seat_counts = [0u32; 4];
        let mut first_share_sum = 0u64;
        let mut rank_sum = 0u64;
        let mut diff_sum = 0i64;
        let mut saturated_count = 0u32;
        let mut elapsed_sum = 0u64;

        for row in &arm_rows {
            let seat = usize::from(row.candidate_seat);
            if seat >= 4 {
                return Err(PuctEvalError::InvalidSeat(seat));
            }
            seat_counts[seat] += 1;
            if row.replay_verified {
                verified += 1;
            }
            if row.saturated {
                saturated_count += 1;
            }
            elapsed_sum = elapsed_sum.saturating_add(row.elapsed_ms);

            let (rank_milli, first_milli) = compute_rank_and_first_share(&row.scores, seat)?;
            rank_sum += u64::from(rank_milli);
            first_share_sum += u64::from(first_milli);
            diff_sum += row.score_diff_vs_opponents_milli()?;
        }

        let seat_rotation_balanced = seat_counts.iter().all(|&c| c == seat_counts[0] && c > 0);
        let saturation_rate_bps =
            ((u64::from(saturated_count) * 10_000) / u64::from(completed)) as u16;
        let summary = ArmEvalSummary {
            arm_id: arm_id.clone(),
            completed_games: completed,
            replay_verified_games: verified,
            all_replays_verified: verified == completed,
            seat_counts,
            seat_rotation_balanced,
            first_place_rate_milli: (first_share_sum / u64::from(completed)) as u32,
            expected_rank_milli: (rank_sum / u64::from(completed)) as u32,
            mean_score_diff_milli: diff_sum / i64::from(completed),
            saturation_rate_bps,
            saturation_guard_triggered: saturation_rate_bps >= manifest.saturation_guard_bps,
            mean_elapsed_ms: elapsed_sum / u64::from(completed),
        };
        out.insert(arm_id, summary);
    }
    Ok(out)
}

/// Classification for diagnosing stalled or zero-row MCTS benchmark runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StallClassification {
    Healthy,
    ZeroCompletedRows,
    ExceedsWallBudget,
}

/// Throughput and stall diagnostic report for a pilot or formal run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StallDiagnostic {
    pub classification: StallClassification,
    pub pilot_wall_ms: u64,
    pub completed_rows: u32,
    pub ms_per_game: Option<u64>,
    pub estimated_full_run_sec: Option<u64>,
}

/// Diagnoses pilot throughput (e.g. a 100s probe returning 0 completed rows)
/// and projects full-scale wall time for `manifest`.
pub fn diagnose_pilot_throughput(
    manifest: &PuctScaleManifest,
    pilot_wall_ms: u64,
    completed_rows: u32,
    max_allowed_run_sec: u64,
) -> StallDiagnostic {
    if completed_rows == 0 {
        return StallDiagnostic {
            classification: StallClassification::ZeroCompletedRows,
            pilot_wall_ms,
            completed_rows,
            ms_per_game: None,
            estimated_full_run_sec: None,
        };
    }
    let ms_per_game = pilot_wall_ms / u64::from(completed_rows);
    let total_games = u64::from(manifest.games_per_arm) * (manifest.arms.len() as u64);
    let est_sec = (ms_per_game.saturating_mul(total_games)) / 1000;
    let classification = if est_sec > max_allowed_run_sec {
        StallClassification::ExceedsWallBudget
    } else {
        StallClassification::Healthy
    };
    StallDiagnostic {
        classification,
        pilot_wall_ms,
        completed_rows,
        ms_per_game: Some(ms_per_game),
        estimated_full_run_sec: Some(est_sec),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_validation_and_250_block_seat_rotation_balance() {
        let manifest = PuctScaleManifest::canonical_issue_627();
        manifest.validate().expect("canonical manifest is valid");

        let schedule = generate_seat_rotation_schedule(manifest.blocks);
        assert_eq!(schedule.len(), 1000);
        let mut seat_freq = [0u32; 4];
        for slot in &schedule {
            seat_freq[usize::from(slot.candidate_seat)] += 1;
        }
        assert_eq!(seat_freq, [250, 250, 250, 250]);
    }

    #[test]
    fn rank_and_first_share_handles_solo_and_tied_finishes() {
        assert_eq!(
            compute_rank_and_first_share(&[42, 35, 31, 28], 0).expect("solo 1st"),
            (1000, 1000)
        );
        assert_eq!(
            compute_rank_and_first_share(&[40, 40, 31, 28], 1).expect("2-way tie 1st"),
            (1500, 500)
        );
        assert_eq!(
            compute_rank_and_first_share(&[45, 38, 38, 20], 3).expect("solo 4th"),
            (4000, 0)
        );
    }

    #[test]
    fn arm_summary_computes_metrics_and_detects_replay_failure() {
        let manifest = PuctScaleManifest::canonical_issue_627();
        let rows = vec![
            EvalMatchRow {
                block_id: 0,
                rotation_index: 0,
                arm_id: "puct_std_t6".to_string(),
                candidate_seat: 0,
                scores: [40, 34, 34, 34],
                replay_verified: true,
                elapsed_ms: 400,
                saturated: false,
            },
            EvalMatchRow {
                block_id: 0,
                rotation_index: 1,
                arm_id: "puct_std_t6".to_string(),
                candidate_seat: 1,
                scores: [30, 36, 30, 30],
                replay_verified: true,
                elapsed_ms: 420,
                saturated: false,
            },
            EvalMatchRow {
                block_id: 0,
                rotation_index: 2,
                arm_id: "puct_std_t6".to_string(),
                candidate_seat: 2,
                scores: [32, 32, 38, 32],
                replay_verified: false,
                elapsed_ms: 410,
                saturated: false,
            },
            EvalMatchRow {
                block_id: 0,
                rotation_index: 3,
                arm_id: "puct_std_t6".to_string(),
                candidate_seat: 3,
                scores: [28, 28, 28, 34],
                replay_verified: true,
                elapsed_ms: 370,
                saturated: false,
            },
        ];

        let summaries = aggregate_arm_summaries(&manifest, &rows).expect("aggregate");
        let s = summaries.get("puct_std_t6").expect("arm present");
        assert_eq!(s.completed_games, 4);
        assert_eq!(s.replay_verified_games, 3);
        assert!(!s.all_replays_verified);
        assert!(s.seat_rotation_balanced);
        assert_eq!(s.first_place_rate_milli, 1000);
        assert_eq!(s.expected_rank_milli, 1000);
        assert_eq!(s.mean_score_diff_milli, 6000);
        assert!(!s.saturation_guard_triggered);
    }

    #[test]
    fn saturation_guard_triggers_above_threshold() {
        let mut manifest = PuctScaleManifest::canonical_issue_627();
        manifest.saturation_guard_bps = 5_000;
        let rows = vec![
            EvalMatchRow {
                block_id: 0,
                rotation_index: 0,
                arm_id: "puct_std_t6".to_string(),
                candidate_seat: 0,
                scores: [50, 20, 20, 20],
                replay_verified: true,
                elapsed_ms: 300,
                saturated: true,
            },
            EvalMatchRow {
                block_id: 0,
                rotation_index: 1,
                arm_id: "puct_std_t6".to_string(),
                candidate_seat: 1,
                scores: [20, 50, 20, 20],
                replay_verified: true,
                elapsed_ms: 300,
                saturated: true,
            },
        ];
        let summaries = aggregate_arm_summaries(&manifest, &rows).expect("aggregate");
        let s = summaries.get("puct_std_t6").expect("arm present");
        assert_eq!(s.saturation_rate_bps, 10_000);
        assert!(s.saturation_guard_triggered);
    }

    #[test]
    fn stall_diagnostics_flags_zero_completed_rows_and_estimates_wall_time() {
        let manifest = PuctScaleManifest::canonical_issue_627();
        let zero = diagnose_pilot_throughput(&manifest, 100_000, 0, 3600);
        assert_eq!(zero.classification, StallClassification::ZeroCompletedRows);
        assert_eq!(zero.ms_per_game, None);

        let slow = diagnose_pilot_throughput(&manifest, 100_000, 10, 3600);
        assert_eq!(slow.classification, StallClassification::ExceedsWallBudget);
        assert_eq!(slow.ms_per_game, Some(10_000));
        assert_eq!(slow.estimated_full_run_sec, Some(20_000));

        let ok = diagnose_pilot_throughput(&manifest, 10_000, 20, 3600);
        assert_eq!(ok.classification, StallClassification::Healthy);
        assert_eq!(ok.ms_per_game, Some(500));
        assert_eq!(ok.estimated_full_run_sec, Some(1000));
    }

    #[test]
    fn serde_roundtrip_preserves_manifest() {
        let manifest = PuctScaleManifest::canonical_issue_627();
        let json = serde_json::to_string(&manifest).expect("serialize");
        let restored: PuctScaleManifest = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(restored, manifest);
    }
}

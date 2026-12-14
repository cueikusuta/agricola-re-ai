//! M8-3 (#110): 2-4 player mass-replay, secrecy-check, and initial AI evaluation harness.
//!
//! Provides deterministic aggregation and statistical evaluation primitives for
//! large-scale seeded self-play runs (e.g., 1,000 games per mode on GitHub
//! Actions standard CPU runners):
//! - Replay hash & save/restore integrity checks,
//! - Hidden-information leakage counting (fail-closed on any leak),
//! - Throughput (`games/sec`, `decisions/sec`) and max move latency tracking
//!   against the 10-second per-move ceiling,
//! - Seat-rotated paired comparison metrics: first-place credit (`1/k` tie split),
//!   expected rank, score differential, paired 95% confidence intervals, and
//!   normal-approximation sample-size recalculation when 1,000 games are insufficient.

use serde::{Deserialize, Serialize};

/// Mode descriptor for M8-3 mass simulation suites.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MassEvalMode {
    TwoPlayerCardless,
    ThreePlayerCardless,
    FourPlayerCardless,
    FourPlayerDrafted,
}

impl MassEvalMode {
    pub fn player_count(self) -> usize {
        match self {
            Self::TwoPlayerCardless => 2,
            Self::ThreePlayerCardless => 3,
            Self::FourPlayerCardless | Self::FourPlayerDrafted => 4,
        }
    }
}

/// Hardware & runner provenance recorded alongside an M8-3 report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunnerMetadata {
    pub runner_label: String,
    pub cpu_cores: usize,
    pub code_sha: String,
    pub move_limit_ms: u64,
}

/// Outcome of a single completed (or failed) seeded game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeededGameRecord {
    pub seed: u64,
    pub mode: MassEvalMode,
    pub rounds_completed: u8,
    pub candidate_seat: usize,
    pub scores: Vec<i32>,
    pub decisions_made: u64,
    pub duration_ms: u64,
    pub max_decision_ms: u64,
    pub replay_hash_match: bool,
    pub save_restore_hash_match: bool,
    pub hidden_info_leaks: u64,
    pub illegal_move_fallbacks: u64,
    pub abnormal_exit: bool,
}

impl SeededGameRecord {
    /// Returns `true` if this game satisfied all M8-3 integrity gates:
    /// full 14-round completion, zero abnormal exits, matching replay & save/restore
    /// hashes, zero hidden-info leaks, and valid score vector.
    pub fn passed_integrity_gates(&self) -> bool {
        !self.abnormal_exit
            && self.rounds_completed == 14
            && self.replay_hash_match
            && self.save_restore_hash_match
            && self.hidden_info_leaks == 0
            && self.scores.len() == self.mode.player_count()
            && self.candidate_seat < self.scores.len()
    }
}

/// Computes `(first_place_credit, expected_rank, score_diff_vs_opponents_mean)`
/// for `target_seat` from a game's final `scores`.
///
/// Ties for 1st place split credit as `1.0 / k`. Expected rank uses average
/// tie rank (1.0 = best, `n` = worst).
pub fn seat_standing_metrics(scores: &[i32], target_seat: usize) -> Option<(f64, f64, f64)> {
    let n = scores.len();
    if n < 2 || target_seat >= n {
        return None;
    }
    let my_score = scores[target_seat];
    let max_score = *scores.iter().max()?;
    let tied_first = scores.iter().filter(|&&s| s == max_score).count();
    let first_credit = if my_score == max_score {
        1.0 / tied_first as f64
    } else {
        0.0
    };

    let strictly_higher = scores.iter().filter(|&&s| s > my_score).count();
    let tied_with_me = scores.iter().filter(|&&s| s == my_score).count();
    // 1-indexed average rank among tied players.
    let expected_rank = (strictly_higher as f64) + 1.0 + ((tied_with_me - 1) as f64) / 2.0;

    let opp_sum: i64 = scores
        .iter()
        .enumerate()
        .filter(|&(idx, _)| idx != target_seat)
        .map(|(_, &s)| i64::from(s))
        .sum();
    let opp_mean = opp_sum as f64 / (n - 1) as f64;
    let score_diff = f64::from(my_score) - opp_mean;

    Some((first_credit, expected_rank, score_diff))
}

/// Mean and two-sided 95% normal-approximation confidence interval (`z = 1.96`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MeanConfidenceInterval {
    pub sample_count: usize,
    pub mean: f64,
    pub std_error: f64,
    pub ci95_low: f64,
    pub ci95_high: f64,
}

impl MeanConfidenceInterval {
    pub fn from_samples(samples: &[f64]) -> Self {
        let n = samples.len();
        if n == 0 {
            return Self {
                sample_count: 0,
                mean: 0.0,
                std_error: 0.0,
                ci95_low: 0.0,
                ci95_high: 0.0,
            };
        }
        let mean = samples.iter().sum::<f64>() / n as f64;
        if n == 1 {
            return Self {
                sample_count: 1,
                mean,
                std_error: 0.0,
                ci95_low: mean,
                ci95_high: mean,
            };
        }
        let variance = samples
            .iter()
            .map(|&x| {
                let d = x - mean;
                d * d
            })
            .sum::<f64>()
            / (n - 1) as f64;
        let std_error = (variance / n as f64).sqrt();
        let half_width = 1.96 * std_error;
        Self {
            sample_count: n,
            mean,
            std_error,
            ci95_low: mean - half_width,
            ci95_high: mean + half_width,
        }
    }
}

/// Estimates the total number of paired games required to achieve a target
/// 95% CI half-width `target_half_width` given an observed sample standard
/// deviation `observed_std_dev`.
pub fn required_games_for_ci_half_width(observed_std_dev: f64, target_half_width: f64) -> usize {
    if !observed_std_dev.is_finite()
        || !target_half_width.is_finite()
        || observed_std_dev <= 0.0
        || target_half_width <= 0.0
    {
        return 0;
    }
    let ratio = (1.96 * observed_std_dev) / target_half_width;
    (ratio * ratio).ceil() as usize
}

/// Aggregated M8-3 mass simulation report.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MassEvalReport {
    pub mode: MassEvalMode,
    pub runner: RunnerMetadata,
    pub total_games: usize,
    pub integrity_passed_games: usize,
    pub abnormal_exit_seeds: Vec<u64>,
    pub hash_mismatch_seeds: Vec<u64>,
    pub hidden_info_leak_seeds: Vec<u64>,
    pub move_limit_violation_seeds: Vec<u64>,
    pub total_decisions: u64,
    pub total_duration_ms: u64,
    pub max_decision_ms: u64,
    pub games_per_sec: f64,
    pub decisions_per_sec: f64,
    pub first_place_credit: MeanConfidenceInterval,
    pub expected_rank: MeanConfidenceInterval,
    pub score_diff: MeanConfidenceInterval,
    pub gate_passed: bool,
}

/// Builds a complete M8-3 report from a slice of seeded game records.
///
/// Fails the top-level `gate_passed` flag if ANY game experienced an abnormal
/// exit, incomplete round count, replay/save hash mismatch, hidden-info leak,
/// or exceeded `runner.move_limit_ms`.
pub fn aggregate_mass_eval(
    mode: MassEvalMode,
    runner: RunnerMetadata,
    records: &[SeededGameRecord],
) -> MassEvalReport {
    let mut integrity_passed_games = 0usize;
    let mut abnormal_exit_seeds = Vec::new();
    let mut hash_mismatch_seeds = Vec::new();
    let mut hidden_info_leak_seeds = Vec::new();
    let mut move_limit_violation_seeds = Vec::new();
    let mut total_decisions = 0u64;
    let mut total_duration_ms = 0u64;
    let mut max_decision_ms = 0u64;

    let mut credits = Vec::with_capacity(records.len());
    let mut ranks = Vec::with_capacity(records.len());
    let mut diffs = Vec::with_capacity(records.len());

    for rec in records {
        total_decisions = total_decisions.saturating_add(rec.decisions_made);
        total_duration_ms = total_duration_ms.saturating_add(rec.duration_ms);
        if rec.max_decision_ms > max_decision_ms {
            max_decision_ms = rec.max_decision_ms;
        }

        if rec.abnormal_exit || rec.rounds_completed != 14 {
            abnormal_exit_seeds.push(rec.seed);
        }
        if !rec.replay_hash_match || !rec.save_restore_hash_match {
            hash_mismatch_seeds.push(rec.seed);
        }
        if rec.hidden_info_leaks > 0 {
            hidden_info_leak_seeds.push(rec.seed);
        }
        if rec.max_decision_ms > runner.move_limit_ms {
            move_limit_violation_seeds.push(rec.seed);
        }
        if rec.passed_integrity_gates() {
            integrity_passed_games += 1;
        }
        if let Some((c, r, d)) = seat_standing_metrics(&rec.scores, rec.candidate_seat) {
            credits.push(c);
            ranks.push(r);
            diffs.push(d);
        }
    }

    let duration_sec = total_duration_ms as f64 / 1000.0;
    let (games_per_sec, decisions_per_sec) = if duration_sec > 0.0 {
        (
            records.len() as f64 / duration_sec,
            total_decisions as f64 / duration_sec,
        )
    } else {
        (0.0, 0.0)
    };

    let gate_passed = !records.is_empty()
        && integrity_passed_games == records.len()
        && abnormal_exit_seeds.is_empty()
        && hash_mismatch_seeds.is_empty()
        && hidden_info_leak_seeds.is_empty()
        && move_limit_violation_seeds.is_empty();

    MassEvalReport {
        mode,
        runner,
        total_games: records.len(),
        integrity_passed_games,
        abnormal_exit_seeds,
        hash_mismatch_seeds,
        hidden_info_leak_seeds,
        move_limit_violation_seeds,
        total_decisions,
        total_duration_ms,
        max_decision_ms,
        games_per_sec,
        decisions_per_sec,
        first_place_credit: MeanConfidenceInterval::from_samples(&credits),
        expected_rank: MeanConfidenceInterval::from_samples(&ranks),
        score_diff: MeanConfidenceInterval::from_samples(&diffs),
        gate_passed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_runner() -> RunnerMetadata {
        RunnerMetadata {
            runner_label: "ubuntu-latest".to_string(),
            cpu_cores: 4,
            code_sha: "1034513e".to_string(),
            move_limit_ms: 10_000,
        }
    }

    #[test]
    fn computes_tie_split_first_place_credit_expected_rank_and_score_diff() {
        // Two-way tie for 1st at 42 points -> credit = 0.5, expected rank = 1.5
        // Opponents: 42, 30, 27 -> mean = 33.0, diff = +9.0
        let (credit, rank, diff) =
            seat_standing_metrics(&[42, 42, 30, 27], 0).expect("valid standing");
        assert!((credit - 0.5).abs() < 1e-9);
        assert!((rank - 1.5).abs() < 1e-9);
        assert!((diff - 9.0).abs() < 1e-9);
    }

    #[test]
    fn aggregates_clean_seat_rotated_batch_and_passes_gate() {
        let records = vec![
            SeededGameRecord {
                seed: 100,
                mode: MassEvalMode::FourPlayerCardless,
                rounds_completed: 14,
                candidate_seat: 0,
                scores: vec![45, 36, 33, 30],
                decisions_made: 120,
                duration_ms: 500,
                max_decision_ms: 42,
                replay_hash_match: true,
                save_restore_hash_match: true,
                hidden_info_leaks: 0,
                illegal_move_fallbacks: 0,
                abnormal_exit: false,
            },
            SeededGameRecord {
                seed: 100,
                mode: MassEvalMode::FourPlayerCardless,
                rounds_completed: 14,
                candidate_seat: 1,
                scores: vec![34, 42, 32, 30],
                decisions_made: 120,
                duration_ms: 500,
                max_decision_ms: 55,
                replay_hash_match: true,
                save_restore_hash_match: true,
                hidden_info_leaks: 0,
                illegal_move_fallbacks: 0,
                abnormal_exit: false,
            },
        ];

        let report = aggregate_mass_eval(MassEvalMode::FourPlayerCardless, test_runner(), &records);
        assert!(report.gate_passed);
        assert_eq!(report.total_games, 2);
        assert_eq!(report.integrity_passed_games, 2);
        assert!((report.games_per_sec - 2.0).abs() < 1e-9);
        assert!((report.decisions_per_sec - 240.0).abs() < 1e-9);
        assert!((report.first_place_credit.mean - 1.0).abs() < 1e-9);
        assert!((report.expected_rank.mean - 1.0).abs() < 1e-9);
        assert!(report.score_diff.mean > 9.0);
    }

    #[test]
    fn fails_closed_on_hidden_info_leak_or_move_limit_violation() {
        let records = vec![SeededGameRecord {
            seed: 999,
            mode: MassEvalMode::TwoPlayerCardless,
            rounds_completed: 14,
            candidate_seat: 0,
            scores: vec![40, 35],
            decisions_made: 60,
            duration_ms: 11_000,
            max_decision_ms: 10_250,
            replay_hash_match: true,
            save_restore_hash_match: true,
            hidden_info_leaks: 1,
            illegal_move_fallbacks: 0,
            abnormal_exit: false,
        }];

        let report = aggregate_mass_eval(MassEvalMode::TwoPlayerCardless, test_runner(), &records);
        assert!(!report.gate_passed);
        assert_eq!(report.hidden_info_leak_seeds, vec![999]);
        assert_eq!(report.move_limit_violation_seeds, vec![999]);
    }

    #[test]
    fn recalculates_required_sample_size_for_target_ci_half_width() {
        // std_dev = 0.5, target_half_width = 0.02 -> (1.96 * 0.5 / 0.02)^2 = 49^2 = 2401
        let n = required_games_for_ci_half_width(0.5, 0.02);
        assert_eq!(n, 2401);
    }
}

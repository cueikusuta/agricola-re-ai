//! Strict per-move budget enforcement, adaptive rollout-stop guard, and
//! acceptance regression evaluator for Issue #167 (M13).
//!
//! Addresses the remaining gaps noted in Issue #167:
//! - Prevents budget overshoots (such as the 68.49ms max observed on a 50ms
//!   4-player budget) by stopping search BEFORE starting another step whose
//!   estimated duration plus detail reserve would exceed the hard ceiling.
//! - Unifies accounting across `SpaceSearch`, `DetailGeneration`,
//!   `DraftSelection`, `WebCpuTurn`, and `FallbackLegalMove`.
//! - Provides a fail-closed `evaluate_budget_acceptance` gate for CI/regression
//!   verification.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Phase charged to a single turn's unified time budget.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BudgetPhase {
    SpaceSearch,
    DetailGeneration,
    DraftSelection,
    WebCpuTurn,
    FallbackLegalMove,
}

/// Configuration for `StrictTurnBudgetGuard`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StrictBudgetConfig {
    /// Total hard ceiling for the entire turn in microseconds (default: 10s = 10_000_000us).
    pub hard_limit_us: u64,
    /// Minimum reserve held back for detail generation / finalization in microseconds.
    pub detail_reserve_us: u64,
    /// Additional safety margin for OS/timer jitter in microseconds.
    pub safety_margin_us: u64,
}

impl StrictBudgetConfig {
    /// Standard 10-second per-move ceiling with 100ms detail reserve and 10ms jitter margin.
    pub const fn ten_seconds_default() -> Self {
        Self {
            hard_limit_us: 10_000_000,
            detail_reserve_us: 100_000,
            safety_margin_us: 10_000,
        }
    }

    /// Creates a custom budget config from millisecond values.
    pub fn from_millis(
        hard_limit_ms: u64,
        detail_reserve_ms: u64,
        safety_margin_ms: u64,
    ) -> Result<Self, String> {
        if hard_limit_ms == 0 {
            return Err("hard_limit_ms must be > 0".to_string());
        }
        let reserve_plus_margin = detail_reserve_ms.saturating_add(safety_margin_ms);
        if reserve_plus_margin >= hard_limit_ms {
            return Err(format!(
                "detail_reserve_ms + safety_margin_ms ({reserve_plus_margin}) must be < hard_limit_ms ({hard_limit_ms})"
            ));
        }
        Ok(Self {
            hard_limit_us: hard_limit_ms.saturating_mul(1_000),
            detail_reserve_us: detail_reserve_ms.saturating_mul(1_000),
            safety_margin_us: safety_margin_ms.saturating_mul(1_000),
        })
    }

    /// Maximum microseconds allocatable to the search loop before detail reserve.
    pub fn search_ceiling_us(&self) -> u64 {
        self.hard_limit_us
            .saturating_sub(self.detail_reserve_us)
            .saturating_sub(self.safety_margin_us)
    }
}

/// Completed per-turn budget audit record.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnBudgetRecord {
    pub hard_limit_us: u64,
    pub total_elapsed_us: u64,
    pub overshoot_us: u64,
    pub search_steps: u64,
    pub used_fallback: bool,
    pub phase_elapsed_us: BTreeMap<BudgetPhase, u64>,
}

/// Stateful per-turn guard tracking elapsed microseconds and adaptive step cost.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StrictTurnBudgetGuard {
    pub config: StrictBudgetConfig,
    pub total_elapsed_us: u64,
    pub max_observed_step_us: u64,
    pub search_steps: u64,
    pub used_fallback: bool,
    pub phase_elapsed_us: BTreeMap<BudgetPhase, u64>,
}

impl StrictTurnBudgetGuard {
    pub fn new(config: StrictBudgetConfig) -> Self {
        Self {
            config,
            total_elapsed_us: 0,
            max_observed_step_us: 0,
            search_steps: 0,
            used_fallback: false,
            phase_elapsed_us: BTreeMap::new(),
        }
    }

    /// Returns `true` if starting one more search/rollout step is predicted to
    /// remain strictly within `search_ceiling_us()`, using the larger of
    /// `estimated_next_step_us` and `max_observed_step_us`.
    pub fn can_start_next_search_step(&self, estimated_next_step_us: u64) -> bool {
        let step_estimate = estimated_next_step_us.max(self.max_observed_step_us);
        let projected = self.total_elapsed_us.saturating_add(step_estimate);
        projected <= self.config.search_ceiling_us()
    }

    /// Returns `true` if detail generation can run within the remaining hard ceiling
    /// (excluding jitter margin).
    pub fn can_run_detail_generation(&self, estimated_detail_us: u64) -> bool {
        let projected = self.total_elapsed_us.saturating_add(estimated_detail_us);
        projected
            <= self
                .config
                .hard_limit_us
                .saturating_sub(self.config.safety_margin_us)
    }

    /// Charges `elapsed_us` to `phase`, updating search step statistics when applicable.
    pub fn record_phase_step(&mut self, phase: BudgetPhase, elapsed_us: u64) {
        self.total_elapsed_us = self.total_elapsed_us.saturating_add(elapsed_us);
        *self.phase_elapsed_us.entry(phase).or_insert(0) += elapsed_us;
        if phase == BudgetPhase::SpaceSearch {
            self.search_steps = self.search_steps.saturating_add(1);
            if elapsed_us > self.max_observed_step_us {
                self.max_observed_step_us = elapsed_us;
            }
        }
        if phase == BudgetPhase::FallbackLegalMove {
            self.used_fallback = true;
        }
    }

    pub fn remaining_hard_us(&self) -> u64 {
        self.config
            .hard_limit_us
            .saturating_sub(self.total_elapsed_us)
    }

    pub fn finish(&self) -> TurnBudgetRecord {
        TurnBudgetRecord {
            hard_limit_us: self.config.hard_limit_us,
            total_elapsed_us: self.total_elapsed_us,
            overshoot_us: self
                .total_elapsed_us
                .saturating_sub(self.config.hard_limit_us),
            search_steps: self.search_steps,
            used_fallback: self.used_fallback,
            phase_elapsed_us: self.phase_elapsed_us.clone(),
        }
    }
}

/// Fail-closed acceptance summary across a batch of `TurnBudgetRecord`s.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BudgetAcceptanceSummary {
    pub sample_count: usize,
    pub hard_limit_us: u64,
    pub max_allowed_overshoot_us: u64,
    pub p50_us: u64,
    pub p95_us: u64,
    pub p99_us: u64,
    pub max_us: u64,
    pub overshoot_count: usize,
    pub fallback_count: usize,
    pub passed: bool,
    pub failure_reasons: Vec<String>,
}

/// Evaluates whether all `records` respect `hard_limit_us + max_allowed_overshoot_us`.
pub fn evaluate_budget_acceptance(
    records: &[TurnBudgetRecord],
    hard_limit_us: u64,
    max_allowed_overshoot_us: u64,
) -> Result<BudgetAcceptanceSummary, String> {
    if records.is_empty() {
        return Err("records cannot be empty".to_string());
    }
    let mut totals: Vec<u64> = records.iter().map(|r| r.total_elapsed_us).collect();
    totals.sort_unstable();
    let pick = |pct: usize| -> u64 {
        // Nearest-rank percentile with ceil rank, matching
        // `crate::decision_budget::percentile_ms` so p95/p99 report the tail
        // instead of collapsing to the low end on small samples.
        let rank = ((totals.len() - 1) * pct).div_ceil(100);
        totals[rank.min(totals.len() - 1)]
    };

    let max_us = *totals.last().unwrap_or(&0);
    let overshoot_count = records
        .iter()
        .filter(|r| r.total_elapsed_us > hard_limit_us)
        .count();
    let fallback_count = records.iter().filter(|r| r.used_fallback).count();

    let allowed_ceiling = hard_limit_us.saturating_add(max_allowed_overshoot_us);
    let mut failure_reasons = Vec::new();
    // Fail closed on any record whose own accounting disagrees with the gate
    // configuration or with its elapsed time; otherwise an inconsistent record
    // could pass the aggregate max check silently.
    for (idx, record) in records.iter().enumerate() {
        if record.hard_limit_us != hard_limit_us {
            failure_reasons.push(format!(
                "record[{idx}] hard_limit_us ({}us) does not match acceptance hard_limit_us ({hard_limit_us}us)",
                record.hard_limit_us
            ));
        }
        let expected_overshoot = record.total_elapsed_us.saturating_sub(record.hard_limit_us);
        if record.overshoot_us != expected_overshoot {
            failure_reasons.push(format!(
                "record[{idx}] overshoot_us ({}us) is inconsistent with total_elapsed_us ({}) - hard_limit_us ({}) = {expected_overshoot}us",
                record.overshoot_us, record.total_elapsed_us, record.hard_limit_us
            ));
        }
        let record_ceiling = record
            .hard_limit_us
            .saturating_add(max_allowed_overshoot_us);
        if record.total_elapsed_us > record_ceiling {
            failure_reasons.push(format!(
                "record[{idx}] elapsed ({}us) exceeded its allowed ceiling ({record_ceiling}us)",
                record.total_elapsed_us
            ));
        }
    }
    if max_us > allowed_ceiling {
        failure_reasons.push(format!(
            "max turn elapsed ({max_us}us) exceeded allowed ceiling ({allowed_ceiling}us)"
        ));
    }

    Ok(BudgetAcceptanceSummary {
        sample_count: records.len(),
        hard_limit_us,
        max_allowed_overshoot_us,
        p50_us: pick(50),
        p95_us: pick(95),
        p99_us: pick(99),
        max_us,
        overshoot_count,
        fallback_count,
        passed: failure_reasons.is_empty(),
        failure_reasons,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adaptive_guard_stops_before_overshooting_50ms_budget() {
        // 50ms hard ceiling, 8ms detail reserve, 2ms jitter margin -> 40ms search ceiling
        let cfg = StrictBudgetConfig::from_millis(50, 8, 2).expect("valid 50ms config");
        let mut guard = StrictTurnBudgetGuard::new(cfg);

        // Each rollout takes 8ms (8_000us)
        while guard.can_start_next_search_step(8_000) {
            guard.record_phase_step(BudgetPhase::SpaceSearch, 8_000);
        }
        assert_eq!(guard.search_steps, 5);
        assert_eq!(guard.total_elapsed_us, 40_000);

        // Detail generation takes 7ms (7_000us) -> total 47ms <= 50ms
        assert!(guard.can_run_detail_generation(7_000));
        guard.record_phase_step(BudgetPhase::DetailGeneration, 7_000);

        let rec = guard.finish();
        assert_eq!(rec.overshoot_us, 0);
        assert!(!rec.used_fallback);
        assert!(rec.total_elapsed_us <= 50_000);
    }

    #[test]
    fn unified_budget_covers_draft_and_web_cpu_and_fallback() {
        let cfg = StrictBudgetConfig::ten_seconds_default();
        let mut guard = StrictTurnBudgetGuard::new(cfg);

        guard.record_phase_step(BudgetPhase::DraftSelection, 1_500_000);
        guard.record_phase_step(BudgetPhase::WebCpuTurn, 8_450_000);
        // Only 50ms remaining (< 100ms detail + 10ms margin) -> trigger fallback
        assert!(!guard.can_run_detail_generation(60_000));
        guard.record_phase_step(BudgetPhase::FallbackLegalMove, 5_000);

        let rec = guard.finish();
        assert!(rec.used_fallback);
        assert_eq!(rec.overshoot_us, 0);
        assert_eq!(
            rec.phase_elapsed_us.get(&BudgetPhase::DraftSelection),
            Some(&1_500_000)
        );
    }

    #[test]
    fn acceptance_gate_catches_68_49ms_regression_on_50ms_budget() {
        let compliant = TurnBudgetRecord {
            hard_limit_us: 50_000,
            total_elapsed_us: 48_200,
            overshoot_us: 0,
            search_steps: 5,
            used_fallback: false,
            phase_elapsed_us: BTreeMap::new(),
        };
        let ok = evaluate_budget_acceptance(std::slice::from_ref(&compliant), 50_000, 2_000)
            .expect("eval");
        assert!(ok.passed);

        let regressed = TurnBudgetRecord {
            hard_limit_us: 50_000,
            total_elapsed_us: 68_490,
            overshoot_us: 18_490,
            search_steps: 7,
            used_fallback: false,
            phase_elapsed_us: BTreeMap::new(),
        };
        let fail =
            evaluate_budget_acceptance(&[compliant, regressed], 50_000, 2_000).expect("eval");
        assert!(!fail.passed);
        assert_eq!(fail.overshoot_count, 1);
        assert_eq!(fail.max_us, 68_490);

        let json = serde_json::to_string(&fail).expect("serialize");
        let parsed: BudgetAcceptanceSummary = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(parsed, fail);
    }

    fn record(total_elapsed_us: u64, hard_limit_us: u64) -> TurnBudgetRecord {
        TurnBudgetRecord {
            hard_limit_us,
            total_elapsed_us,
            overshoot_us: total_elapsed_us.saturating_sub(hard_limit_us),
            search_steps: 1,
            used_fallback: false,
            phase_elapsed_us: BTreeMap::new(),
        }
    }

    #[test]
    fn percentiles_use_nearest_rank_ceil_and_report_the_tail() {
        // 20 sorted samples 1_000..=20_000us.
        let records: Vec<TurnBudgetRecord> =
            (1..=20).map(|ms| record(ms * 1_000, 50_000)).collect();
        let summary = evaluate_budget_acceptance(&records, 50_000, 0).expect("eval");
        assert!(summary.passed, "{:?}", summary.failure_reasons);
        // rank = ceil((20 - 1) * q): p50 -> index 10, p95 -> index 19, p99 -> index 19.
        assert_eq!(summary.p50_us, 11_000);
        assert_eq!(summary.p95_us, 20_000);
        assert_eq!(summary.p99_us, 20_000);
        assert_eq!(summary.max_us, 20_000);

        // 101 samples 1_000..=101_000us: p95 is rank ceil(100 * 0.95) = 95 -> 96_000us.
        let wide: Vec<TurnBudgetRecord> = (1..=101).map(|ms| record(ms * 1_000, 200_000)).collect();
        let summary = evaluate_budget_acceptance(&wide, 200_000, 0).expect("eval");
        assert_eq!(summary.p50_us, 51_000);
        assert_eq!(summary.p95_us, 96_000);
        assert_eq!(summary.p99_us, 100_000);
    }

    #[test]
    fn acceptance_rejects_inconsistent_per_record_accounting() {
        // hard_limit_us disagrees with the gate configuration.
        let mismatched_limit = record(10_000, 40_000);
        let summary = evaluate_budget_acceptance(&[mismatched_limit], 50_000, 2_000).expect("eval");
        assert!(!summary.passed);
        assert!(summary
            .failure_reasons
            .iter()
            .any(|r| r.contains("does not match acceptance hard_limit_us")));

        // overshoot_us claims zero even though elapsed exceeded the record limit.
        let wrong_overshoot = TurnBudgetRecord {
            hard_limit_us: 50_000,
            total_elapsed_us: 60_000,
            overshoot_us: 0,
            search_steps: 1,
            used_fallback: false,
            phase_elapsed_us: BTreeMap::new(),
        };
        let summary = evaluate_budget_acceptance(&[wrong_overshoot], 50_000, 20_000).expect("eval");
        assert!(!summary.passed);
        assert!(summary
            .failure_reasons
            .iter()
            .any(|r| r.contains("overshoot_us") && r.contains("inconsistent")));

        // A consistent record within its allowed ceiling still passes.
        let compliant = record(48_000, 50_000);
        let summary = evaluate_budget_acceptance(&[compliant], 50_000, 2_000).expect("eval");
        assert!(summary.passed, "{:?}", summary.failure_reasons);
    }
}

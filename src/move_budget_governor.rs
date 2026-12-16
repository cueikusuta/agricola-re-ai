//! M13 (#167): Per-move wall-clock budget governor (search + detail generation)
//! and PUCT ablation arm contract.
//!
//! Splits a single move's total time budget (default 10,000 ms) between action
//! search and detail generation, enforces a guaranteed-legal fallback path
//! (analogous to `SimpleDetails`) whenever remaining detail budget is
//! insufficient, and records overrun and fallback telemetry without altering
//! game state, legality checks, or save/hash formats.

use serde::{Deserialize, Serialize};
use std::time::Instant;

/// Default maximum per-move wall-clock budget in milliseconds (10 seconds).
pub const DEFAULT_MAX_MOVE_BUDGET_MS: u64 = 10_000;
/// Default tolerance margin above `total_budget_ms` accounted for OS scheduling jitter.
pub const DEFAULT_TOLERANCE_MS: u64 = 25;

/// Budget allocation policy for a single move (search + detail generation).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoveBudgetPolicy {
    /// Total wall-clock budget for the entire move in milliseconds.
    pub total_budget_ms: u64,
    /// Minimum fixed reserve for detail generation in milliseconds.
    pub detail_reserve_ms: u64,
    /// Minimum proportional reserve for detail generation in permille (0..=1000).
    pub detail_reserve_permille: u16,
    /// Minimum remaining milliseconds required to attempt full detail generation
    /// instead of immediately falling back to fast legal `SimpleDetails`.
    pub min_full_detail_ms: u64,
    /// Documented scheduling tolerance in milliseconds (`total <= budget + tolerance`).
    pub tolerance_ms: u64,
}

impl Default for MoveBudgetPolicy {
    fn default() -> Self {
        Self {
            total_budget_ms: DEFAULT_MAX_MOVE_BUDGET_MS,
            detail_reserve_ms: 150,
            detail_reserve_permille: 50, // 5%
            min_full_detail_ms: 20,
            tolerance_ms: DEFAULT_TOLERANCE_MS,
        }
    }
}

impl MoveBudgetPolicy {
    /// Creates a policy for a custom total budget `total_budget_ms` while
    /// keeping reserves bounded within `total_budget_ms`.
    pub fn for_total_ms(total_budget_ms: u64) -> Self {
        let mut policy = Self {
            total_budget_ms,
            ..Self::default()
        };
        if total_budget_ms < policy.detail_reserve_ms {
            policy.detail_reserve_ms = total_budget_ms / 5;
        }
        if total_budget_ms < policy.min_full_detail_ms {
            policy.min_full_detail_ms = (total_budget_ms / 10).max(1);
        }
        policy
    }

    /// Effective reserve carved out for detail generation (clamped to `total_budget_ms`).
    pub fn effective_detail_reserve_ms(&self) -> u64 {
        let permille = u64::from(self.detail_reserve_permille.min(1000));
        let proportional = (self.total_budget_ms.saturating_mul(permille)) / 1000;
        self.detail_reserve_ms
            .max(proportional)
            .min(self.total_budget_ms)
    }

    /// Hard search deadline in milliseconds so detail generation retains its reserve.
    pub fn search_budget_ms(&self) -> u64 {
        self.total_budget_ms
            .saturating_sub(self.effective_detail_reserve_ms())
    }

    /// Decides whether full detail generation may run or if the fast legal
    /// fallback must be used immediately given `search_elapsed_ms`.
    pub fn decide_detail_stage(&self, search_elapsed_ms: u64) -> DetailStageDecision {
        if search_elapsed_ms >= self.total_budget_ms {
            return DetailStageDecision::FallbackSimpleDetails {
                remaining_ms: 0,
                reason: DetailFallbackReason::SearchExhaustedBudget,
            };
        }
        let remaining_ms = self.total_budget_ms - search_elapsed_ms;
        if remaining_ms < self.min_full_detail_ms {
            DetailStageDecision::FallbackSimpleDetails {
                remaining_ms,
                reason: DetailFallbackReason::DetailReserveInsufficient,
            }
        } else {
            DetailStageDecision::RunFullDetail { remaining_ms }
        }
    }
}

/// Reason why detail generation fell back to fast legal defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DetailFallbackReason {
    SearchExhaustedBudget,
    DetailReserveInsufficient,
    DetailReturnedNone,
}

/// Action to take entering the detail-generation stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DetailStageDecision {
    RunFullDetail {
        remaining_ms: u64,
    },
    FallbackSimpleDetails {
        remaining_ms: u64,
        reason: DetailFallbackReason,
    },
}

/// Telemetry record emitted for a single governed move.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoveBudgetRecord {
    pub total_budget_ms: u64,
    pub tolerance_ms: u64,
    pub search_elapsed_ms: u64,
    pub detail_elapsed_ms: u64,
    pub total_elapsed_ms: u64,
    pub overrun_ms: u64,
    pub within_tolerance: bool,
    pub detail_fallback_used: bool,
    pub fallback_reason: Option<DetailFallbackReason>,
}

impl MoveBudgetRecord {
    pub fn from_elapsed(
        policy: MoveBudgetPolicy,
        search_elapsed_ms: u64,
        detail_elapsed_ms: u64,
        fallback_reason: Option<DetailFallbackReason>,
    ) -> Self {
        let total_elapsed_ms = search_elapsed_ms.saturating_add(detail_elapsed_ms);
        let overrun_ms = total_elapsed_ms.saturating_sub(policy.total_budget_ms);
        let within_tolerance = overrun_ms <= policy.tolerance_ms;
        Self {
            total_budget_ms: policy.total_budget_ms,
            tolerance_ms: policy.tolerance_ms,
            search_elapsed_ms,
            detail_elapsed_ms,
            total_elapsed_ms,
            overrun_ms,
            within_tolerance,
            detail_fallback_used: fallback_reason.is_some(),
            fallback_reason,
        }
    }
}

/// Executes detail generation under `policy`: if remaining budget after search
/// is sufficient, tries `full_detail(remaining_ms)`; if budget is exhausted or
/// `full_detail` returns `None`, invokes guaranteed-legal `simple_fallback()`.
pub fn run_governed_detail<T, F, G>(
    policy: MoveBudgetPolicy,
    search_elapsed_ms: u64,
    full_detail: F,
    simple_fallback: G,
) -> (T, MoveBudgetRecord)
where
    F: FnOnce(u64) -> Option<T>,
    G: FnOnce() -> T,
{
    let detail_start = Instant::now();
    let (value, fallback_reason) = match policy.decide_detail_stage(search_elapsed_ms) {
        DetailStageDecision::RunFullDetail { remaining_ms } => match full_detail(remaining_ms) {
            Some(detail) => (detail, None),
            None => (
                simple_fallback(),
                Some(DetailFallbackReason::DetailReturnedNone),
            ),
        },
        DetailStageDecision::FallbackSimpleDetails { reason, .. } => {
            (simple_fallback(), Some(reason))
        }
    };
    let detail_elapsed_ms = detail_start.elapsed().as_millis() as u64;
    let record = MoveBudgetRecord::from_elapsed(
        policy,
        search_elapsed_ms,
        detail_elapsed_ms,
        fallback_reason,
    );
    (value, record)
}

/// Aggregated budget and fallback telemetry across a match or benchmark suite.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoveBudgetSummary {
    pub moves_recorded: usize,
    pub max_total_ms: u64,
    pub max_overrun_ms: u64,
    pub overrun_count: usize,
    pub within_tolerance_count: usize,
    pub detail_fallback_count: usize,
}

impl MoveBudgetSummary {
    pub fn record(&mut self, rec: &MoveBudgetRecord) {
        self.moves_recorded += 1;
        if rec.total_elapsed_ms > self.max_total_ms {
            self.max_total_ms = rec.total_elapsed_ms;
        }
        if rec.overrun_ms > self.max_overrun_ms {
            self.max_overrun_ms = rec.overrun_ms;
        }
        if rec.overrun_ms > 0 {
            self.overrun_count += 1;
        }
        if rec.within_tolerance {
            self.within_tolerance_count += 1;
        }
        if rec.detail_fallback_used {
            self.detail_fallback_count += 1;
        }
    }

    pub fn all_within_tolerance(&self) -> bool {
        self.within_tolerance_count == self.moves_recorded
    }
}

/// Parameterized PUCT ablation arm configuration for isolating prior, objective,
/// and leaf-value contributions under identical move budgets (#167 Part B).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PuctAblationArm {
    pub arm_id: String,
    pub c_puct: f64,
    pub prior_weight: f64,
    pub leaf_value_weight: f64,
    pub use_time_budget: bool,
    pub simulation_cap: Option<usize>,
    pub budget_policy: MoveBudgetPolicy,
}

impl PuctAblationArm {
    pub fn validate(&self) -> Result<(), String> {
        if self.arm_id.trim().is_empty() {
            return Err("arm_id must not be empty".to_string());
        }
        if !self.c_puct.is_finite() || self.c_puct < 0.0 {
            return Err("c_puct must be finite and >= 0.0".to_string());
        }
        if !self.prior_weight.is_finite() || self.prior_weight < 0.0 {
            return Err("prior_weight must be finite and >= 0.0".to_string());
        }
        if !self.leaf_value_weight.is_finite() || self.leaf_value_weight < 0.0 {
            return Err("leaf_value_weight must be finite and >= 0.0".to_string());
        }
        if !self.use_time_budget && self.simulation_cap.unwrap_or(0) == 0 {
            return Err("simulation-capped ablation arm requires simulation_cap > 0".to_string());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_ten_second_policy_carves_out_detail_reserve() {
        let policy = MoveBudgetPolicy::default();
        assert_eq!(policy.total_budget_ms, 10_000);
        assert_eq!(policy.effective_detail_reserve_ms(), 500);
        assert_eq!(policy.search_budget_ms(), 9_500);
    }

    #[test]
    fn exhausted_budget_triggers_legal_simple_fallback_without_running_full_detail() {
        let policy = MoveBudgetPolicy::for_total_ms(200);
        let mut full_called = false;
        let (detail, rec) = run_governed_detail(
            policy,
            205,
            |_| {
                full_called = true;
                Some("full_detail")
            },
            || "simple_legal_detail",
        );

        assert!(!full_called);
        assert_eq!(detail, "simple_legal_detail");
        assert!(rec.detail_fallback_used);
        assert_eq!(
            rec.fallback_reason,
            Some(DetailFallbackReason::SearchExhaustedBudget)
        );
        assert!(rec.overrun_ms >= 5);
    }

    #[test]
    fn sufficient_remaining_budget_runs_full_detail_and_records_summary() {
        let policy = MoveBudgetPolicy::for_total_ms(200);
        let (detail, rec1) =
            run_governed_detail(policy, 120, |_| Some("full_detail"), || "simple_fallback");
        assert_eq!(detail, "full_detail");
        assert!(!rec1.detail_fallback_used);
        assert!(rec1.within_tolerance);

        let rec2 = MoveBudgetRecord::from_elapsed(
            policy,
            195,
            2,
            Some(DetailFallbackReason::DetailReserveInsufficient),
        );
        let mut summary = MoveBudgetSummary::default();
        summary.record(&rec1);
        summary.record(&rec2);

        assert_eq!(summary.moves_recorded, 2);
        assert_eq!(summary.detail_fallback_count, 1);
        assert!(summary.all_within_tolerance());
    }

    #[test]
    fn puct_ablation_arm_validates_time_and_simulation_modes() {
        let valid_time = PuctAblationArm {
            arm_id: "puct_time_200ms".to_string(),
            c_puct: 1.5,
            prior_weight: 1.0,
            leaf_value_weight: 1.0,
            use_time_budget: true,
            simulation_cap: None,
            budget_policy: MoveBudgetPolicy::for_total_ms(200),
        };
        assert!(valid_time.validate().is_ok());

        let invalid_sim = PuctAblationArm {
            arm_id: "puct_sim_zero".to_string(),
            c_puct: 1.5,
            prior_weight: 1.0,
            leaf_value_weight: 1.0,
            use_time_budget: false,
            simulation_cap: Some(0),
            budget_policy: MoveBudgetPolicy::default(),
        };
        assert!(invalid_sim.validate().is_err());
    }
}

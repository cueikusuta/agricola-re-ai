//! M13-B (#220): Gumbel root sequential halving search primitives.
//!
//! Implements the root-level Gumbel Top-k sampling, sequential halving visit
//! allocation, completed-Q `sigma` transformation, and improved policy
//! extraction described in Danihelka et al. (2021),
//! *Policy improvement by planning with Gumbel*.
//!
//! This module is intentionally decoupled from existing PUCT parameters,
//! `PublicStateHashMaterialV5`, and hidden opponent state so pilot experiments
//! can run deterministically on legal actions only without altering existing
//! search behavior or replay hashes.

use serde::{Deserialize, Serialize};
use std::cmp::Ordering;

/// Configuration for root-level Gumbel Top-k + sequential halving search.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GumbelHalvingConfig {
    /// Maximum number of root candidates `m` considered in sequential halving.
    pub max_considered_actions: usize,
    /// Total root simulation budget `n` distributed across halving phases.
    pub total_simulations: usize,
    /// Visit scaling constant `c_visit` in `sigma(q) = (c_visit + max_n) * c_scale * q`.
    pub c_visit: f64,
    /// Value scaling constant `c_scale` in `sigma(q)`.
    pub c_scale: f64,
    /// Deterministic PRNG seed for Gumbel(0, 1) noise sampling.
    pub seed: u64,
    /// Marks whether the run is a pilot using existing untrained prior/value
    /// estimates rather than a trained Gumbel AlphaZero network.
    pub pilot_nn_untrained: bool,
}

impl Default for GumbelHalvingConfig {
    fn default() -> Self {
        Self {
            max_considered_actions: 16,
            total_simulations: 64,
            c_visit: 50.0,
            c_scale: 1.0,
            seed: 0,
            pilot_nn_untrained: true,
        }
    }
}

/// Prior logit and legality flag for a single root action.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RootActionPrior {
    pub action_id: usize,
    pub prior_logit: f64,
    pub legal: bool,
}

/// Mutable statistics tracked for a root candidate during sequential halving.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RootCandidateState {
    pub action_id: usize,
    pub prior_logit: f64,
    pub gumbel: f64,
    pub visits: usize,
    pub value_sum: f64,
}

impl RootCandidateState {
    /// Empirical mean value `Q(a)` if visited at least once.
    pub fn mean_q(&self) -> Option<f64> {
        if self.visits == 0 {
            None
        } else {
            Some(self.value_sum / self.visits as f64)
        }
    }

    /// Completed Q-value: empirical `Q(a)` when visited, otherwise fallback `mixed_value`.
    pub fn completed_q(&self, mixed_value: f64) -> f64 {
        self.mean_q().unwrap_or(mixed_value)
    }
}

/// One phase in a sequential halving visit schedule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HalvingPhasePlan {
    pub phase_index: usize,
    pub active_candidates: usize,
    pub visits_per_candidate: usize,
    pub phase_total_visits: usize,
}

/// Result of running root-level Gumbel sequential halving.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GumbelHalvingOutcome {
    pub selected_action_id: usize,
    pub total_used_simulations: usize,
    pub phases_executed: Vec<HalvingPhasePlan>,
    pub candidates: Vec<RootCandidateState>,
    /// Normalized improved root policy over legal considered actions.
    pub improved_policy: Vec<(usize, f64)>,
    pub pilot_nn_untrained: bool,
}

/// Fair-comparison experiment contract between Gumbel-root and baseline PUCT.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FairComparisonManifest {
    pub seed: u64,
    pub seat_count: usize,
    pub candidate_seats: Vec<usize>,
    pub baseline_seats: Vec<usize>,
    pub simulations_per_move: usize,
    pub cardless: bool,
    pub pilot_nn_untrained: bool,
    pub replay_hash_unchanged: bool,
}

impl FairComparisonManifest {
    /// Standard 4-player cardless pilot manifest: 1 Gumbel seat vs 3 PUCT seats.
    pub fn cardless_four_player_pilot(
        seed: u64,
        candidate_seat: usize,
        simulations_per_move: usize,
    ) -> Self {
        let seat_count = 4;
        let clamped_seat = candidate_seat % seat_count;
        let baseline_seats = (0..seat_count).filter(|&s| s != clamped_seat).collect();
        Self {
            seed,
            seat_count,
            candidate_seats: vec![clamped_seat],
            baseline_seats,
            simulations_per_move,
            cardless: true,
            pilot_nn_untrained: true,
            replay_hash_unchanged: true,
        }
    }
}

/// Deterministic SplitMix64 PRNG for reproducible Gumbel(0, 1) noise.
#[derive(Debug, Clone)]
pub struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Samples a uniform float strictly inside `(0.0, 1.0)`.
    pub fn next_open_unit_f64(&mut self) -> f64 {
        let bits = self.next_u64() >> 11; // 53 bits of precision
        let denom = (1u64 << 53) as f64;
        ((bits as f64) + 0.5) / denom
    }

    /// Samples standard `Gumbel(0, 1)` noise via `-ln(-ln(U))`.
    pub fn sample_gumbel_01(&mut self) -> f64 {
        let u = self.next_open_unit_f64();
        -(-u.ln()).ln()
    }
}

/// Monotonic `sigma` transformation from Danihelka et al. (2021):
/// `sigma(q) = (c_visit + max_visits) * c_scale * q`.
pub fn sigma_transform(q_value: f64, max_visits: usize, c_visit: f64, c_scale: f64) -> f64 {
    (c_visit + max_visits as f64) * c_scale * q_value
}

/// Computes deterministic sequential halving phase allocations for `num_candidates`
/// and `total_simulations`, ensuring total allocated visits never exceed `total_simulations`.
pub fn plan_sequential_halving_phases(
    num_candidates: usize,
    total_simulations: usize,
) -> Vec<HalvingPhasePlan> {
    if num_candidates <= 1 || total_simulations == 0 {
        return Vec::new();
    }

    let num_phases = ((num_candidates as f64).log2().ceil() as usize).max(1);
    let mut plans = Vec::with_capacity(num_phases);
    let mut active = num_candidates;
    let mut remaining_budget = total_simulations;

    for phase_index in 0..num_phases {
        if active <= 1 || remaining_budget == 0 {
            break;
        }
        let remaining_phases = (num_phases - phase_index).max(1);
        let ideal_per_candidate = total_simulations / (num_phases * active);
        let max_affordable_per_candidate = remaining_budget / active;
        let visits_per_candidate = if ideal_per_candidate >= 1 {
            ideal_per_candidate.min(max_affordable_per_candidate)
        } else if remaining_budget >= active {
            (remaining_budget / (remaining_phases * active)).max(1)
        } else {
            0
        };

        if visits_per_candidate == 0 {
            break;
        }

        let phase_total_visits = visits_per_candidate * active;
        remaining_budget = remaining_budget.saturating_sub(phase_total_visits);
        plans.push(HalvingPhasePlan {
            phase_index,
            active_candidates: active,
            visits_per_candidate,
            phase_total_visits,
        });
        active = active.div_ceil(2);
    }

    plans
}

fn cmp_score_desc(a_score: f64, a_id: usize, b_score: f64, b_id: usize) -> Ordering {
    b_score.total_cmp(&a_score).then_with(|| a_id.cmp(&b_id))
}

/// Performs deterministic Gumbel Top-k sampling over legal actions only.
pub fn select_gumbel_top_k(
    actions: &[RootActionPrior],
    config: &GumbelHalvingConfig,
) -> Vec<RootCandidateState> {
    let mut rng = SplitMix64::new(config.seed);
    let mut candidates: Vec<RootCandidateState> = actions
        .iter()
        .filter(|a| a.legal && a.prior_logit.is_finite())
        .map(|a| RootCandidateState {
            action_id: a.action_id,
            prior_logit: a.prior_logit,
            gumbel: rng.sample_gumbel_01(),
            visits: 0,
            value_sum: 0.0,
        })
        .collect();

    candidates.sort_by(|a, b| {
        cmp_score_desc(
            a.gumbel + a.prior_logit,
            a.action_id,
            b.gumbel + b.prior_logit,
            b.action_id,
        )
    });

    let k = config.max_considered_actions.max(1);
    candidates.truncate(k);
    candidates
}

fn compute_improved_policy(
    candidates: &[RootCandidateState],
    mixed_value: f64,
    config: &GumbelHalvingConfig,
) -> Vec<(usize, f64)> {
    if candidates.is_empty() {
        return Vec::new();
    }
    let max_visits = candidates.iter().map(|c| c.visits).max().unwrap_or(0);
    let logits: Vec<(usize, f64)> = candidates
        .iter()
        .map(|c| {
            let q = c.completed_q(mixed_value);
            let score =
                c.prior_logit + sigma_transform(q, max_visits, config.c_visit, config.c_scale);
            (c.action_id, score)
        })
        .collect();

    let max_logit = logits
        .iter()
        .map(|(_, s)| *s)
        .fold(f64::NEG_INFINITY, f64::max);
    let exps: Vec<(usize, f64)> = logits
        .iter()
        .map(|(id, s)| (*id, (s - max_logit).exp()))
        .collect();
    let sum: f64 = exps.iter().map(|(_, e)| *e).sum();
    if sum <= 0.0 || !sum.is_finite() {
        let uniform = 1.0 / candidates.len() as f64;
        return candidates.iter().map(|c| (c.action_id, uniform)).collect();
    }
    exps.into_iter().map(|(id, e)| (id, e / sum)).collect()
}

/// Executes root-level Gumbel Top-k + sequential halving search using caller-supplied
/// evaluation callback `evaluate_action(action_id, visit_index) -> value`.
///
/// Returns `None` if no legal actions are provided.
pub fn run_root_sequential_halving<F>(
    actions: &[RootActionPrior],
    config: &GumbelHalvingConfig,
    root_value_prior: f64,
    mut evaluate_action: F,
) -> Option<GumbelHalvingOutcome>
where
    F: FnMut(usize, usize) -> f64,
{
    let mut candidates = select_gumbel_top_k(actions, config);
    if candidates.is_empty() {
        return None;
    }

    if candidates.len() == 1 {
        let selected_action_id = candidates[0].action_id;
        return Some(GumbelHalvingOutcome {
            selected_action_id,
            total_used_simulations: 0,
            phases_executed: Vec::new(),
            candidates,
            improved_policy: vec![(selected_action_id, 1.0)],
            pilot_nn_untrained: config.pilot_nn_untrained,
        });
    }

    let phase_plans = plan_sequential_halving_phases(candidates.len(), config.total_simulations);
    let mut active_indices: Vec<usize> = (0..candidates.len()).collect();
    let mut total_used_simulations = 0usize;

    for plan in &phase_plans {
        for &idx in &active_indices {
            for _ in 0..plan.visits_per_candidate {
                let visit_index = candidates[idx].visits;
                let value = evaluate_action(candidates[idx].action_id, visit_index);
                candidates[idx].visits += 1;
                candidates[idx].value_sum += value;
                total_used_simulations += 1;
            }
        }

        let max_visits = candidates.iter().map(|c| c.visits).max().unwrap_or(0);
        active_indices.sort_by(|&ia, &ib| {
            let ca = &candidates[ia];
            let cb = &candidates[ib];
            let sa = ca.gumbel
                + ca.prior_logit
                + sigma_transform(
                    ca.completed_q(root_value_prior),
                    max_visits,
                    config.c_visit,
                    config.c_scale,
                );
            let sb = cb.gumbel
                + cb.prior_logit
                + sigma_transform(
                    cb.completed_q(root_value_prior),
                    max_visits,
                    config.c_visit,
                    config.c_scale,
                );
            cmp_score_desc(sa, ca.action_id, sb, cb.action_id)
        });

        let keep = active_indices.len().div_ceil(2).max(1);
        active_indices.truncate(keep);
        if active_indices.len() == 1 {
            break;
        }
    }

    let max_visits = candidates.iter().map(|c| c.visits).max().unwrap_or(0);
    let best_idx = active_indices
        .into_iter()
        .min_by(|&ia, &ib| {
            let ca = &candidates[ia];
            let cb = &candidates[ib];
            let sa = ca.gumbel
                + ca.prior_logit
                + sigma_transform(
                    ca.completed_q(root_value_prior),
                    max_visits,
                    config.c_visit,
                    config.c_scale,
                );
            let sb = cb.gumbel
                + cb.prior_logit
                + sigma_transform(
                    cb.completed_q(root_value_prior),
                    max_visits,
                    config.c_visit,
                    config.c_scale,
                );
            cmp_score_desc(sa, ca.action_id, sb, cb.action_id)
        })
        .unwrap_or(0);

    let selected_action_id = candidates[best_idx].action_id;
    let improved_policy = compute_improved_policy(&candidates, root_value_prior, config);

    Some(GumbelHalvingOutcome {
        selected_action_id,
        total_used_simulations,
        phases_executed: phase_plans,
        candidates,
        improved_policy,
        pilot_nn_untrained: config.pilot_nn_untrained,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_actions() -> Vec<RootActionPrior> {
        vec![
            RootActionPrior {
                action_id: 0,
                prior_logit: 0.1,
                legal: true,
            },
            RootActionPrior {
                action_id: 1,
                prior_logit: 5.0,
                legal: false, // illegal high-logit decoy
            },
            RootActionPrior {
                action_id: 2,
                prior_logit: 0.2,
                legal: true,
            },
            RootActionPrior {
                action_id: 3,
                prior_logit: 0.15,
                legal: true,
            },
            RootActionPrior {
                action_id: 4,
                prior_logit: 0.05,
                legal: true,
            },
        ]
    }

    #[test]
    fn deterministic_under_fixed_seed_and_excludes_illegal_actions() {
        let actions = sample_actions();
        let cfg = GumbelHalvingConfig {
            max_considered_actions: 4,
            total_simulations: 32,
            seed: 2026_0220,
            ..GumbelHalvingConfig::default()
        };

        let eval = |action_id: usize, _visit: usize| match action_id {
            3 => 0.95,
            2 => 0.30,
            0 => 0.10,
            4 => -0.20,
            _ => -10.0,
        };

        let out_a = run_root_sequential_halving(&actions, &cfg, 0.0, eval).expect("legal moves");
        let out_b = run_root_sequential_halving(&actions, &cfg, 0.0, eval).expect("legal moves");

        assert_eq!(out_a, out_b);
        assert_eq!(out_a.selected_action_id, 3);
        assert!(out_a.total_used_simulations <= cfg.total_simulations);
        assert!(out_a.candidates.iter().all(|c| c.action_id != 1));
        assert!(out_a.improved_policy.iter().all(|(id, _)| *id != 1));

        let prob_sum: f64 = out_a.improved_policy.iter().map(|(_, p)| *p).sum();
        assert!((prob_sum - 1.0).abs() < 1e-9);
        let best_prob = out_a
            .improved_policy
            .iter()
            .find(|(id, _)| *id == 3)
            .map(|(_, p)| *p)
            .unwrap_or(0.0);
        assert!(best_prob > 0.9);
    }

    #[test]
    fn phase_plan_respects_budget_and_halves_candidates() {
        let phases = plan_sequential_halving_phases(8, 48);
        assert_eq!(phases.len(), 3);
        assert_eq!(phases[0].active_candidates, 8);
        assert_eq!(phases[1].active_candidates, 4);
        assert_eq!(phases[2].active_candidates, 2);
        let total: usize = phases.iter().map(|p| p.phase_total_visits).sum();
        assert!(total <= 48);
    }

    #[test]
    fn single_legal_action_returns_immediately_with_zero_simulations() {
        let actions = vec![
            RootActionPrior {
                action_id: 7,
                prior_logit: 1.0,
                legal: false,
            },
            RootActionPrior {
                action_id: 9,
                prior_logit: -0.5,
                legal: true,
            },
        ];
        let cfg = GumbelHalvingConfig::default();
        let out = run_root_sequential_halving(&actions, &cfg, 0.0, |_, _| 0.0)
            .expect("single legal move");
        assert_eq!(out.selected_action_id, 9);
        assert_eq!(out.total_used_simulations, 0);
        assert_eq!(out.improved_policy, vec![(9, 1.0)]);
    }

    #[test]
    fn fair_comparison_manifest_sets_one_candidate_vs_three_baselines() {
        let m = FairComparisonManifest::cardless_four_player_pilot(42, 2, 64);
        assert_eq!(m.seat_count, 4);
        assert_eq!(m.candidate_seats, vec![2]);
        assert_eq!(m.baseline_seats, vec![0, 1, 3]);
        assert!(m.cardless);
        assert!(m.pilot_nn_untrained);
        assert!(m.replay_hash_unchanged);
    }
}

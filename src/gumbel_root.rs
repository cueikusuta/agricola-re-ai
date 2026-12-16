//! Independent Gumbel root sampling + Sequential Halving planner (Issue #220 / M13-B).
//!
//! Reference: Danihelka et al., *Policy improvement by planning with Gumbel* (2021).
//!
//! Scope & isolation:
//! - Implements the root-level Gumbel Top-m without-replacement sampling,
//!   Sequential Halving budget schedule, monotone sigma Q-value transform,
//!   completed Q-values, and improved root policy distribution.
//! - Intentionally does NOT claim full Gumbel AlphaZero / Gumbel MuZero and does
//!   NOT alter existing `mcts_puct` / `SpacePolicy` parameters, determinism, or
//!   `LOG_VERSION=5` replay state hashes.

use std::cmp::Ordering;

use rand::{rngs::StdRng, Rng, SeedableRng};
use serde::{Deserialize, Serialize};

/// Configuration for Gumbel root Sequential Halving.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GumbelRootConfig {
    /// Maximum number of root candidates sampled without replacement (`m`).
    pub max_considered_actions: usize,
    /// Total root simulation budget (`n`).
    pub simulation_budget: usize,
    /// `c_visit` constant in `sigma(q) = (c_visit + max_b N(b)) * c_scale * q`.
    pub c_visit: f64,
    /// `c_scale` constant in `sigma(q) = (c_visit + max_b N(b)) * c_scale * q`.
    pub c_scale: f64,
    /// Deterministic RNG seed for Gumbel(0, 1) noise sampling.
    pub seed: u64,
}

impl Default for GumbelRootConfig {
    fn default() -> Self {
        Self {
            max_considered_actions: 8,
            simulation_budget: 32,
            c_visit: 50.0,
            c_scale: 1.0,
            seed: 0,
        }
    }
}

/// One phase of a Sequential Halving schedule.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HalvingPhase {
    pub active_candidates: usize,
    pub visits_per_candidate: usize,
}

/// Per-candidate statistics collected during Gumbel root Sequential Halving.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GumbelCandidateStats {
    pub candidate_index: usize,
    pub prior_logit: f64,
    pub gumbel_noise: f64,
    pub visits: usize,
    pub value_sum: f64,
    pub mean_q: f64,
    pub final_score: f64,
}

/// Output of `run_gumbel_sequential_halving`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GumbelRootOutcome {
    pub selected_index: usize,
    pub total_simulations: usize,
    pub phases_executed: Vec<HalvingPhase>,
    pub stats: Vec<GumbelCandidateStats>,
    pub improved_policy: Vec<f64>,
}

/// Deterministically samples `n` i.i.d. Gumbel(0, 1) variates from `seed`.
/// Clamps uniform draws away from 0 and 1 so outputs are always finite.
pub fn sample_gumbel_vec(seed: u64, n: usize) -> Vec<f64> {
    let mut rng = StdRng::seed_from_u64(seed);
    let eps = 1e-12_f64;
    (0..n)
        .map(|_| {
            let u: f64 = rng.gen::<f64>().clamp(eps, 1.0 - eps);
            -(-u.ln()).ln()
        })
        .collect()
}

/// Monotone sigma transformation from Danihelka et al. (2021):
/// `sigma(q) = (c_visit + max_visit_count) * c_scale * q`.
pub fn sigma_transform(q_value: f64, max_visit_count: usize, c_visit: f64, c_scale: f64) -> f64 {
    (c_visit + max_visit_count as f64) * c_scale * q_value
}

/// Orders candidates by descending score, breaking ties deterministically toward the
/// smaller candidate index. Top-m selection, halving ranking, and final action
/// selection all use this comparator so every stage shares one tie-breaking rule.
fn cmp_score_desc(a_score: f64, a_index: usize, b_score: f64, b_index: usize) -> Ordering {
    b_score
        .total_cmp(&a_score)
        .then_with(|| a_index.cmp(&b_index))
}

/// Selects the top `m` candidate indices by `gumbel[i] + logits[i]` without replacement,
/// breaking ties deterministically by smaller candidate index.
pub fn select_top_m_without_replacement(logits: &[f64], gumbel: &[f64], m: usize) -> Vec<usize> {
    let count = logits.len().min(gumbel.len());
    if count == 0 || m == 0 {
        return Vec::new();
    }
    let mut scored: Vec<(usize, f64)> = (0..count).map(|i| (i, gumbel[i] + logits[i])).collect();
    scored.sort_by(|&(i_a, s_a), &(i_b, s_b)| cmp_score_desc(s_a, i_a, s_b, i_b));
    scored
        .into_iter()
        .take(m.min(count))
        .map(|(i, _)| i)
        .collect()
}

/// Builds a Sequential Halving schedule for `initial_candidates` (`m`) and total
/// `simulation_budget` (`n`) such that total scheduled visits never exceed `budget`.
pub fn sequential_halving_schedule(
    initial_candidates: usize,
    simulation_budget: usize,
) -> Vec<HalvingPhase> {
    if initial_candidates <= 1 || simulation_budget == 0 {
        return Vec::new();
    }

    // Number of halving rounds: ceil(log2(m))
    let mut phases_count = 0usize;
    let mut rem = initial_candidates;
    while rem > 1 {
        phases_count += 1;
        rem = rem.div_ceil(2);
    }

    let mut schedule = Vec::with_capacity(phases_count);
    let mut remaining_budget = simulation_budget;
    let mut active = initial_candidates;

    for phase_idx in 0..phases_count {
        if active <= 1 || remaining_budget < active {
            break;
        }
        let phases_left = phases_count - phase_idx;
        let phase_budget = remaining_budget / phases_left;
        let visits_per_candidate = (phase_budget / active).max(1);
        let cost = visits_per_candidate * active;
        if cost > remaining_budget {
            break;
        }
        schedule.push(HalvingPhase {
            active_candidates: active,
            visits_per_candidate,
        });
        remaining_budget -= cost;
        active = active.div_ceil(2);
    }

    schedule
}

/// Numerically stable softmax returning a probability distribution summing to 1.0.
pub fn stable_softmax(scores: &[f64]) -> Vec<f64> {
    if scores.is_empty() {
        return Vec::new();
    }
    let max_val = scores
        .iter()
        .copied()
        .fold(f64::NEG_INFINITY, |acc, v| if v > acc { v } else { acc });
    let exps: Vec<f64> = scores.iter().map(|&v| (v - max_val).exp()).collect();
    let sum: f64 = exps.iter().sum();
    if sum <= 0.0 || !sum.is_finite() {
        let uniform = 1.0 / (scores.len() as f64);
        return vec![uniform; scores.len()];
    }
    exps.into_iter().map(|e| e / sum).collect()
}

/// Executes Gumbel Top-m + Sequential Halving over `candidates` using caller-provided
/// `prior_logits` and deterministic/stateful evaluation closure `eval_fn(candidate, sim_idx) -> q`.
///
/// `eval_fn` receives only the candidate and the 0-based simulation counter so the
/// caller controls observation safety (zero hidden opponent information leakage).
pub fn run_gumbel_sequential_halving<A, F>(
    candidates: &[A],
    prior_logits: &[f64],
    config: &GumbelRootConfig,
    mut eval_fn: F,
) -> Result<GumbelRootOutcome, String>
where
    F: FnMut(&A, usize) -> f64,
{
    if candidates.is_empty() {
        return Err("cannot run Gumbel root search on empty candidate list".to_string());
    }
    if candidates.len() != prior_logits.len() {
        return Err(format!(
            "candidate count ({}) != prior_logits length ({})",
            candidates.len(),
            prior_logits.len()
        ));
    }
    if config.max_considered_actions == 0 {
        return Err("max_considered_actions must be >= 1".to_string());
    }

    let n_actions = candidates.len();
    let gumbel = sample_gumbel_vec(config.seed, n_actions);
    let m = config.max_considered_actions.min(n_actions);
    let mut surviving = select_top_m_without_replacement(prior_logits, &gumbel, m);

    let mut visits = vec![0usize; n_actions];
    let mut value_sums = vec![0.0_f64; n_actions];
    let mut total_simulations = 0usize;

    let schedule = sequential_halving_schedule(surviving.len(), config.simulation_budget);
    let mut phases_executed = Vec::with_capacity(schedule.len());

    for phase in schedule {
        if surviving.len() <= 1 {
            break;
        }
        phases_executed.push(HalvingPhase {
            active_candidates: surviving.len(),
            visits_per_candidate: phase.visits_per_candidate,
        });
        for &idx in &surviving {
            for _ in 0..phase.visits_per_candidate {
                let q = eval_fn(&candidates[idx], total_simulations);
                visits[idx] += 1;
                value_sums[idx] += q;
                total_simulations += 1;
            }
        }

        let max_visit = visits.iter().copied().max().unwrap_or(0);
        surviving.sort_by(|&a, &b| {
            let qa = if visits[a] > 0 {
                value_sums[a] / (visits[a] as f64)
            } else {
                0.0
            };
            let qb = if visits[b] > 0 {
                value_sums[b] / (visits[b] as f64)
            } else {
                0.0
            };
            let sa = gumbel[a]
                + prior_logits[a]
                + sigma_transform(qa, max_visit, config.c_visit, config.c_scale);
            let sb = gumbel[b]
                + prior_logits[b]
                + sigma_transform(qb, max_visit, config.c_visit, config.c_scale);
            cmp_score_desc(sa, a, sb, b)
        });

        let keep = surviving.len().div_ceil(2).max(1);
        surviving.truncate(keep);
    }

    let max_visit = visits.iter().copied().max().unwrap_or(0);
    let mean_visited_q = {
        let mut weighted_sum = 0.0_f64;
        let mut total_v = 0usize;
        for (&v, &vs) in visits.iter().zip(value_sums.iter()) {
            if v > 0 {
                weighted_sum += vs;
                total_v += v;
            }
        }
        if total_v > 0 {
            weighted_sum / (total_v as f64)
        } else {
            0.0
        }
    };

    let mut stats = Vec::with_capacity(n_actions);
    let mut improved_logits = Vec::with_capacity(n_actions);
    for i in 0..n_actions {
        let mean_q = if visits[i] > 0 {
            value_sums[i] / (visits[i] as f64)
        } else {
            mean_visited_q
        };
        let sig = sigma_transform(mean_q, max_visit, config.c_visit, config.c_scale);
        let final_score = gumbel[i] + prior_logits[i] + sig;
        improved_logits.push(prior_logits[i] + sig);
        stats.push(GumbelCandidateStats {
            candidate_index: i,
            prior_logit: prior_logits[i],
            gumbel_noise: gumbel[i],
            visits: visits[i],
            value_sum: value_sums[i],
            mean_q,
            final_score,
        });
    }

    // Pick the highest `final_score` among surviving candidates. Ties fall to the
    // smaller candidate index, matching `select_top_m_without_replacement`.
    let selected_index = surviving
        .into_iter()
        .min_by(|&a, &b| cmp_score_desc(stats[a].final_score, a, stats[b].final_score, b))
        .unwrap_or(0);

    let improved_policy = stable_softmax(&improved_logits);

    Ok(GumbelRootOutcome {
        selected_index,
        total_simulations,
        phases_executed,
        stats,
        improved_policy,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Config, Game, Space};

    #[test]
    fn gumbel_noise_is_deterministic_and_finite() {
        let a = sample_gumbel_vec(12345, 16);
        let b = sample_gumbel_vec(12345, 16);
        assert_eq!(a, b);
        assert!(a.iter().all(|v| v.is_finite()));
    }

    #[test]
    fn sequential_halving_schedule_respects_budget_and_halves_candidates() {
        let sched = sequential_halving_schedule(8, 48);
        assert_eq!(sched.len(), 3);
        assert_eq!(sched[0].active_candidates, 8);
        assert_eq!(sched[1].active_candidates, 4);
        assert_eq!(sched[2].active_candidates, 2);
        let total: usize = sched
            .iter()
            .map(|p| p.active_candidates * p.visits_per_candidate)
            .sum();
        assert!(total <= 48);
        assert!(total > 0);
    }

    #[test]
    fn gumbel_root_identifies_high_q_action_and_improves_policy() {
        let candidates = vec![
            Space::Forest,
            Space::ClayPit,
            Space::ReedBank,
            Space::Fishing,
            Space::DayLaborer,
            Space::GrainSeeds,
        ];
        // Uniform prior logits; candidate 3 (Fishing) has clearly superior true Q = +1.0
        let logits = vec![0.0; candidates.len()];
        let cfg = GumbelRootConfig {
            max_considered_actions: 6,
            simulation_budget: 36,
            c_visit: 50.0,
            c_scale: 0.5,
            seed: 7,
        };

        let outcome = run_gumbel_sequential_halving(&candidates, &logits, &cfg, |&space, _| {
            if space == Space::Fishing {
                1.0
            } else {
                0.0
            }
        })
        .expect("gumbel search should succeed");

        assert_eq!(outcome.selected_index, 3);
        assert!(outcome.total_simulations <= cfg.simulation_budget);
        let prob_sum: f64 = outcome.improved_policy.iter().sum();
        assert!((prob_sum - 1.0).abs() < 1e-9);
        assert!(outcome.improved_policy[3] > outcome.improved_policy[0]);
    }

    #[test]
    fn gumbel_root_is_deterministic_on_real_game_legal_spaces() {
        let game = Game::new(Config {
            players: 4,
            seed: 99,
            ..Config::default()
        });
        let legal_spaces: Vec<Space> = vec![
            Space::Forest,
            Space::ClayPit,
            Space::ReedBank,
            Space::Fishing,
            Space::DayLaborer,
            Space::GrainSeeds,
            Space::Farmland,
            Space::FarmExpansion,
        ];
        let logits = vec![0.0; legal_spaces.len()];
        let cfg = GumbelRootConfig {
            max_considered_actions: 4,
            simulation_budget: 16,
            c_visit: 20.0,
            c_scale: 1.0,
            seed: 42,
        };
        let hash_before = game.state_hash();
        let r1 = run_gumbel_sequential_halving(&legal_spaces, &logits, &cfg, |&s, _| {
            if s == Space::Forest {
                0.8
            } else {
                0.2
            }
        })
        .expect("run 1");
        let r2 = run_gumbel_sequential_halving(&legal_spaces, &logits, &cfg, |&s, _| {
            if s == Space::Forest {
                0.8
            } else {
                0.2
            }
        })
        .expect("run 2");
        assert_eq!(r1, r2);
        assert_eq!(game.state_hash(), hash_before);
    }

    #[test]
    fn cmp_score_desc_breaks_ties_toward_smaller_candidate_index() {
        assert_eq!(cmp_score_desc(1.0, 2, 1.0, 5), Ordering::Less);
        assert_eq!(cmp_score_desc(1.0, 5, 1.0, 2), Ordering::Greater);
        assert_eq!(cmp_score_desc(2.0, 5, 1.0, 2), Ordering::Less);
        assert_eq!(cmp_score_desc(1.0, 2, 2.0, 5), Ordering::Greater);
    }

    #[test]
    fn select_top_m_without_replacement_breaks_ties_toward_smaller_index() {
        let gumbel = [0.0_f64; 4];
        let logits = [0.0_f64; 4];
        assert_eq!(
            select_top_m_without_replacement(&logits, &gumbel, 2),
            vec![0, 1]
        );

        // A strictly higher score outranks a smaller candidate index.
        let logits = [0.0_f64, 0.5, 0.5, 0.0];
        assert_eq!(
            select_top_m_without_replacement(&logits, &gumbel, 2),
            vec![1, 2]
        );
    }

    #[test]
    fn truncated_schedule_final_selection_keeps_smaller_index_on_tie() {
        // With 4 candidates and budget 4, sequential halving stops after one phase and
        // keeps 2 survivors, so the final selection itself has to break the tie.
        let seed = 123_u64;
        let candidates = [0usize, 1, 2, 3];
        let gumbel = sample_gumbel_vec(seed, candidates.len());
        // Cancel the Gumbel term so every candidate gets the exact same score at every stage.
        let logits: Vec<f64> = gumbel.iter().map(|g| -g).collect();
        let cfg = GumbelRootConfig {
            max_considered_actions: candidates.len(),
            simulation_budget: 4,
            c_visit: 50.0,
            c_scale: 1.0,
            seed,
        };
        let eval = |_: &usize, _: usize| 0.5;

        let outcome = run_gumbel_sequential_halving(&candidates, &logits, &cfg, eval)
            .expect("gumbel search should succeed");

        assert_eq!(outcome.phases_executed.len(), 1);
        assert_eq!(outcome.stats[0].final_score, outcome.stats[1].final_score);
        assert_eq!(outcome.selected_index, 0);
    }

    #[test]
    fn truncated_schedule_final_selection_prefers_higher_final_score() {
        let candidates = [0usize, 1, 2, 3];
        let logits = [0.0_f64, 0.0, 1000.0, 0.0];
        let cfg = GumbelRootConfig {
            max_considered_actions: candidates.len(),
            simulation_budget: 4,
            c_visit: 50.0,
            c_scale: 1.0,
            seed: 11,
        };
        let eval = |_: &usize, _: usize| 0.25;

        let outcome = run_gumbel_sequential_halving(&candidates, &logits, &cfg, eval)
            .expect("gumbel search should succeed");

        assert_eq!(outcome.phases_executed.len(), 1);
        assert_eq!(outcome.selected_index, 2);
    }
}

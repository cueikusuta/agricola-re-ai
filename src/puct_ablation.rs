//! M13 (#167): 10s/move time-budgeted search & PUCT ablation harness foundation.
//!
//! Provides structured search budgets ([`SearchBudget`]), full PUCT ablation
//! configurations ([`PuctAblationConfig`]), deterministic root Dirichlet noise
//! mixing, and a lightweight ablation matrix runner ([`run_ablation_matrix`])
//! that evaluates candidate arms on deterministic positions while tracking
//! throughput, budget adherence, top-action agreement, and score/win-rate
//! deltas.

use crate::decision_budget::DecisionBudgetSpec;
use crate::evaluation::evaluate_player;
use crate::mcts::SearchLimit;
use crate::mcts_puct::{LeafMode, PuctConfig, PuctPolicy};
use crate::model::{Config, Game, Space};
use crate::policy::{DetailPolicy, SimpleDetails};
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};
use std::f64::consts::TAU;
use std::time::{Duration, Instant};

/// Default per-move wall-clock budget (10 seconds, per M13 / Issue #167).
pub const DEFAULT_TIME_BUDGET_MS: u64 = 10_000;
/// Default simulation cap for safety on fast machines or capped runs.
pub const DEFAULT_MAX_SIMULATIONS: usize = 4_096;
/// Default soft-stop / detail-generation reserve margin in milliseconds.
pub const DEFAULT_SOFT_STOP_MARGIN_MS: u64 = 100;
/// Default deterministic RNG seed for reproducible ablation sweeps.
pub const DEFAULT_ABLATION_SEED: u64 = 0xA61C_0167;

const SEED_MIX_MULTIPLIER: u64 = 0x9E37_79B9_7F4A_7C15;
const SCORE_WIN_EPSILON: f64 = 1e-9;

/// Structured wall-clock and simulation budget for a single AI decision.
///
/// Setting `time_budget_ms` to `0` disables the wall-clock deadline and runs in
/// pure simulation-capped mode (`SearchLimit::Simulations`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchBudget {
    /// Total per-move wall-clock budget in milliseconds (`0` = uncapped by time).
    pub time_budget_ms: u64,
    /// Hard upper bound on simulations per decision.
    pub max_simulations: usize,
    /// Reserve margin (ms) subtracted from the search deadline for detail
    /// generation and tolerated as soft-stop slack when checking adherence.
    pub soft_stop_margin_ms: u64,
    /// Deterministic seed controlling per-position search RNG streams.
    pub seed: u64,
}

impl Default for SearchBudget {
    fn default() -> Self {
        Self {
            time_budget_ms: DEFAULT_TIME_BUDGET_MS,
            max_simulations: DEFAULT_MAX_SIMULATIONS,
            soft_stop_margin_ms: DEFAULT_SOFT_STOP_MARGIN_MS,
            seed: DEFAULT_ABLATION_SEED,
        }
    }
}

impl SearchBudget {
    /// Construct an explicit search budget.
    pub fn new(
        time_budget_ms: u64,
        max_simulations: usize,
        soft_stop_margin_ms: u64,
        seed: u64,
    ) -> Self {
        Self {
            time_budget_ms,
            max_simulations,
            soft_stop_margin_ms,
            seed,
        }
    }

    /// Construct a deterministic simulation-capped budget with no wall-clock limit.
    pub fn simulation_capped(max_simulations: usize, seed: u64) -> Self {
        Self {
            time_budget_ms: 0,
            max_simulations,
            soft_stop_margin_ms: 0,
            seed,
        }
    }

    /// Wall-clock window handed to the tree search after holding back the
    /// soft-stop margin for detail generation.
    pub fn effective_search_budget_ms(&self) -> u64 {
        self.time_budget_ms.saturating_sub(self.soft_stop_margin_ms)
    }

    /// Convert this budget into a [`SearchLimit`] anchored at `now`.
    pub fn to_search_limit(&self, now: Instant) -> SearchLimit {
        if self.time_budget_ms == 0 {
            SearchLimit::Simulations(self.max_simulations)
        } else {
            SearchLimit::TimeBudget {
                deadline: now + Duration::from_millis(self.effective_search_budget_ms()),
                max_simulations: self.max_simulations,
            }
        }
    }

    /// Check whether a measured decision duration stayed within
    /// `time_budget_ms + soft_stop_margin_ms`.
    ///
    /// Simulation-capped budgets (`time_budget_ms == 0`) always report `true`.
    pub fn is_within_budget(&self, elapsed_ms: u64) -> bool {
        if self.time_budget_ms == 0 {
            return true;
        }
        elapsed_ms <= self.time_budget_ms.saturating_add(self.soft_stop_margin_ms)
    }

    /// Bridge into the repository's whole-decision [`DecisionBudgetSpec`].
    pub fn to_decision_budget_spec(&self) -> DecisionBudgetSpec {
        let limit = Duration::from_millis(self.time_budget_ms);
        if self.soft_stop_margin_ms == 0 {
            DecisionBudgetSpec::new(limit)
        } else {
            let reserve = Duration::from_millis(self.soft_stop_margin_ms.min(self.time_budget_ms));
            DecisionBudgetSpec::with_reserve(limit, reserve)
        }
    }
}

/// Full PUCT hyperparameter configuration for ablation experiments.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PuctAblationConfig {
    /// Exploration constant `c_puct` in `Q + c * P * sqrt(N + 1) / (1 + n)`.
    pub c_puct: f64,
    /// Softmax temperature applied to one-step evaluation action values.
    pub prior_temperature: f64,
    /// Concentration parameter `alpha` for root Dirichlet exploration noise.
    pub dirichlet_alpha: f64,
    /// Mixing weight `epsilon` in `[0.0, 1.0]` for root Dirichlet noise (`0.0` disables noise).
    pub dirichlet_epsilon: f64,
    /// Weight in `[0.0, 1.0]` given to search value vs. root prior anchor.
    pub value_weight: f64,
    /// Softmax temperature converting leaf evaluations to first-place credit.
    pub value_temperature: f64,
    /// Maximum tree expansion depth before leaf evaluation or rollout.
    pub tree_depth: usize,
    /// Whether to restrict root expansion via progressive widening / candidate cap.
    pub progressive_widening: bool,
    /// Maximum root candidates expanded when `progressive_widening` is enabled.
    pub progressive_widening_limit: usize,
    /// When `true`, evaluate leaves with terminal rollouts; when `false`, use heuristic leaf values.
    pub use_terminal_rollout: bool,
}

impl Default for PuctAblationConfig {
    fn default() -> Self {
        let base = PuctConfig::default();
        Self {
            c_puct: base.c_puct,
            prior_temperature: base.prior_temperature,
            dirichlet_alpha: 0.3,
            dirichlet_epsilon: 0.0,
            value_weight: 1.0,
            value_temperature: base.value_temperature,
            tree_depth: base.tree_depth,
            progressive_widening: base.root_candidate_limit > 0,
            progressive_widening_limit: 6,
            use_terminal_rollout: base.leaf_mode == LeafMode::Terminal,
        }
    }
}

impl PuctAblationConfig {
    /// Fast heuristic-leaf configuration suitable for rapid sweeps and unit tests.
    pub fn fast_heuristic() -> Self {
        Self {
            use_terminal_rollout: false,
            ..Self::default()
        }
    }

    /// Lower this ablation configuration into the core [`PuctConfig`] consumed by [`PuctPolicy`].
    pub fn to_puct_config(&self, max_simulations: usize) -> PuctConfig {
        let clamped_value_weight = self.value_weight.clamp(0.0, 1.0);
        let root_candidate_limit = if self.progressive_widening {
            self.progressive_widening_limit.max(1)
        } else {
            0
        };
        PuctConfig {
            simulations: max_simulations,
            tree_depth: self.tree_depth.max(1),
            c_puct: self.c_puct.max(0.0),
            prior_temperature: self.prior_temperature.max(1e-6),
            value_temperature: self.value_temperature.max(1e-6),
            leaf_mode: if self.use_terminal_rollout {
                LeafMode::Terminal
            } else {
                LeafMode::Heuristic
            },
            root_candidate_limit,
            final_prior_weight: (1.0 - clamped_value_weight).max(0.0),
        }
    }

    /// Stable, human-readable identifier encoding all ablation parameters so no
    /// two distinct arms collide in logs or reports.
    pub fn config_id(&self) -> String {
        let leaf = if self.use_terminal_rollout {
            "terminal"
        } else {
            "heuristic"
        };
        let pw = if self.progressive_widening {
            format!("pw{}", self.progressive_widening_limit.max(1))
        } else {
            "pw0".to_string()
        };
        format!(
            "puct-d{}-c{:.2}-pt{:.2}-da{:.2}-de{:.2}-vw{:.2}-vt{:.2}-{}-{}",
            self.tree_depth.max(1),
            self.c_puct,
            self.prior_temperature,
            self.dirichlet_alpha,
            self.dirichlet_epsilon,
            self.value_weight.clamp(0.0, 1.0),
            self.value_temperature,
            pw,
            leaf,
        )
    }
}

/// Sample a standard normal variate via Box-Muller transform.
fn sample_standard_normal(rng: &mut ChaCha8Rng) -> f64 {
    let u1 = rng.gen::<f64>().clamp(1e-12, 1.0 - 1e-12);
    let u2 = rng.gen::<f64>();
    (-2.0 * u1.ln()).sqrt() * (TAU * u2).cos()
}

/// Sample a `Gamma(shape, 1.0)` variate using Marsaglia & Tsang's method (2000).
fn sample_gamma(shape: f64, rng: &mut ChaCha8Rng) -> f64 {
    if !shape.is_finite() || shape <= 0.0 {
        return 0.0;
    }
    if shape < 1.0 {
        let u = rng.gen::<f64>().clamp(1e-12, 1.0 - 1e-12);
        return sample_gamma(shape + 1.0, rng) * u.powf(1.0 / shape);
    }
    let d = shape - 1.0 / 3.0;
    let c = 1.0 / (9.0 * d).sqrt();
    loop {
        let x = sample_standard_normal(rng);
        let v_root = 1.0 + c * x;
        if v_root <= 0.0 {
            continue;
        }
        let v = v_root * v_root * v_root;
        let u = rng.gen::<f64>().clamp(1e-12, 1.0 - 1e-12);
        let x2 = x * x;
        if u < 1.0 - 0.0331 * x2 * x2 {
            return d * v;
        }
        if u.ln() < 0.5 * x2 + d * (1.0 - v + v.ln()) {
            return d * v;
        }
    }
}

/// Mix root action priors with deterministic Dirichlet exploration noise.
///
/// Returns a valid probability distribution summing to `1.0`. When `epsilon <= 0.0`
/// or `alpha <= 0.0`, the input priors are normalized and returned unchanged.
pub fn apply_dirichlet_noise(
    priors: &[f64],
    alpha: f64,
    epsilon: f64,
    rng: &mut ChaCha8Rng,
) -> Vec<f64> {
    if priors.is_empty() {
        return Vec::new();
    }
    let clean_priors: Vec<f64> = priors
        .iter()
        .map(|&p| if p.is_finite() && p > 0.0 { p } else { 0.0 })
        .collect();
    let prior_sum: f64 = clean_priors.iter().sum();
    let normalized_priors: Vec<f64> = if prior_sum > 0.0 {
        clean_priors.iter().map(|&p| p / prior_sum).collect()
    } else {
        vec![1.0 / priors.len() as f64; priors.len()]
    };

    let eps = if epsilon.is_finite() {
        epsilon.clamp(0.0, 1.0)
    } else {
        0.0
    };
    if eps <= 0.0 || !alpha.is_finite() || alpha <= 0.0 {
        return normalized_priors;
    }

    let gamma_samples: Vec<f64> = (0..priors.len())
        .map(|_| sample_gamma(alpha, rng).max(1e-12))
        .collect();
    let noise_sum: f64 = gamma_samples.iter().sum();
    let noise: Vec<f64> = if noise_sum.is_finite() && noise_sum > 0.0 {
        gamma_samples.iter().map(|&g| g / noise_sum).collect()
    } else {
        vec![1.0 / priors.len() as f64; priors.len()]
    };

    let mixed: Vec<f64> = normalized_priors
        .iter()
        .zip(noise.iter())
        .map(|(&p, &n)| (1.0 - eps) * p + eps * n)
        .collect();
    let mixed_sum: f64 = mixed.iter().sum();
    if mixed_sum.is_finite() && mixed_sum > 0.0 {
        mixed.iter().map(|&v| v / mixed_sum).collect()
    } else {
        vec![1.0 / priors.len() as f64; priors.len()]
    }
}

/// Named configuration arm evaluated in an ablation matrix.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AblationArm {
    pub name: String,
    pub budget: SearchBudget,
    pub config: PuctAblationConfig,
}

impl AblationArm {
    pub fn new(name: impl Into<String>, budget: SearchBudget, config: PuctAblationConfig) -> Self {
        Self {
            name: name.into(),
            budget,
            config,
        }
    }
}

/// Per-position measurement recorded for a single ablation arm.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PositionDecision {
    pub position_index: usize,
    pub chosen_space: Space,
    pub simulations_completed: usize,
    pub elapsed_ms: u64,
    pub within_budget: bool,
    pub timed_out: bool,
    pub used_fallback: bool,
    pub heuristic_score: f64,
}

/// Aggregate telemetry for a single [`AblationArm`] across a set of positions.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AblationArmSummary {
    pub arm_name: String,
    pub config_id: String,
    pub positions_evaluated: usize,
    pub total_simulations: usize,
    pub total_elapsed_ms: u64,
    pub simulations_per_sec: f64,
    pub budget_adherence_rate: f64,
    pub max_elapsed_ms: u64,
    pub timeout_count: usize,
    pub fallback_count: usize,
    pub mean_heuristic_score: f64,
    pub decisions: Vec<PositionDecision>,
}

/// Pairwise comparison between a baseline arm and a candidate arm.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AblationMatchSummary {
    pub baseline_arm: String,
    pub candidate_arm: String,
    pub positions_compared: usize,
    pub top_action_agreement_rate: f64,
    pub score_delta: f64,
    pub win_rate_delta: f64,
    pub sims_per_sec_ratio: f64,
    pub budget_adherence_delta: f64,
}

/// Complete report emitted by [`run_ablation_matrix`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AblationReport {
    pub baseline_arm: String,
    pub arms: Vec<AblationArmSummary>,
    pub comparisons: Vec<AblationMatchSummary>,
}

/// Build a deterministic suite of benchmark positions from game seeds.
///
/// When `advance_plies > 0`, each game is stepped forward deterministically using
/// [`SimpleDetails`] and the first legal action space so mid-round states can be
/// evaluated alongside opening states.
pub fn build_deterministic_positions(
    players: usize,
    seeds: &[u64],
    advance_plies: usize,
) -> Vec<Game> {
    let details = SimpleDetails;
    seeds
        .iter()
        .map(|&seed| {
            let mut game = Game::new(Config {
                players,
                seed,
                additional_action_space_enabled: false,
            });
            for _ in 0..advance_plies {
                if game.public.finished {
                    break;
                }
                let legal = game.legal_spaces();
                let Some(&space) = legal.first() else {
                    break;
                };
                let Ok(obs) = game.observation(game.public.active_player) else {
                    break;
                };
                let Some(action) = details.produce(&obs, space) else {
                    break;
                };
                if game.apply(action).is_err() {
                    break;
                }
            }
            game
        })
        .collect()
}

/// Evaluate one [`AblationArm`] across all provided deterministic `positions`.
///
/// Wall-clock timing covers both PUCT space selection and [`SimpleDetails`]
/// action construction so budget adherence reflects the full one-move budget.
pub fn evaluate_arm(arm: &AblationArm, positions: &[Game]) -> AblationArmSummary {
    let policy = PuctPolicy {
        config: arm.config.to_puct_config(arm.budget.max_simulations),
    };
    let details = SimpleDetails;
    let mut decisions = Vec::with_capacity(positions.len());
    let mut total_simulations: usize = 0;
    let mut total_elapsed = Duration::ZERO;
    let mut max_elapsed_ms: u64 = 0;
    let mut within_budget_count: usize = 0;
    let mut timeout_count: usize = 0;
    let mut fallback_count: usize = 0;
    let mut score_sum: f64 = 0.0;

    for (position_index, game) in positions.iter().enumerate() {
        if game.public.finished {
            continue;
        }
        let player_id = game.public.active_player;
        let Ok(obs) = game.observation(player_id) else {
            continue;
        };
        let legal = game.legal_spaces();
        if legal.is_empty() {
            continue;
        }

        let position_seed = arm
            .budget
            .seed
            .wrapping_add((position_index as u64).wrapping_mul(SEED_MIX_MULTIPLIER));
        let mut rng = ChaCha8Rng::seed_from_u64(position_seed);

        let started = Instant::now();
        let limit = arm.budget.to_search_limit(started);
        let Some((chosen_space, outcome)) = policy.select_with_limit(&obs, &legal, &mut rng, limit)
        else {
            continue;
        };
        let produced_action = details.produce(&obs, chosen_space);
        let elapsed = started.elapsed();
        let elapsed_ms = elapsed.as_millis().min(u128::from(u64::MAX)) as u64;
        let within_budget = arm.budget.is_within_budget(elapsed_ms);

        // Evaluate the post-action state outside the decision timer.
        let mut next_game = game.clone();
        if let Some(action) = produced_action {
            let _ = next_game.apply(action);
        }
        let heuristic_score =
            evaluate_player(&next_game.public.players[player_id], next_game.public.round).total();

        total_simulations += outcome.simulations_completed;
        total_elapsed += elapsed;
        max_elapsed_ms = max_elapsed_ms.max(elapsed_ms);
        if within_budget {
            within_budget_count += 1;
        }
        if outcome.timed_out {
            timeout_count += 1;
        }
        if outcome.used_fallback {
            fallback_count += 1;
        }
        score_sum += heuristic_score;

        decisions.push(PositionDecision {
            position_index,
            chosen_space,
            simulations_completed: outcome.simulations_completed,
            elapsed_ms,
            within_budget,
            timed_out: outcome.timed_out,
            used_fallback: outcome.used_fallback,
            heuristic_score,
        });
    }

    let positions_evaluated = decisions.len();
    let total_elapsed_ms = total_elapsed.as_millis().min(u128::from(u64::MAX)) as u64;
    let total_elapsed_secs = total_elapsed.as_secs_f64();
    let simulations_per_sec = if total_elapsed_secs > 0.0 {
        total_simulations as f64 / total_elapsed_secs
    } else {
        0.0
    };
    let budget_adherence_rate = if positions_evaluated > 0 {
        within_budget_count as f64 / positions_evaluated as f64
    } else {
        1.0
    };
    let mean_heuristic_score = if positions_evaluated > 0 {
        score_sum / positions_evaluated as f64
    } else {
        0.0
    };

    AblationArmSummary {
        arm_name: arm.name.clone(),
        config_id: arm.config.config_id(),
        positions_evaluated,
        total_simulations,
        total_elapsed_ms,
        simulations_per_sec,
        budget_adherence_rate,
        max_elapsed_ms,
        timeout_count,
        fallback_count,
        mean_heuristic_score,
        decisions,
    }
}

/// Compare a candidate arm summary against a baseline arm summary across shared
/// position indices.
pub fn compare_arms(
    baseline: &AblationArmSummary,
    candidate: &AblationArmSummary,
) -> AblationMatchSummary {
    let mut positions_compared: usize = 0;
    let mut agreement_count: usize = 0;
    let mut candidate_wins: usize = 0;
    let mut baseline_wins: usize = 0;
    let mut score_delta_sum: f64 = 0.0;

    for base_dec in &baseline.decisions {
        let Some(cand_dec) = candidate
            .decisions
            .iter()
            .find(|d| d.position_index == base_dec.position_index)
        else {
            continue;
        };
        positions_compared += 1;
        if base_dec.chosen_space == cand_dec.chosen_space {
            agreement_count += 1;
        }
        let delta = cand_dec.heuristic_score - base_dec.heuristic_score;
        score_delta_sum += delta;
        if delta > SCORE_WIN_EPSILON {
            candidate_wins += 1;
        } else if delta < -SCORE_WIN_EPSILON {
            baseline_wins += 1;
        }
    }

    let (top_action_agreement_rate, score_delta, win_rate_delta) = if positions_compared > 0 {
        let denom = positions_compared as f64;
        (
            agreement_count as f64 / denom,
            score_delta_sum / denom,
            (candidate_wins as f64 - baseline_wins as f64) / denom,
        )
    } else {
        (0.0, 0.0, 0.0)
    };

    let sims_per_sec_ratio = if baseline.simulations_per_sec > 0.0 {
        candidate.simulations_per_sec / baseline.simulations_per_sec
    } else {
        0.0
    };

    AblationMatchSummary {
        baseline_arm: baseline.arm_name.clone(),
        candidate_arm: candidate.arm_name.clone(),
        positions_compared,
        top_action_agreement_rate,
        score_delta,
        win_rate_delta,
        sims_per_sec_ratio,
        budget_adherence_delta: candidate.budget_adherence_rate - baseline.budget_adherence_rate,
    }
}

/// Evaluate all `arms` on `positions` and compare every subsequent arm against
/// `arms[0]` as the baseline.
pub fn run_ablation_matrix(arms: &[AblationArm], positions: &[Game]) -> AblationReport {
    let summaries: Vec<AblationArmSummary> = arms
        .iter()
        .map(|arm| evaluate_arm(arm, positions))
        .collect();
    let Some(baseline) = summaries.first() else {
        return AblationReport {
            baseline_arm: String::new(),
            arms: Vec::new(),
            comparisons: Vec::new(),
        };
    };
    let comparisons: Vec<AblationMatchSummary> = summaries
        .iter()
        .skip(1)
        .map(|candidate| compare_arms(baseline, candidate))
        .collect();

    AblationReport {
        baseline_arm: baseline.arm_name.clone(),
        arms: summaries,
        comparisons,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_search_budget_targets_ten_second_move_limit() {
        let budget = SearchBudget::default();
        assert_eq!(budget.time_budget_ms, 10_000);
        assert_eq!(budget.soft_stop_margin_ms, 100);
        assert_eq!(budget.effective_search_budget_ms(), 9_900);
        assert!(budget.is_within_budget(10_000));
        assert!(budget.is_within_budget(10_100));
        assert!(!budget.is_within_budget(10_101));

        let spec = budget.to_decision_budget_spec();
        assert_eq!(spec.limit(), Duration::from_millis(10_000));
        assert_eq!(spec.reserve(), Duration::from_millis(100));
    }

    #[test]
    fn puct_ablation_config_maps_fields_and_produces_distinct_ids() {
        let baseline = PuctAblationConfig::default();
        let puct = baseline.to_puct_config(64);
        assert_eq!(puct.simulations, 64);
        assert_eq!(puct.leaf_mode, LeafMode::Terminal);
        assert_eq!(puct.root_candidate_limit, 0);
        assert!((puct.final_prior_weight - 0.0).abs() < 1e-9);

        let widened = PuctAblationConfig {
            c_puct: 2.25,
            prior_temperature: 3.0,
            dirichlet_alpha: 0.4,
            dirichlet_epsilon: 0.25,
            value_weight: 0.75,
            progressive_widening: true,
            progressive_widening_limit: 4,
            use_terminal_rollout: false,
            ..baseline
        };
        let widened_puct = widened.to_puct_config(32);
        assert_eq!(widened_puct.simulations, 32);
        assert_eq!(widened_puct.leaf_mode, LeafMode::Heuristic);
        assert_eq!(widened_puct.root_candidate_limit, 4);
        assert!((widened_puct.final_prior_weight - 0.25).abs() < 1e-9);
        assert_ne!(baseline.config_id(), widened.config_id());
    }

    #[test]
    fn dirichlet_noise_is_deterministic_and_preserves_simplex() {
        let priors = [0.5, 0.3, 0.2];
        let mut rng_a = ChaCha8Rng::seed_from_u64(167);
        let mut rng_b = ChaCha8Rng::seed_from_u64(167);

        let no_noise = apply_dirichlet_noise(&priors, 0.3, 0.0, &mut rng_a);
        for (a, b) in no_noise.iter().zip(priors.iter()) {
            assert!((a - b).abs() < 1e-9);
        }

        let mixed_a = apply_dirichlet_noise(&priors, 0.3, 0.25, &mut rng_a);
        let mixed_b = apply_dirichlet_noise(&priors, 0.3, 0.25, &mut rng_b);
        assert_eq!(mixed_a.len(), priors.len());
        let sum: f64 = mixed_a.iter().sum();
        assert!((sum - 1.0).abs() < 1e-9);
        for (a, b) in mixed_a.iter().zip(mixed_b.iter()) {
            assert!((*a - *b).abs() < 1e-12);
            assert!(*a >= 0.0);
        }
    }

    #[test]
    fn simulation_capped_ablation_matrix_is_fast_and_reproducible() {
        let positions = build_deterministic_positions(4, &[101, 202], 2);
        assert_eq!(positions.len(), 2);

        let budget = SearchBudget::simulation_capped(16, 777);
        let arm_base = AblationArm::new("baseline", budget, PuctAblationConfig::fast_heuristic());
        let arm_clone = AblationArm::new("clone", budget, PuctAblationConfig::fast_heuristic());
        let arm_pw = AblationArm::new(
            "pw_high_c",
            budget,
            PuctAblationConfig {
                c_puct: 2.5,
                progressive_widening: true,
                progressive_widening_limit: 4,
                value_weight: 0.8,
                ..PuctAblationConfig::fast_heuristic()
            },
        );

        let report = run_ablation_matrix(&[arm_base, arm_clone, arm_pw], &positions);
        assert_eq!(report.baseline_arm, "baseline");
        assert_eq!(report.arms.len(), 3);
        assert_eq!(report.comparisons.len(), 2);

        // Identical config + identical seed must achieve 100% top-action agreement and 0 delta.
        let same_cmp = &report.comparisons[0];
        assert_eq!(same_cmp.candidate_arm, "clone");
        assert_eq!(same_cmp.positions_compared, 2);
        assert!((same_cmp.top_action_agreement_rate - 1.0).abs() < 1e-9);
        assert!(same_cmp.score_delta.abs() < 1e-9);
        assert!(same_cmp.win_rate_delta.abs() < 1e-9);

        // Candidate arm runs cleanly and produces finite metrics.
        let pw_summary = &report.arms[2];
        assert_eq!(pw_summary.positions_evaluated, 2);
        assert!(pw_summary.total_simulations > 0);
        assert!(pw_summary.simulations_per_sec.is_finite());
        assert!((pw_summary.budget_adherence_rate - 1.0).abs() < 1e-9);
    }

    #[test]
    fn time_budgeted_ablation_arm_respects_tight_wall_clock_budget() {
        let positions = build_deterministic_positions(4, &[303], 0);
        // Use a 20ms budget with 10ms soft-stop margin and 16-simulation cap
        // (heuristic leaves, depth 1) so the test exercises time-budgeted search
        // while completing in a few milliseconds.
        let budget = SearchBudget::new(20, 16, 10, 909);
        let arm = AblationArm::new(
            "timed_20ms",
            budget,
            PuctAblationConfig {
                tree_depth: 1,
                ..PuctAblationConfig::fast_heuristic()
            },
        );

        let summary = evaluate_arm(&arm, &positions);
        assert_eq!(summary.positions_evaluated, 1);
        assert!(summary.simulations_per_sec.is_finite());
        assert!(summary.decisions[0].within_budget);
    }
}

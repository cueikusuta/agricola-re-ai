//! Seed-paired, seat-balanced M2 policy benchmarking.
use crate::cards::CardSet;
use crate::model::{Config, Game, Observation, Space};
use crate::policy::{play_to_end, CardChoiceDetails, SimpleDetails, SpacePolicy};
use crate::score::standings_with_cards;
use rand_chacha::ChaCha8Rng;
use serde::Serialize;

pub struct SeatPolicies<'a> {
    pub seats: [&'a dyn SpacePolicy; 2],
}

impl SpacePolicy for SeatPolicies<'_> {
    fn select(&self, obs: &Observation, legal: &[Space], rng: &mut ChaCha8Rng) -> Option<Space> {
        self.seats.get(obs.player_id)?.select(obs, legal, rng)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MatchSummary {
    pub seeds: usize,
    pub games: usize,
    pub additional_action_space_enabled: bool,
    pub left_wins: usize,
    pub right_wins: usize,
    pub ties: usize,
    pub left_mean_score: f64,
    pub right_mean_score: f64,
    pub left_mean_margin: f64,
    pub left_win_rate: f64,
}

/// Each seed is played twice, with both policy seat assignments.
/// A tie uses the engine's resource tiebreaker; equal ranks count as a draw.
/// The public Observation is the only input forwarded to either AI.
pub fn compare_policies(
    left: &dyn SpacePolicy,
    right: &dyn SpacePolicy,
    seeds: usize,
    first_seed: u64,
    additional_action_space_enabled: bool,
) -> Result<MatchSummary, String> {
    compare_policies_in_mode(
        left,
        right,
        seeds,
        first_seed,
        additional_action_space_enabled,
        None,
    )
}

/// Same paired seats and fixed seeds as M2, with the supplied implemented
/// cards. Both players are controlled using Observation, not private Game.
pub fn compare_policies_with_cards(
    left: &dyn SpacePolicy,
    right: &dyn SpacePolicy,
    seeds: usize,
    first_seed: u64,
    additional_action_space_enabled: bool,
    card_set: &CardSet,
) -> Result<MatchSummary, String> {
    compare_policies_in_mode(
        left,
        right,
        seeds,
        first_seed,
        additional_action_space_enabled,
        Some(card_set),
    )
}

fn compare_policies_in_mode(
    left: &dyn SpacePolicy,
    right: &dyn SpacePolicy,
    seeds: usize,
    first_seed: u64,
    additional_action_space_enabled: bool,
    card_set: Option<&CardSet>,
) -> Result<MatchSummary, String> {
    if seeds == 0 {
        return Err("benchmark needs at least one seed".into());
    }
    if let Some(set) = card_set {
        set.validate(2)?;
    }
    let mut left_wins = 0usize;
    let mut right_wins = 0usize;
    let mut ties = 0usize;
    let mut sum_left = 0i64;
    let mut sum_right = 0i64;
    for n in 0..seeds {
        for swapped in [false, true] {
            let config = Config {
                players: 2,
                seed: first_seed.wrapping_add(n as u64),
                additional_action_space_enabled,
            };
            let mut game = if let Some(set) = card_set {
                Game::with_cards(config, set.clone())?
            } else {
                Game::new(config)
            };
            let seats = if swapped {
                SeatPolicies {
                    seats: [right, left],
                }
            } else {
                SeatPolicies {
                    seats: [left, right],
                }
            };
            if card_set.is_some() {
                play_to_end(&mut game, &seats, &CardChoiceDetails)?;
            } else {
                play_to_end(&mut game, &seats, &SimpleDetails)?;
            }
            let result = standings_with_cards(&game.public.players, &game.card_set);
            let left_id = usize::from(swapped);
            let right_id = 1 - left_id;
            sum_left += i64::from(result.scores[left_id].total);
            sum_right += i64::from(result.scores[right_id].total);
            match result.rank[left_id].cmp(&result.rank[right_id]) {
                std::cmp::Ordering::Less => left_wins += 1,
                std::cmp::Ordering::Greater => right_wins += 1,
                std::cmp::Ordering::Equal => ties += 1,
            }
        }
    }
    let games = 2 * seeds;
    let denominator = games as f64;
    Ok(MatchSummary {
        seeds,
        games,
        additional_action_space_enabled,
        left_wins,
        right_wins,
        ties,
        left_mean_score: sum_left as f64 / denominator,
        right_mean_score: sum_right as f64 / denominator,
        left_mean_margin: (sum_left - sum_right) as f64 / denominator,
        left_win_rate: (left_wins as f64 + ties as f64 * 0.5) / denominator,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::verified_basic_card_set;
    use crate::evaluation::EvaluationPolicy;
    use crate::policy::GreedyPolicy;

    #[test]
    fn card_matches_are_seat_balanced_seeded_and_keep_margin_separate() {
        let set = verified_basic_card_set(2).unwrap();
        let run = || {
            compare_policies_with_cards(&EvaluationPolicy, &GreedyPolicy, 1, 901, false, &set)
                .unwrap()
        };
        let first = run();
        assert_eq!(first, run());
        assert_eq!(first.games, 2);
        assert_eq!(first.left_wins + first.right_wins + first.ties, 2);
        assert_eq!(
            first.left_mean_margin,
            first.left_mean_score - first.right_mean_score
        );
    }

    #[test]
    fn card_mcts_finishes_a_seat_swapped_benchmark() {
        use crate::evaluation::{DetailAwareEvaluationPolicy, WeightedEvaluationPolicy};
        use crate::mcts::MctsPolicy;
        use crate::policy::CardChoiceDetails;

        let set = verified_basic_card_set(2).unwrap();
        let details = CardChoiceDetails;
        let baseline = DetailAwareEvaluationPolicy {
            weights: WeightedEvaluationPolicy {
                prior_weight: 0.5,
                state_weight: 2.0,
            },
            details: &details,
        };
        let mcts = MctsPolicy {
            simulations: 2,
            tree_depth: 2,
        };
        let summary = compare_policies_with_cards(&mcts, &baseline, 1, 901, false, &set).unwrap();
        assert_eq!(summary.games, 2);
        assert_eq!(summary.left_wins + summary.right_wins + summary.ties, 2);
        assert!((0.0..=1.0).contains(&summary.left_win_rate));
        assert!(summary.left_mean_margin.is_finite());
    }

    #[test]
    fn invalid_or_empty_benchmark_is_rejected() {
        let set = verified_basic_card_set(2).unwrap();
        assert!(
            compare_policies_with_cards(&EvaluationPolicy, &GreedyPolicy, 0, 0, false, &set,)
                .is_err()
        );
    }

    /// Reproduces the pending-decision stop reported by the `--benchmark-cards 10 --seed 901`
    /// benchmark (GitHub Actions run 50266816628, HEAD a494ae173104beb6d173519939eab45737fa3911):
    /// the Fencing action pauses on a pending decision that has no headless default, so the
    /// one-shot `apply` path returns "apply cannot represent an interrupt" and the whole
    /// benchmark aborts with an error instead of finishing.
    ///
    /// This is an intentional reproduction, NOT a fix: the pending-decision resume handling
    /// belongs to the split-2/2 card (旧Issue #2124). Do not weaken the assertions or the
    /// benchmark; do not "fix" the underlying Fencing pending decision here.
    ///
    /// Investigation conclusion (see docs/benchmark-pending-decision-repro-2026-12-19.md):
    /// the resume path is `apply_with_plans` + `Game::resolve_pending_and_resume(PendingResolution::...)`
    /// with a legal resolution for the paused kind. The one-shot path is a transaction that
    /// cannot represent the pause, so it rejects instead of resuming. An unbounded resume loop
    /// is prevented by the DEFAULT_EVENT_BUDGET convergence check (`for _ in 0..DEFAULT_EVENT_BUDGET`,
    /// surfacing as `"policy action did not converge"` or the "cannot represent an interrupt" error),
    /// and only a decision with a legal `headless_default_resolution()` may be auto-answered on
    /// the one-shot path. Decisions that genuinely need a player choice (payment selection,
    /// trigger order, animal placement, custom fence-build exchanges without a headless default)
    /// must keep the interrupt contract so the interactive path pauses.
    ///
    /// Reference: Godot Engine's explicit pause state + clean resume
    /// (https://docs.godotengine.org/en/latest/tutorials/scripting/pausing_games.html) and the
    /// bluesky RunEngine checkpoint/resume semantics
    /// (https://blueskyproject.io/bluesky/v1.13.0a4/state-machine.html).
    /// Adopted: explicit pause/resume boundary and a bounded resume loop. Not adopted: no
    /// checkpoint replay-based resume or sub-action timed interruption in this workload.
    #[test]
    fn benchmark_cards_seed_901_stops_on_fencing_pending_decision() {
        let set = crate::cards::card_set_for_game(2, true);
        let result = compare_policies_with_cards(
            &EvaluationPolicy,
            &GreedyPolicy,
            10,
            901,
            false,
            &set,
        );
        let err = result.expect_err(
            "benchmark with the full implemented card set must abort on the pending decision",
        );
        assert!(
            err.contains("Fencing"),
            "expected the Fencing action failure, got: {err}"
        );
        assert!(
            err.contains("cannot represent an interrupt")
                || err.contains("needs a player decision"),
            "expected the pending-decision interrupt contract, got: {err}"
        );
    }
}

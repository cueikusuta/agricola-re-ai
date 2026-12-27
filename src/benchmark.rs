//! Seed-paired, seat-balanced M2 policy benchmarking.
use crate::cards::CardSet;
use crate::model::{Config, Game, Observation, Space};
use crate::policy::{play_to_end, CardChoiceDetails, SimpleDetails, SpacePolicy};
use crate::score::standings_for_game;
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
            let result = standings_for_game(&game).map_err(|error| error.to_string())?;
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

    /// Pins the m7 benchmark wave (`--benchmark-cards 10 --seed 901`, the exact
    /// configuration `ci.yml` runs as the m7-off wave) against the
    /// pending-decision interrupt contract, using the same policy pair the CLI
    /// runs ("eval" left seat = `DetailAwareEvaluationPolicy` with
    /// `CardChoiceDetails`, right seat = `GreedyPolicy`).
    ///
    /// Evidence history (full chain in
    /// docs/benchmark-pending-decision-repro-2026-12-19.md): the one-shot
    /// `apply` path cannot represent a paused action — an action that stops on
    /// a pending decision without a headless default (reported for Fencing)
    /// aborts the whole benchmark with "apply cannot represent an interrupt".
    /// That abort was observed only on the arena branch run 50266816628
    /// (HEAD a494ae173104beb6d173519939eab45737fa3911), whose unmerged refactor
    /// commits (d463495f8, 26c4877a9) never reached main. On main the same
    /// command completes: main's m7-off wave is green (run 50544712273 at
    /// 732161934, after this PR's base; run 51217403700 at ae14d1bbe), and PR
    /// CI run 51214046910 printed the completed MatchSummary (20 games, eval
    /// seat 20 wins) for the first version of this pin.
    ///
    /// This test therefore asserts the verified main behaviour: the benchmark
    /// finishes all 20 games. A future change that makes an action pause on a
    /// pending decision in this configuration surfaces here as an `Err` and
    /// fails CI loudly, keeping the contract (one-shot `apply` rejects,
    /// `apply_with_plans` + `Game::resolve_pending_and_resume(PendingResolution::...)`
    /// resumes, bounded by the DEFAULT_EVENT_BUDGET convergence check)
    /// observable at the benchmark level. Scores stay structural invariants:
    /// the set is the full implemented dealing pool, which grows with every
    /// newly implemented card, so exact trajectories are not stable across
    /// main. The resume handling itself remains the split-2/2 scope
    /// (旧Issue #2124); card effects, card specs and the benchmark scoring are
    /// not modified here.
    ///
    /// Reference: Godot Engine's explicit pause state + clean resume
    /// (https://docs.godotengine.org/en/latest/tutorials/scripting/pausing_games.html) and the
    /// bluesky RunEngine checkpoint/resume semantics
    /// (https://blueskyproject.io/bluesky/v1.13.0a4/state-machine.html).
    /// Adopted: explicit pause/resume boundary and a bounded resume loop. Not adopted: no
    /// checkpoint replay-based resume or sub-action timed interruption in this workload.
    #[test]
    fn benchmark_cards_seed_901_completes_without_pending_decision_abort() {
        let set = crate::cards::card_set_for_game(2, true);
        let details = CardChoiceDetails;
        let evaluation = crate::evaluation::DetailAwareEvaluationPolicy {
            weights: crate::evaluation::WeightedEvaluationPolicy {
                prior_weight: 0.5,
                state_weight: 2.0,
            },
            details: &details,
        };
        let summary = compare_policies_with_cards(&evaluation, &GreedyPolicy, 10, 901, false, &set)
            .expect("m7 benchmark with the full implemented card set must finish");
        assert_eq!(summary.seeds, 10);
        assert_eq!(summary.games, 20);
        assert!(!summary.additional_action_space_enabled);
        assert_eq!(summary.left_wins + summary.right_wins + summary.ties, 20);
        assert!(summary.left_mean_score.is_finite());
        assert!(summary.right_mean_score.is_finite());
        assert!(summary.left_mean_margin.is_finite());
        assert!((0.0..=1.0).contains(&summary.left_win_rate));
        assert!(
            (summary.left_mean_score - summary.right_mean_score - summary.left_mean_margin).abs()
                < 1e-9
        );
    }
}

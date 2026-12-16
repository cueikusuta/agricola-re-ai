//! Shared foundation for bureaucrat/overseer family cards (#576).
//!
//! Covers:
//! - Immediate resource gain scaled by unstarted rounds remaining (`14 - current_round`)
//! - All-player end-game scoring bonuses (explicitly evaluated for every player, not just owner):
//!   - Threshold-condition bonuses (e.g. A136/C135)
//!   - Most-comparison bonuses (e.g. B136/C136/D135/D136/E135/E136) with explicit tie and all-zero policies

use serde::{Deserialize, Serialize};

/// Total rounds in a standard Agricola Revised Edition game.
pub const TOTAL_GAME_ROUNDS: u8 = 14;

/// Returns the number of rounds that have not yet started when a card is played in `current_round` (1..=14).
pub const fn unstarted_rounds_remaining(current_round: u8) -> u8 {
    TOTAL_GAME_ROUNDS.saturating_sub(current_round)
}

/// Computes immediate wood (or resource) gained from unstarted rounds remaining:
/// `min(unstarted_rounds / divisor, cap)` (returns 0 if `divisor == 0`).
pub const fn resource_from_unstarted_rounds(
    current_round: u8,
    divisor: u8,
    cap: Option<u32>,
) -> u32 {
    if divisor == 0 {
        return 0;
    }
    let raw = (unstarted_rounds_remaining(current_round) / divisor) as u32;
    match cap {
        Some(limit) if raw > limit => limit,
        _ => raw,
    }
}

/// How ties for the highest metric value are handled in most-comparison end-game bonuses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TiePolicy {
    /// Every player tied for the maximum receives the bonus.
    AllTiedWinners,
    /// Nobody receives the bonus if two or more players tie for the maximum.
    NoOneOnTie,
}

/// Whether a maximum value of 0 can still win a most-comparison end-game bonus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ZeroPolicy {
    /// Winners must have metric >= 1 (if all players have 0, nobody scores).
    RequirePositive,
    /// Even a maximum of 0 is eligible to score.
    AllowZero,
}

/// All-player end-game bonus rule for bureaucrat/overseer family cards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AllPlayerBonusRule {
    /// Every player meeting `metric >= min_threshold` scores `bonus_vp` (e.g. A136/C135).
    AtLeastThreshold { min_threshold: u32, bonus_vp: i32 },
    /// Player(s) with the highest metric score `bonus_vp` subject to `tie_policy` & `zero_policy`
    /// (e.g. B136/C136/D135/D136/E135/E136).
    MostComparison {
        bonus_vp: i32,
        tie_policy: TiePolicy,
        zero_policy: ZeroPolicy,
    },
}

/// Evaluates an all-player end-game bonus rule over `player_metrics` (one entry per player).
/// Returns a `Vec<i32>` of bonus VP of the same length as `player_metrics`.
pub fn evaluate_all_player_bonus(rule: AllPlayerBonusRule, player_metrics: &[u32]) -> Vec<i32> {
    if player_metrics.is_empty() {
        return Vec::new();
    }
    match rule {
        AllPlayerBonusRule::AtLeastThreshold {
            min_threshold,
            bonus_vp,
        } => player_metrics
            .iter()
            .map(|&m| if m >= min_threshold { bonus_vp } else { 0 })
            .collect(),
        AllPlayerBonusRule::MostComparison {
            bonus_vp,
            tie_policy,
            zero_policy,
        } => {
            let max_val = *player_metrics.iter().max().expect("non-empty metrics");
            if max_val == 0 && zero_policy == ZeroPolicy::RequirePositive {
                return vec![0; player_metrics.len()];
            }
            let winner_count = player_metrics.iter().filter(|&&m| m == max_val).count();
            if winner_count > 1 && tie_policy == TiePolicy::NoOneOnTie {
                return vec![0; player_metrics.len()];
            }
            player_metrics
                .iter()
                .map(|&m| if m == max_val { bonus_vp } else { 0 })
                .collect()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unstarted_rounds_and_resource_scaling() {
        assert_eq!(unstarted_rounds_remaining(1), 13);
        assert_eq!(unstarted_rounds_remaining(7), 7);
        assert_eq!(unstarted_rounds_remaining(14), 0);
        assert_eq!(unstarted_rounds_remaining(20), 0);

        assert_eq!(resource_from_unstarted_rounds(1, 2, None), 6);
        assert_eq!(resource_from_unstarted_rounds(1, 2, Some(4)), 4);
        assert_eq!(resource_from_unstarted_rounds(14, 1, None), 0);
        assert_eq!(resource_from_unstarted_rounds(5, 0, None), 0);
    }

    #[test]
    fn threshold_bonus_applies_to_all_players() {
        let rule = AllPlayerBonusRule::AtLeastThreshold {
            min_threshold: 3,
            bonus_vp: 2,
        };
        let scores = evaluate_all_player_bonus(rule, &[2, 3, 5, 0]);
        assert_eq!(scores, vec![0, 2, 2, 0]);
    }

    #[test]
    fn most_comparison_handles_unique_tie_and_all_zero() {
        let shared_tie = AllPlayerBonusRule::MostComparison {
            bonus_vp: 3,
            tie_policy: TiePolicy::AllTiedWinners,
            zero_policy: ZeroPolicy::RequirePositive,
        };
        // Unique winner (non-owner player 2)
        assert_eq!(
            evaluate_all_player_bonus(shared_tie, &[1, 2, 4, 3]),
            vec![0, 0, 3, 0]
        );
        // Tie for highest -> both tied players score
        assert_eq!(
            evaluate_all_player_bonus(shared_tie, &[4, 2, 4, 1]),
            vec![3, 0, 3, 0]
        );
        // All zero with RequirePositive -> nobody scores
        assert_eq!(
            evaluate_all_player_bonus(shared_tie, &[0, 0, 0, 0]),
            vec![0, 0, 0, 0]
        );

        let no_tie = AllPlayerBonusRule::MostComparison {
            bonus_vp: 3,
            tie_policy: TiePolicy::NoOneOnTie,
            zero_policy: ZeroPolicy::RequirePositive,
        };
        assert_eq!(
            evaluate_all_player_bonus(no_tie, &[4, 2, 4, 1]),
            vec![0, 0, 0, 0]
        );

        let allow_zero = AllPlayerBonusRule::MostComparison {
            bonus_vp: 1,
            tie_policy: TiePolicy::AllTiedWinners,
            zero_policy: ZeroPolicy::AllowZero,
        };
        assert_eq!(
            evaluate_all_player_bonus(allow_zero, &[0, 0, 0]),
            vec![1, 1, 1]
        );
    }
}

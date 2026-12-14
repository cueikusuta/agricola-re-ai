//! Shared foundation for action-space-use conditional triggers (#578).
//!
//! Captures pre-placement vs post-gain accumulation counts, worker ordinal within a round,
//! prior spaces used in the same round, adjacent board-space occupancy, B161's skipped
//! available >=5 accumulation check, tiered accumulation thresholds (A103/D110), and
//! E140's strictly-next-round-only timed trigger window.

use crate::model::Space;
use serde::{Deserialize, Serialize};

/// Distinguishes pre-placement checks (e.g. C158/C154/E055) from post-gain checks (e.g. C058/D164).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TriggerTiming {
    PrePlacement,
    PostGain,
}

/// Snapshot of an action-space placement event used to evaluate conditional triggers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionSpaceUseContext {
    pub round: u8,
    pub space: Space,
    /// Amount accumulated on `space` immediately before the worker is placed.
    pub pre_placement_accumulated: u32,
    /// Amount actually gained from `space` after placement/resolution.
    pub post_gain_received: u32,
    /// 1-based ordinal of this player's worker in the current round (1 = first worker).
    pub worker_index_in_round: u8,
    /// Whether this is this player's last worker in the current round.
    pub is_last_worker_in_round: bool,
    /// Action spaces already used by this player earlier in the same round.
    pub prior_spaces_used_this_round: Vec<Space>,
    /// Board spaces adjacent to `space` that are currently occupied.
    pub adjacent_occupied_spaces: Vec<Space>,
    /// Available (unoccupied) accumulation spaces and their pre-placement counts
    /// immediately before this worker was placed (used by B161).
    pub available_accumulations: Vec<(Space, u32)>,
}

/// Timed trigger active exclusively in the single round immediately following `played_round` (E140).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NextRoundOnlyTrigger {
    pub played_round: u8,
}

impl NextRoundOnlyTrigger {
    pub const fn new(played_round: u8) -> Self {
        Self { played_round }
    }

    /// Returns true only in `played_round + 1` (and never beyond round 14).
    pub const fn is_active_in_round(self, current_round: u8) -> bool {
        let target = self.played_round.saturating_add(1);
        target <= 14 && current_round == target
    }
}

/// Predicate evaluated on an `ActionSpaceUseContext`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActionSpaceCondition {
    /// Checks accumulated count before placement (`>= min_amount`).
    PreAccumulatedAtLeast(u32),
    /// Checks accumulated count before placement (`== exact_amount`).
    PreAccumulatedExact(u32),
    /// Checks gained amount after placement (`>= min_amount`).
    PostGainAtLeast(u32),
    /// Checks 1-based worker ordinal in the current round.
    WorkerIndexEquals(u8),
    /// Checks whether this is the player's last worker in the round.
    IsLastWorker,
    /// Checks whether the player already used `space` earlier in this round.
    PriorSpaceUsedThisRound(Space),
    /// Checks whether a space adjacent to the chosen space is currently occupied.
    AdjacentSpaceOccupied(Space),
    /// B161: An unoccupied accumulation space with `>= threshold` existed, and the player chose a different space.
    SkippedAvailableAccumulationAtLeast(u32),
    /// E140: Active only in the single round immediately after `played_round`.
    NextRoundOnly(NextRoundOnlyTrigger),
}

/// Evaluates whether `condition` holds for `ctx`.
pub fn evaluate_condition(ctx: &ActionSpaceUseContext, condition: ActionSpaceCondition) -> bool {
    match condition {
        ActionSpaceCondition::PreAccumulatedAtLeast(min_amount) => {
            ctx.pre_placement_accumulated >= min_amount
        }
        ActionSpaceCondition::PreAccumulatedExact(exact) => ctx.pre_placement_accumulated == exact,
        ActionSpaceCondition::PostGainAtLeast(min_amount) => ctx.post_gain_received >= min_amount,
        ActionSpaceCondition::WorkerIndexEquals(idx) => ctx.worker_index_in_round == idx,
        ActionSpaceCondition::IsLastWorker => ctx.is_last_worker_in_round,
        ActionSpaceCondition::PriorSpaceUsedThisRound(space) => {
            ctx.prior_spaces_used_this_round.contains(&space)
        }
        ActionSpaceCondition::AdjacentSpaceOccupied(space) => {
            ctx.adjacent_occupied_spaces.contains(&space)
        }
        ActionSpaceCondition::SkippedAvailableAccumulationAtLeast(threshold) => {
            skipped_available_accumulation(ctx, threshold)
        }
        ActionSpaceCondition::NextRoundOnly(trigger) => trigger.is_active_in_round(ctx.round),
    }
}

/// Returns true if an unoccupied accumulation space with at least `threshold` goods
/// was available before placement, and the player chose a different space (B161).
pub fn skipped_available_accumulation(ctx: &ActionSpaceUseContext, threshold: u32) -> bool {
    ctx.available_accumulations
        .iter()
        .any(|&(space, amount)| space != ctx.space && amount >= threshold)
}

/// A threshold tier mapping a minimum count to a reward value (e.g. A103 / D110).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccumulationTier {
    pub min_amount: u32,
    pub reward_amount: u32,
}

/// Mode for resolving tiered thresholds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TierMatchMode {
    /// Grant only the single highest tier whose `min_amount <= observed`.
    HighestOnly,
    /// Sum rewards of all tiers whose `min_amount <= observed`.
    Cumulative,
}

/// Evaluates tiered accumulation thresholds against either pre-placement or post-gain count.
pub fn evaluate_tiered_reward(
    ctx: &ActionSpaceUseContext,
    timing: TriggerTiming,
    tiers: &[AccumulationTier],
    mode: TierMatchMode,
) -> u32 {
    let observed = match timing {
        TriggerTiming::PrePlacement => ctx.pre_placement_accumulated,
        TriggerTiming::PostGain => ctx.post_gain_received,
    };
    match mode {
        TierMatchMode::HighestOnly => tiers
            .iter()
            .filter(|tier| observed >= tier.min_amount)
            .max_by_key(|tier| tier.min_amount)
            .map_or(0, |tier| tier.reward_amount),
        TierMatchMode::Cumulative => tiers
            .iter()
            .filter(|tier| observed >= tier.min_amount)
            .map(|tier| tier.reward_amount)
            .sum(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_context() -> ActionSpaceUseContext {
        ActionSpaceUseContext {
            round: 5,
            space: Space::Fishing,
            pre_placement_accumulated: 2,
            post_gain_received: 3,
            worker_index_in_round: 2,
            is_last_worker_in_round: true,
            prior_spaces_used_this_round: vec![Space::Forest],
            adjacent_occupied_spaces: vec![Space::ReedBank],
            available_accumulations: vec![
                (Space::Fishing, 2),
                (Space::ClayPit, 5),
                (Space::Forest, 3),
            ],
        }
    }

    #[test]
    fn pre_placement_vs_post_gain_boundary_checks() {
        let ctx = sample_context();
        assert!(evaluate_condition(
            &ctx,
            ActionSpaceCondition::PreAccumulatedExact(2)
        ));
        assert!(!evaluate_condition(
            &ctx,
            ActionSpaceCondition::PreAccumulatedAtLeast(3)
        ));
        assert!(evaluate_condition(
            &ctx,
            ActionSpaceCondition::PostGainAtLeast(3)
        ));
        assert!(!evaluate_condition(
            &ctx,
            ActionSpaceCondition::PostGainAtLeast(4)
        ));
    }

    #[test]
    fn b161_skipped_available_five_plus_accumulation() {
        let mut ctx = sample_context();
        // ClayPit had 5 and was unoccupied, player chose Fishing -> triggers.
        assert!(evaluate_condition(
            &ctx,
            ActionSpaceCondition::SkippedAvailableAccumulationAtLeast(5)
        ));

        // If player actually chose ClayPit (the only >=5 space), B161 does not trigger.
        ctx.space = Space::ClayPit;
        assert!(!evaluate_condition(
            &ctx,
            ActionSpaceCondition::SkippedAvailableAccumulationAtLeast(5)
        ));

        // If no space has >=5, does not trigger.
        ctx.space = Space::Fishing;
        ctx.available_accumulations = vec![(Space::Fishing, 2), (Space::ClayPit, 4)];
        assert!(!evaluate_condition(
            &ctx,
            ActionSpaceCondition::SkippedAvailableAccumulationAtLeast(5)
        ));
    }

    #[test]
    fn e140_next_round_only_trigger_lifecycle() {
        let trigger = NextRoundOnlyTrigger::new(4);
        assert!(!trigger.is_active_in_round(4));
        assert!(trigger.is_active_in_round(5));
        assert!(!trigger.is_active_in_round(6));

        let round_14_trigger = NextRoundOnlyTrigger::new(14);
        assert!(!round_14_trigger.is_active_in_round(14));
        assert!(!round_14_trigger.is_active_in_round(15));

        let ctx = sample_context(); // round 5
        assert!(evaluate_condition(
            &ctx,
            ActionSpaceCondition::NextRoundOnly(trigger)
        ));
    }

    #[test]
    fn worker_order_prior_space_and_adjacent_space() {
        let ctx = sample_context();
        assert!(evaluate_condition(
            &ctx,
            ActionSpaceCondition::WorkerIndexEquals(2)
        ));
        assert!(!evaluate_condition(
            &ctx,
            ActionSpaceCondition::WorkerIndexEquals(1)
        ));
        assert!(evaluate_condition(&ctx, ActionSpaceCondition::IsLastWorker));
        assert!(evaluate_condition(
            &ctx,
            ActionSpaceCondition::PriorSpaceUsedThisRound(Space::Forest)
        ));
        assert!(!evaluate_condition(
            &ctx,
            ActionSpaceCondition::PriorSpaceUsedThisRound(Space::DayLaborer)
        ));
        assert!(evaluate_condition(
            &ctx,
            ActionSpaceCondition::AdjacentSpaceOccupied(Space::ReedBank)
        ));
    }

    #[test]
    fn tiered_accumulation_rewards_boundary_values() {
        let tiers = [
            AccumulationTier {
                min_amount: 1,
                reward_amount: 1,
            },
            AccumulationTier {
                min_amount: 2,
                reward_amount: 2,
            },
            AccumulationTier {
                min_amount: 3,
                reward_amount: 3,
            },
        ];

        let mut ctx = sample_context();
        ctx.pre_placement_accumulated = 0;
        assert_eq!(
            evaluate_tiered_reward(
                &ctx,
                TriggerTiming::PrePlacement,
                &tiers,
                TierMatchMode::HighestOnly
            ),
            0
        );
        assert_eq!(
            evaluate_tiered_reward(
                &ctx,
                TriggerTiming::PrePlacement,
                &tiers,
                TierMatchMode::Cumulative
            ),
            0
        );

        ctx.pre_placement_accumulated = 2;
        assert_eq!(
            evaluate_tiered_reward(
                &ctx,
                TriggerTiming::PrePlacement,
                &tiers,
                TierMatchMode::HighestOnly
            ),
            2
        );
        assert_eq!(
            evaluate_tiered_reward(
                &ctx,
                TriggerTiming::PrePlacement,
                &tiers,
                TierMatchMode::Cumulative
            ),
            3
        );

        // PostGain is 3 -> hits top tier.
        assert_eq!(
            evaluate_tiered_reward(
                &ctx,
                TriggerTiming::PostGain,
                &tiers,
                TierMatchMode::HighestOnly
            ),
            3
        );
        assert_eq!(
            evaluate_tiered_reward(
                &ctx,
                TriggerTiming::PostGain,
                &tiers,
                TierMatchMode::Cumulative
            ),
            6
        );
    }
}

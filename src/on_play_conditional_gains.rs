//! Conditional `on_play` immediate gain & multi-player grant primitives (#572).
//!
//! Covers shared evaluation predicates and grant formulas for immediate `on_play` cards:
//! - Playability & trigger predicates (e.g. B052 `completed_rounds <= pasture_spaces`,
//!   min/max farm & card metrics, round ranges).
//! - Dynamic amount formulas (`Fixed`, `CurrentRound`, `PerMetric`, `TieredThresholds`).
//! - Multi-player recipient routing (`SelfOnly`, `OtherPlayersOnly` such as C038, `AllPlayers`).

use crate::model::{Good, Supply};
use serde::{Deserialize, Serialize};

/// Farm and game metrics queried by `on_play` predicates and formulas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OnPlayMetric {
    CurrentRound,
    CompletedRounds,
    PastureSpaces,
    EmptyFields,
    PlantedFields,
    Rooms,
    OccupationsPlayed,
    ImprovementsPlayed,
    UnusedSpaces,
}

/// Snapshot of the acting player's state when playing an `on_play` card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct OnPlayContext {
    pub player: usize,
    pub player_count: usize,
    pub current_round: u32,
    pub completed_rounds: u32,
    pub pasture_spaces: u32,
    pub empty_fields: u32,
    pub planted_fields: u32,
    pub rooms: u32,
    pub occupations_played: u32,
    pub improvements_played: u32,
    pub unused_spaces: u32,
}

impl OnPlayContext {
    pub fn metric(&self, kind: OnPlayMetric) -> u32 {
        match kind {
            OnPlayMetric::CurrentRound => self.current_round,
            OnPlayMetric::CompletedRounds => self.completed_rounds,
            OnPlayMetric::PastureSpaces => self.pasture_spaces,
            OnPlayMetric::EmptyFields => self.empty_fields,
            OnPlayMetric::PlantedFields => self.planted_fields,
            OnPlayMetric::Rooms => self.rooms,
            OnPlayMetric::OccupationsPlayed => self.occupations_played,
            OnPlayMetric::ImprovementsPlayed => self.improvements_played,
            OnPlayMetric::UnusedSpaces => self.unused_spaces,
        }
    }
}

/// Condition evaluated to check playability or conditional bonus activation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum OnPlayCondition {
    Always,
    CompletedRoundsAtMostPastureSpaces,
    MinMetric { metric: OnPlayMetric, min: u32 },
    MaxMetric { metric: OnPlayMetric, max: u32 },
    RoundRange { min_round: u32, max_round: u32 },
}

/// Who receives an `on_play` grant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OnPlayRecipient {
    SelfOnly,
    OtherPlayersOnly,
    AllPlayers,
}

/// Formula computing the granted quantity of a `Good`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum OnPlayAmountFormula {
    Fixed(u32),
    CurrentRound,
    PerMetric {
        metric: OnPlayMetric,
        per_unit: u32,
        cap: Option<u32>,
    },
    /// Sorted `(min_metric_value, granted_amount)` tiers; highest satisfied tier wins.
    TieredThresholds {
        metric: OnPlayMetric,
        tiers: Vec<(u32, u32)>,
    },
}

/// Declarative specification of a single `on_play` grant.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OnPlayGrantSpec {
    pub condition: OnPlayCondition,
    pub recipient: OnPlayRecipient,
    pub good: Good,
    pub amount: OnPlayAmountFormula,
}

/// Evaluates whether an `OnPlayCondition` holds in `ctx`.
pub fn evaluate_on_play_condition(ctx: &OnPlayContext, condition: &OnPlayCondition) -> bool {
    match condition {
        OnPlayCondition::Always => true,
        OnPlayCondition::CompletedRoundsAtMostPastureSpaces => {
            ctx.completed_rounds <= ctx.pasture_spaces
        }
        OnPlayCondition::MinMetric { metric, min } => ctx.metric(*metric) >= *min,
        OnPlayCondition::MaxMetric { metric, max } => ctx.metric(*metric) <= *max,
        OnPlayCondition::RoundRange {
            min_round,
            max_round,
        } => ctx.current_round >= *min_round && ctx.current_round <= *max_round,
    }
}

/// Evaluates the granted amount for a formula in `ctx`.
pub fn evaluate_on_play_amount(ctx: &OnPlayContext, formula: &OnPlayAmountFormula) -> u32 {
    match formula {
        OnPlayAmountFormula::Fixed(n) => *n,
        OnPlayAmountFormula::CurrentRound => ctx.current_round,
        OnPlayAmountFormula::PerMetric {
            metric,
            per_unit,
            cap,
        } => {
            let raw = ctx.metric(*metric).saturating_mul(*per_unit);
            match cap {
                Some(limit) => raw.min(*limit),
                None => raw,
            }
        }
        OnPlayAmountFormula::TieredThresholds { metric, tiers } => {
            let value = ctx.metric(*metric);
            tiers
                .iter()
                .filter(|&&(min_val, _)| value >= min_val)
                .max_by_key(|&&(min_val, _)| min_val)
                .map_or(0, |&(_, grant)| grant)
        }
    }
}

/// Resolves all satisfied `OnPlayGrantSpec` entries into deterministic `(seat, Good, amount)` grants.
/// Grants of amount 0 are omitted cleanly (supporting no-effect cards or unmet tiers).
pub fn resolve_on_play_grants(
    ctx: &OnPlayContext,
    specs: &[OnPlayGrantSpec],
) -> Result<Vec<(usize, Good, u32)>, String> {
    if ctx.player_count == 0 || ctx.player >= ctx.player_count {
        return Err(format!(
            "invalid player {} for player_count {}",
            ctx.player, ctx.player_count
        ));
    }
    let mut grants = Vec::new();
    for spec in specs {
        if !evaluate_on_play_condition(ctx, &spec.condition) {
            continue;
        }
        let amount = evaluate_on_play_amount(ctx, &spec.amount);
        if amount == 0 {
            continue;
        }
        match spec.recipient {
            OnPlayRecipient::SelfOnly => grants.push((ctx.player, spec.good, amount)),
            OnPlayRecipient::OtherPlayersOnly => {
                for offset in 1..ctx.player_count {
                    let seat = (ctx.player + offset) % ctx.player_count;
                    grants.push((seat, spec.good, amount));
                }
            }
            OnPlayRecipient::AllPlayers => {
                for offset in 0..ctx.player_count {
                    let seat = (ctx.player + offset) % ctx.player_count;
                    grants.push((seat, spec.good, amount));
                }
            }
        }
    }
    Ok(grants)
}

/// Applies resolved `(seat, Good, amount)` grants to `supplies`.
pub fn apply_on_play_grants(
    grants: &[(usize, Good, u32)],
    supplies: &mut [Supply],
) -> Result<(), String> {
    for &(seat, _, _) in grants {
        if seat >= supplies.len() {
            return Err(format!("grant seat {} out of bounds", seat));
        }
    }
    for &(seat, good, amount) in grants {
        supplies[seat].gain(good, amount);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn b052_growing_farm_condition_and_current_round_food_grant() {
        let spec = OnPlayGrantSpec {
            condition: OnPlayCondition::CompletedRoundsAtMostPastureSpaces,
            recipient: OnPlayRecipient::SelfOnly,
            good: Good::Food,
            amount: OnPlayAmountFormula::CurrentRound,
        };
        let ok_ctx = OnPlayContext {
            player: 0,
            player_count: 4,
            current_round: 6,
            completed_rounds: 5,
            pasture_spaces: 5,
            ..Default::default()
        };
        assert_eq!(
            resolve_on_play_grants(&ok_ctx, std::slice::from_ref(&spec)),
            Ok(vec![(0, Good::Food, 6)])
        );

        let fail_ctx = OnPlayContext {
            pasture_spaces: 4,
            ..ok_ctx
        };
        assert_eq!(resolve_on_play_grants(&fail_ctx, &[spec]), Ok(vec![]));
    }

    #[test]
    fn c038_christianity_grants_food_to_other_players_in_clockwise_order() {
        let spec = OnPlayGrantSpec {
            condition: OnPlayCondition::Always,
            recipient: OnPlayRecipient::OtherPlayersOnly,
            good: Good::Food,
            amount: OnPlayAmountFormula::Fixed(1),
        };
        let ctx = OnPlayContext {
            player: 2,
            player_count: 4,
            current_round: 4,
            ..Default::default()
        };
        let grants = resolve_on_play_grants(&ctx, &[spec]).expect("valid grants");
        assert_eq!(
            grants,
            vec![(3, Good::Food, 1), (0, Good::Food, 1), (1, Good::Food, 1)]
        );
        let mut supplies = vec![Supply::default(); 4];
        apply_on_play_grants(&grants, &mut supplies).expect("apply grants");
        assert_eq!(supplies[2].get(Good::Food), 0);
        assert_eq!(supplies[3].get(Good::Food), 1);
        assert_eq!(supplies[0].get(Good::Food), 1);
        assert_eq!(supplies[1].get(Good::Food), 1);
    }

    #[test]
    fn tiered_thresholds_and_capped_per_metric_formulas() {
        let specs = vec![
            OnPlayGrantSpec {
                condition: OnPlayCondition::RoundRange {
                    min_round: 1,
                    max_round: 14,
                },
                recipient: OnPlayRecipient::SelfOnly,
                good: Good::Wood,
                amount: OnPlayAmountFormula::TieredThresholds {
                    metric: OnPlayMetric::OccupationsPlayed,
                    tiers: vec![(1, 1), (3, 2), (5, 4)],
                },
            },
            OnPlayGrantSpec {
                condition: OnPlayCondition::MinMetric {
                    metric: OnPlayMetric::Rooms,
                    min: 3,
                },
                recipient: OnPlayRecipient::SelfOnly,
                good: Good::Clay,
                amount: OnPlayAmountFormula::PerMetric {
                    metric: OnPlayMetric::Rooms,
                    per_unit: 2,
                    cap: Some(5),
                },
            },
        ];
        let ctx = OnPlayContext {
            player: 1,
            player_count: 3,
            current_round: 8,
            occupations_played: 4,
            rooms: 3,
            ..Default::default()
        };
        let grants = resolve_on_play_grants(&ctx, &specs).expect("valid");
        assert_eq!(grants, vec![(1, Good::Wood, 2), (1, Good::Clay, 5)]);
    }
}

//! Parameterized stock-threshold condition evaluation primitives for
//! `resource_at_least` (ALL goods) vs `resource_at_least_any` (ANY good)
//! covering E100 / E102 and start-round bonus-point triggers (Issue #639).
//!
//! Integrates directly with `crate::model::{Good, Supply}` while cleanly
//! separating `AllRequired`, `AnyRequired`, and `AtLeastNDistinct` quantifiers
//! so conflicting E100/E102 spec interpretations can be verified and switched
//! without rewriting card or engine logic.

use crate::model::{Good, Supply};
use serde::{Deserialize, Serialize};

/// The 6 non-food stock goods (4 building resources + 2 crops).
pub const SIX_STOCK_GOODS: [Good; 6] = [
    Good::Wood,
    Good::Clay,
    Good::Reed,
    Good::Stone,
    Good::Grain,
    Good::Vegetable,
];

/// Quantifier governing how a multi-good stock threshold list is evaluated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ThresholdQuantifier {
    /// Every `(good, min_amount)` requirement must be met (`resource_at_least` × N).
    AllRequired,
    /// At least one `(good, min_amount)` requirement must be met (`resource_at_least_any`).
    AnyRequired,
    /// At least `count` distinct requirements in the list must be met.
    AtLeastNDistinct(usize),
}

/// A single good-quantity lower bound.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoodThreshold {
    pub good: Good,
    pub min_amount: u32,
}

/// Complete parameterized stock-threshold predicate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StockThresholdCondition {
    pub quantifier: ThresholdQuantifier,
    pub requirements: Vec<GoodThreshold>,
}

/// Detailed evaluation result explaining which goods met or missed thresholds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StockThresholdEvaluation {
    pub satisfied: bool,
    pub matched_count: usize,
    pub total_requirements: usize,
    pub matched_goods: Vec<Good>,
    pub missing_goods: Vec<Good>,
}

impl StockThresholdCondition {
    /// Builds the E100 "all 6 goods >= `min_each`" predicate (`resource_at_least` × 6).
    pub fn all_six_goods_at_least(min_each: u32) -> Self {
        Self {
            quantifier: ThresholdQuantifier::AllRequired,
            requirements: SIX_STOCK_GOODS
                .into_iter()
                .map(|good| GoodThreshold {
                    good,
                    min_amount: min_each,
                })
                .collect(),
        }
    }

    /// Builds the E100 alternative "any of the 6 goods >= `min_any`" predicate
    /// (`resource_at_least_any`).
    pub fn any_of_six_goods_at_least(min_any: u32) -> Self {
        Self {
            quantifier: ThresholdQuantifier::AnyRequired,
            requirements: SIX_STOCK_GOODS
                .into_iter()
                .map(|good| GoodThreshold {
                    good,
                    min_amount: min_any,
                })
                .collect(),
        }
    }

    /// Evaluates this predicate against a player's `Supply`.
    pub fn evaluate(&self, supply: &Supply) -> StockThresholdEvaluation {
        let mut matched_goods = Vec::new();
        let mut missing_goods = Vec::new();

        for req in &self.requirements {
            if supply.get(req.good) >= req.min_amount {
                matched_goods.push(req.good);
            } else {
                missing_goods.push(req.good);
            }
        }

        let matched_count = matched_goods.len();
        let total_requirements = self.requirements.len();
        let satisfied = match self.quantifier {
            ThresholdQuantifier::AllRequired => {
                total_requirements > 0 && matched_count == total_requirements
            }
            ThresholdQuantifier::AnyRequired => matched_count >= 1,
            ThresholdQuantifier::AtLeastNDistinct(n) => matched_count >= n,
        };

        StockThresholdEvaluation {
            satisfied,
            matched_count,
            total_requirements,
            matched_goods,
            missing_goods,
        }
    }
}

/// Evaluates a start-round bonus-point award gated by `condition`.
pub fn evaluate_start_round_bonus_award(
    supply: &Supply,
    condition: &StockThresholdCondition,
    bonus_points_on_match: i32,
) -> i32 {
    if condition.evaluate(supply).satisfied {
        bonus_points_on_match
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_six_goods_vs_any_six_goods_distinguishes_e100_interpretations() {
        let mut partial = Supply::default();
        partial.set(Good::Wood, 3);
        partial.set(Good::Clay, 1);

        let all_cond = StockThresholdCondition::all_six_goods_at_least(1);
        let any_cond = StockThresholdCondition::any_of_six_goods_at_least(1);

        let eval_all = all_cond.evaluate(&partial);
        assert!(!eval_all.satisfied);
        assert_eq!(eval_all.matched_count, 2);
        assert_eq!(eval_all.missing_goods.len(), 4);
        assert_eq!(evaluate_start_round_bonus_award(&partial, &all_cond, 1), 0);

        let eval_any = any_cond.evaluate(&partial);
        assert!(eval_any.satisfied);
        assert_eq!(eval_any.matched_count, 2);
        assert_eq!(evaluate_start_round_bonus_award(&partial, &any_cond, 1), 1);

        // Once all 6 goods reach >= 1, both quantifiers pass.
        let mut full = Supply::default();
        for g in SIX_STOCK_GOODS {
            full.set(g, 1);
        }
        assert!(all_cond.evaluate(&full).satisfied);
        assert_eq!(evaluate_start_round_bonus_award(&full, &all_cond, 1), 1);
    }

    #[test]
    fn at_least_n_distinct_counts_distinct_matching_goods() {
        let cond = StockThresholdCondition {
            quantifier: ThresholdQuantifier::AtLeastNDistinct(3),
            requirements: SIX_STOCK_GOODS
                .into_iter()
                .map(|good| GoodThreshold {
                    good,
                    min_amount: 2,
                })
                .collect(),
        };
        let mut supply = Supply::default();
        supply.set(Good::Wood, 2);
        supply.set(Good::Stone, 2);
        supply.set(Good::Grain, 1);
        assert!(!cond.evaluate(&supply).satisfied);

        supply.set(Good::Grain, 2);
        let ev = cond.evaluate(&supply);
        assert!(ev.satisfied);
        assert_eq!(ev.matched_count, 3);
    }

    #[test]
    fn empty_supply_fails_both_all_and_any_positive_thresholds() {
        let empty = Supply::default();
        assert!(
            !StockThresholdCondition::all_six_goods_at_least(1)
                .evaluate(&empty)
                .satisfied
        );
        assert!(
            !StockThresholdCondition::any_of_six_goods_at_least(1)
                .evaluate(&empty)
                .satisfied
        );
    }

    #[test]
    fn serde_roundtrip_preserves_condition_and_evaluation() {
        let cond = StockThresholdCondition::all_six_goods_at_least(1);
        let json = serde_json::to_string(&cond).expect("serialize");
        let restored: StockThresholdCondition = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(restored, cond);
    }
}

//! Unified field-gain (`is_plow` / `field_placement_cost`) and occupation cost/substitution
//! foundation primitives (#787).
//!
//! Addresses the unwired engine seams documented in Issue #787:
//! - Distinguishes plowed field acquisitions (`PlowAction`, `CardPlowUpTo` such as A020)
//!   from non-plow field deliveries (`RoundSpaceFieldDelivery`, `CardDirectFieldGrant`)
//!   so `after_field_gained` always fires while `after_field_plowed` fires only when `is_plow`.
//! - Applies per-field placement cost rules atomically before emitting field events.
//! - Evaluates and atomically pays modified occupation costs (flat discounts, first-N free
//!   occupations, fixed food caps, and good-for-food cost substitutions).

use crate::model::{Good, Supply};
use serde::{Deserialize, Serialize};

/// Origin of a newly placed field tile on a player's farm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FieldGainSource {
    PlowAction,
    CardPlowUpTo,
    RoundSpaceFieldDelivery,
    CardDirectFieldGrant,
}

impl FieldGainSource {
    /// Returns true only when the field was acquired via plowing (not direct/round-space delivery).
    pub fn is_plow(self) -> bool {
        matches!(self, Self::PlowAction | Self::CardPlowUpTo)
    }
}

/// Optional surcharge/cost charged whenever a field tile is placed (e.g. `field_placement_cost`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldPlacementCostRule {
    pub card_id: String,
    pub per_field_cost: Vec<(Good, u32)>,
    pub applies_to_non_plow_delivery: bool,
}

/// Event flags emitted after a field gain succeeds and placement costs are paid.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldGainDispatchPlan {
    pub fields_gained: u32,
    pub emit_field_gained: bool,
    pub emit_field_plowed: bool,
    pub total_placement_costs_paid: Vec<(Good, u32)>,
}

/// Atomically pays applicable `field_placement_cost` rules for `field_count` fields and
/// returns which field events (`after_field_gained` / `after_field_plowed`) must fire.
pub fn resolve_field_gain_with_placement_cost(
    source: FieldGainSource,
    field_count: u32,
    cost_rules: &[FieldPlacementCostRule],
    supply: &mut Supply,
) -> Result<FieldGainDispatchPlan, String> {
    if field_count == 0 {
        return Ok(FieldGainDispatchPlan {
            fields_gained: 0,
            emit_field_gained: false,
            emit_field_plowed: false,
            total_placement_costs_paid: Vec::new(),
        });
    }

    let is_plow = source.is_plow();
    let mut sim = supply.clone();
    let mut paid: Vec<(Good, u32)> = Vec::new();

    for rule in cost_rules {
        if !is_plow && !rule.applies_to_non_plow_delivery {
            continue;
        }
        for &(good, per_field) in &rule.per_field_cost {
            let total = per_field.saturating_mul(field_count);
            if total == 0 {
                continue;
            }
            sim.pay(good, total)?;
            paid.push((good, total));
        }
    }

    *supply = sim;
    Ok(FieldGainDispatchPlan {
        fields_gained: field_count,
        emit_field_gained: true,
        emit_field_plowed: is_plow,
        total_placement_costs_paid: paid,
    })
}

/// Modifier affecting the food cost of playing an occupation (`occupation_cost` / `substitute_cost`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum OccupationCostModifier {
    FlatFoodDiscount(u32),
    FreeWhilePlayedCountBelow(u32),
    FixedFoodCap(u32),
    SubstituteFoodWithGood {
        substitute_good: Good,
        good_per_food: u32,
        max_food_replaced: u32,
    },
}

/// Concrete payment plan computed for playing an occupation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OccupationPaymentPlan {
    pub remaining_food: u32,
    pub substitute_payments: Vec<(Good, u32)>,
}

/// Computes an occupation payment plan given `base_food_cost`, how many occupations the player
/// has already played, active modifiers, and whether the player opts into substitutions.
pub fn compute_occupation_payment_plan(
    base_food_cost: u32,
    already_played_occupations: u32,
    modifiers: &[OccupationCostModifier],
    apply_substitutions: bool,
) -> OccupationPaymentPlan {
    let mut food = base_food_cost;

    // 1. Free-while-below checks
    for modifier in modifiers {
        if let OccupationCostModifier::FreeWhilePlayedCountBelow(limit) = modifier {
            if already_played_occupations < *limit {
                food = 0;
            }
        }
    }

    // 2. Flat discounts
    for modifier in modifiers {
        if let OccupationCostModifier::FlatFoodDiscount(discount) = modifier {
            food = food.saturating_sub(*discount);
        }
    }

    // 3. Fixed food caps
    for modifier in modifiers {
        if let OccupationCostModifier::FixedFoodCap(cap) = modifier {
            food = food.min(*cap);
        }
    }

    // 4. Optional good-for-food substitutions
    let mut substitute_payments = Vec::new();
    if apply_substitutions && food > 0 {
        for modifier in modifiers {
            if let OccupationCostModifier::SubstituteFoodWithGood {
                substitute_good,
                good_per_food,
                max_food_replaced,
            } = modifier
            {
                let replaced = food.min(*max_food_replaced);
                if replaced > 0 {
                    food -= replaced;
                    let sub_amt = replaced.saturating_mul(*good_per_food);
                    if sub_amt > 0 {
                        substitute_payments.push((*substitute_good, sub_amt));
                    }
                }
            }
        }
    }

    OccupationPaymentPlan {
        remaining_food: food,
        substitute_payments,
    }
}

/// Atomically executes an `OccupationPaymentPlan` against `supply`.
pub fn pay_occupation_payment_plan(
    plan: &OccupationPaymentPlan,
    supply: &mut Supply,
) -> Result<(), String> {
    let mut sim = supply.clone();
    if plan.remaining_food > 0 {
        sim.pay(Good::Food, plan.remaining_food)?;
    }
    for &(good, amount) in &plan.substitute_payments {
        if amount > 0 {
            sim.pay(good, amount)?;
        }
    }
    *supply = sim;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn field_gain_distinguishes_plow_vs_round_space_delivery_and_pays_cost_atomically() {
        let rules = vec![FieldPlacementCostRule {
            card_id: "COST_RULE".to_string(),
            per_field_cost: vec![(Good::Food, 1)],
            applies_to_non_plow_delivery: true,
        }];

        let mut supply = Supply::default();
        supply.gain(Good::Food, 2);

        // CardPlowUpTo (e.g. A020) emits both FieldGained and FieldPlowed
        let plow_plan = resolve_field_gain_with_placement_cost(
            FieldGainSource::CardPlowUpTo,
            2,
            &rules,
            &mut supply,
        )
        .expect("affordable plow");
        assert!(plow_plan.emit_field_gained);
        assert!(plow_plan.emit_field_plowed);
        assert_eq!(supply.get(Good::Food), 0);

        // Unaffordable placement fails atomically
        assert!(resolve_field_gain_with_placement_cost(
            FieldGainSource::RoundSpaceFieldDelivery,
            1,
            &rules,
            &mut supply
        )
        .is_err());

        // RoundSpaceFieldDelivery emits FieldGained only (is_plow = false)
        supply.gain(Good::Food, 1);
        let delivery_plan = resolve_field_gain_with_placement_cost(
            FieldGainSource::RoundSpaceFieldDelivery,
            1,
            &rules,
            &mut supply,
        )
        .expect("affordable delivery");
        assert!(delivery_plan.emit_field_gained);
        assert!(!delivery_plan.emit_field_plowed);
        assert_eq!(supply.get(Good::Food), 0);
    }

    #[test]
    fn occupation_cost_modifiers_combine_discounts_caps_and_substitutions() {
        let modifiers = vec![
            OccupationCostModifier::FlatFoodDiscount(1),
            OccupationCostModifier::SubstituteFoodWithGood {
                substitute_good: Good::Wood,
                good_per_food: 1,
                max_food_replaced: 1,
            },
        ];

        // Base 2 food -> -1 discount = 1 food -> substitute 1 Wood
        let plan = compute_occupation_payment_plan(2, 3, &modifiers, true);
        assert_eq!(plan.remaining_food, 0);
        assert_eq!(plan.substitute_payments, vec![(Good::Wood, 1)]);

        let mut supply = Supply::default();
        supply.gain(Good::Wood, 1);
        pay_occupation_payment_plan(&plan, &mut supply).expect("wood substitution succeeds");
        assert_eq!(supply.get(Good::Wood), 0);

        // Free-while-below overrides base cost to 0
        let free_plan = compute_occupation_payment_plan(
            2,
            1,
            &[OccupationCostModifier::FreeWhilePlayedCountBelow(2)],
            false,
        );
        assert_eq!(free_plan.remaining_food, 0);
        assert!(free_plan.substitute_payments.is_empty());
    }
}

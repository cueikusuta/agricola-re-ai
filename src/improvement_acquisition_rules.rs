//! Shared foundation for improvement/occupation acquisition rule overrides,
//! cost substitutions, and loop-guarded replays (#584).
//!
//! Covers the 6-card rule primitives implemented in this module:
//! - Minor-slot Major Improvement allowance & stone discount (C027/D131)
//! - Unused improvement-slot reward (B103)
//! - Single-use Food-1 action replay with strict infinite-loop guard (C096)
//! - Payment option generation for resource cost substitutions (D117/E060)
//!
//! C140/D021 (alternative action substitution on improvement slots) are not
//! implemented in this module; their engine foundation is tracked separately
//! (PR #681 / Issue #714). Marking them as "covered" here would be an
//! unverified claim (AGENTS.md #3).

use crate::model::{Good, Supply};
use serde::{Deserialize, Serialize};

/// Distinguishes minor-only improvement slots (e.g. Meeting Place) from Major-or-Minor slots.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ImprovementSlotKind {
    MinorOnly,
    MajorOrMinor,
}

/// Rule permitting specific Major Improvements to be built via a Minor Improvement slot
/// (e.g. C027 with 3 specific majors + 1 Stone discount, D131 with bottom-row majors).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MajorInMinorSlotRule {
    pub card_id: String,
    pub allowed_major_ids: Vec<String>,
    pub stone_discount: u32,
}

impl MajorInMinorSlotRule {
    /// Returns the adjusted Stone cost if `major_id` is eligible under this rule.
    pub fn discounted_stone_cost(&self, major_id: &str, base_stone_cost: u32) -> Option<u32> {
        if self.allowed_major_ids.iter().any(|id| id == major_id) {
            Some(base_stone_cost.saturating_sub(self.stone_discount))
        } else {
            None
        }
    }
}

/// Checks whether `major_id` may be built on `slot` given active `MajorInMinorSlotRule`s,
/// returning the effective Stone cost if permitted.
pub fn resolve_major_build_stone_cost(
    slot: ImprovementSlotKind,
    major_id: &str,
    base_stone_cost: u32,
    rules: &[MajorInMinorSlotRule],
) -> Option<u32> {
    match slot {
        ImprovementSlotKind::MajorOrMinor => Some(base_stone_cost),
        ImprovementSlotKind::MinorOnly => rules
            .iter()
            .filter_map(|rule| rule.discounted_stone_cost(major_id, base_stone_cost))
            .min(),
    }
}

/// Reward granted when a player intentionally declines to build an improvement,
/// keyed by the declined improvement's slot kind (B103: declined minor -> 1 food,
/// declined major -> 1 vegetable).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnusedImprovementReward {
    pub card_id: String,
    /// Reward per declined improvement slot kind.
    pub rewards: Vec<(ImprovementSlotKind, Vec<(Good, u32)>)>,
}

impl UnusedImprovementReward {
    pub fn grants_for(&self, slot: ImprovementSlotKind, improvement_built: bool) -> bool {
        !improvement_built && self.rewards.iter().any(|(s, _)| s == &slot)
    }

    /// Reward granted for declining an improvement on `slot`, if any.
    pub fn reward_for(&self, slot: ImprovementSlotKind) -> Option<&Vec<(Good, u32)>> {
        self.rewards
            .iter()
            .find(|(s, _)| s == &slot)
            .map(|(_, r)| r)
    }
}

/// Error returned when a loop-guarded action replay (C096) cannot be triggered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReplayError {
    AlreadyReplayedInThisAction,
    InsufficientFood { required: u32, available: u32 },
}

/// Strict single-use replay guard preventing infinite loops when re-executing the same
/// improvement action for 1 Food (C096).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SingleActionReplayGuard {
    replayed: bool,
}

impl SingleActionReplayGuard {
    pub const fn new() -> Self {
        Self { replayed: false }
    }

    pub const fn has_replayed(self) -> bool {
        self.replayed
    }

    /// Attempts to consume `food_cost` to replay the action once.
    /// Returns remaining food on success, or `AlreadyReplayedInThisAction` on any second attempt.
    pub fn try_replay(&mut self, available_food: u32, food_cost: u32) -> Result<u32, ReplayError> {
        if self.replayed {
            return Err(ReplayError::AlreadyReplayedInThisAction);
        }
        if available_food < food_cost {
            return Err(ReplayError::InsufficientFood {
                required: food_cost,
                available: available_food,
            });
        }
        self.replayed = true;
        Ok(available_food - food_cost)
    }

    pub fn reset(&mut self) {
        self.replayed = false;
    }
}

/// Rule allowing up to `max_replaced` units of `original_good` in a card cost to be
/// replaced by substitute goods (D117/E060). Distinct from
/// `crate::model::CostSubstitutionRule`, which is the engine's passive, scope-based
/// 1-for-1 cost substitution; this one enumerates affordable card-cost payment
/// options.
///
/// `substitute_per_original` substitute units are granted per replaced unit
/// (D117: 1 wood -> 1 food). `substitute_total_cap` caps the total substitutes
/// granted per payment regardless of how many originals are replaced
/// (E060: up to 2 food -> 1 building resource total); `None` means uncapped.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CostSubstitutionRule {
    pub card_id: String,
    pub original_good: Good,
    pub max_replaced: u32,
    pub substitute_choices: Vec<Good>,
    pub substitute_per_original: u32,
    pub substitute_total_cap: Option<u32>,
}

/// A concrete payment option generated by applying zero or one cost substitution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaymentOption {
    pub goods: Vec<(Good, u32)>,
    pub used_substitution_card: Option<String>,
}

fn can_afford(supply: &Supply, goods: &[(Good, u32)]) -> bool {
    let mut scratch = supply.clone();
    for &(good, amount) in goods {
        if scratch.pay(good, amount).is_err() {
            return false;
        }
    }
    true
}

/// Generates all affordable payment options (base cost + single-rule substitutions)
/// for a card cost against `supply` (supports D117 wood->food and E060 food->building resource).
pub fn generate_affordable_payment_options(
    base_cost: &[(Good, u32)],
    rules: &[CostSubstitutionRule],
    supply: &Supply,
) -> Vec<PaymentOption> {
    let mut options = Vec::new();
    if can_afford(supply, base_cost) {
        options.push(PaymentOption {
            goods: base_cost.to_vec(),
            used_substitution_card: None,
        });
    }

    for rule in rules {
        let base_original: u32 = base_cost
            .iter()
            .filter(|&&(g, _)| g == rule.original_good)
            .map(|&(_, amt)| amt)
            .sum();
        if base_original == 0 || rule.max_replaced == 0 || rule.substitute_choices.is_empty() {
            continue;
        }
        let max_replaced = base_original.min(rule.max_replaced);
        for replaced in 1..=max_replaced {
            let remaining_original = base_original - replaced;
            let per_unit = replaced * rule.substitute_per_original;
            let sub_total = rule
                .substitute_total_cap
                .map_or(per_unit, |cap| cap.min(per_unit));
            if sub_total == 0 {
                continue;
            }
            for &sub_good in &rule.substitute_choices {
                let mut candidate: Vec<(Good, u32)> = base_cost
                    .iter()
                    .copied()
                    .filter(|&(g, _)| g != rule.original_good)
                    .collect();
                if remaining_original > 0 {
                    candidate.push((rule.original_good, remaining_original));
                }
                candidate.push((sub_good, sub_total));
                if can_afford(supply, &candidate) {
                    options.push(PaymentOption {
                        goods: candidate,
                        used_substitution_card: Some(rule.card_id.clone()),
                    });
                }
            }
        }
    }

    options
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c027_and_d131_major_in_minor_slot_and_stone_discount() {
        let c027 = MajorInMinorSlotRule {
            card_id: "C027".to_string(),
            allowed_major_ids: vec![
                "pottery".to_string(),
                "basketmakers_workshop".to_string(),
                "joinery".to_string(),
            ],
            stone_discount: 1,
        };
        let d131 = MajorInMinorSlotRule {
            card_id: "D131".to_string(),
            allowed_major_ids: vec![
                "clay_oven".to_string(),
                "stone_oven".to_string(),
                "joinery".to_string(),
                "pottery".to_string(),
                "basketry".to_string(),
            ],
            stone_discount: 0,
        };
        let rules = [c027, d131];

        assert_eq!(
            resolve_major_build_stone_cost(ImprovementSlotKind::MinorOnly, "pottery", 2, &rules),
            Some(1)
        );
        assert_eq!(
            resolve_major_build_stone_cost(ImprovementSlotKind::MinorOnly, "clay_oven", 3, &rules),
            Some(3)
        );
        assert_eq!(
            resolve_major_build_stone_cost(ImprovementSlotKind::MinorOnly, "fireplace", 0, &rules),
            None
        );
        assert_eq!(
            resolve_major_build_stone_cost(
                ImprovementSlotKind::MajorOrMinor,
                "fireplace",
                0,
                &rules
            ),
            Some(0)
        );
    }

    #[test]
    fn b103_unused_improvement_slot_reward() {
        let b103 = UnusedImprovementReward {
            card_id: "B103".to_string(),
            rewards: vec![
                (ImprovementSlotKind::MinorOnly, vec![(Good::Food, 1)]),
                (
                    ImprovementSlotKind::MajorOrMinor,
                    vec![(Good::Vegetable, 1)],
                ),
            ],
        };
        assert!(b103.grants_for(ImprovementSlotKind::MinorOnly, false));
        assert!(!b103.grants_for(ImprovementSlotKind::MinorOnly, true));
        assert_eq!(
            b103.reward_for(ImprovementSlotKind::MinorOnly),
            Some(&vec![(Good::Food, 1)])
        );
        assert_eq!(
            b103.reward_for(ImprovementSlotKind::MajorOrMinor),
            Some(&vec![(Good::Vegetable, 1)])
        );
    }

    #[test]
    fn c096_single_replay_infinite_loop_guard() {
        let mut guard = SingleActionReplayGuard::new();
        assert_eq!(
            guard.try_replay(0, 1),
            Err(ReplayError::InsufficientFood {
                required: 1,
                available: 0
            })
        );
        assert!(!guard.has_replayed());

        assert_eq!(guard.try_replay(2, 1), Ok(1));
        assert!(guard.has_replayed());

        // Second replay in the same action must be blocked even with plenty of food.
        assert_eq!(
            guard.try_replay(10, 1),
            Err(ReplayError::AlreadyReplayedInThisAction)
        );

        guard.reset();
        assert_eq!(guard.try_replay(1, 1), Ok(0));
    }

    #[test]
    fn d117_and_e060_cost_substitution_payment_options() {
        // D117: each Wood in an improvement cost may be paid with 1 Food, up to 2 Woods.
        let d117 = CostSubstitutionRule {
            card_id: "D117".to_string(),
            original_good: Good::Wood,
            max_replaced: 2,
            substitute_choices: vec![Good::Food],
            substitute_per_original: 1,
            substitute_total_cap: None,
        };
        let mut supply = Supply::default();
        supply.gain(Good::Wood, 1);
        supply.gain(Good::Food, 2);

        let base_cost = [(Good::Wood, 3)];
        let options =
            generate_affordable_payment_options(&base_cost, std::slice::from_ref(&d117), &supply);
        // Cannot afford 3 Wood. Replacing 1 Wood needs 2 Wood + 1 Food (too little wood);
        // replacing 2 Woods costs 1 Wood + 2 Food.
        assert_eq!(options.len(), 1);
        assert_eq!(options[0].used_substitution_card.as_deref(), Some("D117"));
        assert_eq!(options[0].goods, vec![(Good::Wood, 1), (Good::Food, 2)]);

        // Replacing just 1 Wood when both wood and food are plentiful.
        let mut supply2 = Supply::default();
        supply2.gain(Good::Wood, 2);
        supply2.gain(Good::Food, 1);
        let options2 =
            generate_affordable_payment_options(&base_cost, std::slice::from_ref(&d117), &supply2);
        assert_eq!(options2.len(), 1);
        assert_eq!(options2[0].goods, vec![(Good::Wood, 2), (Good::Food, 1)]);

        // E060: up to 2 Food in an occupation cost may be replaced by 1 building
        // resource total (a 1-Food cost may also be substituted).
        let e060 = CostSubstitutionRule {
            card_id: "E060".to_string(),
            original_good: Good::Food,
            max_replaced: 2,
            substitute_choices: vec![Good::Wood, Good::Clay, Good::Reed, Good::Stone],
            substitute_per_original: 1,
            substitute_total_cap: Some(1),
        };
        let mut occ_supply = Supply::default();
        occ_supply.gain(Good::Clay, 1);
        occ_supply.gain(Good::Reed, 1);
        let occ_cost = [(Good::Food, 2)];
        let occ_options = generate_affordable_payment_options(
            &occ_cost,
            std::slice::from_ref(&e060),
            &occ_supply,
        );
        // Base cost needs 2 Food (none available). Substituting 1 Food still leaves
        // 1 Food to pay (none available); substituting 2 Food leaves none.
        // Affordable: 1 Clay or 1 Reed only.
        assert_eq!(occ_options.len(), 2);
        assert!(occ_options
            .iter()
            .all(|o| o.used_substitution_card.as_deref() == Some("E060")));
        assert!(occ_options.iter().any(|o| o.goods == vec![(Good::Clay, 1)]));
        assert!(occ_options.iter().any(|o| o.goods == vec![(Good::Reed, 1)]));
    }
}

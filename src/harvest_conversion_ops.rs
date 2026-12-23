//! Shared foundation for harvest-phase resource conversions and bonus-VP purchases (#591).
//!
//! Covers:
//! - Explicit harvest conversion stage windows (`AfterFieldPhase`, `FeedingPhase`, `AfterHarvest`)
//! - A059 (Potato Ridger) optional-at-3 / mandatory-at-4+ vegetable-to-6-food rule
//! - A061 (Winnowing Fan) non-bake conversion metadata (`counts_as_bake_action = false`)
//! - C054 unbuilt stock-fence consumption with remaining fence-supply decrement
//! - Per-harvest usage-cap enforcement (e.g. E142 max 2/harvest, E049 dynamic cap)

use crate::model::{Good, Supply};
use serde::{Deserialize, Serialize};

/// Sub-stage within a harvest during which a conversion or bonus-VP purchase may occur.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HarvestConversionStage {
    AfterFieldPhase,
    FeedingPhase,
    AfterHarvest,
}

/// E142 choices are ordered; a grain gained by the first may pay the second.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SmugglerExchange {
    WoodForGrain,
    GrainForStone,
}

impl SmugglerExchange {
    fn pair(self) -> (Good, Good) {
        match self {
            Self::WoodForGrain => (Good::Wood, Good::Grain),
            Self::GrainForStone => (Good::Grain, Good::Stone),
        }
    }
}

/// Apply one owner's complete feeding-phase exchange selection atomically.
/// The feeding plan is per harvest, so no mutable/resettable counter survives
/// into future harvests. The caller validates ownership and the feeding window.
pub(crate) fn settle_smuggler_exchanges(
    stock: &mut Supply,
    choices: &[SmugglerExchange],
) -> Result<(), String> {
    if choices.len() > 2 {
        return Err("E142 allows at most two exchanges per harvest".into());
    }
    let mut after = stock.clone();
    for choice in choices {
        let (give, receive) = choice.pair();
        after.pay(give, 1)?;
        let next = after
            .get(receive)
            .checked_add(1)
            .ok_or("resource overflow")?;
        after.set_uncounted(receive, next);
    }
    *stock = after;
    Ok(())
}

#[cfg(test)]
mod smuggler_tests {
    use super::*;

    #[test]
    fn e142_order_limit_and_full_rollback() {
        use SmugglerExchange::{GrainForStone, WoodForGrain};
        let initial = Supply {
            wood: 1,
            ..Default::default()
        };
        for invalid in [
            vec![GrainForStone, WoodForGrain],
            vec![WoodForGrain, WoodForGrain],
            vec![WoodForGrain, GrainForStone, WoodForGrain],
        ] {
            let mut stock = initial.clone();
            assert!(settle_smuggler_exchanges(&mut stock, &invalid).is_err());
            assert_eq!(stock, initial);
        }
        let mut stock = initial;
        settle_smuggler_exchanges(&mut stock, &[WoodForGrain, GrainForStone]).unwrap();
        assert_eq!((stock.wood, stock.grain, stock.stone), (0, 0, 1));
        let mut overflow = Supply {
            grain: 1,
            stone: u32::MAX,
            ..Default::default()
        };
        let before = overflow.clone();
        assert!(settle_smuggler_exchanges(&mut overflow, &[GrainForStone]).is_err());
        assert_eq!(overflow, before);
    }
}

/// Eligibility and obligation for A059 (Potato Ridger) after harvesting vegetables.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PotatoRidgerDecision {
    NotEligible,
    Optional { pay_vegetable: u32, gain_food: u32 },
    Mandatory { pay_vegetable: u32, gain_food: u32 },
}

/// Evaluates A059 (Potato Ridger):
/// When `harvested_vegetables >= 1`:
/// - `stock_vegetables < 3` => not eligible
/// - `stock_vegetables == 3` => optional (1 Vegetable -> 6 Food)
/// - `stock_vegetables >= 4` => mandatory (1 Vegetable -> 6 Food)
pub const fn evaluate_a059_potato_ridger(
    harvested_vegetables: u32,
    stock_vegetables_after_field_phase: u32,
) -> PotatoRidgerDecision {
    if harvested_vegetables == 0 || stock_vegetables_after_field_phase < 3 {
        PotatoRidgerDecision::NotEligible
    } else if stock_vegetables_after_field_phase == 3 {
        PotatoRidgerDecision::Optional {
            pay_vegetable: 1,
            gain_food: 6,
        }
    } else {
        PotatoRidgerDecision::Mandatory {
            pay_vegetable: 1,
            gain_food: 6,
        }
    }
}

/// Outcome of a harvest conversion or bonus-VP purchase.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HarvestConversionOutcome {
    pub food_gained: u32,
    pub bonus_vp_gained: i32,
    /// Explicitly `false` for cards like A061 (Winnowing Fan) that do not count as a "Bake Bread" action.
    pub counts_as_bake_action: bool,
}

/// Error returned when a harvest conversion cannot be executed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HarvestConversionError {
    WrongStage {
        expected: HarvestConversionStage,
        actual: HarvestConversionStage,
    },
    PerHarvestLimitReached {
        max_uses: u32,
    },
    InsufficientGood {
        good: Good,
        required: u32,
        available: u32,
    },
    InsufficientStockFences {
        required: u8,
        available: u8,
    },
}

/// Definition of a harvest-phase conversion or bonus-VP purchase rule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HarvestConversionRule {
    pub card_id: String,
    pub stage: HarvestConversionStage,
    pub pay_good: Good,
    pub pay_amount: u32,
    pub gain_food: u32,
    pub gain_bonus_vp: i32,
    pub counts_as_bake_action: bool,
    pub max_uses_per_harvest: u32,
}

/// Tracks per-harvest usage counts for a single conversion rule and executes atomic conversions.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HarvestConversionTracker {
    uses_this_harvest: u32,
}

impl HarvestConversionTracker {
    pub const fn new() -> Self {
        Self {
            uses_this_harvest: 0,
        }
    }

    pub const fn uses_this_harvest(self) -> u32 {
        self.uses_this_harvest
    }

    pub fn reset_for_next_harvest(&mut self) {
        self.uses_this_harvest = 0;
    }

    /// Executes `rule` once during `current_stage`, enforcing `rule.max_uses_per_harvest`
    /// and atomically updating `supply`.
    pub fn execute(
        &mut self,
        rule: &HarvestConversionRule,
        current_stage: HarvestConversionStage,
        supply: &mut Supply,
    ) -> Result<HarvestConversionOutcome, HarvestConversionError> {
        if current_stage != rule.stage {
            return Err(HarvestConversionError::WrongStage {
                expected: rule.stage,
                actual: current_stage,
            });
        }
        if self.uses_this_harvest >= rule.max_uses_per_harvest {
            return Err(HarvestConversionError::PerHarvestLimitReached {
                max_uses: rule.max_uses_per_harvest,
            });
        }
        let available = supply.get(rule.pay_good);
        if supply.pay(rule.pay_good, rule.pay_amount).is_err() {
            return Err(HarvestConversionError::InsufficientGood {
                good: rule.pay_good,
                required: rule.pay_amount,
                available,
            });
        }
        if rule.gain_food > 0 {
            supply.gain(Good::Food, rule.gain_food);
        }
        self.uses_this_harvest += 1;
        Ok(HarvestConversionOutcome {
            food_gained: rule.gain_food,
            bonus_vp_gained: rule.gain_bonus_vp,
            counts_as_bake_action: rule.counts_as_bake_action,
        })
    }
}

/// C054: consumes `fences_to_spend` unbuilt fences from `remaining_stock_fences` to pay for a
/// harvest effect, reducing the player's remaining fence stock cleanly.
pub fn consume_stock_fences(
    remaining_stock_fences: &mut u8,
    fences_to_spend: u8,
) -> Result<u8, HarvestConversionError> {
    if *remaining_stock_fences < fences_to_spend {
        return Err(HarvestConversionError::InsufficientStockFences {
            required: fences_to_spend,
            available: *remaining_stock_fences,
        });
    }
    *remaining_stock_fences -= fences_to_spend;
    Ok(*remaining_stock_fences)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a059_potato_ridger_thresholds() {
        assert_eq!(
            evaluate_a059_potato_ridger(0, 5),
            PotatoRidgerDecision::NotEligible
        );
        assert_eq!(
            evaluate_a059_potato_ridger(1, 2),
            PotatoRidgerDecision::NotEligible
        );
        assert_eq!(
            evaluate_a059_potato_ridger(1, 3),
            PotatoRidgerDecision::Optional {
                pay_vegetable: 1,
                gain_food: 6
            }
        );
        assert_eq!(
            evaluate_a059_potato_ridger(2, 4),
            PotatoRidgerDecision::Mandatory {
                pay_vegetable: 1,
                gain_food: 6
            }
        );
    }

    #[test]
    fn a061_non_bake_and_e142_per_harvest_limit() {
        let rule = HarvestConversionRule {
            card_id: "E142".to_string(),
            stage: HarvestConversionStage::FeedingPhase,
            pay_good: Good::Grain,
            pay_amount: 1,
            gain_food: 2,
            gain_bonus_vp: 1,
            counts_as_bake_action: false,
            max_uses_per_harvest: 2,
        };
        let mut tracker = HarvestConversionTracker::new();
        let mut supply = Supply::default();
        supply.gain(Good::Grain, 3);

        // Wrong stage rejected.
        assert_eq!(
            tracker.execute(&rule, HarvestConversionStage::AfterHarvest, &mut supply),
            Err(HarvestConversionError::WrongStage {
                expected: HarvestConversionStage::FeedingPhase,
                actual: HarvestConversionStage::AfterHarvest,
            })
        );

        let r1 = tracker
            .execute(&rule, HarvestConversionStage::FeedingPhase, &mut supply)
            .unwrap();
        assert_eq!(r1.food_gained, 2);
        assert_eq!(r1.bonus_vp_gained, 1);
        assert!(!r1.counts_as_bake_action);

        tracker
            .execute(&rule, HarvestConversionStage::FeedingPhase, &mut supply)
            .unwrap();
        assert_eq!(supply.get(Good::Grain), 1);
        assert_eq!(supply.get(Good::Food), 4);

        // Third use in same harvest hits cap.
        assert_eq!(
            tracker.execute(&rule, HarvestConversionStage::FeedingPhase, &mut supply),
            Err(HarvestConversionError::PerHarvestLimitReached { max_uses: 2 })
        );

        tracker.reset_for_next_harvest();
        assert!(tracker
            .execute(&rule, HarvestConversionStage::FeedingPhase, &mut supply)
            .is_ok());
    }

    #[test]
    fn c054_consumes_remaining_stock_fences() {
        let mut stock_fences = 1u8;
        assert_eq!(consume_stock_fences(&mut stock_fences, 1), Ok(0));
        assert_eq!(stock_fences, 0);
        assert_eq!(
            consume_stock_fences(&mut stock_fences, 1),
            Err(HarvestConversionError::InsufficientStockFences {
                required: 1,
                available: 0,
            })
        );
    }
}

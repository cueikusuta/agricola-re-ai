//! Farming, livestock-payout, harvest, and baking card helpers for `D090`, `A057`, `A064`, and `B025`.
//!
//! Covered cards:
//! - `D090` 鋤鍛冶 (Plow Maker): Whenever you use the "Farmland" or "Cultivation" action space,
//!   you may pay 1 food to plow 1 additional field.
//! - `A057` 搾乳施設 (Milking Parlor): When played, immediately gain 2/3/4 food for at least
//!   1/3/4 sheep, and likewise 2/3/4 food for at least 1/2/3 cattle.
//! - `A064` 大麦製粉機 (Barley Mill): During each harvest's field phase, gain 1 food for each
//!   grain field you harvest.
//! - `B025` パン焼き棒 (Bread Paddle): Immediately gain 1 food when played; each time you play an
//!   occupation, you may immediately take 1 "Bake Bread" action.

use crate::model::{Good, Supply};

/// Action spaces relevant to `D090` 鋤鍛冶 (Plow Maker).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlowActionSpace {
    /// 農地 (Farmland).
    Farmland,
    /// 耕作 (Cultivation).
    Cultivation,
    /// Any other action space.
    Other,
}

/// Returns `true` if `D090` 鋤鍛冶 (Plow Maker) can trigger for `action` with the current `supply`.
pub fn plow_maker_can_trigger(action: PlowActionSpace, supply: &Supply) -> bool {
    matches!(
        action,
        PlowActionSpace::Farmland | PlowActionSpace::Cultivation
    ) && supply.get(Good::Food) >= 1
}

/// Applies the optional `D090` 鋤鍛冶 (Plow Maker) extra plow, returning the number of extra fields plowed (`0` or `1`).
pub fn apply_plow_maker_extra_plow(
    action: PlowActionSpace,
    supply: &mut Supply,
    choose_extra_plow: bool,
) -> Result<u32, String> {
    if !choose_extra_plow
        || !matches!(
            action,
            PlowActionSpace::Farmland | PlowActionSpace::Cultivation
        )
    {
        return Ok(0);
    }
    supply.pay(Good::Food, 1)?;
    Ok(1)
}

/// Computes the sheep food tier for `A057` 搾乳施設 (Milking Parlor): 1/3/4+ sheep -> 2/3/4 food.
pub fn milking_parlor_sheep_food(sheep_count: u32) -> u32 {
    match sheep_count {
        0 => 0,
        1..=2 => 2,
        3 => 3,
        _ => 4,
    }
}

/// Computes the cattle food tier for `A057` 搾乳施設 (Milking Parlor): 1/2/3+ cattle -> 2/3/4 food.
pub fn milking_parlor_cattle_food(cattle_count: u32) -> u32 {
    match cattle_count {
        0 => 0,
        1 => 2,
        2 => 3,
        _ => 4,
    }
}

/// Immediate food breakdown for `A057` 搾乳施設 (Milking Parlor).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MilkingParlorPayout {
    pub sheep_food: u32,
    pub cattle_food: u32,
    pub total_food: u32,
}

/// Evaluates the immediate food payout for `A057` 搾乳施設 (Milking Parlor).
pub fn evaluate_milking_parlor(sheep_count: u32, cattle_count: u32) -> MilkingParlorPayout {
    let sheep_food = milking_parlor_sheep_food(sheep_count);
    let cattle_food = milking_parlor_cattle_food(cattle_count);
    MilkingParlorPayout {
        sheep_food,
        cattle_food,
        total_food: sheep_food + cattle_food,
    }
}

/// Grants the immediate `A057` 搾乳施設 (Milking Parlor) food payout into `supply`.
pub fn apply_milking_parlor_on_play(
    supply: &mut Supply,
    sheep_count: u32,
    cattle_count: u32,
) -> MilkingParlorPayout {
    let payout = evaluate_milking_parlor(sheep_count, cattle_count);
    if payout.total_food > 0 {
        supply.gain(Good::Food, payout.total_food);
    }
    payout
}

/// Computes the harvest field-phase food bonus for `A064` 大麦製粉機 (Barley Mill).
pub fn barley_mill_harvest_food(harvested_grain_fields: u32) -> u32 {
    harvested_grain_fields
}

/// Applies `A064` 大麦製粉機 (Barley Mill) during the harvest field phase, returning food gained.
pub fn apply_barley_mill_field_phase(supply: &mut Supply, harvested_grain_fields: u32) -> u32 {
    let food = barley_mill_harvest_food(harvested_grain_fields);
    if food > 0 {
        supply.gain(Good::Food, food);
    }
    food
}

/// Grants the immediate 1 food when playing `B025` パン焼き棒 (Bread Paddle).
pub fn apply_baking_peel_on_play(supply: &mut Supply) -> u32 {
    supply.gain(Good::Food, 1);
    1
}

/// Post-occupation bake grant for `B025` パン焼き棒 (Bread Paddle).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BakingPeelBakeGrant {
    pub can_bake_bread: bool,
    pub bake_actions_granted: u32,
}

/// Evaluates whether `B025` パン焼き棒 (Bread Paddle) grants an immediate "Bake Bread" action.
pub fn evaluate_baking_peel_after_occupation(
    played_occupation: bool,
    has_baking_improvement: bool,
) -> BakingPeelBakeGrant {
    if played_occupation && has_baking_improvement {
        BakingPeelBakeGrant {
            can_bake_bread: true,
            bake_actions_granted: 1,
        }
    } else {
        BakingPeelBakeGrant {
            can_bake_bread: false,
            bake_actions_granted: 0,
        }
    }
}

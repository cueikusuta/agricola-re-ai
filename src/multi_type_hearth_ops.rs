//! Pure domain primitives for multi-type hearth/oven improvements that return a
//! Fireplace or Cooking Hearth to the supply board (#714).
//!
//! Covers:
//! - A060 Oriental Fireplace (東洋かまど): return Fireplace or Cooking Hearth, 1 VP,
//!   boar excluded from anytime conversion, Bake Bread 1 grain -> 2 food
//! - D059 Earth Oven (掘り土窯): return Fireplace ONLY (not Cooking Hearth), 3 VP,
//!   anytime veg->3F / sheep->2F / boar->3F / cattle->3F, Bake Bread 1 grain -> 2 food

use crate::model::{Animal, Good, Supply};
use serde::{Deserialize, Serialize};

/// Major improvement returned to the supply board when playing A060 or D059.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReturnableHearth {
    Fireplace2,
    Fireplace3,
    CookingHearth4,
    CookingHearth5,
}

/// How a multi-type improvement (A060 / D059) is counted for a single card/scoring query.
/// It may count as 1 Minor OR 1 Major, never both simultaneously.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MultiTypeCountChoice {
    AsMinorImprovement,
    AsMajorImprovement,
}

/// Returns `(minor_count, major_count)` for a multi-type improvement choice (always sums to 1).
pub const fn multi_type_improvement_contribution(choice: MultiTypeCountChoice) -> (u32, u32) {
    match choice {
        MultiTypeCountChoice::AsMinorImprovement => (1, 0),
        MultiTypeCountChoice::AsMajorImprovement => (0, 1),
    }
}

/// Returns whether `returned` is a legal return cost for A060 Oriental Fireplace (東洋かまど).
/// Both Fireplaces and Cooking Hearths are accepted.
pub const fn can_return_for_oriental_fireplace(_returned: ReturnableHearth) -> bool {
    true
}

/// Returns whether `returned` is a legal return cost for D059 Earth Oven (掘り土窯).
/// Only Fireplaces (`Fireplace2` / `Fireplace3`) are accepted; Cooking Hearths are rejected.
pub const fn can_return_for_earth_oven(returned: ReturnableHearth) -> bool {
    matches!(
        returned,
        ReturnableHearth::Fireplace2 | ReturnableHearth::Fireplace3
    )
}

/// Printed victory points for A060 Oriental Fireplace (東洋かまど).
pub const ORIENTAL_FIREPLACE_VP: u32 = 1;

/// Printed victory points for D059 Earth Oven (掘り土窯).
pub const EARTH_OVEN_VP: u32 = 3;

/// Convertible item for anytime hearth conversions (A060 / D059).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HearthConvertible {
    Vegetable,
    Animal(Animal),
}

/// Anytime food conversion rate for A060 Oriental Fireplace (東洋かまど).
/// Wild Boar is explicitly excluded (`None`).
pub const fn oriental_fireplace_anytime_rate(item: HearthConvertible) -> Option<u32> {
    match item {
        HearthConvertible::Vegetable => Some(4),
        HearthConvertible::Animal(Animal::Sheep) => Some(3),
        HearthConvertible::Animal(Animal::Boar) => None,
        HearthConvertible::Animal(Animal::Cattle) => Some(5),
    }
}

/// Anytime food conversion rate for D059 Earth Oven (掘り土窯):
/// vegetable -> 3F, sheep -> 2F, boar -> 3F, cattle -> 3F.
pub const fn earth_oven_anytime_rate(item: HearthConvertible) -> u32 {
    match item {
        HearthConvertible::Vegetable => 3,
        HearthConvertible::Animal(Animal::Sheep) => 2,
        HearthConvertible::Animal(Animal::Boar) => 3,
        HearthConvertible::Animal(Animal::Cattle) => 3,
    }
}

/// Applies Bake Bread conversion (`grain_amount` grain -> `2 * grain_amount` food)
/// shared by A060 Oriental Fireplace and D059 Earth Oven.
pub fn apply_multi_type_hearth_bake_bread(
    supply: &mut Supply,
    grain_amount: u32,
) -> Result<u32, String> {
    if grain_amount == 0 {
        return Ok(0);
    }
    supply.pay(Good::Grain, grain_amount)?;
    let food = grain_amount.saturating_mul(2);
    supply.set(Good::Food, supply.get(Good::Food).saturating_add(food));
    Ok(food)
}

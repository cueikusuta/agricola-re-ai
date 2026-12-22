//! Pure end-game bonus scoring primitives for C031 Writing Chamber and C033 Greening Plan (#504).
//!
//! Covers:
//! - C031 Writing Chamber (書斎): cost 2 wood, 0 VP; at end-game scoring, gain bonus points equal
//!   to `min(negative_points_total, 7)` (cancels up to 7 negative points).
//! - C033 Greening Plan (緑化計画): cost 3 food, 0 VP; at end-game scoring, 2/4/5/6+ empty fields
//!   grant 1/2/3/5 bonus points.

use crate::model::{Good, Supply};

/// Maximum negative points offset by C031 Writing Chamber (書斎).
pub const WRITING_CHAMBER_MAX_BONUS: u32 = 7;

/// Pays the play cost of C031 Writing Chamber (2 wood).
pub fn pay_writing_chamber_cost(supply: &mut Supply) -> Result<(), String> {
    supply.pay(Good::Wood, 2)
}

/// Computes end-game bonus points for C031 Writing Chamber (書斎):
/// offsets up to 7 negative points (`min(negative_points_total, 7)`).
pub const fn writing_chamber_bonus_points(negative_points_total: u32) -> u32 {
    if negative_points_total > WRITING_CHAMBER_MAX_BONUS {
        WRITING_CHAMBER_MAX_BONUS
    } else {
        negative_points_total
    }
}

/// Pays the play cost of C033 Greening Plan (3 food).
pub fn pay_greening_plan_cost(supply: &mut Supply) -> Result<(), String> {
    supply.pay(Good::Food, 3)
}

/// Computes end-game bonus points for C033 Greening Plan (緑化計画) from empty field count:
/// 0..=1 -> 0, 2..=3 -> 1, 4 -> 2, 5 -> 3, 6+ -> 5 bonus points.
pub const fn greening_plan_bonus_points(empty_fields: u32) -> u32 {
    match empty_fields {
        0..=1 => 0,
        2..=3 => 1,
        4 => 2,
        5 => 3,
        _ => 5,
    }
}

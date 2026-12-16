//! Wood-accumulation bonus purchase and future-round food-well helpers for `D039`, `D044`, `D045`, and `D046`.
//!
//! Covered cards:
//! - `D039` トリュフスライサー (Truffle Slicer): Whenever you use a wood accumulation space, if
//!   you own at least 1 wild boar, you may pay 1 additional food to buy 1 bonus point.
//! - `D044` 森の井戸 (Forest Well): Place 1 food on unstarted future round spaces up to the
//!   amount of wood in your supply; collect each food at the start of its round.
//! - `D045` 羊の井戸 (Sheep Well): Place 1 food on future round spaces up to the number of sheep
//!   you own; collect each food at the start of its round.
//! - `D046` ペレット圧縮機 (Pellet Press): Once per round, you may pay 1 reed to place 1 food on
//!   each of the next 4 round spaces; collect each food at the start of its round.

use crate::model::{Good, Supply};

/// Maximum valid round number in Agricola Revised Edition.
pub const MAX_ROUND: u8 = 14;

/// Helper computing up to `max_spaces` unstarted future round numbers strictly after `current_round`.
fn next_future_rounds(current_round: u8, max_spaces: u32) -> Vec<u8> {
    if current_round >= MAX_ROUND || max_spaces == 0 {
        return Vec::new();
    }
    let start = current_round.saturating_add(1);
    (start..=MAX_ROUND).take(max_spaces as usize).collect()
}

/// Returns `true` if `D039` トリュフスライサー (Truffle Slicer) can be activated.
pub fn truffle_slicer_can_buy(
    used_wood_accum_space: bool,
    boar_count: u32,
    supply: &Supply,
) -> bool {
    used_wood_accum_space && boar_count >= 1 && supply.get(Good::Food) >= 1
}

/// Applies optional `D039` トリュフスライサー (Truffle Slicer) bonus purchase: pays 1 food for
/// 1 bonus point when using a wood accumulation space while owning at least 1 boar.
/// Returns bonus points purchased (`0` or `1`).
pub fn apply_truffle_slicer_purchase(
    used_wood_accum_space: bool,
    boar_count: u32,
    supply: &mut Supply,
    choose_buy: bool,
) -> Result<u32, String> {
    if !choose_buy || !used_wood_accum_space || boar_count == 0 {
        return Ok(0);
    }
    supply.pay(Good::Food, 1)?;
    Ok(1)
}

/// Computes the unstarted future round spaces receiving 1 food from `D044` 森の井戸 (Forest Well),
/// capped by `wood_in_supply` and round 14.
pub fn forest_well_food_rounds(current_round: u8, wood_in_supply: u32) -> Vec<u8> {
    next_future_rounds(current_round, wood_in_supply)
}

/// Computes the future round spaces receiving 1 food from `D045` 羊の井戸 (Sheep Well),
/// capped by `sheep_count` and round 14.
pub fn sheep_well_food_rounds(current_round: u8, sheep_count: u32) -> Vec<u8> {
    next_future_rounds(current_round, sheep_count)
}

/// Activates `D046` ペレット圧縮機 (Pellet Press) once per round: pays 1 reed to schedule 1 food
/// on each of the next 4 future round spaces (`<= 14`). Returns the scheduled round numbers.
pub fn apply_pellet_press_round_action(
    supply: &mut Supply,
    current_round: u8,
    already_used_this_round: bool,
) -> Result<Vec<u8>, String> {
    if already_used_this_round {
        return Err("Pellet Press can only be used once per round".to_string());
    }
    supply.pay(Good::Reed, 1)?;
    Ok(next_future_rounds(current_round, 4))
}

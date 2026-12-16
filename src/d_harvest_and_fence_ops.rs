//! Harvest exchange, fence-build livestock, and scoring helpers for `D083`, `D133`, `D153`, `D155`, and `E037`.
//!
//! Covered cards:
//! - `D083` 残飯 (Pigswill): Whenever you use the "Build Fences" action space, gain 1
//!   additional wild boar.
//! - `D133` ビール露店経営者 (Beer Tent Operator): During each harvest's feeding phase, you
//!   may use this card once to exchange 1 wood and 1 grain for 1 bonus point and 2 food.
//! - `D153` 裕福な男 (Wealthy Man): At the start of the 1st/2nd/3rd/4th/5th/6th harvest, if you
//!   have at least 1/2/3/4/5/6 grain fields, gain 1 bonus point.
//! - `D155` 黒檀細工職人 (Ebonist): Once during each harvest, you may exchange exactly 1 wood for
//!   1 food and 1 grain.
//! - `E037` 牛の頭骨 (Ox Skull): When you play this card, gain 1 food. During final scoring, if
//!   you own 0 cattle, gain 3 bonus points.

use crate::model::{Good, Supply};

/// Returns the extra wild boar gained from `D083` 残飯 (Pigswill) when using an action space.
pub fn leftovers_extra_boar(used_build_fences_space: bool) -> u32 {
    if used_build_fences_space {
        1
    } else {
        0
    }
}

/// Applies `D133` ビール露店経営者 (Beer Tent Operator) during a harvest's feeding phase:
/// optionally exchanges 1 wood + 1 grain for 1 bonus point and 2 food, at most once per harvest
/// (`used_this_harvest` mirrors the per-harvest usage flag of the feeding-phase window).
/// Returns bonus points gained.
pub fn apply_beer_stall_operator_feeding(
    supply: &mut Supply,
    used_this_harvest: bool,
    choose_exchange: bool,
) -> Result<u32, String> {
    if !choose_exchange {
        return Ok(0);
    }
    if used_this_harvest {
        return Err("Beer Tent Operator can only be used once per harvest".to_string());
    }
    if supply.get(Good::Wood) < 1 || supply.get(Good::Grain) < 1 {
        return Err("Beer Tent Operator requires 1 wood and 1 grain".to_string());
    }
    supply.pay(Good::Wood, 1)?;
    supply.pay(Good::Grain, 1)?;
    supply.gain(Good::Food, 2);
    Ok(1)
}

/// Evaluates `D153` 裕福な男 (Wealthy Man) at the start of `harvest_number` (`1..=6`):
/// returns `1` bonus point if `grain_fields >= harvest_number`, otherwise `0`.
pub fn wealthy_man_harvest_bonus(harvest_number: u8, grain_fields: u32) -> u32 {
    if (1..=6).contains(&harvest_number) && grain_fields >= u32::from(harvest_number) {
        1
    } else {
        0
    }
}

/// Applies `D155` 黒檀細工職人 (Ebonist) once per harvest: exchanges exactly 1 wood for
/// 1 food and 1 grain. `used_this_harvest` mirrors the per-harvest usage flag and rejects
/// a second activation in the same harvest. Returns `true` if the exchange was performed.
pub fn apply_ebony_carver_harvest(
    supply: &mut Supply,
    used_this_harvest: bool,
    choose_exchange: bool,
) -> Result<bool, String> {
    if !choose_exchange {
        return Ok(false);
    }
    if used_this_harvest {
        return Err("Ebonist can only be used once per harvest".to_string());
    }
    supply.pay(Good::Wood, 1)?;
    supply.gain(Good::Food, 1);
    supply.gain(Good::Grain, 1);
    Ok(true)
}

/// Applies `E037` 牛の頭骨 (Ox Skull) when played: gains 1 food immediately. Returns the food
/// gained (`1`).
pub fn apply_ox_skull_on_play(supply: &mut Supply) -> u32 {
    supply.gain(Good::Food, 1);
    1
}

/// Evaluates `E037` 牛の頭骨 (Ox Skull) during final scoring: returns `3` bonus points if
/// `cattle_count == 0`, otherwise `0`.
pub fn cattle_skull_bonus_points(cattle_count: u32) -> u32 {
    if cattle_count == 0 {
        3
    } else {
        0
    }
}

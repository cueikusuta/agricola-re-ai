//! Wood-accum trade, stone-house fence building, major-build plow, and action-trigger
//! helpers for `E075`, `E088`, `E128`, and `E141`.
//!
//! Covered cards:
//! - `E075` 石斧 (Stone Axe): Whenever you use a wood accumulation space, you may return
//!   1 stone to the general supply to gain 3 wood.
//! - `E088` 柵作りの達人 (Master Fencer): Once you live in a stone house, at the start of each
//!   round you may pay 2 or 3 wood to build 3 or 4 fences respectively.
//! - `E128` 馬具屋 (Saddler): Whenever you build a major improvement, you may pay 1 food to
//!   plow 1 field.
//! - `E141` 野菜販売人 (Vegetable Vendor): Whenever you use the "Major Improvement" action
//!   space, gain 1 vegetable; whenever you use the "Vegetable Seeds" action space, the owner
//!   may take 1 "Major or Minor Improvement" action.

use crate::model::{Good, Supply};

/// Applies `E075` 石斧 (Stone Axe) when using a wood accumulation space: optionally pays 1 stone
/// to gain 3 wood. Returns wood gained (`0` or `3`).
pub fn apply_stone_axe_on_wood_accum(
    supply: &mut Supply,
    used_wood_accum_space: bool,
    choose_trade: bool,
) -> Result<u32, String> {
    if !choose_trade || !used_wood_accum_space {
        return Ok(0);
    }
    supply.pay(Good::Stone, 1)?;
    supply.gain(Good::Wood, 3);
    Ok(3)
}

/// Fence-building tier selectable at round start with `E088` 柵作りの達人 (Master Fencer).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FenceMasterChoice {
    /// Pay 2 wood to build 3 fences.
    Pay2WoodBuild3Fences,
    /// Pay 3 wood to build 4 fences.
    Pay3WoodBuild4Fences,
}

impl FenceMasterChoice {
    /// Returns `(wood_cost, fences_built)`.
    pub fn cost_and_fences(self) -> (u32, u32) {
        match self {
            Self::Pay2WoodBuild3Fences => (2, 3),
            Self::Pay3WoodBuild4Fences => (3, 4),
        }
    }
}

/// Applies `E088` 柵作りの達人 (Master Fencer) at round start if living in a stone house.
/// Returns the number of fences built (`0`, `3`, or `4`).
pub fn apply_fence_master_round_start(
    supply: &mut Supply,
    lives_in_stone_house: bool,
    choice: Option<FenceMasterChoice>,
) -> Result<u32, String> {
    if !lives_in_stone_house {
        return Ok(0);
    }
    let Some(tier) = choice else {
        return Ok(0);
    };
    let (wood_cost, fences_built) = tier.cost_and_fences();
    supply.pay(Good::Wood, wood_cost)?;
    Ok(fences_built)
}

/// Applies `E128` 馬具屋 (Saddler) after building a major improvement: optionally pays 1 food to
/// plow 1 field. Returns fields plowed (`0` or `1`).
pub fn apply_saddler_after_major_build(
    supply: &mut Supply,
    built_major_improvement: bool,
    choose_plow: bool,
) -> Result<u32, String> {
    if !choose_plow || !built_major_improvement {
        return Ok(0);
    }
    supply.pay(Good::Food, 1)?;
    Ok(1)
}

/// Action spaces observed by `E141` 野菜販売人 (Vegetable Vendor).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VegetableVendorSpace {
    MajorImprovement,
    VegetableSeeds,
    Other,
}

/// Triggered outcome for `E141` 野菜販売人 (Vegetable Vendor).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct VegetableVendorOutcome {
    pub vegetable_gained: u32,
    pub improvement_action_granted: bool,
}

/// Resolves `E141` 野菜販売人 (Vegetable Vendor) when using `space`.
///
/// The +1 vegetable on the Major Improvement space is unconditional, while the Vegetable Seeds
/// "Major or Minor Improvement" action grant is optional (`decision_owner: owner` in the card
/// spec) and is taken only when the owner passes `choose_grant_action`.
pub fn apply_vegetable_vendor(
    supply: &mut Supply,
    space: VegetableVendorSpace,
    choose_grant_action: bool,
) -> VegetableVendorOutcome {
    match space {
        VegetableVendorSpace::MajorImprovement => {
            supply.gain(Good::Vegetable, 1);
            VegetableVendorOutcome {
                vegetable_gained: 1,
                improvement_action_granted: false,
            }
        }
        VegetableVendorSpace::VegetableSeeds => VegetableVendorOutcome {
            vegetable_gained: 0,
            improvement_action_granted: choose_grant_action,
        },
        VegetableVendorSpace::Other => VegetableVendorOutcome::default(),
    }
}

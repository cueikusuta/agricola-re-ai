//! Harvest-exchange, future-round food, and per-round scoring helpers for `C041`, `C044`, `C046`, and `C049`.
//!
//! Covered cards:
//! - `C041` 農産店 (Farm Shop): After the feeding phase of a harvest, you may exchange exactly
//!   1 food for either 2 different building resources or 1 vegetable.
//! - `C044` 鶏小屋 (Chicken Coop): Place 1 food on each of the next 8 round spaces; collect each
//!   food at the start of its round.
//! - `C046` マンドリン (Mandolin): Once per round, you may pay 1 vegetable to gain 1 bonus point
//!   and place 1 food on each of the next 2 round spaces.
//! - `C049` ビール屋台 (Beer Stall): During each harvest's feeding phase, for each unfenced empty
//!   stable you own, you may convert 1 grain into 5 food.

use crate::model::{Good, Supply};

/// Maximum valid round number in Agricola Revised Edition.
pub const MAX_ROUND: u8 = 14;

/// Building resource categories selectable via `C041` 農産店 (Farm Shop).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildingResource {
    Wood,
    Clay,
    Reed,
    Stone,
}

impl BuildingResource {
    /// Converts this building resource into the corresponding `Good`.
    pub fn to_good(self) -> Good {
        match self {
            Self::Wood => Good::Wood,
            Self::Clay => Good::Clay,
            Self::Reed => Good::Reed,
            Self::Stone => Good::Stone,
        }
    }
}

/// Post-feeding exchange choice for `C041` 農産店 (Farm Shop).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FarmShopChoice {
    TwoDistinctBuildingResources(BuildingResource, BuildingResource),
    OneVegetable,
}

/// Applies `C041` 農産店 (Farm Shop): exchanges exactly 1 food for 2 distinct building resources
/// or 1 vegetable.
pub fn apply_farm_shop_exchange(supply: &mut Supply, choice: FarmShopChoice) -> Result<(), String> {
    if let FarmShopChoice::TwoDistinctBuildingResources(first, second) = choice {
        if first == second {
            return Err("Farm Shop requires two distinct building resources".to_string());
        }
    }
    supply.pay(Good::Food, 1)?;
    match choice {
        FarmShopChoice::TwoDistinctBuildingResources(first, second) => {
            supply.gain(first.to_good(), 1);
            supply.gain(second.to_good(), 1);
        }
        FarmShopChoice::OneVegetable => {
            supply.gain(Good::Vegetable, 1);
        }
    }
    Ok(())
}

/// Computes the valid future round numbers (`1..=14`) that receive 1 food from `C044` 鶏小屋 (Chicken Coop).
pub fn chicken_coop_rounds(current_round: u8) -> Vec<u8> {
    let mut rounds = Vec::new();
    for offset in 1..=8 {
        let target = current_round.saturating_add(offset);
        if (1..=MAX_ROUND).contains(&target) {
            rounds.push(target);
        }
    }
    rounds
}

/// Outcome of activating `C046` マンドリン (Mandolin) in a round.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MandolinOutcome {
    pub bonus_points: u32,
    pub food_rounds: Vec<u8>,
}

/// Activates `C046` マンドリン (Mandolin) once per round: pays 1 vegetable to gain 1 bonus point
/// and schedule 1 food on each of the next 2 round spaces (`<= 14`).
pub fn apply_mandolin_round_action(
    supply: &mut Supply,
    current_round: u8,
    already_used_this_round: bool,
) -> Result<MandolinOutcome, String> {
    if already_used_this_round {
        return Err("Mandolin can only be used once per round".to_string());
    }
    supply.pay(Good::Vegetable, 1)?;
    let mut food_rounds = Vec::new();
    for offset in 1..=2 {
        let target = current_round.saturating_add(offset);
        if (1..=MAX_ROUND).contains(&target) {
            food_rounds.push(target);
        }
    }
    Ok(MandolinOutcome {
        bonus_points: 1,
        food_rounds,
    })
}

/// Applies `C049` ビール屋台 (Beer Stall) during the harvest feeding phase: converts up to
/// `unfenced_empty_stables` grain into 5 food each. Returns total food gained.
pub fn apply_beer_stall_feeding(
    supply: &mut Supply,
    unfenced_empty_stables: u32,
    requested_conversions: u32,
) -> Result<u32, String> {
    if requested_conversions > unfenced_empty_stables {
        return Err(format!(
            "Beer Stall conversions ({}) exceed unfenced empty stables ({})",
            requested_conversions, unfenced_empty_stables
        ));
    }
    if requested_conversions == 0 {
        return Ok(0);
    }
    supply.pay(Good::Grain, requested_conversions)?;
    let food_gained = requested_conversions * 5;
    supply.gain(Good::Food, food_gained);
    Ok(food_gained)
}

//! Future-round placement and house-tier feeding helpers for `E042`, `E043`, `E044`, `E048`, and `E108`.
//!
//! Covered cards:
//! - `E042` 水路 (Waterway): Place 1 cattle, 1 grain, and 1 cattle in that order on the next 3
//!   round spaces; collect each item at the start of its round.
//! - `E043` 納屋の猫 (Barn Cat): If you have 1/2/3/4 stables on your farm, place 1 food on each
//!   of the next 2/3/4/5 round spaces.
//! - `E044` 飼料ビート (Fodder Beets): Place 1 food on every unplayed odd-numbered round space.
//! - `E048` 町役場 (Town Hall): During each harvest's feeding phase, gain 1 food if you live in
//!   a clay house or 2 food if you live in a stone house.
//! - `E108` ブラックベリー農家 (Blackberry Farmer): Whenever you build fences, place 1 food on
//!   remaining round spaces up to the number of fences built.

use crate::model::{Good, Supply};

/// Maximum valid round number in Agricola Revised Edition.
pub const MAX_ROUND: u8 = 14;

/// Reward item placed on a future round space by `E042` 水路 (Waterway).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaterwayReward {
    Cattle,
    Grain,
}

/// A single future-round placement for `E042` 水路 (Waterway).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WaterwayEntry {
    pub round: u8,
    pub reward: WaterwayReward,
}

/// Computes the ordered placements for `E042` 水路 (Waterway): Cattle, Grain, Cattle on the
/// next 3 round spaces (`<= 14`).
pub fn waterway_placements(current_round: u8) -> Vec<WaterwayEntry> {
    let pattern = [
        (1_u8, WaterwayReward::Cattle),
        (2_u8, WaterwayReward::Grain),
        (3_u8, WaterwayReward::Cattle),
    ];
    let mut entries = Vec::new();
    for (offset, reward) in pattern {
        let target = current_round.saturating_add(offset);
        if (1..=MAX_ROUND).contains(&target) {
            entries.push(WaterwayEntry {
                round: target,
                reward,
            });
        }
    }
    entries
}

/// Computes the future round spaces receiving 1 food from `E043` 納屋の猫 (Barn Cat):
/// `1/2/3/4+` stables -> `2/3/4/5` next round spaces (`<= 14`).
pub fn barn_cat_food_rounds(current_round: u8, stables: u32) -> Vec<u8> {
    let span: u8 = match stables {
        0 => 0,
        1 => 2,
        2 => 3,
        3 => 4,
        _ => 5,
    };
    let mut rounds = Vec::new();
    for offset in 1..=span {
        let target = current_round.saturating_add(offset);
        if (1..=MAX_ROUND).contains(&target) {
            rounds.push(target);
        }
    }
    rounds
}

/// Computes all unplayed odd-numbered round spaces (`> current_round`, `<= 14`) receiving 1 food
/// from `E044` 飼料ビート (Fodder Beets).
pub fn fodder_beets_odd_rounds(current_round: u8) -> Vec<u8> {
    let start = current_round.saturating_add(1);
    (start..=MAX_ROUND).filter(|&r| r % 2 == 1).collect()
}

/// House material tier checked by `E048` 町役場 (Town Hall).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TownHallHouseType {
    Wood,
    Clay,
    Stone,
}

/// Applies `E048` 町役場 (Town Hall) during each harvest's feeding phase: grants 1 food for clay
/// or 2 food for stone (0 for wood). Returns food gained.
pub fn apply_town_hall_feeding(supply: &mut Supply, house_type: TownHallHouseType) -> u32 {
    let food = match house_type {
        TownHallHouseType::Wood => 0,
        TownHallHouseType::Clay => 1,
        TownHallHouseType::Stone => 2,
    };
    if food > 0 {
        supply.gain(Good::Food, food);
    }
    food
}

/// Computes the remaining round spaces (`> current_round`, `<= 14`) receiving 1 food from
/// `E108` ブラックベリー農家 (Blackberry Farmer), capped by `fences_built`.
pub fn blackberry_farmer_food_rounds(current_round: u8, fences_built: u32) -> Vec<u8> {
    if current_round >= MAX_ROUND || fences_built == 0 {
        return Vec::new();
    }
    let start = current_round.saturating_add(1);
    (start..=MAX_ROUND).take(fences_built as usize).collect()
}

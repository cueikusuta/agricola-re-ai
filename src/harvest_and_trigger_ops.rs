//! Harvest purchase, stone-accumulation trigger, and room-build reward helpers for `B065`, `B079`, `B082`, and `B111`.
//!
//! Covered cards:
//! - `B065` 小麦貯蔵庫 (Grain Silo): Depending on whether you paid wood, clay, or stone to play
//!   this card, place 1 grain on each of the next 2, 3, or 4 round spaces; collect each grain at
//!   the start of its round.
//! - `B079` 荷揚げかご (Unloading Basket): Whenever any player (including you) takes 3 or more
//!   stone from an accumulation space, gain 1 stone from the general supply.
//! - `B082` 資産価値 (Asset Value): After each harvest, you may buy exactly one building resource:
//!   1 food -> 1 wood, 1 food -> 1 clay, 2 food -> 1 reed, or 2 food -> 1 stone.
//! - `B111` 純朴な人 (Simpleton): For each newly built clay room, gain 2 food and 1 bonus point
//!   (renovating wood rooms to clay or building stone rooms does not trigger).

use crate::model::{Good, Supply};

/// Maximum valid round number in Agricola Revised Edition.
pub const MAX_ROUND: u8 = 14;

/// Payment resource chosen when playing `B065` 小麦貯蔵庫 (Grain Silo).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GrainSiloPayment {
    /// Paid wood -> next 2 rounds.
    Wood,
    /// Paid clay -> next 3 rounds.
    Clay,
    /// Paid stone -> next 4 rounds.
    Stone,
}

impl GrainSiloPayment {
    /// Returns the number of future rounds that receive 1 grain.
    pub fn round_span(self) -> u8 {
        match self {
            Self::Wood => 2,
            Self::Clay => 3,
            Self::Stone => 4,
        }
    }
}

/// Computes the valid future round numbers (`<= 14`) that receive 1 grain from `B065` 小麦貯蔵庫 (Grain Silo).
pub fn grain_silo_rounds(current_round: u8, payment: GrainSiloPayment) -> Vec<u8> {
    let mut rounds = Vec::new();
    for offset in 1..=payment.round_span() {
        let target = current_round.saturating_add(offset);
        if target >= 1 && target <= MAX_ROUND {
            rounds.push(target);
        }
    }
    rounds
}

/// Applies `B079` 荷揚げかご (Unloading Basket): grants 1 stone to `owner_supply` whenever any
/// player takes 3 or more stone from an accumulation space. Returns stone gained (`0` or `1`).
pub fn apply_unloading_basket_trigger(
    owner_supply: &mut Supply,
    stone_taken_from_accum_space: u32,
) -> u32 {
    if stone_taken_from_accum_space >= 3 {
        owner_supply.gain(Good::Stone, 1);
        1
    } else {
        0
    }
}

/// Single post-harvest building-resource purchase option for `B082` 資産価値 (Asset Value).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssetValuePurchase {
    /// 1 food -> 1 wood.
    Wood,
    /// 1 food -> 1 clay.
    Clay,
    /// 2 food -> 1 reed.
    Reed,
    /// 2 food -> 1 stone.
    Stone,
}

impl AssetValuePurchase {
    /// Returns the food cost for this purchase option.
    pub fn food_cost(self) -> u32 {
        match self {
            Self::Wood | Self::Clay => 1,
            Self::Reed | Self::Stone => 2,
        }
    }

    /// Returns the building resource gained by this purchase option.
    pub fn good(self) -> Good {
        match self {
            Self::Wood => Good::Wood,
            Self::Clay => Good::Clay,
            Self::Reed => Good::Reed,
            Self::Stone => Good::Stone,
        }
    }
}

/// Applies one post-harvest purchase for `B082` 資産価値 (Asset Value).
pub fn apply_asset_value_purchase(
    supply: &mut Supply,
    choice: AssetValuePurchase,
) -> Result<Good, String> {
    supply.pay(Good::Food, choice.food_cost())?;
    let gained = choice.good();
    supply.gain(gained, 1);
    Ok(gained)
}

/// Room construction or renovation event checked by `B111` 純朴な人 (Simpleton).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoomBuildEvent {
    NewWoodRoom,
    NewClayRoom,
    NewStoneRoom,
    RenovateWoodToClay,
    RenovateClayToStone,
}

/// Reward granted by `B111` 純朴な人 (Simpleton) for newly built clay rooms.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SimpletonReward {
    pub food_gained: u32,
    pub bonus_points: u32,
}

/// Applies `B111` 純朴な人 (Simpleton): grants 2 food and 1 bonus point per newly built clay room.
pub fn apply_simpleton_room_build(
    supply: &mut Supply,
    event: RoomBuildEvent,
    rooms_count: u32,
) -> SimpletonReward {
    if event != RoomBuildEvent::NewClayRoom || rooms_count == 0 {
        return SimpletonReward::default();
    }
    let food_gained = rooms_count * 2;
    supply.gain(Good::Food, food_gained);
    SimpletonReward {
        food_gained,
        bonus_points: rooms_count,
    }
}

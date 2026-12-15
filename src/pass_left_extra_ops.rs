//! Remaining pass-left card operations (`t_668acf9f` / #581 and `t_cb002165` / #577).
//!
//! - **C008 (Plant Fertilizer / 植物性肥料)**: on play, add 1 good of the same
//!   type onto every field that currently holds exactly 1 good.
//! - **C009 (Automatic Water Trough / 自動水受け皿)**: on play, if able to
//!   accommodate the chosen animal, buy 1 Sheep / Wild Boar / Cattle for
//!   0 / 1 / 2 Food respectively.
//! - **D006 (Petrified Wood / 珪化木)**: on play, optionally exchange up to 2
//!   Wood for the same number of Stone (0, 1, or 2).

use serde::{Deserialize, Serialize};

/// Crop type on a sown field for C008 (Plant Fertilizer / 植物性肥料).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FieldCropKind {
    Grain,
    Vegetable,
}

/// Evaluate C008 (Plant Fertilizer / 植物性肥料):
/// Adds 1 good of the same type to every field currently holding exactly 1 good,
/// returning the total number of goods added.
pub fn apply_c008_plant_fertilizer(fields: &mut [Option<(FieldCropKind, u32)>]) -> u32 {
    let mut added = 0;
    for slot in fields.iter_mut() {
        if let Some((_, count)) = slot {
            if *count == 1 {
                *count += 1;
                added += 1;
            }
        }
    }
    added
}

/// Animal purchase choice for C009 (Automatic Water Trough / 自動水受け皿).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum C009AnimalChoice {
    Sheep,
    Boar,
    Cattle,
}

impl C009AnimalChoice {
    pub const fn food_cost(self) -> u32 {
        match self {
            Self::Sheep => 0,
            Self::Boar => 1,
            Self::Cattle => 2,
        }
    }
}

/// Resolution of C009 (Automatic Water Trough / 自動水受け皿) on play.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct C009Resolution {
    pub bought: Option<C009AnimalChoice>,
    pub food_spent: u32,
    pub remaining_food: u32,
}

/// Evaluate C009 (Automatic Water Trough / 自動水受け皿):
/// If `choice` is `Some(animal)` and the player has capacity (`has_capacity`)
/// and enough `current_food` (0/1/2 for Sheep/Boar/Cattle), buys 1 animal;
/// otherwise fails or declines cleanly.
pub fn evaluate_c009_automatic_water_trough(
    choice: Option<C009AnimalChoice>,
    has_capacity: bool,
    current_food: u32,
) -> Result<C009Resolution, &'static str> {
    let Some(animal) = choice else {
        return Ok(C009Resolution {
            bought: None,
            food_spent: 0,
            remaining_food: current_food,
        });
    };
    if !has_capacity {
        return Err("C009 requires capacity to accommodate the chosen animal");
    }
    let cost = animal.food_cost();
    if current_food < cost {
        return Err("C009 requires enough food for the chosen animal");
    }
    Ok(C009Resolution {
        bought: Some(animal),
        food_spent: cost,
        remaining_food: current_food - cost,
    })
}

/// Maximum number of Wood that D006 (Petrified Wood / 珪化木) can exchange for Stone.
pub const D006_MAX_EXCHANGE: u32 = 2;

/// Evaluate D006 (Petrified Wood / 珪化木):
/// Exchanges `exchange_amount` (0, 1, or 2) Wood for the same amount of Stone,
/// returning `(wood_after, stone_gained)`.
pub fn evaluate_d006_petrified_wood(
    current_wood: u32,
    exchange_amount: u32,
) -> Result<(u32, u32), &'static str> {
    if exchange_amount > D006_MAX_EXCHANGE {
        return Err("D006 allows exchanging at most 2 wood");
    }
    if current_wood < exchange_amount {
        return Err("D006 requires enough wood for the chosen exchange");
    }
    Ok((current_wood - exchange_amount, exchange_amount))
}

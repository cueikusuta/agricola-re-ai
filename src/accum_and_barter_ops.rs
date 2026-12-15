//! Accumulation-space follow-up trades, hand-discard bonus, and pass-left animal barter
//! (`B146`, `B147`, `B166`, `E009`).

use crate::model::{Good, Supply};

fn add_good(supply: &mut Supply, good: Good, amount: u32) {
    let current = supply.get(good);
    supply.set(good, current.saturating_add(amount));
}

/// Building resources recognized by `B146` Illusionist and `E009` Barter Hut.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BuildingResource {
    Wood,
    Clay,
    Reed,
    Stone,
}

impl BuildingResource {
    pub fn into_good(self) -> Good {
        match self {
            Self::Wood => Good::Wood,
            Self::Clay => Good::Clay,
            Self::Reed => Good::Reed,
            Self::Stone => Good::Stone,
        }
    }
}

/// Livestock species gained via `B147`, `B166`, and `E009`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BarterAnimal {
    Sheep,
    Boar,
    Cattle,
}

impl BarterAnimal {
    /// Building-resource cost required per trade on `E009` Barter Hut (物々交換所).
    pub fn barter_hut_cost(self) -> u32 {
        match self {
            Self::Sheep => 2,
            Self::Boar => 3,
            Self::Cattle => 4,
        }
    }
}

/// Applies `B146` Illusionist (イリュージョニスト) after using a building-resource accumulation space.
///
/// If `discard_card_from_hand` is true, discards 1 card from `hand_size` (requires `hand_size >= 1`)
/// and grants 1 additional unit of `accumulated_resource` to `supply`.
pub fn apply_b146_illusionist_on_building_accum(
    accumulated_resource: BuildingResource,
    discard_card_from_hand: bool,
    hand_size: &mut usize,
    supply: &mut Supply,
) -> Result<bool, String> {
    if !discard_card_from_hand {
        return Ok(false);
    }
    if *hand_size == 0 {
        return Err("B146 requires at least 1 card in hand to discard".to_string());
    }
    *hand_size -= 1;
    add_good(supply, accumulated_resource.into_good(), 1);
    Ok(true)
}

/// Applies `B147` Green Huntsman (緑衣の狩人) after using a wood accumulation space.
///
/// If `pay_grain_for_boar` is true, pays 1 grain and returns `Some(BarterAnimal::Boar)`.
pub fn apply_b147_green_huntsman_after_wood_accum(
    pay_grain_for_boar: bool,
    supply: &mut Supply,
) -> Result<Option<BarterAnimal>, String> {
    if !pay_grain_for_boar {
        return Ok(None);
    }
    supply.pay(Good::Grain, 1)?;
    Ok(Some(BarterAnimal::Boar))
}

/// Applies `B166` Cattlewoman (牛飼いの女) after using the Take 1 Grain action space.
///
/// If `pay_food_for_cattle` is true, pays 1 food and returns `Some(BarterAnimal::Cattle)`.
pub fn apply_b166_cattlewoman_after_take_grain(
    pay_food_for_cattle: bool,
    supply: &mut Supply,
) -> Result<Option<BarterAnimal>, String> {
    if !pay_food_for_cattle {
        return Ok(None);
    }
    supply.pay(Good::Food, 1)?;
    Ok(Some(BarterAnimal::Cattle))
}

/// Single trade request for `E009` Barter Hut (物々交換所).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BarterHutTrade {
    pub target: BarterAnimal,
    /// Exact building resources paid for this trade (sum must equal `target.barter_hut_cost()`).
    pub payment: Vec<(BuildingResource, u32)>,
}

/// Outcome of playing `E009` Barter Hut (物々交換所).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BarterHutOutcome {
    pub animals_gained: Vec<BarterAnimal>,
    /// `E009` is never placed in front of the player; it always passes to the left neighbor's hand.
    pub pass_left_to_hand: bool,
}

/// Applies `E009` Barter Hut (物々交換所) on play.
///
/// Allows up to 2 trades of 2/3/4 building resources for 1 Sheep/Boar/Cattle respectively,
/// validating payments atomically before mutating `supply`, and marks `pass_left_to_hand = true`.
pub fn apply_e009_barter_hut_on_play(
    trades: &[BarterHutTrade],
    supply: &mut Supply,
) -> Result<BarterHutOutcome, String> {
    if trades.len() > 2 {
        return Err(format!(
            "E009 allows at most 2 barter trades, got {}",
            trades.len()
        ));
    }

    let mut needed_wood = 0u32;
    let mut needed_clay = 0u32;
    let mut needed_reed = 0u32;
    let mut needed_stone = 0u32;

    for (idx, trade) in trades.iter().enumerate() {
        let required = trade.target.barter_hut_cost();
        let paid: u32 = trade.payment.iter().map(|&(_, n)| n).sum();
        if paid != required {
            return Err(format!(
                "E009 trade #{idx} for {:?} requires {required} building resources, got {paid}",
                trade.target
            ));
        }
        for &(res, n) in &trade.payment {
            match res {
                BuildingResource::Wood => needed_wood += n,
                BuildingResource::Clay => needed_clay += n,
                BuildingResource::Reed => needed_reed += n,
                BuildingResource::Stone => needed_stone += n,
            }
        }
    }

    if supply.get(Good::Wood) < needed_wood
        || supply.get(Good::Clay) < needed_clay
        || supply.get(Good::Reed) < needed_reed
        || supply.get(Good::Stone) < needed_stone
    {
        return Err("insufficient building resources for E009 barter trades".to_string());
    }

    if needed_wood > 0 {
        supply.pay(Good::Wood, needed_wood)?;
    }
    if needed_clay > 0 {
        supply.pay(Good::Clay, needed_clay)?;
    }
    if needed_reed > 0 {
        supply.pay(Good::Reed, needed_reed)?;
    }
    if needed_stone > 0 {
        supply.pay(Good::Stone, needed_stone)?;
    }

    Ok(BarterHutOutcome {
        animals_gained: trades.iter().map(|t| t.target).collect(),
        pass_left_to_hand: true,
    })
}

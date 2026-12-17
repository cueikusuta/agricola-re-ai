//! Post-action and harvest food-purchase / bonus-choice operations (`D137`, `D073`, `C138`, `D113`).

use crate::model::{Good, Supply};

fn add_good(supply: &mut Supply, good: Good, amount: u32) {
    let current = supply.get(good);
    supply.set(good, current.saturating_add(amount));
}

/// Livestock species returned by cards that grant or sell animals without mutating farm layout directly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AnimalKind {
    Sheep,
    Boar,
    Cattle,
}

/// Items purchasable after using a Lesson action space via `D137` Trade Teacher (交易教師).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TradeTeacherItem {
    Grain,
    Stone,
    Sheep,
    Boar,
    Cattle,
    Vegetable,
}

impl TradeTeacherItem {
    pub fn food_cost(self) -> u32 {
        match self {
            Self::Grain | Self::Stone | Self::Sheep | Self::Boar => 1,
            Self::Cattle | Self::Vegetable => 2,
        }
    }
}

/// Result of resolving `D137` Trade Teacher after a Lesson action space.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TradeTeacherOutcome {
    pub food_paid: u32,
    pub resources_gained: Vec<(Good, u32)>,
    pub animals_gained: Vec<(AnimalKind, u32)>,
}

/// Applies `D137` Trade Teacher (交易教師) after using a Lesson action space.
///
/// Allows buying up to 2 **distinct** items:
/// - 1 food each: Grain, Stone, Sheep, Boar
/// - 2 food each: Cattle, Vegetable
pub fn apply_d137_trade_teacher_after_lesson(
    selections: &[TradeTeacherItem],
    supply: &mut Supply,
) -> Result<TradeTeacherOutcome, String> {
    if selections.len() > 2 {
        return Err(format!(
            "D137 allows purchasing at most 2 items, got {}",
            selections.len()
        ));
    }
    if selections.len() == 2 && selections[0] == selections[1] {
        return Err("D137 requires purchased items to be different types".to_string());
    }

    let total_food: u32 = selections.iter().map(|item| item.food_cost()).sum();
    if supply.get(Good::Food) < total_food {
        return Err(format!(
            "insufficient food for D137: need {total_food}, have {}",
            supply.get(Good::Food)
        ));
    }

    if total_food > 0 {
        supply.pay(Good::Food, total_food)?;
    }

    let mut outcome = TradeTeacherOutcome {
        food_paid: total_food,
        ..Default::default()
    };

    for &item in selections {
        match item {
            TradeTeacherItem::Grain => {
                add_good(supply, Good::Grain, 1);
                outcome.resources_gained.push((Good::Grain, 1));
            }
            TradeTeacherItem::Stone => {
                add_good(supply, Good::Stone, 1);
                outcome.resources_gained.push((Good::Stone, 1));
            }
            TradeTeacherItem::Vegetable => {
                add_good(supply, Good::Vegetable, 1);
                outcome.resources_gained.push((Good::Vegetable, 1));
            }
            TradeTeacherItem::Sheep => outcome.animals_gained.push((AnimalKind::Sheep, 1)),
            TradeTeacherItem::Boar => outcome.animals_gained.push((AnimalKind::Boar, 1)),
            TradeTeacherItem::Cattle => outcome.animals_gained.push((AnimalKind::Cattle, 1)),
        }
    }

    Ok(outcome)
}

/// Optional purchase after using the Fishing accumulation space via `D073` Supply Boat (補給ボート).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SupplyBoatChoice {
    Skip,
    BuyGrainFor1Food,
    BuyVegetableFor3Food,
}

/// Applies `D073` Supply Boat (補給ボート) after using Fishing.
pub fn apply_d073_supply_boat_after_fishing(
    choice: SupplyBoatChoice,
    supply: &mut Supply,
) -> Result<Option<(Good, u32)>, String> {
    match choice {
        SupplyBoatChoice::Skip => Ok(None),
        SupplyBoatChoice::BuyGrainFor1Food => {
            supply.pay(Good::Food, 1)?;
            add_good(supply, Good::Grain, 1);
            Ok(Some((Good::Grain, 1)))
        }
        SupplyBoatChoice::BuyVegetableFor3Food => {
            supply.pay(Good::Food, 3)?;
            add_good(supply, Good::Vegetable, 1);
            Ok(Some((Good::Vegetable, 1)))
        }
    }
}

/// Bonus choice offered on Day Laborer via `C138` Animal Feeder (家畜餌やり).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnimalFeederChoice {
    Skip,
    GainSheep,
    GainGrain,
    BuyBoarFor1Food,
    BuyCattleFor2Food,
}

/// Outcome of resolving `C138` Animal Feeder on Day Laborer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AnimalFeederOutcome {
    pub food_paid: u32,
    pub grain_gained: u32,
    pub animal_gained: Option<AnimalKind>,
}

/// Applies `C138` Animal Feeder (家畜餌やり) when using Day Laborer.
pub fn apply_c138_animal_feeder_on_day_laborer(
    choice: AnimalFeederChoice,
    supply: &mut Supply,
) -> Result<AnimalFeederOutcome, String> {
    match choice {
        AnimalFeederChoice::Skip => Ok(AnimalFeederOutcome::default()),
        AnimalFeederChoice::GainSheep => Ok(AnimalFeederOutcome {
            food_paid: 0,
            grain_gained: 0,
            animal_gained: Some(AnimalKind::Sheep),
        }),
        AnimalFeederChoice::GainGrain => {
            add_good(supply, Good::Grain, 1);
            Ok(AnimalFeederOutcome {
                food_paid: 0,
                grain_gained: 1,
                animal_gained: None,
            })
        }
        AnimalFeederChoice::BuyBoarFor1Food => {
            supply.pay(Good::Food, 1)?;
            Ok(AnimalFeederOutcome {
                food_paid: 1,
                grain_gained: 0,
                animal_gained: Some(AnimalKind::Boar),
            })
        }
        AnimalFeederChoice::BuyCattleFor2Food => {
            supply.pay(Good::Food, 2)?;
            Ok(AnimalFeederOutcome {
                food_paid: 2,
                grain_gained: 0,
                animal_gained: Some(AnimalKind::Cattle),
            })
        }
    }
}

/// Outcome of resolving `D113` Food Merchant (食料商人) during the field harvest phase.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FoodMerchantOutcome {
    pub vegetables_bought: u32,
    pub discounted_purchases: u32,
    pub regular_purchases: u32,
    pub food_paid: u32,
}

/// Applies `D113` Food Merchant (食料商人) during the field harvest phase.
///
/// For each grain harvested from fields (`harvested_grain_count`), the player may buy 1 vegetable:
/// - 2 food each for grains that were the last grain harvested from a field (`last_grain_from_field_count`),
/// - 3 food each for all other harvested grains.
///
/// Discounted (2-food) slots are applied first.
pub fn apply_d113_food_merchant_on_grain_harvest(
    harvested_grain_count: u32,
    last_grain_from_field_count: u32,
    buy_count: u32,
    supply: &mut Supply,
) -> Result<FoodMerchantOutcome, String> {
    if last_grain_from_field_count > harvested_grain_count {
        return Err("last_grain_from_field_count cannot exceed harvested_grain_count".to_string());
    }
    if buy_count > harvested_grain_count {
        return Err(format!(
            "D113 allows buying at most {harvested_grain_count} vegetables, requested {buy_count}"
        ));
    }

    let discounted = buy_count.min(last_grain_from_field_count);
    let regular = buy_count - discounted;
    let total_food = discounted * 2 + regular * 3;

    if total_food > 0 {
        supply.pay(Good::Food, total_food)?;
        add_good(supply, Good::Vegetable, buy_count);
    }

    Ok(FoodMerchantOutcome {
        vegetables_bought: buy_count,
        discounted_purchases: discounted,
        regular_purchases: regular,
        food_paid: total_food,
    })
}

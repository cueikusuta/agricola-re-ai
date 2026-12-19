//! Priority 4 Hard Unimplemented Card Cluster 3 (remaining 10 bga_checked cards):
//! - `C010` 二段ベッド (Bunk Beds)
//! - `C085` ねぐら作り (Den Builder)
//! - `C097` (Grain/Vegetable Seeds returning-home helper)
//! - `D010` (Rooms > people round-end family growth)
//! - `D073` (Fishing mutually exclusive food->grain/veg exchange)
//! - `D137` 交易教師 (Trading Teacher)
//! - `E025` 豊作 (Bumper Harvest)
//! - `E057` チーズフォンデュ (Cheese Fondue)
//! - `E126` 収税官 (Tax Collector)
//! - `E165` 熟練猟師 (Master Huntsman)

use crate::model::{Animal, Good, Supply};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum HardCluster3CardKind {
    C010BunkBeds,
    C085DenBuilder,
    C097SeedsHelper,
    D010GuestRoom,
    D073FishingExchange,
    D137TradingTeacher,
    E025BumperHarvest,
    E057CheeseFondue,
    E126TaxCollector,
    E165MasterHuntsman,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HouseKind {
    Wood,
    Clay,
    Stone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum D073Choice {
    OneGrainForOneFood,
    OneVegForThreeFood,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum D137Good {
    Grain,
    Stone,
    Sheep,
    Boar,
    Cattle,
    Vegetable,
}

impl D137Good {
    pub fn food_cost(self) -> u32 {
        match self {
            Self::Grain | Self::Stone | Self::Sheep | Self::Boar => 1,
            Self::Cattle | Self::Vegetable => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum E126Choice {
    TwoWood,
    TwoClay,
    OneReed,
    OneStone,
}

fn add_good(supply: &mut Supply, good: Good, amount: u32) {
    let cur = supply.get(good);
    supply.set(good, cur.saturating_add(amount));
}

/// `C010` 二段ベッド (Bunk Beds): +1 house person capacity when room count is at least 4.
pub fn c010_bonus_capacity(room_count: u8) -> u8 {
    u8::from(room_count >= 4)
}

/// `C085` ねぐら作り (Den Builder): on play, if house is Clay or Stone, owner may pay
/// 1 grain and 2 food to gain +1 permanent card person capacity.
pub fn c085_on_play_capacity(
    house: HouseKind,
    supply: &mut Supply,
    card_person_capacity: &mut u8,
) -> Result<bool, String> {
    if !matches!(house, HouseKind::Clay | HouseKind::Stone) {
        return Ok(false);
    }
    if supply.get(Good::Grain) < 1 || supply.get(Good::Food) < 2 {
        return Err("C085 requires 1 grain and 2 food".to_string());
    }
    supply.pay(Good::Grain, 1)?;
    supply.pay(Good::Food, 2)?;
    *card_person_capacity = card_person_capacity.saturating_add(1);
    Ok(true)
}

/// `C097`: during returning-home phase, if both Grain Seeds and Vegetable Seeds were
/// used this round by any player, owner gains 2 food and may play 1 occupation without
/// paying its occupation cost.
pub fn c097_returning_home(
    grain_seeds_used: bool,
    veg_seeds_used: bool,
    owner_supply: &mut Supply,
) -> bool {
    if !grain_seeds_used || !veg_seeds_used {
        return false;
    }
    add_good(owner_supply, Good::Food, 2);
    true
}

/// `D010`: at round end, if owner has more rooms than people, may pay 1 food to trigger
/// a family growth action.
pub fn d010_round_end_growth(rooms: u8, people: u8, supply: &mut Supply) -> Result<bool, String> {
    if rooms <= people {
        return Ok(false);
    }
    supply.pay(Good::Food, 1)?;
    Ok(true)
}

/// `D073`: after Fishing action, mutually exclusive exchange of 1 food -> 1 grain
/// or 3 food -> 1 vegetable.
pub fn d073_after_fishing(choice: D073Choice, supply: &mut Supply) -> Result<(), String> {
    match choice {
        D073Choice::OneGrainForOneFood => {
            supply.pay(Good::Food, 1)?;
            add_good(supply, Good::Grain, 1);
        }
        D073Choice::OneVegForThreeFood => {
            supply.pay(Good::Food, 3)?;
            add_good(supply, Good::Vegetable, 1);
        }
    }
    Ok(())
}

/// `D137` 交易教師 (Trading Teacher): after Lesson use, buy up to 2 DIFFERENT goods
/// from the general supply (grain/stone/sheep/boar: 1 food; cattle/vegetable: 2 food).
pub fn d137_after_lesson_buy(
    choices: &[D137Good],
    supply: &mut Supply,
) -> Result<(u32, Vec<D137Good>), String> {
    if choices.len() > 2 {
        return Err("D137 allows at most 2 different goods".to_string());
    }
    let mut seen = BTreeSet::new();
    let mut total_food = 0u32;
    for &g in choices {
        if !seen.insert(g) {
            return Err("D137 requires different goods".to_string());
        }
        total_food = total_food.saturating_add(g.food_cost());
    }
    supply.pay(Good::Food, total_food)?;
    for &g in choices {
        match g {
            D137Good::Grain => add_good(supply, Good::Grain, 1),
            D137Good::Stone => add_good(supply, Good::Stone, 1),
            D137Good::Vegetable => add_good(supply, Good::Vegetable, 1),
            D137Good::Sheep | D137Good::Boar | D137Good::Cattle => {}
        }
    }
    Ok((total_food, choices.to_vec()))
}

/// `E025` 豊作 (Bumper Harvest): on play (requires >= 2 grain fields), runs an owner-only
/// field phase harvesting 1 grain from each grain field.
pub fn e025_on_play_owner_field_phase(
    grain_fields: &mut [u8],
    owner_supply: &mut Supply,
) -> Result<u32, String> {
    let active_grain_fields = grain_fields.iter().filter(|&&n| n > 0).count();
    if active_grain_fields < 2 {
        return Err("E025 requires at least 2 grain fields".to_string());
    }
    let mut harvested = 0u32;
    for count in grain_fields.iter_mut() {
        if *count > 0 {
            *count -= 1;
            harvested += 1;
        }
    }
    add_good(owner_supply, Good::Grain, harvested);
    Ok(harvested)
}

/// `E057` チーズフォンデュ (Cheese Fondue): once per Bake Bread action (>= 1 grain baked),
/// gain +1 food if owner has >= 1 sheep and +1 food if owner has >= 1 cattle.
pub fn e057_after_bake_bread(
    grain_baked: u32,
    sheep_count: u32,
    cattle_count: u32,
    owner_supply: &mut Supply,
) -> u32 {
    if grain_baked == 0 {
        return 0;
    }
    let bonus = u32::from(sheep_count >= 1) + u32::from(cattle_count >= 1);
    add_good(owner_supply, Good::Food, bonus);
    bonus
}

/// `E126` 収税官 (Tax Collector): at round start, if owner's house is Stone, gain
/// 1 chosen resource (2 Wood, 2 Clay, 1 Reed, or 1 Stone).
pub fn e126_round_start(house: HouseKind, choice: E126Choice, supply: &mut Supply) -> bool {
    if house != HouseKind::Stone {
        return false;
    }
    match choice {
        E126Choice::TwoWood => add_good(supply, Good::Wood, 2),
        E126Choice::TwoClay => add_good(supply, Good::Clay, 2),
        E126Choice::OneReed => add_good(supply, Good::Reed, 1),
        E126Choice::OneStone => add_good(supply, Good::Stone, 1),
    }
    true
}

/// `E165` 熟練猟師 (Master Huntsman): on play gains 1 wild boar; each time owner
/// builds a major improvement (including fireplace -> cooking hearth), gains 1 wild boar.
pub fn e165_boar_reward(built_by_owner: bool) -> Option<(Animal, u32)> {
    if built_by_owner {
        Some((Animal::Boar, 1))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_c010_and_c085_housing() {
        assert_eq!(c010_bonus_capacity(3), 0);
        assert_eq!(c010_bonus_capacity(4), 1);

        let mut s = Supply::default();
        s.set(Good::Grain, 1);
        s.set(Good::Food, 2);
        let mut cap = 0;
        assert!(!c085_on_play_capacity(HouseKind::Wood, &mut s, &mut cap).unwrap());
        assert!(c085_on_play_capacity(HouseKind::Clay, &mut s, &mut cap).unwrap());
        assert_eq!(cap, 1);
        assert_eq!(s.get(Good::Grain), 0);
        assert_eq!(s.get(Good::Food), 0);
    }

    #[test]
    fn test_c097_and_d010() {
        let mut s = Supply::default();
        assert!(!c097_returning_home(true, false, &mut s));
        assert!(c097_returning_home(true, true, &mut s));
        assert_eq!(s.get(Good::Food), 2);

        assert!(!d010_round_end_growth(2, 2, &mut s).unwrap());
        assert!(d010_round_end_growth(3, 2, &mut s).unwrap());
        assert_eq!(s.get(Good::Food), 1);
    }

    #[test]
    fn test_d073_and_d137() {
        let mut s = Supply::default();
        s.set(Good::Food, 6);
        d073_after_fishing(D073Choice::OneVegForThreeFood, &mut s).unwrap();
        assert_eq!(s.get(Good::Vegetable), 1);
        assert_eq!(s.get(Good::Food), 3);

        assert!(d137_after_lesson_buy(&[D137Good::Stone, D137Good::Stone], &mut s).is_err());
        let (paid, bought) =
            d137_after_lesson_buy(&[D137Good::Stone, D137Good::Vegetable], &mut s).unwrap();
        assert_eq!(paid, 3);
        assert_eq!(bought.len(), 2);
        assert_eq!(s.get(Good::Stone), 1);
        assert_eq!(s.get(Good::Vegetable), 2);
        assert_eq!(s.get(Good::Food), 0);
    }

    #[test]
    fn test_e025_e057_e126_e165() {
        let mut s = Supply::default();
        let mut fields = [2, 1, 0];
        let harvested = e025_on_play_owner_field_phase(&mut fields, &mut s).unwrap();
        assert_eq!(harvested, 2);
        assert_eq!(fields, [1, 0, 0]);
        assert_eq!(s.get(Good::Grain), 2);

        assert_eq!(e057_after_bake_bread(0, 2, 1, &mut s), 0);
        assert_eq!(e057_after_bake_bread(1, 2, 1, &mut s), 2);
        assert_eq!(s.get(Good::Food), 2);

        assert!(!e126_round_start(
            HouseKind::Clay,
            E126Choice::TwoClay,
            &mut s
        ));
        assert!(e126_round_start(
            HouseKind::Stone,
            E126Choice::TwoClay,
            &mut s
        ));
        assert_eq!(s.get(Good::Clay), 2);

        assert_eq!(e165_boar_reward(true), Some((Animal::Boar, 1)));
        assert_eq!(e165_boar_reward(false), None);
    }
}

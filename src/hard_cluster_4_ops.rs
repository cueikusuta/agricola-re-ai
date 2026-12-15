//! Priority 4 Hard Unimplemented Card Cluster 4 (10 complex cards):
//! - `A097` 新入生 (Newcomer)
//! - `B014` (Round <= 7, round 12 stone-house free room)
//! - `B022` (Family size <= 4, gain 2 food + 1 family growth)
//! - `B042` (Forest Inn public action space)
//! - `B137` (4-good card storage triggered by VegetableSeeds/PigMarket/WesternQuarry/CattleMarket)
//! - `B138` (On play +2 wood; other player wood space >= 5 wood -> pay 1 food to owner)
//! - `B139` (Rounds 1..=4 returning home if board wood empty -> +1 food)
//! - `C040` (0 occupations, cost 1 grain -> +1 veg OR 1 reed -> +4 wood)
//! - `C054` (Cost return 1 stable from supply; harvest exchange 1 grain + 1 fence/wood -> 5 food)
//! - `C099` (End scoring: place food on empty fields -> 1/4/7 food = 1/2/3 VP)

use crate::model::{Good, Space, Supply};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum HardCluster4CardKind {
    A097Newcomer,
    B014StoneRoomReservation,
    B022FamilyGrowthMinor,
    B042ForestInn,
    B137FourGoodsStorage,
    B138WoodTax,
    B139EmptyWoodFood,
    C040AlternativeCost,
    C054StableReturnExchange,
    C099FoodFieldScoring,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum C040CostChoice {
    OneGrain,
    OneReed,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct B137Storage {
    pub vegetable: bool,
    pub boar: bool,
    pub stone: bool,
    pub cattle: bool,
}

impl B137Storage {
    pub fn on_play() -> Self {
        Self {
            vegetable: true,
            boar: true,
            stone: true,
            cattle: true,
        }
    }

    pub fn take_for_space(&mut self, space: Space) -> Option<&'static str> {
        match space {
            Space::VegetableSeeds if self.vegetable => {
                self.vegetable = false;
                Some("vegetable")
            }
            Space::PigMarket if self.boar => {
                self.boar = false;
                Some("boar")
            }
            Space::WesternQuarry if self.stone => {
                self.stone = false;
                Some("stone")
            }
            Space::CattleMarket if self.cattle => {
                self.cattle = false;
                Some("cattle")
            }
            _ => None,
        }
    }
}

fn add_good(supply: &mut Supply, good: Good, amount: u32) {
    let cur = supply.get(good);
    supply.set(good, cur.saturating_add(amount));
}

/// `A097` 新入生 (Newcomer): replaces a Bake Bread action (max 1 per turn) to play
/// an occupation without paying its occupation cost.
pub fn a097_replace_bake_bread(can_bake_bread: bool, used_this_turn: &mut bool) -> bool {
    if !can_bake_bread || *used_this_turn {
        return false;
    }
    *used_this_turn = true;
    true
}

/// `B014`: playable only in rounds 1..=7; at start of round 12, if owner's house is Stone,
/// grants 1 free room; otherwise marker is discarded.
pub fn b014_can_play(current_round: u8) -> bool {
    current_round <= 7
}

pub fn b014_round_12_trigger(
    marker_present: &mut bool,
    current_round: u8,
    has_stone_house: bool,
) -> bool {
    if !*marker_present || current_round != 12 {
        return false;
    }
    *marker_present = false;
    has_stone_house
}

/// `B022`: playable only with `family_size <= 4`; immediately grants 2 food and 1 family growth.
pub fn b022_on_play(family_size: &mut u8, supply: &mut Supply) -> Result<(), String> {
    if *family_size > 4 {
        return Err("B022 requires family size <= 4".to_string());
    }
    add_good(supply, Good::Food, 2);
    *family_size += 1;
    Ok(())
}

/// `B042` Forest Inn: playable in rounds 1..=6; provides a public action space.
pub fn b042_can_play(current_round: u8) -> bool {
    (1..=6).contains(&current_round)
}

/// `B138`: on play gains 2 wood; when another player uses Forest/Copse/Grove with >= 5 wood,
/// they pay 1 food to owner.
pub fn b138_on_other_wood_space(
    space: Space,
    accumulated_wood: u32,
    actor_supply: &mut Supply,
    owner_supply: &mut Supply,
) -> Result<bool, String> {
    if !matches!(space, Space::Forest | Space::Copse | Space::Grove) || accumulated_wood < 5 {
        return Ok(false);
    }
    actor_supply.pay(Good::Food, 1)?;
    add_good(owner_supply, Good::Food, 1);
    Ok(true)
}

/// `B139`: during returning-home phase in rounds 1..=4, if all board wood spaces are empty,
/// owner gains 1 food.
pub fn b139_returning_home(
    current_round: u8,
    board_wood_empty: bool,
    owner_supply: &mut Supply,
) -> bool {
    if !(1..=4).contains(&current_round) || !board_wood_empty {
        return false;
    }
    add_good(owner_supply, Good::Food, 1);
    true
}

/// `C040`: requires 0 occupations played; pay 1 grain for 1 vegetable OR pay 1 reed for 4 wood.
pub fn c040_play_with_choice(
    occupations_played: u8,
    choice: C040CostChoice,
    supply: &mut Supply,
) -> Result<(), String> {
    if occupations_played != 0 {
        return Err("C040 requires 0 occupations played".to_string());
    }
    match choice {
        C040CostChoice::OneGrain => {
            supply.pay(Good::Grain, 1)?;
            add_good(supply, Good::Vegetable, 1);
        }
        C040CostChoice::OneReed => {
            supply.pay(Good::Reed, 1)?;
            add_good(supply, Good::Wood, 4);
        }
    }
    Ok(())
}

/// `C054`: cost returns 1 stable from supply; each harvest may exchange 1 grain + 1 wood
/// (fence proxy) for 5 food.
pub fn c054_play_return_stable(stables_in_supply: &mut u8) -> Result<(), String> {
    if *stables_in_supply == 0 {
        return Err("C054 requires returning 1 stable from supply".to_string());
    }
    *stables_in_supply -= 1;
    Ok(())
}

pub fn c054_harvest_exchange(supply: &mut Supply) -> Result<(), String> {
    if supply.get(Good::Grain) < 1 || supply.get(Good::Wood) < 1 {
        return Err("C054 harvest exchange requires 1 grain and 1 wood".to_string());
    }
    supply.pay(Good::Grain, 1)?;
    supply.pay(Good::Wood, 1)?;
    add_good(supply, Good::Food, 5);
    Ok(())
}

/// `C099`: at end scoring, each empty field holding exactly 1 / 4 / 7 food yields 1 / 2 / 3 VP.
pub fn c099_score_food_fields(food_per_empty_field: &[u32]) -> i32 {
    food_per_empty_field
        .iter()
        .map(|&n| match n {
            1 => 1,
            4 => 2,
            7 => 3,
            _ => 0,
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_a097_b014_b022_b042() {
        let mut used = false;
        assert!(a097_replace_bake_bread(true, &mut used));
        assert!(!a097_replace_bake_bread(true, &mut used));

        assert!(b014_can_play(7));
        assert!(!b014_can_play(8));
        let mut marker = true;
        assert!(b014_round_12_trigger(&mut marker, 12, true));
        assert!(!marker);

        let mut fam = 4;
        let mut s = Supply::default();
        b022_on_play(&mut fam, &mut s).unwrap();
        assert_eq!(fam, 5);
        assert_eq!(s.get(Good::Food), 2);
        assert!(b022_on_play(&mut fam, &mut s).is_err());

        assert!(b042_can_play(6));
        assert!(!b042_can_play(7));
    }

    #[test]
    fn test_b137_b138_b139() {
        let mut st = B137Storage::on_play();
        assert_eq!(st.take_for_space(Space::VegetableSeeds), Some("vegetable"));
        assert_eq!(st.take_for_space(Space::VegetableSeeds), None);
        assert_eq!(st.take_for_space(Space::PigMarket), Some("boar"));
        assert_eq!(st.take_for_space(Space::WesternQuarry), Some("stone"));
        assert_eq!(st.take_for_space(Space::CattleMarket), Some("cattle"));

        let mut actor = Supply::default();
        actor.set(Good::Food, 2);
        let mut owner = Supply::default();
        assert!(!b138_on_other_wood_space(Space::Forest, 4, &mut actor, &mut owner).unwrap());
        assert!(b138_on_other_wood_space(Space::Forest, 5, &mut actor, &mut owner).unwrap());
        assert_eq!(owner.get(Good::Food), 1);

        assert!(b139_returning_home(4, true, &mut owner));
        assert!(!b139_returning_home(5, true, &mut owner));
        assert_eq!(owner.get(Good::Food), 2);
    }

    #[test]
    fn test_c040_c054_c099() {
        let mut s = Supply::default();
        s.set(Good::Reed, 1);
        c040_play_with_choice(0, C040CostChoice::OneReed, &mut s).unwrap();
        assert_eq!(s.get(Good::Wood), 4);
        assert!(c040_play_with_choice(1, C040CostChoice::OneGrain, &mut s).is_err());

        let mut stables = 4;
        c054_play_return_stable(&mut stables).unwrap();
        assert_eq!(stables, 3);
        s.set(Good::Grain, 1);
        c054_harvest_exchange(&mut s).unwrap();
        assert_eq!(s.get(Good::Food), 5);

        assert_eq!(c099_score_food_fields(&[1, 4, 7, 2, 0]), 6);
    }
}

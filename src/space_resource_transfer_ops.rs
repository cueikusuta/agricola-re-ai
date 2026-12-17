//! Direct action-space resource placement, leave-behind, extraction, and cross-space
//! transfer foundation primitives (#596).
//!
//! Supports both accumulating and non-accumulating action spaces carrying mixed goods
//! and animals:
//! - Placing goods from player supply onto an action space (e.g. E015, E152, D101).
//! - Direct extraction from or leave-behind on a space (e.g. D138 Pet Lover leaving
//!   an exact-1 animal on a space and gaining a matching animal from common supply).
//! - Atomic cross-space good transfers (e.g. E166 Roastmaster moving 1 Food between
//!   Traveling Players and Fishing).
//! - Full mixed-pile collection on space entry.

use crate::model::{Animal, Good, Supply};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Bundle of goods and animals currently sitting on an action space.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SpaceItemBundle {
    pub goods: BTreeMap<Good, u32>,
    pub animals: BTreeMap<Animal, u32>,
}

impl SpaceItemBundle {
    pub fn is_empty(&self) -> bool {
        self.goods.values().all(|&v| v == 0) && self.animals.values().all(|&v| v == 0)
    }

    pub fn add_good(&mut self, good: Good, amount: u32) {
        if amount > 0 {
            *self.goods.entry(good).or_insert(0) += amount;
        }
    }

    pub fn add_animal(&mut self, animal: Animal, amount: u32) {
        if amount > 0 {
            *self.animals.entry(animal).or_insert(0) += amount;
        }
    }

    pub fn good_count(&self, good: Good) -> u32 {
        self.goods.get(&good).copied().unwrap_or(0)
    }

    pub fn animal_count(&self, animal: Animal) -> u32 {
        self.animals.get(&animal).copied().unwrap_or(0)
    }

    pub fn total_animals(&self) -> u32 {
        self.animals.values().copied().sum()
    }

    pub fn take_good(&mut self, good: Good, amount: u32) -> Result<(), String> {
        let have = self.good_count(good);
        if have < amount {
            return Err(format!(
                "space lacks {:?}: need {}, have {}",
                good, amount, have
            ));
        }
        if have == amount {
            self.goods.remove(&good);
        } else if let Some(slot) = self.goods.get_mut(&good) {
            *slot -= amount;
        }
        Ok(())
    }

    pub fn take_animal(&mut self, animal: Animal, amount: u32) -> Result<(), String> {
        let have = self.animal_count(animal);
        if have < amount {
            return Err(format!(
                "space lacks {:?}: need {}, have {}",
                animal, amount, have
            ));
        }
        if have == amount {
            self.animals.remove(&animal);
        } else if let Some(slot) = self.animals.get_mut(&animal) {
            *slot -= amount;
        }
        Ok(())
    }
}

/// Board-wide registry of goods and animals placed on accumulating and non-accumulating spaces.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ActionSpaceItemRegistry {
    spaces: BTreeMap<u16, SpaceItemBundle>,
}

/// Result of a D138-style leave-behind animal substitution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeaveBehindAnimalGrant {
    pub space_id: u16,
    pub left_animal: Animal,
    pub gained_from_supply: Animal,
    pub bonus_goods: Vec<(Good, u32)>,
}

impl ActionSpaceItemRegistry {
    pub fn bundle(&self, space_id: u16) -> SpaceItemBundle {
        self.spaces.get(&space_id).cloned().unwrap_or_default()
    }

    /// Places goods directly from the common supply onto `space_id` (accumulating or non-accumulating).
    pub fn place_from_common_supply(&mut self, space_id: u16, good: Good, amount: u32) {
        self.spaces
            .entry(space_id)
            .or_default()
            .add_good(good, amount);
    }

    /// Places animals directly from the common supply onto `space_id`.
    pub fn place_animal_from_common_supply(&mut self, space_id: u16, animal: Animal, amount: u32) {
        self.spaces
            .entry(space_id)
            .or_default()
            .add_animal(animal, amount);
    }

    /// Atomically moves `amount` of `good` from a player's `Supply` onto `space_id`
    /// (e.g. E015 Stone onto Wood space, E152 Food onto Traveling Players, D101 Food onto Grain Utilization).
    pub fn place_from_player_supply(
        &mut self,
        space_id: u16,
        good: Good,
        amount: u32,
        player_supply: &mut Supply,
    ) -> Result<(), String> {
        if amount == 0 {
            return Err("placement amount must be greater than zero".to_string());
        }
        player_supply.pay(good, amount)?;
        self.spaces
            .entry(space_id)
            .or_default()
            .add_good(good, amount);
        Ok(())
    }

    /// Atomically transfers `amount` of `good` from `from_space` to `to_space`
    /// (e.g. E166 Roastmaster moving 1 Food between Traveling Players and Fishing).
    pub fn move_good_between_spaces(
        &mut self,
        from_space: u16,
        to_space: u16,
        good: Good,
        amount: u32,
    ) -> Result<(), String> {
        if from_space == to_space {
            return Err("source and destination spaces must differ".to_string());
        }
        if amount == 0 {
            return Err("transfer amount must be greater than zero".to_string());
        }
        let Some(src) = self.spaces.get_mut(&from_space) else {
            return Err(format!("source space {} is empty", from_space));
        };
        src.take_good(good, amount)?;
        if src.is_empty() {
            self.spaces.remove(&from_space);
        }
        self.spaces
            .entry(to_space)
            .or_default()
            .add_good(good, amount);
        Ok(())
    }

    /// Extracts `amount` of `good` directly from `space_id` into `player_supply` without
    /// clearing the rest of the space.
    pub fn extract_good_to_player(
        &mut self,
        space_id: u16,
        good: Good,
        amount: u32,
        player_supply: &mut Supply,
    ) -> Result<(), String> {
        let Some(src) = self.spaces.get_mut(&space_id) else {
            return Err(format!("space {} is empty", space_id));
        };
        src.take_good(good, amount)?;
        if src.is_empty() {
            self.spaces.remove(&space_id);
        }
        player_supply.gain(good, amount);
        Ok(())
    }

    /// Collects all goods and animals currently on `space_id`, clearing the space.
    pub fn collect_all_on_space(&mut self, space_id: u16) -> SpaceItemBundle {
        self.spaces.remove(&space_id).unwrap_or_default()
    }

    /// Evaluates D138-style leave-behind substitution: requires `space_id` to hold
    /// **exactly 1 animal total** (of a single species), leaves that animal on `space_id`,
    /// and returns a grant for 1 matching animal from common supply plus `bonus_goods`.
    pub fn leave_behind_single_animal(
        &self,
        space_id: u16,
        bonus_goods: Vec<(Good, u32)>,
    ) -> Result<LeaveBehindAnimalGrant, String> {
        let bundle = self.bundle(space_id);
        if bundle.total_animals() != 1 {
            return Err(format!(
                "space {} must contain exactly 1 animal, found {}",
                space_id,
                bundle.total_animals()
            ));
        }
        let (&animal, _) = bundle
            .animals
            .iter()
            .find(|&(_, &c)| c == 1)
            .ok_or_else(|| "single animal species not found".to_string())?;
        Ok(LeaveBehindAnimalGrant {
            space_id,
            left_animal: animal,
            gained_from_supply: animal,
            bonus_goods,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn e015_and_d101_place_from_supply_then_next_visitor_collects_mixed_pile() {
        let mut reg = ActionSpaceItemRegistry::default();
        // Forest (space 1) already has 3 Wood
        reg.place_from_common_supply(1, Good::Wood, 3);

        let mut p0 = Supply::default();
        p0.gain(Good::Stone, 1);

        // E015 places 1 Stone onto Forest
        reg.place_from_player_supply(1, Good::Stone, 1, &mut p0)
            .expect("E015 stone placement");
        assert_eq!(p0.get(Good::Stone), 0);

        // Next visitor collects both 3 Wood and 1 Stone
        let collected = reg.collect_all_on_space(1);
        assert_eq!(collected.good_count(Good::Wood), 3);
        assert_eq!(collected.good_count(Good::Stone), 1);
        assert!(reg.bundle(1).is_empty());
    }

    #[test]
    fn e166_moves_food_between_traveling_players_and_fishing_atomically() {
        let mut reg = ActionSpaceItemRegistry::default();
        reg.place_from_common_supply(10, Good::Food, 2); // Traveling Players
        reg.place_from_common_supply(11, Good::Food, 1); // Fishing

        reg.move_good_between_spaces(10, 11, Good::Food, 1)
            .expect("E166 transfer");
        assert_eq!(reg.bundle(10).good_count(Good::Food), 1);
        assert_eq!(reg.bundle(11).good_count(Good::Food), 2);

        // Insufficient food fails without changing either space
        assert!(reg.move_good_between_spaces(10, 11, Good::Food, 5).is_err());
        assert_eq!(reg.bundle(10).good_count(Good::Food), 1);
        assert_eq!(reg.bundle(11).good_count(Good::Food), 2);
    }

    #[test]
    fn d138_pet_lover_requires_exact_one_animal_and_leaves_it_on_space() {
        let mut reg = ActionSpaceItemRegistry::default();
        reg.place_animal_from_common_supply(20, Animal::Sheep, 1);

        let grant = reg
            .leave_behind_single_animal(20, vec![(Good::Food, 3), (Good::Grain, 1)])
            .expect("D138 triggers on exact 1 animal");
        assert_eq!(grant.left_animal, Animal::Sheep);
        assert_eq!(grant.gained_from_supply, Animal::Sheep);
        assert_eq!(reg.bundle(20).animal_count(Animal::Sheep), 1);

        // Adding a second animal disqualifies D138
        reg.place_animal_from_common_supply(20, Animal::Sheep, 1);
        assert!(reg.leave_behind_single_animal(20, vec![]).is_err());
    }
}

//! Shared foundation for heterogeneous (mixed-goods) accumulation space operations (#906).
//!
//! Provides pure domain vocabulary for Choice A's 22 cards:
//! - Placing arbitrary/heterogeneous goods onto an accumulation space (e.g. A056/A108)
//! - Direct taking of specific goods without occupying the space (e.g. A082 >=4 building resources)
//! - Leaving specified goods behind when collecting a space (残置)
//! - Atomic movement of goods between accumulation spaces

use crate::model::{Good, Space, Supply};
use serde::{Deserialize, Serialize};

const ALL_GOODS: [Good; 7] = [
    Good::Wood,
    Good::Clay,
    Good::Reed,
    Good::Stone,
    Good::Food,
    Good::Grain,
    Good::Vegetable,
];

/// Error returned when a mixed accumulation space operation cannot be completed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MixedPileError {
    SpaceNotTracked(Space),
    InsufficientGoodOnSpace {
        space: Space,
        good: Good,
        requested: u32,
        available: u32,
    },
    InsufficientPlayerGood {
        good: Good,
        requested: u32,
        available: u32,
    },
    BuildingThresholdNotMet {
        space: Space,
        required: u32,
        actual: u32,
    },
}

/// Heterogeneous goods pile residing on a single accumulation `Space`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MixedAccumulationPile {
    pub space: Space,
    pub goods: Supply,
}

impl MixedAccumulationPile {
    pub fn new(space: Space) -> Self {
        Self {
            space,
            goods: Supply::default(),
        }
    }

    /// Places `amount` units of `good` directly onto this accumulation space.
    pub fn place_good(&mut self, good: Good, amount: u32) {
        self.goods.gain(good, amount);
    }

    /// Takes `amount` units of `good` directly from this space without occupying it.
    pub fn take_good(&mut self, good: Good, amount: u32) -> Result<u32, MixedPileError> {
        let available = self.goods.get(good);
        if self.goods.pay(good, amount).is_err() {
            return Err(MixedPileError::InsufficientGoodOnSpace {
                space: self.space,
                good,
                requested: amount,
                available,
            });
        }
        Ok(amount)
    }

    /// Collects all goods on this space except those explicitly specified in `leave_behind` (残置).
    /// Fails atomically without mutating the pile if the space has fewer goods than requested to leave.
    pub fn take_all_except(
        &mut self,
        leave_behind: &[(Good, u32)],
    ) -> Result<Supply, MixedPileError> {
        let mut required_leave = Supply::default();
        for &(good, amount) in leave_behind {
            required_leave.gain(good, amount);
        }
        for good in ALL_GOODS {
            let need = required_leave.get(good);
            let avail = self.goods.get(good);
            if avail < need {
                return Err(MixedPileError::InsufficientGoodOnSpace {
                    space: self.space,
                    good,
                    requested: need,
                    available: avail,
                });
            }
        }
        let mut taken = Supply::default();
        for good in ALL_GOODS {
            let avail = self.goods.get(good);
            let keep = required_leave.get(good);
            let take_amt = avail - keep;
            if take_amt > 0 {
                taken.gain(good, take_amt);
            }
            self.goods.set(good, keep);
        }
        Ok(taken)
    }

    /// Total building resources (Wood + Clay + Reed + Stone) currently on this space.
    pub fn building_resource_total(&self) -> u32 {
        self.goods.building_total()
    }
}

/// Collection of heterogeneous accumulation piles across board spaces.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MixedAccumulationBoard {
    pub piles: Vec<MixedAccumulationPile>,
}

impl MixedAccumulationBoard {
    pub fn new() -> Self {
        Self { piles: Vec::new() }
    }

    fn pile_mut_or_insert(&mut self, space: Space) -> &mut MixedAccumulationPile {
        if let Some(idx) = self.piles.iter().position(|p| p.space == space) {
            &mut self.piles[idx]
        } else {
            self.piles.push(MixedAccumulationPile::new(space));
            self.piles
                .last_mut()
                .expect("just pushed MixedAccumulationPile")
        }
    }

    pub fn pile(&self, space: Space) -> Option<&MixedAccumulationPile> {
        self.piles.iter().find(|p| p.space == space)
    }

    /// Places `amount` of `good` onto `space` (creating the tracked pile if absent).
    pub fn place_on_space(&mut self, space: Space, good: Good, amount: u32) {
        self.pile_mut_or_insert(space).place_good(good, amount);
    }

    /// Takes `amount` of `good` directly from `space`.
    pub fn take_from_space(
        &mut self,
        space: Space,
        good: Good,
        amount: u32,
    ) -> Result<u32, MixedPileError> {
        let Some(pile) = self.piles.iter_mut().find(|p| p.space == space) else {
            return Err(MixedPileError::SpaceNotTracked(space));
        };
        pile.take_good(good, amount)
    }

    /// Atomically moves `amount` of `good` from `from` to `to`.
    pub fn move_between_spaces(
        &mut self,
        from: Space,
        to: Space,
        good: Good,
        amount: u32,
    ) -> Result<(), MixedPileError> {
        self.take_from_space(from, good, amount)?;
        self.place_on_space(to, good, amount);
        Ok(())
    }

    /// Lists all tracked accumulation spaces holding at least `min_building_resources`
    /// combined building resources (e.g. A082 Work Certificate threshold = 4).
    pub fn spaces_with_building_resources_at_least(
        &self,
        min_building_resources: u32,
    ) -> Vec<Space> {
        self.piles
            .iter()
            .filter(|p| p.building_resource_total() >= min_building_resources)
            .map(|p| p.space)
            .collect()
    }

    /// A082 (Work Certificate): takes `amount` of a building resource from `space`
    /// only if `space` holds at least `min_building_threshold` (4) building resources.
    pub fn take_with_building_threshold(
        &mut self,
        space: Space,
        good: Good,
        amount: u32,
        min_building_threshold: u32,
    ) -> Result<u32, MixedPileError> {
        let Some(pile) = self.piles.iter_mut().find(|p| p.space == space) else {
            return Err(MixedPileError::SpaceNotTracked(space));
        };
        let actual = pile.building_resource_total();
        if actual < min_building_threshold {
            return Err(MixedPileError::BuildingThresholdNotMet {
                space,
                required: min_building_threshold,
                actual,
            });
        }
        pile.take_good(good, amount)
    }

    /// A056 (Basket) / A108 (Mushroom Collector): exchanges `wood_amount` Wood from
    /// `player_supply` for `food_gain` Food and places the exchanged Wood directly onto `space`.
    pub fn exchange_wood_onto_space(
        &mut self,
        player_supply: &mut Supply,
        space: Space,
        wood_amount: u32,
        food_gain: u32,
    ) -> Result<(), MixedPileError> {
        let available = player_supply.get(Good::Wood);
        if player_supply.pay(Good::Wood, wood_amount).is_err() {
            return Err(MixedPileError::InsufficientPlayerGood {
                good: Good::Wood,
                requested: wood_amount,
                available,
            });
        }
        player_supply.gain(Good::Food, food_gain);
        self.place_on_space(space, Good::Wood, wood_amount);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixed_goods_place_leave_behind_and_move() {
        let mut board = MixedAccumulationBoard::new();
        board.place_on_space(Space::Forest, Good::Wood, 3);
        board.place_on_space(Space::Forest, Good::Food, 2);

        // Move 1 Wood from Forest to Fishing (heterogeneous mixing on Fishing).
        assert_eq!(
            board.move_between_spaces(Space::Forest, Space::Fishing, Good::Wood, 1),
            Ok(())
        );
        assert_eq!(board.pile(Space::Forest).unwrap().goods.get(Good::Wood), 2);
        assert_eq!(board.pile(Space::Fishing).unwrap().goods.get(Good::Wood), 1);

        // Collect all from Forest except 1 Wood left behind.
        let taken = board
            .piles
            .iter_mut()
            .find(|p| p.space == Space::Forest)
            .unwrap()
            .take_all_except(&[(Good::Wood, 1)])
            .unwrap();
        assert_eq!(taken.get(Good::Wood), 1);
        assert_eq!(taken.get(Good::Food), 2);
        assert_eq!(board.pile(Space::Forest).unwrap().goods.get(Good::Wood), 1);
        assert_eq!(board.pile(Space::Forest).unwrap().goods.get(Good::Food), 0);
    }

    #[test]
    fn a056_a108_wood_exchange_places_wood_onto_space() {
        let mut board = MixedAccumulationBoard::new();
        let mut supply = Supply::default();
        supply.gain(Good::Wood, 2);

        assert_eq!(
            board.exchange_wood_onto_space(&mut supply, Space::Forest, 1, 2),
            Ok(())
        );
        assert_eq!(supply.get(Good::Wood), 1);
        assert_eq!(supply.get(Good::Food), 2);
        assert_eq!(board.pile(Space::Forest).unwrap().goods.get(Good::Wood), 1);

        assert_eq!(
            board.exchange_wood_onto_space(&mut supply, Space::Forest, 5, 2),
            Err(MixedPileError::InsufficientPlayerGood {
                good: Good::Wood,
                requested: 5,
                available: 1,
            })
        );
    }

    #[test]
    fn a082_building_resource_threshold_take() {
        let mut board = MixedAccumulationBoard::new();
        board.place_on_space(Space::ClayPit, Good::Clay, 3);
        board.place_on_space(Space::ClayPit, Good::Food, 5); // Food does not count as building resource.
        assert!(board.spaces_with_building_resources_at_least(4).is_empty());
        assert_eq!(
            board.take_with_building_threshold(Space::ClayPit, Good::Clay, 1, 4),
            Err(MixedPileError::BuildingThresholdNotMet {
                space: Space::ClayPit,
                required: 4,
                actual: 3,
            })
        );

        // Adding 1 Wood brings building total to 4 -> eligible.
        board.place_on_space(Space::ClayPit, Good::Wood, 1);
        assert_eq!(
            board.spaces_with_building_resources_at_least(4),
            vec![Space::ClayPit]
        );
        assert_eq!(
            board.take_with_building_threshold(Space::ClayPit, Good::Clay, 1, 4),
            Ok(1)
        );
        assert_eq!(board.pile(Space::ClayPit).unwrap().goods.get(Good::Clay), 2);
    }
}

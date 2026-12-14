//! Pass-left immediate gain, exchange, renovation, and sow foundation primitives (#581).
//!
//! Covers engine blockers identified for pass-left difficulty-2 cards:
//! - Alternative cost bundles supporting both goods and animals (e.g. E002 3 Clay + 1 Reed).
//! - Total room count and planted-field count play requirements.
//! - Per-player action-space occupancy tracking (e.g. B004).
//! - Public renovation cost evaluation & atomic payment helper.
//! - Mandatory immediate sow precondition and atomic crop deduction (e.g. D008).
//! - Deterministic left-neighbor seat resolution for hidden-hand transfer.

use crate::model::{Animal, Good, Supply};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// House material tier for renovation eligibility checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum HouseTier {
    Wood,
    Clay,
    Stone,
}

impl HouseTier {
    /// Returns the next renovation tier, or `None` if already Stone.
    pub fn next_tier(self) -> Option<Self> {
        match self {
            Self::Wood => Some(Self::Clay),
            Self::Clay => Some(Self::Stone),
            Self::Stone => None,
        }
    }

    /// Standard building material required to renovate into the next tier.
    pub fn next_renovation_material(self) -> Option<Good> {
        match self {
            Self::Wood => Some(Good::Clay),
            Self::Clay => Some(Good::Stone),
            Self::Stone => None,
        }
    }
}

/// Single payable cost option consisting of goods and/or animals.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CostOption {
    pub goods: Vec<(Good, u32)>,
    pub animals: Vec<(Animal, u32)>,
}

/// Alternative cost bundle (e.g., E002 allowing standard cost OR 3 Clay + 1 Reed).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct AlternativeCostBundle {
    pub options: Vec<CostOption>,
}

/// Snapshot of farm state needed to evaluate pass-left card preconditions.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct FarmPreconditionSnapshot {
    pub total_rooms: u32,
    pub planted_fields: u32,
    pub empty_fields: u32,
    pub house_tier: Option<HouseTier>,
}

/// Preconditions required to play a pass-left immediate card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PassLeftRequirement {
    MinimumRooms(u32),
    MinimumPlantedFields(u32),
    MinimumEmptyFields(u32),
    MinimumPlayerSpaceOccupancies { space_id: u16, min_count: u32 },
    CanRenovate,
    MandatoryImmediateSow,
}

/// Tracks how many times each player has occupied each action space in the current round.
///
/// Unblocks cards like B004 that depend on per-player occupancy counts rather than
/// only aggregate space occupancy or first occupant.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct PlayerSpaceOccupancyTracker {
    counts: BTreeMap<(usize, u16), u32>,
}

impl PlayerSpaceOccupancyTracker {
    pub fn record_occupancy(&mut self, player: usize, space_id: u16) {
        *self.counts.entry((player, space_id)).or_insert(0) += 1;
    }

    pub fn count_for_player(&self, player: usize, space_id: u16) -> u32 {
        self.counts.get(&(player, space_id)).copied().unwrap_or(0)
    }

    pub fn total_for_player(&self, player: usize) -> u32 {
        self.counts
            .iter()
            .filter(|&(&(p, _), _)| p == player)
            .map(|(_, &c)| c)
            .sum()
    }

    pub fn clear_round(&mut self) {
        self.counts.clear();
    }
}

/// Minimal animal inventory snapshot for cost options requiring livestock.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct AnimalInventory {
    pub sheep: u32,
    pub boar: u32,
    pub cattle: u32,
}

impl AnimalInventory {
    pub fn get(&self, animal: Animal) -> u32 {
        match animal {
            Animal::Sheep => self.sheep,
            Animal::Boar => self.boar,
            Animal::Cattle => self.cattle,
        }
    }

    pub fn pay(&mut self, animal: Animal, amount: u32) -> Result<(), String> {
        let slot = match animal {
            Animal::Sheep => &mut self.sheep,
            Animal::Boar => &mut self.boar,
            Animal::Cattle => &mut self.cattle,
        };
        if *slot < amount {
            return Err(format!(
                "insufficient {:?}: need {}, have {}",
                animal, amount, *slot
            ));
        }
        *slot -= amount;
        Ok(())
    }
}

/// Renovation cost rule (standard `rooms * material + 1 Reed`, with optional discounts).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct RenovationDiscount {
    pub material_discount: u32,
    pub reed_discount: u32,
}

/// Outcome of resolving a pass-left card play.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PassLeftImmediateOutcome {
    pub card_id: String,
    pub chosen_cost_option: usize,
    pub passed_to_seat: Option<usize>,
    pub renovated_to: Option<HouseTier>,
    pub sowed_crops: Vec<Good>,
}

/// Resolves the left-neighbor seat index (clockwise transfer).
/// Returns `None` for solo (<= 1 player) games where there is no left neighbor.
pub fn pass_left_recipient(player_seat: usize, player_count: usize) -> Option<usize> {
    if player_count <= 1 || player_seat >= player_count {
        return None;
    }
    Some((player_seat + 1) % player_count)
}

/// Checks whether a specific `CostOption` can be paid from `supply` and `animals`.
pub fn can_pay_cost_option(
    option: &CostOption,
    supply: &Supply,
    animals: &AnimalInventory,
) -> bool {
    let mut sim_supply = supply.clone();
    for &(good, amount) in &option.goods {
        if sim_supply.pay(good, amount).is_err() {
            return false;
        }
    }
    let mut sim_animals = animals.clone();
    for &(animal, amount) in &option.animals {
        if sim_animals.pay(animal, amount).is_err() {
            return false;
        }
    }
    true
}

/// Atomically pays `bundle.options[option_index]`. On error, neither `supply` nor `animals` changes.
pub fn pay_alternative_cost(
    bundle: &AlternativeCostBundle,
    option_index: usize,
    supply: &mut Supply,
    animals: &mut AnimalInventory,
) -> Result<(), String> {
    let option = bundle
        .options
        .get(option_index)
        .ok_or_else(|| format!("cost option index {} out of range", option_index))?;
    if !can_pay_cost_option(option, supply, animals) {
        return Err("insufficient resources for chosen cost option".to_string());
    }
    for &(good, amount) in &option.goods {
        supply.pay(good, amount)?;
    }
    for &(animal, amount) in &option.animals {
        animals.pay(animal, amount)?;
    }
    Ok(())
}

/// Checks all `PassLeftRequirement` preconditions for a player.
pub fn check_pass_left_requirements(
    requirements: &[PassLeftRequirement],
    player: usize,
    farm: &FarmPreconditionSnapshot,
    supply: &Supply,
    tracker: &PlayerSpaceOccupancyTracker,
) -> Result<(), String> {
    for req in requirements {
        match *req {
            PassLeftRequirement::MinimumRooms(min_rooms) => {
                if farm.total_rooms < min_rooms {
                    return Err(format!(
                        "need at least {} rooms, have {}",
                        min_rooms, farm.total_rooms
                    ));
                }
            }
            PassLeftRequirement::MinimumPlantedFields(min_planted) => {
                if farm.planted_fields < min_planted {
                    return Err(format!(
                        "need at least {} planted fields, have {}",
                        min_planted, farm.planted_fields
                    ));
                }
            }
            PassLeftRequirement::MinimumEmptyFields(min_empty) => {
                if farm.empty_fields < min_empty {
                    return Err(format!(
                        "need at least {} empty fields, have {}",
                        min_empty, farm.empty_fields
                    ));
                }
            }
            PassLeftRequirement::MinimumPlayerSpaceOccupancies {
                space_id,
                min_count,
            } => {
                let have = tracker.count_for_player(player, space_id);
                if have < min_count {
                    return Err(format!(
                        "need at least {} occupancies on space {}, have {}",
                        min_count, space_id, have
                    ));
                }
            }
            PassLeftRequirement::CanRenovate => {
                let Some(tier) = farm.house_tier else {
                    return Err("house tier unavailable for renovation".to_string());
                };
                if tier.next_tier().is_none() {
                    return Err("house is already at maximum Stone tier".to_string());
                }
            }
            PassLeftRequirement::MandatoryImmediateSow => {
                let has_seed = supply.get(Good::Grain) > 0 || supply.get(Good::Vegetable) > 0;
                if farm.empty_fields == 0 || !has_seed {
                    return Err(
                        "mandatory immediate sow requires at least 1 empty field and 1 seed"
                            .to_string(),
                    );
                }
            }
        }
    }
    Ok(())
}

/// Computes renovation cost (`rooms * next_material + 1 Reed` minus discounts) and pays atomically.
pub fn apply_renovation(
    current_tier: HouseTier,
    room_count: u32,
    discount: RenovationDiscount,
    supply: &mut Supply,
) -> Result<HouseTier, String> {
    let next_tier = current_tier
        .next_tier()
        .ok_or_else(|| "cannot renovate beyond Stone".to_string())?;
    let material = current_tier
        .next_renovation_material()
        .ok_or_else(|| "no renovation material for Stone".to_string())?;
    let mat_cost = room_count.saturating_sub(discount.material_discount);
    let reed_cost = 1u32.saturating_sub(discount.reed_discount);

    let mut sim = supply.clone();
    sim.pay(material, mat_cost)?;
    sim.pay(Good::Reed, reed_cost)?;
    *supply = sim;
    Ok(next_tier)
}

/// Atomically deducts seeds for an immediate sow action (e.g. D008).
pub fn apply_immediate_sow(
    crops: &[Good],
    empty_fields: u32,
    supply: &mut Supply,
) -> Result<Vec<Good>, String> {
    if crops.is_empty() {
        return Err("immediate sow must plant at least 1 crop".to_string());
    }
    if crops.len() as u32 > empty_fields {
        return Err(format!(
            "cannot sow {} crops into {} empty fields",
            crops.len(),
            empty_fields
        ));
    }
    let mut sim = supply.clone();
    for &crop in crops {
        match crop {
            Good::Grain | Good::Vegetable => sim.pay(crop, 1)?,
            other => return Err(format!("invalid sow crop: {:?}", other)),
        }
    }
    *supply = sim;
    Ok(crops.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pass_left_seat_wraps_clockwise_and_handles_solo() {
        assert_eq!(pass_left_recipient(0, 4), Some(1));
        assert_eq!(pass_left_recipient(3, 4), Some(0));
        assert_eq!(pass_left_recipient(0, 1), None);
        assert_eq!(pass_left_recipient(4, 4), None);
    }

    #[test]
    fn e002_alternative_cost_bundle_pays_atomically_or_rolls_back() {
        let bundle = AlternativeCostBundle {
            options: vec![
                CostOption {
                    goods: vec![(Good::Stone, 2)],
                    animals: vec![],
                },
                CostOption {
                    goods: vec![(Good::Clay, 3), (Good::Reed, 1)],
                    animals: vec![],
                },
            ],
        };
        let mut supply = Supply::default();
        supply.gain(Good::Clay, 3);
        supply.gain(Good::Reed, 1);
        let mut animals = AnimalInventory::default();

        // Option 0 fails without mutating supply
        let before = supply.clone();
        assert!(pay_alternative_cost(&bundle, 0, &mut supply, &mut animals).is_err());
        assert_eq!(supply, before);

        // Option 1 (3 Clay + 1 Reed) succeeds
        pay_alternative_cost(&bundle, 1, &mut supply, &mut animals).expect("E002 alt cost");
        assert_eq!(supply.get(Good::Clay), 0);
        assert_eq!(supply.get(Good::Reed), 0);
    }

    #[test]
    fn b004_per_player_space_occupancy_and_planted_fields_requirements() {
        let mut tracker = PlayerSpaceOccupancyTracker::default();
        tracker.record_occupancy(0, 12);
        tracker.record_occupancy(1, 12);
        tracker.record_occupancy(0, 12);

        assert_eq!(tracker.count_for_player(0, 12), 2);
        assert_eq!(tracker.count_for_player(1, 12), 1);

        let farm = FarmPreconditionSnapshot {
            total_rooms: 3,
            planted_fields: 2,
            empty_fields: 1,
            house_tier: Some(HouseTier::Wood),
        };
        let mut supply = Supply::default();
        supply.gain(Good::Grain, 1);

        let reqs = vec![
            PassLeftRequirement::MinimumRooms(3),
            PassLeftRequirement::MinimumPlantedFields(2),
            PassLeftRequirement::MinimumPlayerSpaceOccupancies {
                space_id: 12,
                min_count: 2,
            },
            PassLeftRequirement::CanRenovate,
            PassLeftRequirement::MandatoryImmediateSow,
        ];
        assert!(check_pass_left_requirements(&reqs, 0, &farm, &supply, &tracker).is_ok());
        assert!(check_pass_left_requirements(&reqs, 1, &farm, &supply, &tracker).is_err());
    }

    #[test]
    fn renovation_and_d008_immediate_sow_are_atomic() {
        let mut supply = Supply::default();
        supply.gain(Good::Clay, 2);
        supply.gain(Good::Reed, 1);
        supply.gain(Good::Grain, 1);
        supply.gain(Good::Vegetable, 1);

        // 3 rooms with 1 clay discount -> costs 2 Clay + 1 Reed
        let tier = apply_renovation(
            HouseTier::Wood,
            3,
            RenovationDiscount {
                material_discount: 1,
                reed_discount: 0,
            },
            &mut supply,
        )
        .expect("renovation succeeds");
        assert_eq!(tier, HouseTier::Clay);
        assert_eq!(supply.get(Good::Clay), 0);
        assert_eq!(supply.get(Good::Reed), 0);

        // D008 sow fails atomically if too few empty fields
        let before_sow = supply.clone();
        assert!(apply_immediate_sow(&[Good::Grain, Good::Vegetable], 1, &mut supply).is_err());
        assert_eq!(supply, before_sow);

        let planted = apply_immediate_sow(&[Good::Grain, Good::Vegetable], 2, &mut supply)
            .expect("sow succeeds");
        assert_eq!(planted, vec![Good::Grain, Good::Vegetable]);
        assert_eq!(supply.get(Good::Grain), 0);
        assert_eq!(supply.get(Good::Vegetable), 0);
    }
}

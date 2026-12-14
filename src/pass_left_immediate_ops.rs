//! Pass-left immediate gain, exchange, renovation, and sow foundation primitives (#581).
//!
//! Covers engine blockers identified for pass-left difficulty-2 cards:
//! - Alternative cost bundles supporting both goods and animals (e.g. A004 2 food or 1 grain,
//!   A009 1 sheep). E002 is NOT an alternative cost: its cost is fixed `all_of` 3 Clay + 1 Reed,
//!   confirmed by `data/bga-card-specs/E002.json` and
//!   `docs/rule-decisions.md` Lane-C Batch C4-3.
//! - Total room count and planted-field count play requirements.
//! - Generic per-player, per-space, per-round occupancy counter. B004 itself needs
//!   `PublicState` to expose currently-placed persons and stays `needs_resolution` (Issue #347/V02).
//! - Public renovation cost evaluation & atomic payment helper, including free renovation
//!   (`free_building_resources`, e.g. E002 renovates to a clay house at no building-resource
//!   cost regardless of room count; the card's own play cost is still paid by the caller).
//! - Mandatory immediate sow of the just-gained grain only (e.g. D008: 1 grain,
//!   `source: "just_gained"`); this is not a general Sow action from stock.
//! - Deterministic left-neighbor seat resolution for hidden-hand transfer.
//!
//! Seat direction reuses `post_play_destination::left_neighbor_seat`
//! (`(seat + 1) % player_count`, clockwise next seat = left neighbor), matching the project's
//! confirmed pass direction (`docs/rule-decisions.md`: `1P -> 2P -> 3P -> 4P -> 1P`). The engine's
//! `card_zones::handle_post_play_destination` still uses the opposite
//! `(player + n - 1) % n`; that discrepancy must be resolved with a regression test before
//! `passed_to_seat` is wired into the engine. This module provides primitives only;
//! card-effect wiring is deferred.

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

/// Alternative cost bundle: pay exactly one of `options` (e.g. A004 2 food or 1 grain,
/// A009 1 sheep). Fixed `all_of` costs such as E002 (3 Clay + 1 Reed) are a single-option
/// bundle and are not alternative costs.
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
/// A generic per-round, per-player, per-space occupancy counter. B004-style "currently
/// placed persons" is a different query (`PublicState` exposure, Issue #347/V02) and is
/// intentionally not implemented here; `release_occupancy` lets callers maintain a
/// currently-placed-style count externally.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct PlayerSpaceOccupancyTracker {
    counts: BTreeMap<(usize, u16), u32>,
}

impl PlayerSpaceOccupancyTracker {
    pub fn record_occupancy(&mut self, player: usize, space_id: u16) {
        *self.counts.entry((player, space_id)).or_insert(0) += 1;
    }

    /// Releases one previously recorded occupancy for `player` on `space_id`
    /// (e.g. a person leaving the space), floored at 0.
    pub fn release_occupancy(&mut self, player: usize, space_id: u16) {
        if let Some(count) = self.counts.get_mut(&(player, space_id)) {
            if *count > 0 {
                *count -= 1;
            }
        }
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
/// When `free_building_resources` is true no building resources are collected at all
/// (e.g. E002 renovates to a clay house free of renovation cost regardless of room count;
/// the card's own play cost is still paid by the caller).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct RenovationDiscount {
    pub material_discount: u32,
    pub reed_discount: u32,
    pub free_building_resources: bool,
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
    _supply: &Supply,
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
                // The grain to sow comes from the effect itself (`source: "just_gained"`,
                // e.g. D008's 1 grain), not from stock, so only an empty field is required.
                if farm.empty_fields == 0 {
                    return Err(
                        "mandatory immediate sow requires at least 1 empty field".to_string()
                    );
                }
            }
        }
    }
    Ok(())
}

/// Computes renovation cost (`rooms * next_material + 1 Reed` minus discounts) and pays atomically.
/// When `discount.free_building_resources` is true, no payment is taken and the next tier is
/// returned immediately.
pub fn apply_renovation(
    current_tier: HouseTier,
    room_count: u32,
    discount: RenovationDiscount,
    supply: &mut Supply,
) -> Result<HouseTier, String> {
    let next_tier = current_tier
        .next_tier()
        .ok_or_else(|| "cannot renovate beyond Stone".to_string())?;
    if discount.free_building_resources {
        return Ok(next_tier);
    }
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

/// Sows the `grain_from_effect` grain just gained by an on-play effect
/// (e.g. D008: 1 grain, `source: "just_gained"`), one grain per empty field.
///
/// This is not a general Sow action: only `Good::Grain` may be sown, the amount is fixed by
/// the effect, and seeds already in stock cannot be substituted. On failure `supply` is
/// left unchanged.
pub fn apply_immediate_sow(
    grain_from_effect: u32,
    empty_fields: u32,
    supply: &mut Supply,
) -> Result<Vec<Good>, String> {
    if grain_from_effect == 0 {
        return Err("immediate sow must plant at least 1 crop".to_string());
    }
    if grain_from_effect > empty_fields {
        return Err(format!(
            "cannot sow {} grain into {} empty fields",
            grain_from_effect, empty_fields
        ));
    }
    let mut sim = supply.clone();
    sim.pay(Good::Grain, grain_from_effect)?;
    *supply = sim;
    Ok(vec![Good::Grain; grain_from_effect as usize])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::post_play_destination::left_neighbor_seat;

    #[test]
    fn pass_left_seat_wraps_clockwise_and_handles_solo() {
        // Canonical resolution lives in post_play_destination::left_neighbor_seat
        // ((seat + 1) % player_count = clockwise next seat = left neighbor).
        assert_eq!(left_neighbor_seat(0, 0), None);
        assert_eq!(left_neighbor_seat(0, 1), None);
        assert_eq!(left_neighbor_seat(0, 4), Some(1));
        assert_eq!(left_neighbor_seat(3, 4), Some(0));
        assert_eq!(left_neighbor_seat(4, 4), None);
    }

    #[test]
    fn e002_fixed_play_cost_is_single_option_and_paid_atomically() {
        // E002: fixed all_of cost 3 Clay + 1 Reed, not an alternative cost.
        let option = CostOption {
            goods: vec![(Good::Clay, 3), (Good::Reed, 1)],
            animals: vec![],
        };
        let mut supply = Supply::default();
        supply.gain(Good::Clay, 3);
        supply.gain(Good::Reed, 1);
        let mut animals = AnimalInventory::default();

        assert!(can_pay_cost_option(&option, &supply, &animals));

        let bundle = AlternativeCostBundle {
            options: vec![option],
        };
        pay_alternative_cost(&bundle, 0, &mut supply, &mut animals).expect("E002 cost");
        assert_eq!(supply.get(Good::Clay), 0);
        assert_eq!(supply.get(Good::Reed), 0);

        // Out-of-range option index fails without mutating supply or animals.
        let before = (supply.clone(), animals.clone());
        assert!(pay_alternative_cost(&bundle, 1, &mut supply, &mut animals).is_err());
        assert_eq!((supply, animals), before);
    }

    #[test]
    fn a004_alternative_cost_one_of_food_or_grain_pays_atomically() {
        // A004: cost_expr one_of(2 Food / 1 Grain).
        let bundle = AlternativeCostBundle {
            options: vec![
                CostOption {
                    goods: vec![(Good::Food, 2)],
                    animals: vec![],
                },
                CostOption {
                    goods: vec![(Good::Grain, 1)],
                    animals: vec![],
                },
            ],
        };
        let mut supply = Supply::default();
        supply.gain(Good::Food, 2);
        let mut animals = AnimalInventory::default();

        // Option 0 (2 Food) succeeds atomically.
        pay_alternative_cost(&bundle, 0, &mut supply, &mut animals).expect("A004 option 0");
        assert_eq!(supply.get(Good::Food), 0);

        // Option 1 (1 Grain) fails without mutating when no grain is available.
        let before = supply.clone();
        assert!(pay_alternative_cost(&bundle, 1, &mut supply, &mut animals).is_err());
        assert_eq!(supply, before);

        supply.gain(Good::Grain, 1);
        pay_alternative_cost(&bundle, 1, &mut supply, &mut animals).expect("A004 option 1");
        assert_eq!(supply.get(Good::Grain), 0);
    }

    #[test]
    fn a009_animal_cost_one_sheep_pays_atomically() {
        // A009: animal cost 1 Sheep.
        let bundle = AlternativeCostBundle {
            options: vec![CostOption {
                goods: vec![],
                animals: vec![(Animal::Sheep, 1)],
            }],
        };
        let mut supply = Supply::default();
        let mut animals = AnimalInventory {
            sheep: 1,
            boar: 0,
            cattle: 0,
        };

        pay_alternative_cost(&bundle, 0, &mut supply, &mut animals).expect("A009 cost");
        assert_eq!(animals.sheep, 0);

        // Insufficient livestock fails atomically.
        let mut animals = AnimalInventory::default();
        let before = (supply.clone(), animals.clone());
        assert!(pay_alternative_cost(&bundle, 0, &mut supply, &mut animals).is_err());
        assert_eq!((supply, animals), before);
    }

    #[test]
    fn player_space_occupancy_tracker_semantics() {
        // Generic per-round per-player per-space counter (not a B004 play precondition;
        // B004 stays needs_resolution until PublicState exposes currently-placed persons).
        let mut tracker = PlayerSpaceOccupancyTracker::default();
        tracker.record_occupancy(0, 12);
        tracker.record_occupancy(1, 12);
        tracker.record_occupancy(0, 12);

        assert_eq!(tracker.count_for_player(0, 12), 2);
        assert_eq!(tracker.count_for_player(1, 12), 1);
        assert_eq!(tracker.total_for_player(0), 2);

        tracker.release_occupancy(0, 12);
        assert_eq!(tracker.count_for_player(0, 12), 1);
        tracker.release_occupancy(0, 12);
        tracker.release_occupancy(0, 12); // floored at 0
        assert_eq!(tracker.count_for_player(0, 12), 0);

        // Re-record occupancies for the requirements check (tracker was emptied above for player 0).
        // Player 1 still has 1 occupancy from initial setup (line 465); keep it at 1 to test failure branch.
        tracker.record_occupancy(0, 12);
        tracker.record_occupancy(0, 12);

        let farm = FarmPreconditionSnapshot {
            total_rooms: 3,
            planted_fields: 2,
            empty_fields: 1,
            house_tier: Some(HouseTier::Wood),
        };
        let supply = Supply::default();
        let reqs = vec![
            PassLeftRequirement::MinimumRooms(3),
            PassLeftRequirement::MinimumPlantedFields(2),
            PassLeftRequirement::MinimumPlayerSpaceOccupancies {
                space_id: 12,
                min_count: 2,
            },
        ];
        assert!(check_pass_left_requirements(&reqs, 0, &farm, &supply, &tracker).is_ok());
        assert!(check_pass_left_requirements(&reqs, 1, &farm, &supply, &tracker).is_err());

        tracker.clear_round();
        assert_eq!(tracker.total_for_player(1), 0);
    }

    #[test]
    fn renovation_paid_and_free_are_atomic() {
        // Paid: 3 rooms with 1 clay discount -> 2 Clay + 1 Reed.
        let mut supply = Supply::default();
        supply.gain(Good::Clay, 2);
        supply.gain(Good::Reed, 1);
        let tier = apply_renovation(
            HouseTier::Wood,
            3,
            RenovationDiscount {
                material_discount: 1,
                reed_discount: 0,
                free_building_resources: false,
            },
            &mut supply,
        )
        .expect("renovation succeeds");
        assert_eq!(tier, HouseTier::Clay);
        assert_eq!(supply.get(Good::Clay), 0);
        assert_eq!(supply.get(Good::Reed), 0);

        // Free: E002 renovates wood -> clay at no building-resource cost even with 4 rooms
        // and an otherwise empty supply.
        let mut supply = Supply::default();
        let tier = apply_renovation(
            HouseTier::Wood,
            4,
            RenovationDiscount {
                material_discount: 0,
                reed_discount: 0,
                free_building_resources: true,
            },
            &mut supply,
        )
        .expect("free renovation succeeds");
        assert_eq!(tier, HouseTier::Clay);
        assert_eq!(supply.get(Good::Clay), 0);
        assert_eq!(supply.get(Good::Reed), 0);

        // Paid failure is atomic: insufficient clay leaves supply unchanged.
        let mut supply = Supply::default();
        supply.gain(Good::Clay, 1);
        supply.gain(Good::Reed, 1);
        let before = supply.clone();
        assert!(apply_renovation(
            HouseTier::Wood,
            3,
            RenovationDiscount {
                material_discount: 0,
                reed_discount: 0,
                free_building_resources: false,
            },
            &mut supply,
        )
        .is_err());
        assert_eq!(supply, before);

        // reed_discount saturates at the 1 Reed charge (never underflows).
        let mut supply = Supply::default();
        supply.gain(Good::Clay, 3);
        let tier = apply_renovation(
            HouseTier::Wood,
            3,
            RenovationDiscount {
                material_discount: 0,
                reed_discount: 5,
                free_building_resources: false,
            },
            &mut supply,
        )
        .expect("reed discount saturates");
        assert_eq!(tier, HouseTier::Clay);
        assert_eq!(supply.get(Good::Clay), 0);
        assert_eq!(supply.get(Good::Reed), 0);
    }

    #[test]
    fn d008_immediate_sow_sows_only_just_gained_grain() {
        // D008: gain 1 grain, then must sow that 1 grain immediately into an empty field.
        let mut supply = Supply::default();
        supply.gain(Good::Grain, 1); // the just-gained grain

        let planted = apply_immediate_sow(1, 1, &mut supply).expect("sow succeeds");
        assert_eq!(planted, vec![Good::Grain]);
        assert_eq!(supply.get(Good::Grain), 0);

        // Not a general Sow: grain count is fixed by the effect; 0 grain is rejected.
        let mut supply = Supply::default();
        supply.gain(Good::Grain, 5);
        assert!(apply_immediate_sow(0, 5, &mut supply).is_err());

        // Too few empty fields fails atomically (stock vegetables are never sown).
        let mut supply = Supply::default();
        supply.gain(Good::Grain, 1);
        supply.gain(Good::Vegetable, 5);
        let before = supply.clone();
        assert!(apply_immediate_sow(2, 1, &mut supply).is_err());
        assert_eq!(supply, before);
    }

    #[test]
    fn pass_left_requirements_cover_negative_branches() {
        let supply = Supply::default();
        let empty_farm = FarmPreconditionSnapshot {
            total_rooms: 1,
            planted_fields: 0,
            empty_fields: 0,
            house_tier: None,
        };
        let stone_farm = FarmPreconditionSnapshot {
            total_rooms: 1,
            planted_fields: 0,
            empty_fields: 0,
            house_tier: Some(HouseTier::Stone),
        };
        let tracker = PlayerSpaceOccupancyTracker::default();

        assert!(check_pass_left_requirements(
            &[PassLeftRequirement::MinimumRooms(2)],
            0,
            &empty_farm,
            &supply,
            &tracker,
        )
        .is_err());
        assert!(check_pass_left_requirements(
            &[PassLeftRequirement::MinimumPlantedFields(1)],
            0,
            &empty_farm,
            &supply,
            &tracker,
        )
        .is_err());
        assert!(check_pass_left_requirements(
            &[PassLeftRequirement::MinimumEmptyFields(1)],
            0,
            &empty_farm,
            &supply,
            &tracker,
        )
        .is_err());
        assert!(check_pass_left_requirements(
            &[PassLeftRequirement::CanRenovate],
            0,
            &empty_farm,
            &supply,
            &tracker,
        )
        .is_err());
        assert!(check_pass_left_requirements(
            &[PassLeftRequirement::CanRenovate],
            0,
            &stone_farm,
            &supply,
            &tracker,
        )
        .is_err()); // already at maximum Stone tier
                    // MandatoryImmediateSow needs an empty field only; stock seed is not required.
        assert!(check_pass_left_requirements(
            &[PassLeftRequirement::MandatoryImmediateSow],
            0,
            &empty_farm,
            &supply,
            &tracker,
        )
        .is_err());
    }

    #[test]
    fn can_pay_cost_option_and_animal_inventory_semantics() {
        let supply = Supply::default();
        let animals = AnimalInventory::default();
        let option = CostOption {
            goods: vec![(Good::Clay, 3)],
            animals: vec![],
        };
        assert!(!can_pay_cost_option(&option, &supply, &animals));

        let animals = AnimalInventory {
            sheep: 1,
            boar: 0,
            cattle: 0,
        };
        let option = CostOption {
            goods: vec![],
            animals: vec![(Animal::Sheep, 1)],
        };
        assert!(can_pay_cost_option(&option, &supply, &animals));
    }
}

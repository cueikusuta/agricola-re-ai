//! Action-space resource transfer Group-C2 card operations (Issue #797 / Kanban `t_46dcc4af`):
//! C102 (Tree Guard), C114 (Soil Scientist), C130 (Outskirts Director), and C156 (Hoof Caregiver).
//!
//! Built directly on top of `crate::space_resource_transfer_ops::ActionSpaceItemRegistry`
//! while preserving all `LOG_VERSION=5` hash invariants.

use crate::model::{Animal, Good, Supply};
use crate::space_resource_transfer_ops::ActionSpaceItemRegistry;

/// C102 (森林保護者 / Tree Guard):
/// After using a wood accumulation space (Forest / Copse / Grove), the owner may return 4 wood
/// from their supply onto that space to gain 2 stone, 1 clay, 1 reed, and 1 grain.
pub fn apply_c102_tree_guard(
    registry: &mut ActionSpaceItemRegistry,
    space_id: u16,
    is_wood_accum_space: bool,
    supply: &mut Supply,
) -> Result<(), String> {
    if !is_wood_accum_space {
        return Err(format!(
            "C102 only triggers on a wood accumulation space (space {space_id})"
        ));
    }
    registry.place_from_player_supply(space_id, Good::Wood, 4, supply)?;
    supply.gain(Good::Stone, 2);
    supply.gain(Good::Clay, 1);
    supply.gain(Good::Reed, 1);
    supply.grain += 1;
    Ok(())
}

/// Which accumulation space category triggered C114 (Soil Scientist / 土壌科学者).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum C114SpaceKind {
    ClayAccumulation,
    StoneAccumulation,
}

/// C114 (土壌科学者 / Soil Scientist):
/// After using a clay accumulation space, may place 1 stone from supply onto that space to gain
/// 2 grain; after using a stone accumulation space, may place 2 clay from supply onto that space
/// to gain 1 vegetable.
pub fn apply_c114_soil_scientist(
    registry: &mut ActionSpaceItemRegistry,
    space_id: u16,
    kind: C114SpaceKind,
    supply: &mut Supply,
) -> Result<(), String> {
    match kind {
        C114SpaceKind::ClayAccumulation => {
            registry.place_from_player_supply(space_id, Good::Stone, 1, supply)?;
            supply.grain += 2;
        }
        C114SpaceKind::StoneAccumulation => {
            registry.place_from_player_supply(space_id, Good::Clay, 2, supply)?;
            supply.vegetable += 1;
        }
    }
    Ok(())
}

/// Which of the two paired accumulation spaces was used for C130 (Outskirts Director).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum C130UsedSpace {
    Grove,
    Hollow,
}

/// Result of applying C130 (Outskirts Director / 郊外指導者).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C130OutskirtsDirectorOutcome {
    pub placed_reed: u32,
    pub target_space_id: Option<u16>,
    pub can_place_extra_worker: bool,
}

/// C130 (郊外指導者 / Outskirts Director):
/// After using Grove or Hollow, the owner may place 2 reed from the common supply onto the other
/// space to immediately place another unplaced person (chained optional steps).
pub fn apply_c130_outskirts_director(
    registry: &mut ActionSpaceItemRegistry,
    used: C130UsedSpace,
    grove_space_id: u16,
    hollow_space_id: u16,
    place_reed: bool,
    remaining_unplaced_workers: u32,
) -> C130OutskirtsDirectorOutcome {
    if !place_reed {
        return C130OutskirtsDirectorOutcome {
            placed_reed: 0,
            target_space_id: None,
            can_place_extra_worker: false,
        };
    }
    let target = match used {
        C130UsedSpace::Grove => hollow_space_id,
        C130UsedSpace::Hollow => grove_space_id,
    };
    registry.place_from_common_supply(target, Good::Reed, 2);
    C130OutskirtsDirectorOutcome {
        placed_reed: 2,
        target_space_id: Some(target),
        can_place_extra_worker: remaining_unplaced_workers > 0,
    }
}

/// Result of applying C156 (Hoof Caregiver / 装蹄師).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C156HoofCaregiverOutcome {
    pub cattle_on_market_after: u32,
    pub gained_grain: u32,
    pub gained_food: u32,
}

/// C156 (装蹄師 / Hoof Caregiver):
/// On play, place 1 cattle from the common supply onto the Cattle Market space, then gain
/// 1 grain and 1 food for each cattle currently on the Cattle Market.
pub fn apply_c156_hoof_caregiver(
    registry: &mut ActionSpaceItemRegistry,
    cattle_market_space_id: u16,
    supply: &mut Supply,
) -> C156HoofCaregiverOutcome {
    registry.place_animal_from_common_supply(cattle_market_space_id, Animal::Cattle, 1);
    let cattle_count = registry
        .bundle(cattle_market_space_id)
        .animal_count(Animal::Cattle);
    supply.grain += cattle_count;
    supply.food += cattle_count;
    C156HoofCaregiverOutcome {
        cattle_on_market_after: cattle_count,
        gained_grain: cattle_count,
        gained_food: cattle_count,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c102_returns_four_wood_for_mixed_resources() {
        let mut reg = ActionSpaceItemRegistry::default();
        let mut supply = Supply {
            wood: 5,
            ..Supply::default()
        };

        apply_c102_tree_guard(&mut reg, 1, true, &mut supply).unwrap();
        assert_eq!(supply.wood, 1);
        assert_eq!(supply.stone, 2);
        assert_eq!(supply.clay, 1);
        assert_eq!(supply.reed, 1);
        assert_eq!(supply.grain, 1);
        assert_eq!(reg.bundle(1).good_count(Good::Wood), 4);
        assert!(apply_c102_tree_guard(&mut reg, 2, false, &mut supply).is_err());
    }

    #[test]
    fn c114_handles_both_clay_and_stone_space_exchanges() {
        let mut reg = ActionSpaceItemRegistry::default();
        let mut supply = Supply {
            stone: 1,
            clay: 2,
            ..Supply::default()
        };

        apply_c114_soil_scientist(&mut reg, 10, C114SpaceKind::ClayAccumulation, &mut supply)
            .unwrap();
        assert_eq!(supply.stone, 0);
        assert_eq!(supply.grain, 2);
        assert_eq!(reg.bundle(10).good_count(Good::Stone), 1);

        apply_c114_soil_scientist(&mut reg, 11, C114SpaceKind::StoneAccumulation, &mut supply)
            .unwrap();
        assert_eq!(supply.clay, 0);
        assert_eq!(supply.vegetable, 1);
        assert_eq!(reg.bundle(11).good_count(Good::Clay), 2);

        assert!(apply_c114_soil_scientist(
            &mut reg,
            10,
            C114SpaceKind::ClayAccumulation,
            &mut supply
        )
        .is_err());
    }

    #[test]
    fn c130_places_two_reed_on_paired_space_and_chains_worker() {
        let mut reg = ActionSpaceItemRegistry::default();

        let skipped =
            apply_c130_outskirts_director(&mut reg, C130UsedSpace::Grove, 30, 31, false, 2);
        assert_eq!(skipped.placed_reed, 0);
        assert_eq!(skipped.target_space_id, None);
        assert!(!skipped.can_place_extra_worker);

        let from_grove =
            apply_c130_outskirts_director(&mut reg, C130UsedSpace::Grove, 30, 31, true, 1);
        assert_eq!(from_grove.placed_reed, 2);
        assert_eq!(from_grove.target_space_id, Some(31));
        assert!(from_grove.can_place_extra_worker);
        assert_eq!(reg.bundle(31).good_count(Good::Reed), 2);

        let from_hollow_no_worker =
            apply_c130_outskirts_director(&mut reg, C130UsedSpace::Hollow, 30, 31, true, 0);
        assert_eq!(from_hollow_no_worker.target_space_id, Some(30));
        assert!(!from_hollow_no_worker.can_place_extra_worker);
        assert_eq!(reg.bundle(30).good_count(Good::Reed), 2);
    }

    #[test]
    fn c156_adds_cattle_to_market_and_grants_grain_and_food_per_cattle() {
        let mut reg = ActionSpaceItemRegistry::default();
        reg.place_animal_from_common_supply(40, Animal::Cattle, 2);
        let mut supply = Supply::default();

        let out = apply_c156_hoof_caregiver(&mut reg, 40, &mut supply);
        assert_eq!(
            out,
            C156HoofCaregiverOutcome {
                cattle_on_market_after: 3,
                gained_grain: 3,
                gained_food: 3,
            }
        );
        assert_eq!(supply.grain, 3);
        assert_eq!(supply.food, 3);
        assert_eq!(reg.bundle(40).animal_count(Animal::Cattle), 3);
    }
}

//! Action-space resource transfer Group-BC1 card operations (Issue #796 / Kanban `t_764e8b55`):
//! B028 (Forestry Studies), B081 (Handcart), C036 (Clay Deposit), and C093 (Stone Gatherer).
//!
//! Built directly on top of `crate::space_resource_transfer_ops::ActionSpaceItemRegistry`
//! while preserving all `LOG_VERSION=5` hash invariants.

use crate::model::{Good, Supply};
use crate::space_resource_transfer_ops::ActionSpaceItemRegistry;

/// Result of applying B028 (Forestry Studies / 林学教育).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct B028ForestryStudiesOutcome {
    pub space_id: u16,
    pub returned_wood: u32,
    pub free_occupation_play: bool,
}

/// B028 (林学教育 / Forestry Studies):
/// When using the Forest accumulation space, the owner may return 2 wood from their supply
/// onto that accumulation space to play 1 occupation without paying its food cost.
pub fn apply_b028_forestry_studies(
    registry: &mut ActionSpaceItemRegistry,
    space_id: u16,
    is_forest_accum_space: bool,
    supply: &mut Supply,
) -> Result<B028ForestryStudiesOutcome, String> {
    if !is_forest_accum_space {
        return Err(format!(
            "B028 only triggers on the Forest accumulation space (space {space_id})"
        ));
    }
    registry.place_from_player_supply(space_id, Good::Wood, 2, supply)?;
    Ok(B028ForestryStudiesOutcome {
        space_id,
        returned_wood: 2,
        free_occupation_play: true,
    })
}

/// Minimum accumulated quantity required on an action space for B081 (Handcart / 手引き車).
pub fn b081_handcart_threshold(good: Good) -> Option<u32> {
    match good {
        Good::Wood => Some(6),
        Good::Clay => Some(5),
        Good::Reed => Some(4),
        Good::Stone => Some(4),
        _ => None,
    }
}

/// B081 (手引き車 / Handcart):
/// At the start of the work phase, if a building-resource accumulation space holds at least
/// its threshold (6 Wood, 5 Clay, 4 Reed, or 4 Stone), the owner may take 1 of that resource
/// directly from the space into their supply.
pub fn apply_b081_handcart(
    registry: &mut ActionSpaceItemRegistry,
    space_id: u16,
    good: Good,
    supply: &mut Supply,
) -> Result<u32, String> {
    let Some(threshold) = b081_handcart_threshold(good) else {
        return Err(format!("B081 does not apply to {good:?}"));
    };
    let current = registry.bundle(space_id).good_count(good);
    if current < threshold {
        return Err(format!(
            "B081 requires at least {threshold} {good:?} on space {space_id}, found {current}"
        ));
    }
    registry.extract_good_to_player(space_id, good, 1, supply)?;
    Ok(1)
}

/// C036 (粘土地帯 / Clay Deposit):
/// After using a clay accumulation space, the owner may return 1 clay from their supply
/// onto that accumulation space to gain 1 bonus point.
pub fn apply_c036_clay_deposit(
    registry: &mut ActionSpaceItemRegistry,
    space_id: u16,
    is_clay_accum_space: bool,
    supply: &mut Supply,
    bonus_points: &mut i32,
) -> Result<i32, String> {
    if !is_clay_accum_space {
        return Err(format!(
            "C036 only triggers on a clay accumulation space (space {space_id})"
        ));
    }
    registry.place_from_player_supply(space_id, Good::Clay, 1, supply)?;
    *bonus_points += 1;
    Ok(1)
}

/// Which of the two paired accumulation spaces was used for C093.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum C093UsedSpace {
    Forest,
    ClayPit,
}

/// Result of applying C093 (Stone Gatherer / 石拾い).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct C093StoneGathererOutcome {
    pub placed_stone: bool,
    pub target_space_id: Option<u16>,
    pub can_place_extra_worker: bool,
}

/// C093 (石拾い / Stone Gatherer):
/// Each time the owner uses the Forest or Clay Pit accumulation space, they may place 1 stone
/// from the common supply onto the other of the two spaces. Only when they do so may they
/// immediately place 1 more of their unplaced people (chained optional steps).
pub fn apply_c093_stone_gatherer(
    registry: &mut ActionSpaceItemRegistry,
    used: C093UsedSpace,
    forest_space_id: u16,
    clay_pit_space_id: u16,
    place_stone: bool,
    remaining_unplaced_workers: u32,
) -> C093StoneGathererOutcome {
    if !place_stone {
        return C093StoneGathererOutcome {
            placed_stone: false,
            target_space_id: None,
            can_place_extra_worker: false,
        };
    }
    let target = match used {
        C093UsedSpace::Forest => clay_pit_space_id,
        C093UsedSpace::ClayPit => forest_space_id,
    };
    registry.place_from_common_supply(target, Good::Stone, 1);
    C093StoneGathererOutcome {
        placed_stone: true,
        target_space_id: Some(target),
        can_place_extra_worker: remaining_unplaced_workers > 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn b028_returns_two_wood_to_forest_for_free_occupation() {
        let mut reg = ActionSpaceItemRegistry::default();
        let mut supply = Supply {
            wood: 3,
            ..Supply::default()
        };

        let out = apply_b028_forestry_studies(&mut reg, 1, true, &mut supply).unwrap();
        assert_eq!(
            out,
            B028ForestryStudiesOutcome {
                space_id: 1,
                returned_wood: 2,
                free_occupation_play: true,
            }
        );
        assert_eq!(supply.wood, 1);
        assert_eq!(reg.bundle(1).good_count(Good::Wood), 2);
        assert!(apply_b028_forestry_studies(&mut reg, 2, false, &mut supply).is_err());
    }

    #[test]
    fn b081_extracts_one_good_only_when_threshold_met() {
        let mut reg = ActionSpaceItemRegistry::default();
        let mut supply = Supply::default();

        reg.place_from_common_supply(10, Good::Wood, 5);
        assert!(apply_b081_handcart(&mut reg, 10, Good::Wood, &mut supply).is_err());

        reg.place_from_common_supply(10, Good::Wood, 1);
        assert_eq!(
            apply_b081_handcart(&mut reg, 10, Good::Wood, &mut supply).unwrap(),
            1
        );
        assert_eq!(supply.wood, 1);
        assert_eq!(reg.bundle(10).good_count(Good::Wood), 5);

        reg.place_from_common_supply(11, Good::Stone, 4);
        assert_eq!(
            apply_b081_handcart(&mut reg, 11, Good::Stone, &mut supply).unwrap(),
            1
        );
        assert_eq!(supply.stone, 1);
        assert_eq!(reg.bundle(11).good_count(Good::Stone), 3);
        assert!(apply_b081_handcart(&mut reg, 11, Good::Food, &mut supply).is_err());
    }

    #[test]
    fn c036_returns_one_clay_for_one_bonus_point() {
        let mut reg = ActionSpaceItemRegistry::default();
        let mut supply = Supply {
            clay: 2,
            ..Supply::default()
        };
        let mut bonus_points = 0;

        let gained =
            apply_c036_clay_deposit(&mut reg, 4, true, &mut supply, &mut bonus_points).unwrap();
        assert_eq!(gained, 1);
        assert_eq!(bonus_points, 1);
        assert_eq!(supply.clay, 1);
        assert_eq!(reg.bundle(4).good_count(Good::Clay), 1);
        assert!(
            apply_c036_clay_deposit(&mut reg, 5, false, &mut supply, &mut bonus_points).is_err()
        );
    }

    #[test]
    fn c093_places_stone_on_paired_space_and_chains_extra_worker() {
        let mut reg = ActionSpaceItemRegistry::default();

        let skipped = apply_c093_stone_gatherer(&mut reg, C093UsedSpace::Forest, 1, 2, false, 2);
        assert!(!skipped.placed_stone);
        assert_eq!(skipped.target_space_id, None);
        assert!(!skipped.can_place_extra_worker);
        assert_eq!(reg.bundle(2).good_count(Good::Stone), 0);

        let used_forest = apply_c093_stone_gatherer(&mut reg, C093UsedSpace::Forest, 1, 2, true, 1);
        assert!(used_forest.placed_stone);
        assert_eq!(used_forest.target_space_id, Some(2));
        assert!(used_forest.can_place_extra_worker);
        assert_eq!(reg.bundle(2).good_count(Good::Stone), 1);

        let used_clay_no_workers =
            apply_c093_stone_gatherer(&mut reg, C093UsedSpace::ClayPit, 1, 2, true, 0);
        assert!(used_clay_no_workers.placed_stone);
        assert_eq!(used_clay_no_workers.target_space_id, Some(1));
        assert!(!used_clay_no_workers.can_place_extra_worker);
        assert_eq!(reg.bundle(1).good_count(Good::Stone), 1);
    }
}

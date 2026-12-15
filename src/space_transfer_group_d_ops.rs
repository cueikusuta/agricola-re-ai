//! Action-space resource transfer Group-D card operations (Issue #798 / Kanban `t_d7124910`):
//! D019 (Pulverizer Plow), D068 (Small Basket), D098 (Transactor), and D101 (Grain Utilization
//! food-for-point placement).
//!
//! Built directly on top of `crate::space_resource_transfer_ops::ActionSpaceItemRegistry`
//! while preserving all `LOG_VERSION=5` hash invariants.

use crate::model::{Good, Supply};
use crate::space_resource_transfer_ops::ActionSpaceItemRegistry;

/// Result of applying D019 (Pulverizer Plow / 粉砕鋤).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct D019PulverizerPlowOutcome {
    pub space_id: u16,
    pub returned_clay: u32,
    pub plow_one_field: bool,
}

/// D019 (粉砕鋤 / Pulverizer Plow):
/// After using a clay accumulation space, the owner may return 1 clay from their supply onto
/// that space to plow 1 field.
pub fn apply_d019_pulverizer_plow(
    registry: &mut ActionSpaceItemRegistry,
    space_id: u16,
    is_clay_accum_space: bool,
    supply: &mut Supply,
) -> Result<D019PulverizerPlowOutcome, String> {
    if !is_clay_accum_space {
        return Err(format!(
            "D019 only triggers on a clay accumulation space (space {space_id})"
        ));
    }
    registry.place_from_player_supply(space_id, Good::Clay, 1, supply)?;
    Ok(D019PulverizerPlowOutcome {
        space_id,
        returned_clay: 1,
        plow_one_field: true,
    })
}

/// Result of applying D068 (Small Basket / 小さなかご).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct D068SmallBasketOutcome {
    pub reed_placed_on_space: bool,
    pub gained_vegetable: u32,
}

/// D068 (小さなかご / Small Basket):
/// When using the Reed Bank space, the owner may pay 1 reed to gain 1 vegetable.
/// In 4+ player games, the paid reed is placed onto the Reed Bank space rather than returned
/// to the common supply.
pub fn apply_d068_small_basket(
    registry: &mut ActionSpaceItemRegistry,
    reed_bank_space_id: u16,
    is_reed_bank_space: bool,
    player_count: usize,
    supply: &mut Supply,
) -> Result<D068SmallBasketOutcome, String> {
    if !is_reed_bank_space {
        return Err(format!(
            "D068 only triggers on the Reed Bank space (space {reed_bank_space_id})"
        ));
    }
    let reed_placed_on_space = if player_count >= 4 {
        registry.place_from_player_supply(reed_bank_space_id, Good::Reed, 1, supply)?;
        true
    } else {
        if supply.reed < 1 {
            return Err("D068 requires at least 1 reed in supply".to_string());
        }
        supply.reed -= 1;
        false
    };
    supply.vegetable += 1;
    Ok(D068SmallBasketOutcome {
        reed_placed_on_space,
        gained_vegetable: 1,
    })
}

/// Totals collected by D098 (Transactor / 交渉使節) before the final harvest.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct D098TransactorOutcome {
    pub wood: u32,
    pub clay: u32,
    pub reed: u32,
    pub stone: u32,
}

/// D098 (交渉使節 / Transactor):
/// Immediately before the final harvest (Round 14), take all building resources (Wood, Clay,
/// Reed, Stone) currently on the given board accumulation spaces into the owner's supply,
/// leaving non-building goods and animals untouched.
pub fn apply_d098_transactor(
    registry: &mut ActionSpaceItemRegistry,
    space_ids: &[u16],
    supply: &mut Supply,
) -> Result<D098TransactorOutcome, String> {
    let mut out = D098TransactorOutcome::default();
    for &space_id in space_ids {
        let bundle = registry.bundle(space_id);
        for good in [Good::Wood, Good::Clay, Good::Reed, Good::Stone] {
            let amt = bundle.good_count(good);
            if amt > 0 {
                registry.extract_good_to_player(space_id, good, amt, supply)?;
                match good {
                    Good::Wood => out.wood += amt,
                    Good::Clay => out.clay += amt,
                    Good::Reed => out.reed += amt,
                    Good::Stone => out.stone += amt,
                    _ => {}
                }
            }
        }
    }
    Ok(out)
}

/// D101:
/// After using the Grain Utilization action space, the owner may pay 1 food onto that space
/// to gain 1 bonus point.
pub fn apply_d101_grain_utilization_point(
    registry: &mut ActionSpaceItemRegistry,
    grain_util_space_id: u16,
    is_grain_utilization_space: bool,
    supply: &mut Supply,
    bonus_points: &mut i32,
) -> Result<i32, String> {
    if !is_grain_utilization_space {
        return Err(format!(
            "D101 only triggers on the Grain Utilization space (space {grain_util_space_id})"
        ));
    }
    registry.place_from_player_supply(grain_util_space_id, Good::Food, 1, supply)?;
    *bonus_points += 1;
    Ok(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Animal;

    #[test]
    fn d019_returns_one_clay_to_plow_one_field() {
        let mut reg = ActionSpaceItemRegistry::default();
        let mut supply = Supply {
            clay: 2,
            ..Supply::default()
        };

        let out = apply_d019_pulverizer_plow(&mut reg, 5, true, &mut supply).unwrap();
        assert_eq!(
            out,
            D019PulverizerPlowOutcome {
                space_id: 5,
                returned_clay: 1,
                plow_one_field: true,
            }
        );
        assert_eq!(supply.clay, 1);
        assert_eq!(reg.bundle(5).good_count(Good::Clay), 1);
        assert!(apply_d019_pulverizer_plow(&mut reg, 6, false, &mut supply).is_err());
    }

    #[test]
    fn d068_places_reed_on_space_only_in_four_plus_player_games() {
        let mut reg = ActionSpaceItemRegistry::default();
        let mut supply = Supply {
            reed: 2,
            ..Supply::default()
        };

        let out_3p = apply_d068_small_basket(&mut reg, 7, true, 3, &mut supply).unwrap();
        assert!(!out_3p.reed_placed_on_space);
        assert_eq!(out_3p.gained_vegetable, 1);
        assert_eq!(supply.reed, 1);
        assert_eq!(supply.vegetable, 1);
        assert_eq!(reg.bundle(7).good_count(Good::Reed), 0);

        let out_4p = apply_d068_small_basket(&mut reg, 7, true, 4, &mut supply).unwrap();
        assert!(out_4p.reed_placed_on_space);
        assert_eq!(out_4p.gained_vegetable, 1);
        assert_eq!(supply.reed, 0);
        assert_eq!(supply.vegetable, 2);
        assert_eq!(reg.bundle(7).good_count(Good::Reed), 1);

        assert!(apply_d068_small_basket(&mut reg, 7, true, 4, &mut supply).is_err());
    }

    #[test]
    fn d098_collects_only_building_resources_across_spaces() {
        let mut reg = ActionSpaceItemRegistry::default();
        reg.place_from_common_supply(1, Good::Wood, 3);
        reg.place_from_common_supply(1, Good::Food, 2);
        reg.place_from_common_supply(2, Good::Clay, 2);
        reg.place_from_common_supply(2, Good::Reed, 1);
        reg.place_from_common_supply(3, Good::Stone, 4);
        reg.place_animal_from_common_supply(3, Animal::Sheep, 2);

        let mut supply = Supply::default();
        let out = apply_d098_transactor(&mut reg, &[1, 2, 3], &mut supply).unwrap();
        assert_eq!(
            out,
            D098TransactorOutcome {
                wood: 3,
                clay: 2,
                reed: 1,
                stone: 4,
            }
        );
        assert_eq!(supply.wood, 3);
        assert_eq!(supply.clay, 2);
        assert_eq!(supply.reed, 1);
        assert_eq!(supply.stone, 4);
        assert_eq!(reg.bundle(1).good_count(Good::Food), 2);
        assert_eq!(reg.bundle(3).animal_count(Animal::Sheep), 2);
    }

    #[test]
    fn d101_places_one_food_on_grain_utilization_for_one_bonus_point() {
        let mut reg = ActionSpaceItemRegistry::default();
        let mut supply = Supply {
            food: 2,
            ..Supply::default()
        };
        let mut bonus_points = 0;

        let gained =
            apply_d101_grain_utilization_point(&mut reg, 12, true, &mut supply, &mut bonus_points)
                .unwrap();
        assert_eq!(gained, 1);
        assert_eq!(bonus_points, 1);
        assert_eq!(supply.food, 1);
        assert_eq!(reg.bundle(12).good_count(Good::Food), 1);
        assert!(apply_d101_grain_utilization_point(
            &mut reg,
            13,
            false,
            &mut supply,
            &mut bonus_points
        )
        .is_err());
    }
}

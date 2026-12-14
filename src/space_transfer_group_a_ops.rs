//! Action-space resource transfer Group-A card operations (Issue #795 / Kanban `t_855bc5f7`):
//! A056 (Basket), A082 (Work Certificate), A108 (Mushroom Collector),
//! A137 (Riverside Shepherd), and A164 (Brushwood Collector).
//!
//! Built directly on top of `crate::space_resource_transfer_ops::ActionSpaceItemRegistry`
//! while preserving all `LOG_VERSION=5` hash invariants.

use crate::model::{Animal, Good, Supply};
use crate::space_resource_transfer_ops::ActionSpaceItemRegistry;
use serde::{Deserialize, Serialize};

/// Building-resource kinds eligible for A082 (Work Certificate).
pub const BUILDING_RESOURCES: [Good; 4] = [Good::Wood, Good::Clay, Good::Reed, Good::Stone];

/// Which of the two paired spaces triggered A137 (Riverside Shepherd).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum A137TriggeredSpace {
    SheepMarket,
    ReedBank,
}

/// Outcome of applying A137 (Riverside Shepherd).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum A137Outcome {
    /// Used Sheep Market -> took 1 Reed from Reed Bank into player supply.
    TookReedFromReedBank { reed_bank_space_id: u16 },
    /// Used Reed Bank -> took 1 Sheep from Sheep Market (caller places sheep on farm).
    TookSheepFromSheepMarket { sheep_market_space_id: u16 },
}

/// Outcome of applying A164 (Brushwood Collector).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct A164Outcome {
    pub space_id: u16,
    pub wood_left_on_space: u32,
    pub sheep_gained: u32,
}

/// Returns `true` if `good` is one of the four building resources (Wood, Clay, Reed, Stone).
pub fn is_building_resource(good: Good) -> bool {
    BUILDING_RESOURCES.contains(&good)
}

/// Total count of building resources currently sitting on `space_id`.
pub fn total_building_resources_on_space(registry: &ActionSpaceItemRegistry, space_id: u16) -> u32 {
    let bundle = registry.bundle(space_id);
    BUILDING_RESOURCES
        .iter()
        .map(|&good| bundle.good_count(good))
        .sum()
}

/// A056 かご (Basket):
/// Whenever the owner uses a wood accumulation space, immediately exchange
/// 2 Wood (placed back onto `space_id`) for +3 Food.
pub fn apply_a056_basket(
    registry: &mut ActionSpaceItemRegistry,
    space_id: u16,
    is_wood_accum_space: bool,
    supply: &mut Supply,
) -> Result<u32, String> {
    if !is_wood_accum_space {
        return Err(format!(
            "A056 only triggers on a wood accumulation space (space {space_id})"
        ));
    }
    registry.place_from_player_supply(space_id, Good::Wood, 2, supply)?;
    supply.food += 3;
    Ok(3)
}

/// A082 労働証明書 (Work Certificate):
/// After using an action space, take 1 building resource `good` from a building-resource
/// accumulation space `target_space_id` that currently holds at least 4 building resources.
pub fn apply_a082_work_certificate(
    registry: &mut ActionSpaceItemRegistry,
    target_space_id: u16,
    is_building_accum_space: bool,
    good: Good,
    supply: &mut Supply,
) -> Result<Good, String> {
    if !is_building_accum_space {
        return Err(format!(
            "A082 target space {target_space_id} is not a building-resource accumulation space"
        ));
    }
    if !is_building_resource(good) {
        return Err(format!(
            "A082 only extracts building resources (got {good:?})"
        ));
    }
    let total = total_building_resources_on_space(registry, target_space_id);
    if total < 4 {
        return Err(format!(
            "A082 requires at least 4 building resources on space {target_space_id} (has {total})"
        ));
    }
    registry.extract_good_to_player(target_space_id, good, 1, supply)?;
    Ok(good)
}

/// A108 キノコ探し (Mushroom Collector):
/// Whenever the owner uses a wood accumulation space, immediately exchange
/// 1 Wood (placed back onto `space_id`) for +2 Food.
pub fn apply_a108_mushroom_collector(
    registry: &mut ActionSpaceItemRegistry,
    space_id: u16,
    is_wood_accum_space: bool,
    supply: &mut Supply,
) -> Result<u32, String> {
    if !is_wood_accum_space {
        return Err(format!(
            "A108 only triggers on a wood accumulation space (space {space_id})"
        ));
    }
    registry.place_from_player_supply(space_id, Good::Wood, 1, supply)?;
    supply.food += 2;
    Ok(2)
}

/// A137 川辺の羊飼い (Riverside Shepherd):
/// Whenever the owner uses Sheep Market or Reed Bank, take 1 item from the OTHER
/// accumulation space (1 Reed from Reed Bank, or 1 Sheep from Sheep Market).
pub fn apply_a137_riverside_shepherd(
    registry: &mut ActionSpaceItemRegistry,
    triggered: A137TriggeredSpace,
    sheep_market_space_id: u16,
    reed_bank_space_id: u16,
    supply: &mut Supply,
) -> Result<A137Outcome, String> {
    match triggered {
        A137TriggeredSpace::SheepMarket => {
            registry.extract_good_to_player(reed_bank_space_id, Good::Reed, 1, supply)?;
            Ok(A137Outcome::TookReedFromReedBank { reed_bank_space_id })
        }
        A137TriggeredSpace::ReedBank => {
            let bundle = registry.bundle(sheep_market_space_id);
            let sheep_count = bundle.animal_count(Animal::Sheep);
            if sheep_count == 0 {
                return Err(format!(
                    "A137 cannot take sheep from empty sheep market space {sheep_market_space_id}"
                ));
            }
            // Rebuild the space bundle with 1 fewer sheep while preserving any mixed items.
            let collected = registry.collect_all_on_space(sheep_market_space_id);
            for (g, amt) in collected.goods {
                if amt > 0 {
                    registry.place_good_from_common_supply(sheep_market_space_id, g, amt);
                }
            }
            for (a, amt) in collected.animals {
                let keep = if a == Animal::Sheep { amt - 1 } else { amt };
                if keep > 0 {
                    registry.place_animal_from_common_supply(sheep_market_space_id, a, keep);
                }
            }
            Ok(A137Outcome::TookSheepFromSheepMarket {
                sheep_market_space_id,
            })
        }
    }
}

/// A164 柴刈り (Brushwood Collector):
/// Whenever the owner takes wood from an accumulation space, leave 1 Wood on
/// `space_id` in exchange for 1 Sheep (caller places the sheep on their farm).
pub fn apply_a164_brushwood_collector(
    registry: &mut ActionSpaceItemRegistry,
    space_id: u16,
    took_wood_from_accum_space: bool,
    supply: &mut Supply,
) -> Result<A164Outcome, String> {
    if !took_wood_from_accum_space {
        return Err(format!(
            "A164 only triggers when taking wood from an accumulation space (space {space_id})"
        ));
    }
    registry.place_from_player_supply(space_id, Good::Wood, 1, supply)?;
    Ok(A164Outcome {
        space_id,
        wood_left_on_space: 1,
        sheep_gained: 1,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a056_and_a108_leave_wood_on_space_for_food() {
        let mut reg = ActionSpaceItemRegistry::default();
        let mut supply = Supply {
            wood: 3,
            ..Supply::default()
        };

        assert!(apply_a056_basket(&mut reg, 1, false, &mut supply).is_err());
        assert_eq!(
            apply_a056_basket(&mut reg, 1, true, &mut supply).unwrap(),
            3
        );
        assert_eq!(supply.wood, 1);
        assert_eq!(supply.food, 3);
        assert_eq!(reg.bundle(1).good_count(Good::Wood), 2);

        assert_eq!(
            apply_a108_mushroom_collector(&mut reg, 1, true, &mut supply).unwrap(),
            2
        );
        assert_eq!(supply.wood, 0);
        assert_eq!(supply.food, 5);
        assert_eq!(reg.bundle(1).good_count(Good::Wood), 3);
    }

    #[test]
    fn a082_requires_at_least_four_building_resources() {
        let mut reg = ActionSpaceItemRegistry::default();
        reg.place_good_from_common_supply(10, Good::Wood, 3);
        let mut supply = Supply::default();

        assert!(apply_a082_work_certificate(&mut reg, 10, true, Good::Wood, &mut supply).is_err());
        reg.place_good_from_common_supply(10, Good::Clay, 1);
        assert_eq!(
            apply_a082_work_certificate(&mut reg, 10, true, Good::Clay, &mut supply).unwrap(),
            Good::Clay
        );
        assert_eq!(supply.clay, 1);
        assert_eq!(reg.bundle(10).good_count(Good::Wood), 3);
        assert_eq!(reg.bundle(10).good_count(Good::Clay), 0);
    }

    #[test]
    fn a137_takes_from_opposite_space_preserving_other_items() {
        let mut reg = ActionSpaceItemRegistry::default();
        reg.place_good_from_common_supply(20, Good::Reed, 2);
        reg.place_animal_from_common_supply(21, Animal::Sheep, 2);
        reg.place_good_from_common_supply(21, Good::Food, 1);
        let mut supply = Supply::default();

        let out1 = apply_a137_riverside_shepherd(
            &mut reg,
            A137TriggeredSpace::SheepMarket,
            21,
            20,
            &mut supply,
        )
        .unwrap();
        assert_eq!(
            out1,
            A137Outcome::TookReedFromReedBank {
                reed_bank_space_id: 20
            }
        );
        assert_eq!(supply.reed, 1);
        assert_eq!(reg.bundle(20).good_count(Good::Reed), 1);

        let out2 = apply_a137_riverside_shepherd(
            &mut reg,
            A137TriggeredSpace::ReedBank,
            21,
            20,
            &mut supply,
        )
        .unwrap();
        assert_eq!(
            out2,
            A137Outcome::TookSheepFromSheepMarket {
                sheep_market_space_id: 21
            }
        );
        assert_eq!(reg.bundle(21).animal_count(Animal::Sheep), 1);
        assert_eq!(reg.bundle(21).good_count(Good::Food), 1);
    }

    #[test]
    fn a164_leaves_one_wood_on_space_for_one_sheep() {
        let mut reg = ActionSpaceItemRegistry::default();
        let mut supply = Supply {
            wood: 2,
            ..Supply::default()
        };
        assert!(apply_a164_brushwood_collector(&mut reg, 5, false, &mut supply).is_err());
        let out = apply_a164_brushwood_collector(&mut reg, 5, true, &mut supply).unwrap();
        assert_eq!(out.sheep_gained, 1);
        assert_eq!(supply.wood, 1);
        assert_eq!(reg.bundle(5).good_count(Good::Wood), 1);
    }
}

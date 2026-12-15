//! Tier-2 building, renovation, fence, and stable cost-discount/override cards
//! (Kanban `t_d9a0173b` / Issue #579 — 6 remaining cards):
//! - `C014` わら葺き屋根 (Straw-Thatched Roof)
//! - `C088` 見習い大工 (Carpenter's Apprentice)
//! - `C122` レンガ貼り (Bricklayer)
//! - `C128` 木の家増築士 (Wooden Hut Extender)
//! - `D082` 狩りの記念品 (Hunting Trophy)
//! - `D154` 煙突掃除人 (Chimney Sweep)

use crate::model::Space;
use serde::{Deserialize, Serialize};

/// Identifies one of the 6 Tier-2 build/renovation discount cards in Kanban `t_d9a0173b`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum BuildDiscountBatchCardKind {
    /// C014 わら葺き屋根 (Straw-Thatched Roof): requires 3 grain fields;
    /// building rooms and renovating no longer require reed.
    C014StrawThatchedRoof,
    /// C088 見習い大工 (Carpenter's Apprentice): wood rooms -2 wood,
    /// 3rd/4th stables -1 wood each, 13th-15th fences free.
    C088CarpentersApprentice,
    /// C122 レンガ貼り (Bricklayer): improvements & renovations -1 clay,
    /// rooms -2 clay (floor 0, stacks with other reductions).
    C122Bricklayer,
    /// C128 木の家増築士 (Wooden Hut Extender): replaces base wood-room cost
    /// with 1 reed + 5/4/3 wood in rounds 1-5/6-7/8-14.
    C128WoodenHutExtender,
    /// D082 狩りの記念品 (Hunting Trophy): House Redevelopment improvements -1
    /// building resource of choice (excluding C096 Merchant); Farm Redevelopment
    /// fences -3 wood total.
    D082HuntingTrophy,
    /// D154 煙突掃除人 (Chimney Sweep): renovating to stone house -2 stone;
    /// end-game +1 bonus point per other player living in a stone house.
    D154ChimneySweep,
}

impl BuildDiscountBatchCardKind {
    /// Returns the canonical BGA card identifier.
    pub const fn card_id(self) -> &'static str {
        match self {
            Self::C014StrawThatchedRoof => "C014",
            Self::C088CarpentersApprentice => "C088",
            Self::C122Bricklayer => "C122",
            Self::C128WoodenHutExtender => "C128",
            Self::D082HuntingTrophy => "D082",
            Self::D154ChimneySweep => "D154",
        }
    }
}

/// House material types for renovation and end-game house checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum HouseMaterial {
    Wood,
    Clay,
    Stone,
}

/// Building resource types eligible for `D082` Hunting Trophy's 1-resource discount.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BuildingResource {
    Wood,
    Clay,
    Reed,
    Stone,
}

/// Building resource cost bundle for rooms, renovations, and improvements.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CostBundle {
    pub wood: u32,
    pub clay: u32,
    pub reed: u32,
    pub stone: u32,
}

/// Play cost choice for `D082` Hunting Trophy (return 1 boar OR cook 1 boar).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum HuntingTrophyPlayCost {
    ReturnWildBoarToSupply,
    CookWildBoar { food_gained: u32 },
}

/// `C014` わら葺き屋根 (Straw-Thatched Roof): prerequisite check (at least 3 grain fields).
pub const fn can_play_c014_straw_thatched_roof(grain_field_count: u32) -> bool {
    grain_field_count >= 3
}

/// `C014` わら葺き屋根 (Straw-Thatched Roof): removes reed cost from room building and renovation.
pub const fn apply_c014_room_or_renovation_cost(mut cost: CostBundle) -> CostBundle {
    cost.reed = 0;
    cost
}

/// `C088` 見習い大工 (Carpenter's Apprentice): wood rooms cost 2 less wood (floor 0).
pub const fn apply_c088_wood_room_cost(mut cost: CostBundle) -> CostBundle {
    cost.wood = cost.wood.saturating_sub(2);
    cost
}

/// `C088` 見習い大工 (Carpenter's Apprentice): 3rd and 4th stables cost 1 less wood each.
pub const fn c088_stable_wood_discount(existing_stables_before: u32) -> u32 {
    match existing_stables_before {
        2 | 3 => 1,
        _ => 0,
    }
}

/// `C088` 見習い大工 (Carpenter's Apprentice): 13th, 14th, and 15th fences cost 0 wood (-1 wood each).
pub fn c088_fence_wood_discount(existing_fences_before: u32, fences_to_build: u32) -> u32 {
    let start = existing_fences_before.saturating_add(1);
    let end = existing_fences_before.saturating_add(fences_to_build);
    let lo = start.max(13);
    let hi = end.min(15);
    if hi >= lo {
        hi - lo + 1
    } else {
        0
    }
}

/// `C122` レンガ貼り (Bricklayer): each improvement (major/minor) and renovation costs 1 clay less.
pub const fn apply_c122_improvement_or_renovation_cost(mut cost: CostBundle) -> CostBundle {
    cost.clay = cost.clay.saturating_sub(1);
    cost
}

/// `C122` レンガ貼り (Bricklayer): each room costs 2 clay less (floor 0).
pub const fn apply_c122_room_cost(mut cost: CostBundle) -> CostBundle {
    cost.clay = cost.clay.saturating_sub(2);
    cost
}

/// `C128` 木の家増築士 (Wooden Hut Extender): replaces base wood-room cost with
/// 1 reed + 5 wood (rounds 1-5), 4 wood (rounds 6-7), or 3 wood (rounds 8-14).
/// Does not stack with other base-cost replacements, but stacks with discounts/substitutions.
pub const fn c128_wood_room_base_cost(round: u8) -> CostBundle {
    let wood = match round {
        0..=5 => 5,
        6..=7 => 4,
        _ => 3,
    };
    CostBundle {
        wood,
        clay: 0,
        reed: 1,
        stone: 0,
    }
}

/// `D082` 狩りの記念品 (Hunting Trophy) effect 1: on `Space::HouseRedevelopment`,
/// any major/minor improvement (excluding C096 Merchant) costs 1 fewer building resource of choice.
pub const fn apply_d082_house_redevelopment_improvement_discount(
    used_space: Space,
    is_c096_merchant: bool,
    chosen_resource: BuildingResource,
    mut cost: CostBundle,
) -> CostBundle {
    if !matches!(used_space, Space::HouseRedevelopment) || is_c096_merchant {
        return cost;
    }
    match chosen_resource {
        BuildingResource::Wood => cost.wood = cost.wood.saturating_sub(1),
        BuildingResource::Clay => cost.clay = cost.clay.saturating_sub(1),
        BuildingResource::Reed => cost.reed = cost.reed.saturating_sub(1),
        BuildingResource::Stone => cost.stone = cost.stone.saturating_sub(1),
    }
    cost
}

/// `D082` 狩りの記念品 (Hunting Trophy) effect 2: on `Space::FarmRedevelopment`,
/// fences built via that action cost 3 fewer wood in total (floor 0).
pub const fn apply_d082_farm_redevelopment_fence_discount(
    used_space: Space,
    fence_wood_cost: u32,
) -> u32 {
    if matches!(used_space, Space::FarmRedevelopment) {
        fence_wood_cost.saturating_sub(3)
    } else {
        fence_wood_cost
    }
}

/// `D154` 煙突掃除人 (Chimney Sweep) effect 1: renovating to a Stone house costs 2 stone less.
pub const fn apply_d154_stone_renovation_cost(
    target_house: HouseMaterial,
    mut cost: CostBundle,
) -> CostBundle {
    if matches!(target_house, HouseMaterial::Stone) {
        cost.stone = cost.stone.saturating_sub(2);
    }
    cost
}

/// `D154` 煙突掃除人 (Chimney Sweep) effect 2: at end of game, +1 bonus point for each
/// other player living in a Stone house.
pub fn d154_end_game_bonus_points(owner: usize, player_houses: &[HouseMaterial]) -> u32 {
    player_houses
        .iter()
        .enumerate()
        .filter(|&(idx, &mat)| idx != owner && mat == HouseMaterial::Stone)
        .count() as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c014_straw_thatched_roof_prereq_and_zero_reed() {
        assert!(!can_play_c014_straw_thatched_roof(2));
        assert!(can_play_c014_straw_thatched_roof(3));

        let room = CostBundle {
            wood: 5,
            clay: 0,
            reed: 2,
            stone: 0,
        };
        let discounted = apply_c014_room_or_renovation_cost(room);
        assert_eq!(discounted.wood, 5);
        assert_eq!(discounted.reed, 0);
    }

    #[test]
    fn c088_carpenters_apprentice_rooms_stables_and_fences() {
        let wood_room = CostBundle {
            wood: 5,
            clay: 0,
            reed: 2,
            stone: 0,
        };
        assert_eq!(apply_c088_wood_room_cost(wood_room).wood, 3);

        assert_eq!(c088_stable_wood_discount(0), 0);
        assert_eq!(c088_stable_wood_discount(1), 0);
        assert_eq!(c088_stable_wood_discount(2), 1);
        assert_eq!(c088_stable_wood_discount(3), 1);
        assert_eq!(c088_stable_wood_discount(4), 0);

        assert_eq!(c088_fence_wood_discount(8, 4), 0);
        assert_eq!(c088_fence_wood_discount(11, 4), 3);
        assert_eq!(c088_fence_wood_discount(12, 2), 2);
        assert_eq!(c088_fence_wood_discount(14, 3), 1);
    }

    #[test]
    fn c122_bricklayer_improvement_renovation_and_room_clay_discounts() {
        let major = CostBundle {
            wood: 0,
            clay: 3,
            reed: 0,
            stone: 1,
        };
        assert_eq!(apply_c122_improvement_or_renovation_cost(major).clay, 2);

        let clay_room = CostBundle {
            wood: 0,
            clay: 5,
            reed: 2,
            stone: 0,
        };
        assert_eq!(apply_c122_room_cost(clay_room).clay, 3);
    }

    #[test]
    fn c128_wooden_hut_extender_base_cost_by_round_and_stacks_with_discounts() {
        assert_eq!(
            c128_wood_room_base_cost(5),
            CostBundle {
                wood: 5,
                clay: 0,
                reed: 1,
                stone: 0,
            }
        );
        assert_eq!(c128_wood_room_base_cost(6).wood, 4);
        assert_eq!(c128_wood_room_base_cost(7).wood, 4);
        assert_eq!(c128_wood_room_base_cost(8).wood, 3);
        assert_eq!(c128_wood_room_base_cost(14).wood, 3);

        // Stacks with C014 (0 reed) and C088 (-2 wood).
        let stacked = apply_c088_wood_room_cost(apply_c014_room_or_renovation_cost(
            c128_wood_room_base_cost(10),
        ));
        assert_eq!(stacked.wood, 1);
        assert_eq!(stacked.reed, 0);
    }

    #[test]
    fn d082_hunting_trophy_redevelopment_discounts() {
        let imp = CostBundle {
            wood: 2,
            clay: 1,
            reed: 0,
            stone: 2,
        };
        let disc = apply_d082_house_redevelopment_improvement_discount(
            Space::HouseRedevelopment,
            false,
            BuildingResource::Stone,
            imp,
        );
        assert_eq!(disc.stone, 1);

        // Does not apply on MajorImprovement or for C096 Merchant.
        assert_eq!(
            apply_d082_house_redevelopment_improvement_discount(
                Space::MajorImprovement,
                false,
                BuildingResource::Stone,
                imp,
            ),
            imp
        );
        assert_eq!(
            apply_d082_house_redevelopment_improvement_discount(
                Space::HouseRedevelopment,
                true,
                BuildingResource::Stone,
                imp,
            ),
            imp
        );

        assert_eq!(
            apply_d082_farm_redevelopment_fence_discount(Space::FarmRedevelopment, 5),
            2
        );
        assert_eq!(
            apply_d082_farm_redevelopment_fence_discount(Space::FarmRedevelopment, 2),
            0
        );
        assert_eq!(
            apply_d082_farm_redevelopment_fence_discount(Space::Fencing, 5),
            5
        );
    }

    #[test]
    fn d154_chimney_sweep_stone_renovation_discount_and_end_game_scoring() {
        let stone_reno = CostBundle {
            wood: 0,
            clay: 0,
            reed: 1,
            stone: 4,
        };
        assert_eq!(
            apply_d154_stone_renovation_cost(HouseMaterial::Stone, stone_reno).stone,
            2
        );
        assert_eq!(
            apply_d154_stone_renovation_cost(HouseMaterial::Clay, stone_reno).stone,
            4
        );

        let houses = [
            HouseMaterial::Stone,
            HouseMaterial::Stone,
            HouseMaterial::Clay,
            HouseMaterial::Stone,
        ];
        // Owner (index 0) is excluded; players 1 and 3 live in stone houses => +2 BP.
        assert_eq!(d154_end_game_bonus_points(0, &houses), 2);
    }
}

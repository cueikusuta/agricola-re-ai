//! Action-space resource transfer Group-DE card operations (Issue #799 / Kanban `t_fcc242f6`):
//! D138 (Pet Lover), E015 (Nail Basket), E152 (Bargain Hunter), and E166 (Roastmaster).
//!
//! Built directly on top of `crate::space_resource_transfer_ops::ActionSpaceItemRegistry`
//! while preserving all `LOG_VERSION=5` hash invariants.

use crate::model::{Good, Supply};
use crate::space_resource_transfer_ops::{ActionSpaceItemRegistry, LeaveBehindAnimalGrant};

/// D138 (動物好き / Pet Lover):
/// When using an animal accumulation space containing exactly 1 animal (sheep, boar, or cattle),
/// the owner may leave that animal on the space and instead gain 1 animal of the same species
/// from the common supply plus 3 food and 1 grain.
pub fn apply_d138_pet_lover(
    registry: &ActionSpaceItemRegistry,
    space_id: u16,
    supply: &mut Supply,
) -> Result<LeaveBehindAnimalGrant, String> {
    let grant =
        registry.leave_behind_single_animal(space_id, vec![(Good::Food, 3), (Good::Grain, 1)])?;
    supply.food += 3;
    supply.grain += 1;
    Ok(grant)
}

/// Result of applying E015 (Nail Basket / 釘入れかご).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct E015NailBasketOutcome {
    pub space_id: u16,
    pub placed_stone: u32,
    pub grant_build_fences_action: bool,
}

/// E015 (釘入れかご / Nail Basket):
/// After using a wood accumulation space, the owner may place 1 stone from their supply onto
/// that space (for the next visitor to collect) to take a Build Fences action.
pub fn apply_e015_nail_basket(
    registry: &mut ActionSpaceItemRegistry,
    space_id: u16,
    is_wood_accum_space: bool,
    supply: &mut Supply,
) -> Result<E015NailBasketOutcome, String> {
    if !is_wood_accum_space {
        return Err(format!(
            "E015 only triggers on a wood accumulation space (space {space_id})"
        ));
    }
    registry.place_from_player_supply(space_id, Good::Stone, 1, supply)?;
    Ok(E015NailBasketOutcome {
        space_id,
        placed_stone: 1,
        grant_build_fences_action: true,
    })
}

/// Result of applying E152 (Bargain Hunter / バーゲンハンター).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct E152BargainHunterOutcome {
    pub traveling_players_space_id: u16,
    pub direct_minor_improvement_play: bool,
    /// Per BGA #177741, this is a direct play rather than a literal Minor Improvement action,
    /// so Minor Improvement action-replacement cards (e.g. C140 Packaging Artist) do not trigger.
    pub triggers_minor_action_replacements: bool,
}

/// E152 (バーゲンハンター / Bargain Hunter):
/// At the start of a round, the owner may place 1 food from their supply onto the Traveling
/// Players space to directly play 1 minor improvement from hand at its normal cost/prerequisites.
pub fn apply_e152_bargain_hunter(
    registry: &mut ActionSpaceItemRegistry,
    traveling_players_space_id: u16,
    supply: &mut Supply,
) -> Result<E152BargainHunterOutcome, String> {
    registry.place_from_player_supply(traveling_players_space_id, Good::Food, 1, supply)?;
    Ok(E152BargainHunterOutcome {
        traveling_players_space_id,
        direct_minor_improvement_play: true,
        triggers_minor_action_replacements: false,
    })
}

/// Which of the two paired food accumulation spaces was used for E166 (Roastmaster).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum E166UsedSpace {
    TravelingPlayers,
    Fishing,
}

/// Result of applying E166 (Roastmaster / 肉焼き人).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct E166RoastmasterOutcome {
    pub from_space_id: u16,
    pub to_space_id: u16,
    pub moved_food: u32,
    pub remaining_food_to_collect: u32,
    pub gained_cattle: u32,
}

/// E166 (肉焼き人 / Roastmaster):
/// When using Traveling Players or Fishing while that space holds at least 1 food, the owner may
/// move 1 food from the used space onto the other of the two spaces (reducing their collected food
/// by 1) to gain 1 cattle.
pub fn apply_e166_roastmaster(
    registry: &mut ActionSpaceItemRegistry,
    used: E166UsedSpace,
    traveling_players_space_id: u16,
    fishing_space_id: u16,
) -> Result<E166RoastmasterOutcome, String> {
    let (from_space_id, to_space_id) = match used {
        E166UsedSpace::TravelingPlayers => (traveling_players_space_id, fishing_space_id),
        E166UsedSpace::Fishing => (fishing_space_id, traveling_players_space_id),
    };
    registry.move_good_between_spaces(from_space_id, to_space_id, Good::Food, 1)?;
    let remaining_food_to_collect = registry.bundle(from_space_id).good_count(Good::Food);
    Ok(E166RoastmasterOutcome {
        from_space_id,
        to_space_id,
        moved_food: 1,
        remaining_food_to_collect,
        gained_cattle: 1,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Animal;

    #[test]
    fn d138_leaves_single_animal_and_grants_matching_animal_plus_food_and_grain() {
        let mut reg = ActionSpaceItemRegistry::default();
        reg.place_animal_from_common_supply(10, Animal::Boar, 1);
        let mut supply = Supply::default();

        let grant = apply_d138_pet_lover(&reg, 10, &mut supply).unwrap();
        assert_eq!(grant.left_animal, Animal::Boar);
        assert_eq!(grant.gained_from_supply, Animal::Boar);
        assert_eq!(supply.food, 3);
        assert_eq!(supply.grain, 1);
        assert_eq!(reg.bundle(10).animal_count(Animal::Boar), 1);

        reg.place_animal_from_common_supply(10, Animal::Boar, 1);
        assert!(apply_d138_pet_lover(&reg, 10, &mut supply).is_err());
    }

    #[test]
    fn e015_places_one_stone_on_wood_space_and_grants_build_fences() {
        let mut reg = ActionSpaceItemRegistry::default();
        let mut supply = Supply {
            stone: 1,
            ..Supply::default()
        };

        let out = apply_e015_nail_basket(&mut reg, 1, true, &mut supply).unwrap();
        assert_eq!(
            out,
            E015NailBasketOutcome {
                space_id: 1,
                placed_stone: 1,
                grant_build_fences_action: true,
            }
        );
        assert_eq!(supply.stone, 0);
        assert_eq!(reg.bundle(1).good_count(Good::Stone), 1);
        assert!(apply_e015_nail_basket(&mut reg, 2, false, &mut supply).is_err());
    }

    #[test]
    fn e152_places_one_food_on_traveling_players_for_direct_minor_play() {
        let mut reg = ActionSpaceItemRegistry::default();
        let mut supply = Supply {
            food: 2,
            ..Supply::default()
        };

        let out = apply_e152_bargain_hunter(&mut reg, 20, &mut supply).unwrap();
        assert_eq!(
            out,
            E152BargainHunterOutcome {
                traveling_players_space_id: 20,
                direct_minor_improvement_play: true,
                triggers_minor_action_replacements: false,
            }
        );
        assert_eq!(supply.food, 1);
        assert_eq!(reg.bundle(20).good_count(Good::Food), 1);
    }

    #[test]
    fn e166_moves_one_food_between_traveling_players_and_fishing_for_cattle() {
        let mut reg = ActionSpaceItemRegistry::default();
        assert!(apply_e166_roastmaster(&mut reg, E166UsedSpace::Fishing, 20, 21).is_err());

        reg.place_from_common_supply(21, Good::Food, 3);
        let out = apply_e166_roastmaster(&mut reg, E166UsedSpace::Fishing, 20, 21).unwrap();
        assert_eq!(
            out,
            E166RoastmasterOutcome {
                from_space_id: 21,
                to_space_id: 20,
                moved_food: 1,
                remaining_food_to_collect: 2,
                gained_cattle: 1,
            }
        );
        assert_eq!(reg.bundle(21).good_count(Good::Food), 2);
        assert_eq!(reg.bundle(20).good_count(Good::Food), 1);
    }
}

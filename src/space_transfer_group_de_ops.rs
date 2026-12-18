//! Action-space resource transfer Group-DE card operations (Issue #799 / Kanban `t_fcc242f6`):
//! D138 (Pet Lover), E015 (Nail Basket), E152 (Bargain Hunter), and E166 (Roastmaster).
//!
//! Built directly on top of `crate::space_resource_transfer_ops::ActionSpaceItemRegistry`
//! while preserving all `LOG_VERSION=5` hash invariants.
//!
//! These are operation primitives, not playable card implementations. The caller
//! must validate ownership, player count, space identity and timing, obtain the
//! owner's optional decision, and atomically execute the granted action/animal
//! placement. In particular, none of these helpers registers a verified card.
//! See `docs/pr-1613-remediation.md` for the outstanding integration contract.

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
    // Validate both gains before changing either: a rejected substitution must
    // leave both the player's supply and the animal on the space untouched.
    let food = supply.food.checked_add(3).ok_or("D138 food overflow")?;
    let grain = supply.grain.checked_add(1).ok_or("D138 grain overflow")?;
    supply.food = food;
    supply.grain = grain;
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
    ensure_room_for_one(registry, space_id, Good::Stone)?;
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
    ensure_room_for_one(registry, traveling_players_space_id, Good::Food)?;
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
    // Never substitute food from the player's supply when the source is empty.
    // Check the destination before the move so overflow cannot consume food.
    ensure_room_for_one(registry, to_space_id, Good::Food)?;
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

fn ensure_room_for_one(
    registry: &ActionSpaceItemRegistry,
    space_id: u16,
    good: Good,
) -> Result<(), String> {
    registry
        .bundle(space_id)
        .good_count(good)
        .checked_add(1)
        .ok_or_else(|| format!("space {space_id} {good:?} overflow"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Animal;

    #[test]
    fn unintegrated_cards_are_not_in_verified_pools() {
        for players in [2, 3, 4] {
            let set = crate::cards::verified_basic_card_set(players).unwrap();
            for id in ["D138", "E015", "E152", "E166"] {
                assert!(set.definition(id).is_none(), "{id} is not integrated yet");
            }
        }
    }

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

    #[test]
    fn d138_rejected_bonus_is_atomic_for_either_overflow() {
        let mut reg = ActionSpaceItemRegistry::default();
        reg.place_animal_from_common_supply(10, Animal::Sheep, 1);
        for (food, grain) in [(u32::MAX, 0), (0, u32::MAX)] {
            let mut supply = Supply {
                food,
                grain,
                ..Supply::default()
            };
            let before_supply = supply.clone();
            let before_reg = reg.clone();
            assert!(apply_d138_pet_lover(&reg, 10, &mut supply).is_err());
            assert_eq!(supply, before_supply);
            assert_eq!(reg, before_reg);
        }
    }

    #[test]
    fn d138_rejects_empty_and_mixed_species_without_bonus() {
        let mut reg = ActionSpaceItemRegistry::default();
        let mut supply = Supply::default();
        let before = supply.clone();
        assert!(apply_d138_pet_lover(&reg, 10, &mut supply).is_err());
        reg.place_animal_from_common_supply(10, Animal::Sheep, 1);
        reg.place_animal_from_common_supply(10, Animal::Cattle, 1);
        let before_reg = reg.clone();
        assert!(apply_d138_pet_lover(&reg, 10, &mut supply).is_err());
        assert_eq!(supply, before);
        assert_eq!(reg, before_reg);
    }

    #[test]
    fn e015_and_e152_reject_unpayable_cost_without_placing_goods() {
        let mut reg = ActionSpaceItemRegistry::default();
        let before_reg = reg.clone();
        let mut supply = Supply::default();
        assert!(apply_e015_nail_basket(&mut reg, 1, true, &mut supply).is_err());
        assert!(apply_e152_bargain_hunter(&mut reg, 20, &mut supply).is_err());
        assert_eq!(reg, before_reg);
        assert_eq!(supply, Supply::default());
    }

    #[test]
    fn e015_and_e152_reject_full_destination_before_paying() {
        let mut reg = ActionSpaceItemRegistry::default();
        reg.place_from_common_supply(1, Good::Stone, u32::MAX);
        reg.place_from_common_supply(20, Good::Food, u32::MAX);
        let mut supply = Supply {
            stone: 1,
            food: 1,
            ..Supply::default()
        };
        let before_reg = reg.clone();
        let before_supply = supply.clone();
        assert!(apply_e015_nail_basket(&mut reg, 1, true, &mut supply).is_err());
        assert!(apply_e152_bargain_hunter(&mut reg, 20, &mut supply).is_err());
        assert_eq!(reg, before_reg);
        assert_eq!(supply, before_supply);
    }

    #[test]
    fn e166_zero_food_never_grants_cattle_or_changes_the_pair() {
        let mut reg = ActionSpaceItemRegistry::default();
        // Food on the other space is not a valid source, in either direction.
        for used in [E166UsedSpace::Fishing, E166UsedSpace::TravelingPlayers] {
            let other = match used {
                E166UsedSpace::Fishing => 20,
                E166UsedSpace::TravelingPlayers => 21,
            };
            reg.place_from_common_supply(other, Good::Food, 2);
            let before = reg.clone();
            assert!(apply_e166_roastmaster(&mut reg, used, 20, 21).is_err());
            assert_eq!(reg, before);
            reg.collect_all_on_space(other);
        }
    }

    #[test]
    fn e166_rejects_full_destination_without_consuming_source() {
        let mut reg = ActionSpaceItemRegistry::default();
        reg.place_from_common_supply(20, Good::Food, u32::MAX);
        reg.place_from_common_supply(21, Good::Food, 1);
        let before = reg.clone();
        assert!(apply_e166_roastmaster(&mut reg, E166UsedSpace::Fishing, 20, 21).is_err());
        assert_eq!(reg, before);
    }

    #[test]
    fn e166_moves_from_theater_and_preserves_unrelated_goods() {
        let mut reg = ActionSpaceItemRegistry::default();
        reg.place_from_common_supply(20, Good::Food, 1);
        reg.place_from_common_supply(20, Good::Stone, 2);
        reg.place_from_common_supply(21, Good::Food, 3);
        let out =
            apply_e166_roastmaster(&mut reg, E166UsedSpace::TravelingPlayers, 20, 21).unwrap();
        assert_eq!(out.remaining_food_to_collect, 0);
        assert_eq!(out.gained_cattle, 1);
        assert_eq!(reg.bundle(20).good_count(Good::Food), 0);
        assert_eq!(reg.bundle(20).good_count(Good::Stone), 2);
        assert_eq!(reg.bundle(21).good_count(Good::Food), 4);
    }
}

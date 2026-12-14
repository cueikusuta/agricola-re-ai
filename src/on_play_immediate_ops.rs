//! Shared foundation for `on_play` immediate actions, exchanges, purchases, and builds (#573).
//!
//! Provides pure domain primitives for:
//! - Optional vs mandatory immediate sub-actions and chained `on_play` steps (A013/B088/E094/E097)
//! - Fixed/substitute-cost Major Improvement payment checks (A027/C095/D095)
//! - Family growth without room with max-family-size guard (B127/C127)
//! - Capacity-gated animal gain (B167 all-or-nothing 3-animal housing, E138 doubling)
//! - Farmyard stable return with pasture/unfenced capacity impact checks (E076)

use crate::model::{Animal, Good, Supply};
use serde::{Deserialize, Serialize};

/// Maximum number of family members allowed on a player's board in Agricola Revised Edition.
pub const MAX_FAMILY_MEMBERS: u8 = 5;

/// Whether an immediate `on_play` sub-action may be declined by the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActionObligation {
    Optional,
    Mandatory,
}

/// Immediate sub-action kind triggered inside an `on_play` hook.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ImmediateSubAction {
    /// Gain resources immediately (e.g. A013 gain 3 Clay).
    GainGoods(Vec<(Good, u32)>),
    /// Renovate immediately with optional building-material waiver (A013/B088).
    Renovate { free_building_materials: bool },
    /// Build a Major Improvement using a fixed or substitute cost bundle (A027/C095/D095).
    BuildMajorImprovement { cost: Vec<(Good, u32)> },
    /// Grow family without requiring an empty room (B127/C127).
    FamilyGrowthWithoutRoom,
    /// Build fences immediately.
    BuildFences,
    /// Exchange resources immediately.
    Exchange {
        pay: Vec<(Good, u32)>,
        gain: Vec<(Good, u32)>,
    },
}

/// A single step inside a chained `on_play` immediate sequence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImmediateActionStep {
    pub action: ImmediateSubAction,
    pub obligation: ActionObligation,
}

/// Legal execution decision for an `ImmediateActionStep`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepExecutionOptions {
    pub can_execute: bool,
    pub can_skip: bool,
}

/// Determines whether a step can be executed and/or skipped given its feasibility and obligation.
/// Even a `Mandatory` step is skipped cleanly when its preconditions cannot be met.
pub const fn resolve_step_options(
    obligation: ActionObligation,
    is_executable: bool,
) -> StepExecutionOptions {
    match obligation {
        ActionObligation::Optional => StepExecutionOptions {
            can_execute: is_executable,
            can_skip: true,
        },
        ActionObligation::Mandatory => StepExecutionOptions {
            can_execute: is_executable,
            can_skip: !is_executable,
        },
    }
}

/// Checks whether `supply` can pay all `(Good, u32)` entries in `cost` (handling duplicate goods).
pub fn can_afford_bundle(supply: &Supply, cost: &[(Good, u32)]) -> bool {
    let mut scratch = supply.clone();
    for &(good, amount) in cost {
        if scratch.pay(good, amount).is_err() {
            return false;
        }
    }
    true
}

/// Pays all `(Good, u32)` entries in `cost` atomically from `supply`.
/// Leaves `supply` unchanged and returns `false` if any resource is insufficient.
pub fn pay_bundle_atomic(supply: &mut Supply, cost: &[(Good, u32)]) -> bool {
    if !can_afford_bundle(supply, cost) {
        return false;
    }
    for &(good, amount) in cost {
        let paid = supply.pay(good, amount);
        debug_assert!(paid.is_ok());
    }
    true
}

/// Validates whether family growth without room (B127/C127) is legal.
pub const fn can_grow_family_without_room(current_family_members: u8) -> bool {
    current_family_members < MAX_FAMILY_MEMBERS
}

/// Error returned when a capacity-gated animal gain cannot be completed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AnimalHousingError {
    InsufficientCapacity {
        animal: Animal,
        required: u32,
        available: u32,
    },
}

/// Validates an all-or-nothing animal gain that requires housing all `required_count` animals
/// simultaneously (e.g. B167 requiring 3 simultaneous animal slots).
pub const fn validate_all_or_nothing_animal_gain(
    animal: Animal,
    required_count: u32,
    available_capacity: u32,
) -> Result<u32, AnimalHousingError> {
    if available_capacity < required_count {
        Err(AnimalHousingError::InsufficientCapacity {
            animal,
            required: required_count,
            available: available_capacity,
        })
    } else {
        Ok(required_count)
    }
}

/// Validates doubling the player's current count of `animal` (e.g. E138).
/// Returns the number of newly added animals (`current_count`) if `available_capacity` fits them.
pub const fn validate_animal_doubling(
    animal: Animal,
    current_count: u32,
    available_capacity: u32,
) -> Result<u32, AnimalHousingError> {
    if available_capacity < current_count {
        Err(AnimalHousingError::InsufficientCapacity {
            animal,
            required: current_count,
            available: available_capacity,
        })
    } else {
        Ok(current_count)
    }
}

/// Location of a stable on the player's farmyard when evaluating a stable return (E076).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StableReturnLocation {
    /// Standalone unfenced stable (holds 1 animal -> 0 after return).
    UnfencedTile { current_animals: u32 },
    /// Stable inside a fenced pasture (removing 1 stable halves the pasture's capacity).
    InsidePasture {
        pasture_capacity_before: u32,
        pasture_animals: u32,
    },
}

/// Capacity impact of returning a stable from the farmyard to the general supply (E076).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct StableReturnImpact {
    pub capacity_before: u32,
    pub capacity_after: u32,
    /// Number of animals that exceed `capacity_after` and must be relocated or released.
    pub overflow_animals: u32,
}

/// Computes the housing capacity impact of returning a farmyard stable (E076).
pub const fn evaluate_stable_return(location: StableReturnLocation) -> StableReturnImpact {
    match location {
        StableReturnLocation::UnfencedTile { current_animals } => StableReturnImpact {
            capacity_before: 1,
            capacity_after: 0,
            overflow_animals: current_animals,
        },
        StableReturnLocation::InsidePasture {
            pasture_capacity_before,
            pasture_animals,
        } => {
            let capacity_after = pasture_capacity_before / 2;
            StableReturnImpact {
                capacity_before: pasture_capacity_before,
                capacity_after,
                overflow_animals: pasture_animals.saturating_sub(capacity_after),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn optional_vs_mandatory_step_options() {
        assert_eq!(
            resolve_step_options(ActionObligation::Optional, true),
            StepExecutionOptions {
                can_execute: true,
                can_skip: true
            }
        );
        assert_eq!(
            resolve_step_options(ActionObligation::Optional, false),
            StepExecutionOptions {
                can_execute: false,
                can_skip: true
            }
        );
        assert_eq!(
            resolve_step_options(ActionObligation::Mandatory, true),
            StepExecutionOptions {
                can_execute: true,
                can_skip: false
            }
        );
        assert_eq!(
            resolve_step_options(ActionObligation::Mandatory, false),
            StepExecutionOptions {
                can_execute: false,
                can_skip: true
            }
        );
    }

    #[test]
    fn atomic_substitute_cost_payment() {
        let mut supply = Supply::default();
        supply.gain(Good::Clay, 2);
        supply.gain(Good::Stone, 1);

        let cost = [(Good::Clay, 2), (Good::Stone, 2)];
        assert!(!can_afford_bundle(&supply, &cost));
        assert!(!pay_bundle_atomic(&mut supply, &cost));
        // Supply untouched on failed atomic payment.
        assert_eq!(supply.get(Good::Clay), 2);
        assert_eq!(supply.get(Good::Stone), 1);

        supply.gain(Good::Stone, 1);
        assert!(pay_bundle_atomic(&mut supply, &cost));
        assert_eq!(supply.get(Good::Clay), 0);
        assert_eq!(supply.get(Good::Stone), 0);
    }

    #[test]
    fn b127_c127_family_growth_without_room_cap() {
        assert!(can_grow_family_without_room(2));
        assert!(can_grow_family_without_room(4));
        assert!(!can_grow_family_without_room(5));
    }

    #[test]
    fn b167_all_or_nothing_and_e138_doubling() {
        assert_eq!(
            validate_all_or_nothing_animal_gain(Animal::Sheep, 3, 2),
            Err(AnimalHousingError::InsufficientCapacity {
                animal: Animal::Sheep,
                required: 3,
                available: 2
            })
        );
        assert_eq!(
            validate_all_or_nothing_animal_gain(Animal::Sheep, 3, 3),
            Ok(3)
        );

        assert_eq!(validate_animal_doubling(Animal::Boar, 0, 0), Ok(0));
        assert_eq!(validate_animal_doubling(Animal::Boar, 2, 2), Ok(2));
        assert_eq!(
            validate_animal_doubling(Animal::Boar, 2, 1),
            Err(AnimalHousingError::InsufficientCapacity {
                animal: Animal::Boar,
                required: 2,
                available: 1
            })
        );
    }

    #[test]
    fn e076_stable_return_capacity_and_overflow() {
        let unfenced =
            evaluate_stable_return(StableReturnLocation::UnfencedTile { current_animals: 1 });
        assert_eq!(
            unfenced,
            StableReturnImpact {
                capacity_before: 1,
                capacity_after: 0,
                overflow_animals: 1
            }
        );

        let pasture_ok = evaluate_stable_return(StableReturnLocation::InsidePasture {
            pasture_capacity_before: 8,
            pasture_animals: 4,
        });
        assert_eq!(
            pasture_ok,
            StableReturnImpact {
                capacity_before: 8,
                capacity_after: 4,
                overflow_animals: 0
            }
        );

        let pasture_overflow = evaluate_stable_return(StableReturnLocation::InsidePasture {
            pasture_capacity_before: 8,
            pasture_animals: 6,
        });
        assert_eq!(
            pasture_overflow,
            StableReturnImpact {
                capacity_before: 8,
                capacity_after: 4,
                overflow_animals: 2
            }
        );
    }
}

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

/// C127: validate the food and growth together so neither mutates on failure.
pub(crate) fn grow_for_remaining_round_food(
    player: &mut crate::model::Player,
    round: u8,
) -> Result<(), String> {
    if !(1..=14).contains(&round) {
        return Err("family growth payment requires a normal round".into());
    }
    let cost = u32::from(14 - round);
    if player.supply.food < cost {
        return Err("not enough food for remaining rounds".into());
    }
    crate::engine::grow(player, false, round)?;
    player.supply.food -= cost;
    Ok(())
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

/// Harvest round numbers in Agricola: Revised Edition (14-round game).
pub const HARVEST_ROUNDS: [u8; 6] = [4, 7, 9, 11, 13, 14];

/// Maximum number of building resources exchangeable via E078 Sleight of Hand.
pub const SLEIGHT_OF_HAND_MAX_EXCHANGE: u32 = 4;

/// Minimum played occupations required to play E078 Sleight of Hand.
pub const SLEIGHT_OF_HAND_MIN_OCCUPATIONS: u32 = 3;

/// Returns `true` if `good` is one of the four building resources (wood, clay, reed, stone).
pub const fn is_building_resource(good: Good) -> bool {
    matches!(good, Good::Wood | Good::Clay | Good::Reed | Good::Stone)
}

/// Returns whether the player can pay the 1 food required by B123 Roof Ballaster (屋根付け).
pub fn can_use_roof_ballaster(supply: &Supply) -> bool {
    supply.get(Good::Food) >= 1
}

/// Applies B123 Roof Ballaster (屋根付け) `on_play` optional exchange:
/// pay 1 food to immediately receive 1 stone per room.
pub fn apply_roof_ballaster_exchange(supply: &mut Supply, room_count: u32) -> Result<u32, String> {
    supply.pay(Good::Food, 1)?;
    let next_stone = supply.get(Good::Stone).saturating_add(room_count);
    supply.set(Good::Stone, next_stone);
    Ok(room_count)
}

/// Counts how many harvests remain in the game from the given `round` (inclusive).
/// Rounds 1..=4 have 6 remaining harvests; round 14 has 1.
pub fn remaining_harvests_from_round(round: u8) -> u32 {
    if round == 0 || round > 14 {
        return 0;
    }
    HARVEST_ROUNDS.iter().filter(|&&r| r >= round).count() as u32
}

/// Play-legality or payment error for C165 Game Catcher (獲物捕り).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameCatcherPlayError {
    InvalidRound { round: u8 },
    InsufficientFood { required: u32, available: u32 },
}

/// Resolution result for C165 Game Catcher (獲物捕り) `on_play`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameCatcherResolution {
    pub remaining_harvests: u32,
    pub total_food_paid: u32,
    pub gained_animals: [(Animal, u32); 2],
}

/// Computes `(remaining_harvests, total_food_cost)` for playing C165 Game Catcher
/// in `round`, adding the mandatory 1 food per remaining harvest to `occupation_cost_food`.
pub fn evaluate_game_catcher_cost(
    round: u8,
    occupation_cost_food: u32,
) -> Result<(u32, u32), GameCatcherPlayError> {
    if !(1..=14).contains(&round) {
        return Err(GameCatcherPlayError::InvalidRound { round });
    }
    let remaining_harvests = remaining_harvests_from_round(round);
    let total_food_cost = occupation_cost_food.saturating_add(remaining_harvests);
    Ok((remaining_harvests, total_food_cost))
}

/// Applies C165 Game Catcher (獲物捕り) mandatory on-play food payment (occupation cost +
/// 1 food per remaining harvest) and returns the gained animals (1 cattle + 1 wild boar).
/// Fails atomically without mutating `supply` if the player lacks enough food.
pub fn apply_game_catcher_on_play(
    supply: &mut Supply,
    round: u8,
    occupation_cost_food: u32,
) -> Result<GameCatcherResolution, GameCatcherPlayError> {
    let (remaining_harvests, total_food_paid) =
        evaluate_game_catcher_cost(round, occupation_cost_food)?;
    let available = supply.get(Good::Food);
    if available < total_food_paid {
        return Err(GameCatcherPlayError::InsufficientFood {
            required: total_food_paid,
            available,
        });
    }
    let _ = supply.pay(Good::Food, total_food_paid);
    Ok(GameCatcherResolution {
        remaining_harvests,
        total_food_paid,
        gained_animals: [(Animal::Cattle, 1), (Animal::Boar, 1)],
    })
}

/// Validation and payment errors for E078 Sleight of Hand and E106 Emergency Seller.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BuildingResourceExchangeError {
    PrerequisiteNotMet {
        required_occupations: u32,
        actual_occupations: u32,
    },
    NonBuildingResource(Good),
    ExceedsLimit {
        requested: u32,
        max: u32,
    },
    MismatchedTotals {
        given: u32,
        received: u32,
    },
    InsufficientSupply {
        good: Good,
        required: u32,
        available: u32,
    },
}

fn aggregate_building_resources(
    entries: &[(Good, u32)],
) -> Result<([u32; 4], u32), BuildingResourceExchangeError> {
    let mut totals = [0u32; 4];
    let mut grand_total = 0u32;
    for &(good, count) in entries {
        let idx = match good {
            Good::Wood => 0,
            Good::Clay => 1,
            Good::Reed => 2,
            Good::Stone => 3,
            other => return Err(BuildingResourceExchangeError::NonBuildingResource(other)),
        };
        totals[idx] = totals[idx].saturating_add(count);
        grand_total = grand_total.saturating_add(count);
    }
    Ok((totals, grand_total))
}

const BUILDING_RESOURCES: [Good; 4] = [Good::Wood, Good::Clay, Good::Reed, Good::Stone];

/// Applies E078 Sleight of Hand (手品) `on_play` optional exchange:
/// requires at least 3 played occupations; exchanges up to 4 building resources
/// for an equal total number of building resources. Atomic on error.
pub fn apply_sleight_of_hand_exchange(
    supply: &mut Supply,
    played_occupations: u32,
    give: &[(Good, u32)],
    receive: &[(Good, u32)],
) -> Result<u32, BuildingResourceExchangeError> {
    if played_occupations < SLEIGHT_OF_HAND_MIN_OCCUPATIONS {
        return Err(BuildingResourceExchangeError::PrerequisiteNotMet {
            required_occupations: SLEIGHT_OF_HAND_MIN_OCCUPATIONS,
            actual_occupations: played_occupations,
        });
    }
    let (give_counts, give_total) = aggregate_building_resources(give)?;
    let (receive_counts, receive_total) = aggregate_building_resources(receive)?;
    if give_total != receive_total {
        return Err(BuildingResourceExchangeError::MismatchedTotals {
            given: give_total,
            received: receive_total,
        });
    }
    if give_total > SLEIGHT_OF_HAND_MAX_EXCHANGE {
        return Err(BuildingResourceExchangeError::ExceedsLimit {
            requested: give_total,
            max: SLEIGHT_OF_HAND_MAX_EXCHANGE,
        });
    }
    for (idx, &good) in BUILDING_RESOURCES.iter().enumerate() {
        let req = give_counts[idx];
        let avail = supply.get(good);
        if avail < req {
            return Err(BuildingResourceExchangeError::InsufficientSupply {
                good,
                required: req,
                available: avail,
            });
        }
    }
    for (idx, &good) in BUILDING_RESOURCES.iter().enumerate() {
        let given = give_counts[idx];
        let received = receive_counts[idx];
        let next = supply
            .get(good)
            .saturating_sub(given)
            .saturating_add(received);
        supply.set(good, next);
    }
    Ok(give_total)
}

/// Returns the food conversion rate per unit for E106 Emergency Seller (急ぎの売り手):
/// wood/clay => 2 food, reed/stone => 3 food.
pub const fn emergency_seller_food_rate(good: Good) -> Option<u32> {
    match good {
        Good::Wood | Good::Clay => Some(2),
        Good::Reed | Good::Stone => Some(3),
        _ => None,
    }
}

/// Applies E106 Emergency Seller (急ぎの売り手) `on_play` optional exchange:
/// converts up to `person_count` building resources into food (2 per wood/clay, 3 per reed/stone).
/// Atomic on error.
pub fn apply_emergency_seller_exchange(
    supply: &mut Supply,
    person_count: u32,
    give: &[(Good, u32)],
) -> Result<u32, BuildingResourceExchangeError> {
    let (give_counts, give_total) = aggregate_building_resources(give)?;
    if give_total > person_count {
        return Err(BuildingResourceExchangeError::ExceedsLimit {
            requested: give_total,
            max: person_count,
        });
    }
    for (idx, &good) in BUILDING_RESOURCES.iter().enumerate() {
        let req = give_counts[idx];
        let avail = supply.get(good);
        if avail < req {
            return Err(BuildingResourceExchangeError::InsufficientSupply {
                good,
                required: req,
                available: avail,
            });
        }
    }
    let mut food_gained = 0u32;
    for (idx, &good) in BUILDING_RESOURCES.iter().enumerate() {
        let req = give_counts[idx];
        if req > 0 {
            supply.set(good, supply.get(good).saturating_sub(req));
            let rate = emergency_seller_food_rate(good).unwrap_or(0);
            food_gained = food_gained.saturating_add(req.saturating_mul(rate));
        }
    }
    supply.set(
        Good::Food,
        supply.get(Good::Food).saturating_add(food_gained),
    );
    Ok(food_gained)
}

/// Payment option for C040 Canvas Sack (ズタ袋).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CanvasSackPayment {
    /// Pay 1 grain -> immediately gain 1 vegetable.
    Grain,
    /// Pay 1 reed -> immediately gain 4 wood.
    Reed,
}

/// Validation and payment errors for C040 Canvas Sack (ズタ袋).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CanvasSackError {
    /// Requires exactly 0 played occupations.
    PrerequisiteNotMet {
        played_occupations: u32,
    },
    InsufficientResource {
        good: Good,
    },
}

/// Applies C040 Canvas Sack (ズタ袋) `on_play` alternative cost + immediate gain:
/// requires 0 played occupations; pay 1 grain -> +1 vegetable, or pay 1 reed -> +4 wood.
pub fn apply_canvas_sack_on_play(
    supply: &mut Supply,
    played_occupations: u32,
    payment: CanvasSackPayment,
) -> Result<(Good, u32), CanvasSackError> {
    if played_occupations != 0 {
        return Err(CanvasSackError::PrerequisiteNotMet { played_occupations });
    }
    let (cost_good, gain_good, gain_amount) = match payment {
        CanvasSackPayment::Grain => (Good::Grain, Good::Vegetable, 1),
        CanvasSackPayment::Reed => (Good::Reed, Good::Wood, 4),
    };
    if supply.get(cost_good) < 1 {
        return Err(CanvasSackError::InsufficientResource { good: cost_good });
    }
    let _ = supply.pay(cost_good, 1);
    supply.set(gain_good, supply.get(gain_good).saturating_add(gain_amount));
    Ok((gain_good, gain_amount))
}

/// Resource choice for E145 Parvenu (成金) `on_play` supply doubling.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ParvenuResource {
    Clay,
    Reed,
}

/// Applies E145 Parvenu (成金) `on_play` conditional doubling:
/// if played in round 1..=7, doubles current personal supply of Clay or Reed;
/// if played in round 8..=14, no resource is gained (returns `Ok(0)`).
pub fn apply_parvenu_on_play(
    supply: &mut Supply,
    current_round: u8,
    choice: ParvenuResource,
) -> Result<u32, String> {
    if !(1..=14).contains(&current_round) {
        return Err(format!("invalid round for E145 Parvenu: {current_round}"));
    }
    if current_round > 7 {
        return Ok(0);
    }
    let good = match choice {
        ParvenuResource::Clay => Good::Clay,
        ParvenuResource::Reed => Good::Reed,
    };
    let current = supply.get(good);
    supply.set(good, current.saturating_add(current));
    Ok(current)
}

/// Outcome of A054 Credit (信用貸し) at the end of a round.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CreditRoundEndOutcome {
    /// Harvest round: no repayment due.
    HarvestRoundExempt,
    /// Non-harvest round: paid 1 food.
    PaidOneFood,
    /// Non-harvest round with 0 food: took 1 begging marker.
    TookBeggingMarker,
}

/// Applies A054 Credit (信用貸し) `on_play`: immediately gain 5 food.
pub fn apply_credit_on_play(supply: &mut Supply) {
    supply.set(Good::Food, supply.get(Good::Food).saturating_add(5));
}

/// Applies A054 Credit (信用貸し) end-of-round upkeep:
/// at the end of each non-harvest round, pay 1 food or take 1 begging marker.
pub fn apply_credit_non_harvest_round_end(
    supply: &mut Supply,
    round: u8,
) -> Result<CreditRoundEndOutcome, String> {
    if !(1..=14).contains(&round) {
        return Err(format!("invalid round for A054 Credit: {round}"));
    }
    if HARVEST_ROUNDS.contains(&round) {
        return Ok(CreditRoundEndOutcome::HarvestRoundExempt);
    }
    if supply.get(Good::Food) >= 1 {
        let _ = supply.pay(Good::Food, 1);
        Ok(CreditRoundEndOutcome::PaidOneFood)
    } else {
        Ok(CreditRoundEndOutcome::TookBeggingMarker)
    }
}

/// Action space trigger for C121 Clay Kneader (レンガこね) passive clay gain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClayKneaderTriggerSpace {
    GrainSeeds,
    VegetableSeeds,
}

/// Applies C121 Clay Kneader (レンガこね) `on_play`: immediately gain 1 wood and 2 clay.
pub fn apply_clay_kneader_on_play(supply: &mut Supply) {
    supply.set(Good::Wood, supply.get(Good::Wood).saturating_add(1));
    supply.set(Good::Clay, supply.get(Good::Clay).saturating_add(2));
}

/// Applies C121 Clay Kneader (レンガこね) passive trigger after using Grain Seeds or Vegetable Seeds:
/// immediately gain 1 clay (confirmed via Compendium v4.1).
pub fn apply_clay_kneader_after_seeds_space(
    supply: &mut Supply,
    _space: ClayKneaderTriggerSpace,
) -> u32 {
    supply.set(Good::Clay, supply.get(Good::Clay).saturating_add(1));
    1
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
    fn c127_caps_growth_without_charging_and_round_fourteen_is_free() {
        let mut full = crate::model::Player::new(0, 8);
        full.family = 5;
        assert!(grow_for_remaining_round_food(&mut full, 10).is_err());
        assert_eq!(full.supply.food, 8);
        assert_eq!(full.family, 5);
        assert_eq!(full.newborns, 0);

        let mut after_last_reveal = crate::model::Player::new(0, 0);
        grow_for_remaining_round_food(&mut after_last_reveal, 14).unwrap();
        assert_eq!(after_last_reveal.supply.food, 0);
        assert_eq!(after_last_reveal.family, 3);
        assert_eq!(after_last_reveal.newborns, 1);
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

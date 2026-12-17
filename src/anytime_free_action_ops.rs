//! Pure domain primitives for anytime free actions, once-per-round conversions,
//! and workerless renovations (`t_b38f0207`).
//!
//! Covers:
//! - B032 Kettle (煮沸釜): discrete 3-tier grain -> food + bonus VP anytime conversion
//! - C050 Stable Yard (厩の中庭): 3 stables + 3 pastures prereq, food per unstarted round
//! - C057 Crudite (生野菜): on-play vegetable buy + anytime field-stack top vegetable discard
//! - C101 Stall Holder (屋台商): once-per-round 2 grain -> 1 VP + 1..=5 food by unfenced stables
//! - D013 Trowel (こて): anytime workerless renovation directly to Stone from Wood or Clay
//! - D060 Large Pottery (大製陶所): anytime 1 clay -> 2 food + end-game 3/5/6/7 clay -> 1/2/3/4 VP
//! - D106 Whisky Distiller (ウイスキー蒸留師): anytime 1 grain -> 4 food on round + 2 (discarded > 14)
//! - E013 Stone House Reconstruction (石の家再建): anytime workerless Clay -> Stone renovation

use crate::model::{Good, Supply};
use serde::{Deserialize, Serialize};

/// Discrete exchange tiers for B032 Kettle (煮沸釜).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum KettleTier {
    /// Pay 1 grain -> gain 3 food, 0 bonus points.
    OneGrain,
    /// Pay 3 grain -> gain 4 food, 1 bonus point.
    ThreeGrain,
    /// Pay 5 grain -> gain 5 food, 2 bonus points.
    FiveGrain,
}

/// Outcome of a B032 Kettle (煮沸釜) conversion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct KettleOutcome {
    pub grain_paid: u32,
    pub food_gained: u32,
    pub bonus_points: u32,
}

/// Returns the `(grain_cost, food_gain, bonus_points)` tuple for a B032 Kettle tier.
pub const fn kettle_tier_spec(tier: KettleTier) -> (u32, u32, u32) {
    match tier {
        KettleTier::OneGrain => (1, 3, 0),
        KettleTier::ThreeGrain => (3, 4, 1),
        KettleTier::FiveGrain => (5, 5, 2),
    }
}

/// Applies B032 Kettle (煮沸釜) discrete anytime conversion.
pub fn apply_kettle_conversion(
    supply: &mut Supply,
    tier: KettleTier,
) -> Result<KettleOutcome, String> {
    let (grain_cost, food_gain, bonus_points) = kettle_tier_spec(tier);
    supply.pay(Good::Grain, grain_cost)?;
    supply.set(Good::Food, supply.get(Good::Food).saturating_add(food_gain));
    Ok(KettleOutcome {
        grain_paid: grain_cost,
        food_gained: food_gain,
        bonus_points,
    })
}

/// Validation errors for C050 Stable Yard (厩の中庭).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StableYardError {
    InvalidRound { round: u8 },
    PrerequisiteNotMet { stables: u32, pastures: u32 },
}

/// Computes food gained on playing C050 Stable Yard (1 food per round not yet started).
/// Requires at least 3 stables and 3 pastures.
pub fn evaluate_stable_yard_on_play(
    current_round: u8,
    stables: u32,
    pastures: u32,
) -> Result<u32, StableYardError> {
    if !(1..=14).contains(&current_round) {
        return Err(StableYardError::InvalidRound {
            round: current_round,
        });
    }
    if stables < 3 || pastures < 3 {
        return Err(StableYardError::PrerequisiteNotMet { stables, pastures });
    }
    Ok(14u32.saturating_sub(u32::from(current_round)))
}

/// Applies C050 Stable Yard (厩の中庭) `on_play` food gain.
pub fn apply_stable_yard_on_play(
    supply: &mut Supply,
    current_round: u8,
    stables: u32,
    pastures: u32,
) -> Result<u32, StableYardError> {
    let food = evaluate_stable_yard_on_play(current_round, stables, pastures)?;
    supply.set(Good::Food, supply.get(Good::Food).saturating_add(food));
    Ok(food)
}

/// Applies C057 Crudite (生野菜) Effect 1 (`on_play`): optionally buy 1 vegetable for 3 food.
pub fn apply_crudite_on_play_buy(supply: &mut Supply) -> Result<(), String> {
    supply.pay(Good::Food, 3)?;
    supply.set(
        Good::Vegetable,
        supply.get(Good::Vegetable).saturating_add(1),
    );
    Ok(())
}

/// Applies C057 Crudite (生野菜) Effect 2 (`anytime` free action):
/// discard the top vegetable from a vegetable field stack of at least 2 vegetables to gain 4 food.
pub fn apply_crudite_field_discard(
    supply: &mut Supply,
    field_vegetable_stack: &mut u32,
) -> Result<u32, String> {
    if *field_vegetable_stack < 2 {
        return Err(format!(
            "C057 Crudite requires a vegetable field stack of at least 2 (got {})",
            *field_vegetable_stack
        ));
    }
    *field_vegetable_stack -= 1;
    supply.set(Good::Food, supply.get(Good::Food).saturating_add(4));
    Ok(4)
}

/// Errors for C101 Stall Holder (屋台商) once-per-round trade.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StallHolderError {
    AlreadyUsedThisRound,
    InsufficientGrain { required: u32, available: u32 },
}

/// Outcome of a C101 Stall Holder (屋台商) once-per-round trade.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct StallHolderOutcome {
    pub grain_paid: u32,
    pub food_gained: u32,
    pub bonus_points: u32,
}

/// Returns food gained by C101 Stall Holder for the given number of unfenced stables (0..=4 -> 1..=5).
pub const fn stall_holder_food_for_unfenced_stables(unfenced_stables: u32) -> u32 {
    let capped = if unfenced_stables > 4 {
        4
    } else {
        unfenced_stables
    };
    1 + capped
}

/// Applies C101 Stall Holder (屋台商) once-per-round trade:
/// pay 2 grain for 1 bonus point and 1/2/3/4/5 food (for 0/1/2/3/4 unfenced stables).
pub fn apply_stall_holder_trade(
    supply: &mut Supply,
    unfenced_stables: u32,
    already_used_this_round: bool,
) -> Result<StallHolderOutcome, StallHolderError> {
    if already_used_this_round {
        return Err(StallHolderError::AlreadyUsedThisRound);
    }
    let available = supply.get(Good::Grain);
    if available < 2 {
        return Err(StallHolderError::InsufficientGrain {
            required: 2,
            available,
        });
    }
    let _ = supply.pay(Good::Grain, 2);
    let food_gained = stall_holder_food_for_unfenced_stables(unfenced_stables);
    supply.set(
        Good::Food,
        supply.get(Good::Food).saturating_add(food_gained),
    );
    Ok(StallHolderOutcome {
        grain_paid: 2,
        food_gained,
        bonus_points: 1,
    })
}

/// House material for anytime workerless renovations (D013 Trowel, E013 Stone House Reconstruction).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RenovationHouseMaterial {
    Wood,
    Clay,
    Stone,
}

/// Validation and payment errors for workerless renovations (D013 / E013).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RenovationError {
    ZeroRooms,
    InvalidSourceMaterial(RenovationHouseMaterial),
    InsufficientResource {
        good: Good,
        required: u32,
        available: u32,
    },
}

fn pay_cost_bundle_atomic(
    supply: &mut Supply,
    cost: &[(Good, u32)],
) -> Result<(), RenovationError> {
    for &(good, required) in cost {
        let available = supply.get(good);
        if available < required {
            return Err(RenovationError::InsufficientResource {
                good,
                required,
                available,
            });
        }
    }
    for &(good, required) in cost {
        if required > 0 {
            let _ = supply.pay(good, required);
        }
    }
    Ok(())
}

/// Computes the resource cost for D013 Trowel (こて) anytime direct renovation to Stone:
/// - From Wood: `rooms` Stone + `rooms` Reed + `rooms` Food
/// - From Clay: `rooms` Stone (no Reed)
pub fn trowel_renovation_cost(
    from: RenovationHouseMaterial,
    rooms: u32,
) -> Result<Vec<(Good, u32)>, RenovationError> {
    if rooms == 0 {
        return Err(RenovationError::ZeroRooms);
    }
    match from {
        RenovationHouseMaterial::Wood => Ok(vec![
            (Good::Stone, rooms),
            (Good::Reed, rooms),
            (Good::Food, rooms),
        ]),
        RenovationHouseMaterial::Clay => Ok(vec![(Good::Stone, rooms)]),
        RenovationHouseMaterial::Stone => Err(RenovationError::InvalidSourceMaterial(from)),
    }
}

/// Applies D013 Trowel (こて) anytime workerless renovation to Stone atomically.
pub fn apply_trowel_renovation(
    supply: &mut Supply,
    from: RenovationHouseMaterial,
    rooms: u32,
) -> Result<RenovationHouseMaterial, RenovationError> {
    let cost = trowel_renovation_cost(from, rooms)?;
    pay_cost_bundle_atomic(supply, &cost)?;
    Ok(RenovationHouseMaterial::Stone)
}

/// Computes the resource cost for E013 Stone House Reconstruction (石の家再建):
/// normal Clay -> Stone renovation cost (`rooms` Stone + `1` Reed).
pub fn stone_house_reconstruction_cost(
    from: RenovationHouseMaterial,
    rooms: u32,
) -> Result<Vec<(Good, u32)>, RenovationError> {
    if rooms == 0 {
        return Err(RenovationError::ZeroRooms);
    }
    match from {
        RenovationHouseMaterial::Clay => Ok(vec![(Good::Stone, rooms), (Good::Reed, 1)]),
        other => Err(RenovationError::InvalidSourceMaterial(other)),
    }
}

/// Applies E013 Stone House Reconstruction (石の家再建) anytime workerless Clay -> Stone renovation.
pub fn apply_stone_house_reconstruction(
    supply: &mut Supply,
    from: RenovationHouseMaterial,
    rooms: u32,
) -> Result<RenovationHouseMaterial, RenovationError> {
    let cost = stone_house_reconstruction_cost(from, rooms)?;
    pay_cost_bundle_atomic(supply, &cost)?;
    Ok(RenovationHouseMaterial::Stone)
}

/// Applies D060 Large Pottery (大製陶所) anytime unlimited conversion: `units` Clay -> `2 * units` Food.
pub fn apply_large_pottery_conversion(supply: &mut Supply, units: u32) -> Result<u32, String> {
    if units == 0 {
        return Ok(0);
    }
    supply.pay(Good::Clay, units)?;
    let food = units.saturating_mul(2);
    supply.set(Good::Food, supply.get(Good::Food).saturating_add(food));
    Ok(food)
}

/// Returns end-game bonus points for D060 Large Pottery (大製陶所) for an exact clay payment tier:
/// 3 clay -> 1 VP, 5 clay -> 2 VP, 6 clay -> 3 VP, 7 clay -> 4 VP.
pub const fn large_pottery_endgame_bonus_vp(clay_paid: u32) -> Option<u32> {
    match clay_paid {
        3 => Some(1),
        5 => Some(2),
        6 => Some(3),
        7 => Some(4),
        _ => None,
    }
}

/// Applies D060 Large Pottery (大製陶所) end-game clay payment for bonus VP.
/// Paying from supply ensures the spent clay cannot be double-counted with regular Pottery.
pub fn apply_large_pottery_endgame_scoring(
    supply: &mut Supply,
    clay_to_pay: u32,
) -> Result<u32, String> {
    let vp = large_pottery_endgame_bonus_vp(clay_to_pay)
        .ok_or_else(|| format!("invalid D060 Large Pottery clay tier: {clay_to_pay}"))?;
    supply.pay(Good::Clay, clay_to_pay)?;
    Ok(vp)
}

/// Outcome of D106 Whisky Distiller (ウイスキー蒸留師) anytime free action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WhiskyDistillerOutcome {
    /// Target future round space (`current_round + 2`), or `None` if beyond round 14 (discarded).
    pub target_round: Option<u8>,
    pub food_placed: u32,
}

/// Applies D106 Whisky Distiller (ウイスキー蒸留師) anytime free action:
/// pay 1 grain to place 4 food on the round space 2 rounds ahead (discarded if > 14).
pub fn apply_whisky_distiller_action(
    supply: &mut Supply,
    current_round: u8,
) -> Result<WhiskyDistillerOutcome, String> {
    if !(1..=14).contains(&current_round) {
        return Err(format!("invalid round: {current_round}"));
    }
    supply.pay(Good::Grain, 1)?;
    let target = current_round.saturating_add(2);
    if target <= 14 {
        Ok(WhiskyDistillerOutcome {
            target_round: Some(target),
            food_placed: 4,
        })
    } else {
        Ok(WhiskyDistillerOutcome {
            target_round: None,
            food_placed: 0,
        })
    }
}

/// Validation errors for C003 Carriage Trip (馬車旅行).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CarriageTripError {
    NoUnplacedPerson,
}

/// Outcome of playing C003 Carriage Trip (馬車旅行).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CarriageTripOutcome {
    pub placed_extra_person: bool,
    pub remaining_unplaced_people: u8,
    pub passed_to_seat: Option<usize>,
}

/// Resolves C003 Carriage Trip (馬車旅行):
/// requires at least 1 unplaced person; if played during the work phase, immediately places 1
/// additional unplaced person; then passes the card to the left neighbor's hand (clockwise next
/// seat when `player_count >= 2`).
pub fn apply_carriage_trip_on_play(
    in_work_phase: bool,
    unplaced_people: &mut u8,
    owner_seat: usize,
    player_count: usize,
) -> Result<CarriageTripOutcome, CarriageTripError> {
    if *unplaced_people == 0 {
        return Err(CarriageTripError::NoUnplacedPerson);
    }
    let placed_extra_person = if in_work_phase {
        *unplaced_people -= 1;
        true
    } else {
        false
    };
    let passed_to_seat = if player_count >= 2 {
        Some((owner_seat + 1) % player_count)
    } else {
        None
    };
    Ok(CarriageTripOutcome {
        placed_extra_person,
        remaining_unplaced_people: *unplaced_people,
        passed_to_seat,
    })
}

/// Swap choice for D027 Retraining (再教育) at the end of a renovation turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RetrainingSwap {
    JoineryToPottery,
    PotteryToBasketry,
}

/// Applies D027 Retraining (再教育) optional major-improvement swap at the end
/// of a renovation turn: returns the player's current craft improvement to the
/// shared market and takes the upgraded craft improvement from the market.
pub fn apply_retraining_major_swap(
    player_improvements: &mut Vec<crate::model::Improvement>,
    improvement_market: &mut Vec<crate::model::Improvement>,
    swap: RetrainingSwap,
) -> Result<(), String> {
    let (from, to) = match swap {
        RetrainingSwap::JoineryToPottery => (
            crate::model::Improvement::Joinery,
            crate::model::Improvement::Pottery,
        ),
        RetrainingSwap::PotteryToBasketry => (
            crate::model::Improvement::Pottery,
            crate::model::Improvement::Basketry,
        ),
    };
    let Some(player_idx) = player_improvements.iter().position(|imp| *imp == from) else {
        return Err("player does not own source improvement for D027 swap".into());
    };
    let Some(market_idx) = improvement_market.iter().position(|imp| *imp == to) else {
        return Err("target improvement is not available in market for D027 swap".into());
    };
    player_improvements.remove(player_idx);
    improvement_market.remove(market_idx);
    player_improvements.push(to);
    improvement_market.push(from);
    Ok(())
}

/// State of the virtual Traveling Players ("小劇場") accumulation space provided
/// by C039 Studio Boat (アトリエボート) in 1-3 player games.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StudioBoatSpaceState {
    pub accumulated_food: u32,
}

impl StudioBoatSpaceState {
    /// Replenishes 1 food at the start of a round (active only in 1-3 player games).
    pub fn replenish(&mut self, player_count: usize) {
        if player_count <= 3 {
            self.accumulated_food = self.accumulated_food.saturating_add(1);
        }
    }

    /// Uses the virtual Traveling Players space in a 1-3 player game:
    /// collects all accumulated food and returns `(food_gained, bonus_points_for_owner)`.
    pub fn use_space(
        &mut self,
        player_count: usize,
        supply: &mut Supply,
    ) -> Result<(u32, i32), String> {
        if player_count > 3 {
            return Err(
                "C039 virtual Traveling Players space is only active in 1-3 player games".into(),
            );
        }
        let food = self.accumulated_food;
        self.accumulated_food = 0;
        supply.set(Good::Food, supply.get(Good::Food).saturating_add(food));
        Ok((food, 1))
    }
}

/// One-shot state tracker for B034 Special Food (特別な餌).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpecialFoodState {
    pub triggered: bool,
}

impl SpecialFoodState {
    /// Evaluates B034 Special Food (特別な餌) when the owner takes `taken` livestock from an
    /// accumulation space and accommodates `accommodated_on_farm` of them on their farm.
    ///
    /// Fires at most once per game on the first time `taken > 0 && accommodated_on_farm == taken`,
    /// awarding `taken` bonus points. If any taken animal is not accommodated (e.g. cooked or
    /// released), the card does not trigger and remains armed for a future turn.
    pub fn on_accumulation_livestock_taken(
        &mut self,
        taken: u32,
        accommodated_on_farm: u32,
        bonus_points: &mut i32,
    ) -> u32 {
        if self.triggered || taken == 0 || accommodated_on_farm != taken {
            return 0;
        }
        self.triggered = true;
        *bonus_points = bonus_points.saturating_add(i32::try_from(taken).unwrap_or(i32::MAX));
        taken
    }
}

/// Applies C139 Basketmaker's Wife (籠造りの妻) anytime unlimited conversion:
/// `units` Reed -> `2 * units` Food.
pub fn apply_basketmakers_wife_conversion(supply: &mut Supply, units: u32) -> Result<u32, String> {
    if units == 0 {
        return Ok(0);
    }
    supply.pay(Good::Reed, units)?;
    let food = units.saturating_mul(2);
    supply.set(Good::Food, supply.get(Good::Food).saturating_add(food));
    Ok(food)
}

/// Validation and payment errors for D127 Hardworking Man (稼ぎ頭) personal action space.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HardworkingManError {
    InsufficientPlayerCount,
    OwnerOnlySpace,
    RoomCountConditionNotMet,
    MinorImprovementForbidden,
    InsufficientResource {
        good: Good,
        required: u32,
        available: u32,
    },
}

/// Outcome of using D127 Hardworking Man (稼ぎ頭) personal action space.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HardworkingManOutcome {
    pub food_gained: u32,
    pub triggers_day_laborer_combos: bool,
    pub rooms_built: u32,
    pub major_improvement_acquired: bool,
}

/// Evaluates whether D127 Hardworking Man (稼ぎ頭) room-count condition is satisfied:
/// every other player must have strictly more rooms than the owner.
pub fn hardworking_man_condition_met(owner_rooms: u32, other_player_rooms: &[u32]) -> bool {
    !other_player_rooms.is_empty() && other_player_rooms.iter().all(|&r| r > owner_rooms)
}

/// Applies D127 Hardworking Man (稼ぎ頭) owner-only personal action space (3+ players):
/// grants Day Laborer (+2 food, without triggering Day Laborer combos), optional Build Rooms,
/// and optional Major Improvement (minor improvements are disallowed).
#[allow(clippy::too_many_arguments)]
pub fn apply_hardworking_man_action(
    supply: &mut Supply,
    player_count: u8,
    is_owner: bool,
    owner_rooms: u32,
    other_player_rooms: &[u32],
    house: RenovationHouseMaterial,
    rooms_to_build: u32,
    major_improvement_cost: Option<&[(Good, u32)]>,
    requested_minor_improvement: bool,
) -> Result<HardworkingManOutcome, HardworkingManError> {
    if player_count < 3 {
        return Err(HardworkingManError::InsufficientPlayerCount);
    }
    if !is_owner {
        return Err(HardworkingManError::OwnerOnlySpace);
    }
    if !hardworking_man_condition_met(owner_rooms, other_player_rooms) {
        return Err(HardworkingManError::RoomCountConditionNotMet);
    }
    if requested_minor_improvement {
        return Err(HardworkingManError::MinorImprovementForbidden);
    }

    let mut staged = supply.clone();
    staged.set(Good::Food, staged.get(Good::Food).saturating_add(2));

    let mut total_cost: Vec<(Good, u32)> = Vec::new();
    if rooms_to_build > 0 {
        let wall_good = match house {
            RenovationHouseMaterial::Wood => Good::Wood,
            RenovationHouseMaterial::Clay => Good::Clay,
            RenovationHouseMaterial::Stone => Good::Stone,
        };
        total_cost.push((wall_good, rooms_to_build.saturating_mul(5)));
        total_cost.push((Good::Reed, rooms_to_build.saturating_mul(2)));
    }
    if let Some(major_cost) = major_improvement_cost {
        for &(good, amount) in major_cost {
            if let Some((_, existing)) = total_cost.iter_mut().find(|(g, _)| *g == good) {
                *existing = existing.saturating_add(amount);
            } else {
                total_cost.push((good, amount));
            }
        }
    }

    if let Err(RenovationError::InsufficientResource {
        good,
        required,
        available,
    }) = pay_cost_bundle_atomic(&mut staged, &total_cost)
    {
        return Err(HardworkingManError::InsufficientResource {
            good,
            required,
            available,
        });
    }

    *supply = staged;
    Ok(HardworkingManOutcome {
        food_gained: 2,
        triggers_day_laborer_combos: false,
        rooms_built: rooms_to_build,
        major_improvement_acquired: major_improvement_cost.is_some(),
    })
}

/// Outcome of D014 Hammer Crusher (ハンマー破砕機) pre-stone-renovation trigger.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HammerCrusherOutcome {
    pub rooms_built: u32,
    pub final_rooms: u32,
    pub clay_gained: u32,
    pub reed_gained: u32,
    pub house: RenovationHouseMaterial,
}

/// Applies D014 Hammer Crusher (ハンマー破砕機) immediately before renovating from Clay to Stone:
/// grants 2 Clay and 1 Reed, optionally builds `rooms_to_build` Clay rooms (5 Clay + 2 Reed each),
/// and then pays the Stone renovation cost (`(rooms + rooms_to_build)` Stone + 1 Reed) atomically.
pub fn apply_hammer_crusher_before_stone_renovation(
    supply: &mut Supply,
    from: RenovationHouseMaterial,
    rooms: u32,
    rooms_to_build: u32,
) -> Result<HammerCrusherOutcome, RenovationError> {
    if rooms == 0 {
        return Err(RenovationError::ZeroRooms);
    }
    if from != RenovationHouseMaterial::Clay {
        return Err(RenovationError::InvalidSourceMaterial(from));
    }

    let final_rooms = rooms.saturating_add(rooms_to_build);
    let mut staged = supply.clone();
    staged.set(Good::Clay, staged.get(Good::Clay).saturating_add(2));
    staged.set(Good::Reed, staged.get(Good::Reed).saturating_add(1));

    let mut total_cost = Vec::with_capacity(3);
    if rooms_to_build > 0 {
        total_cost.push((Good::Clay, rooms_to_build.saturating_mul(5)));
    }
    total_cost.push((
        Good::Reed,
        rooms_to_build.saturating_mul(2).saturating_add(1),
    ));
    total_cost.push((Good::Stone, final_rooms));

    pay_cost_bundle_atomic(&mut staged, &total_cost)?;
    *supply = staged;

    Ok(HammerCrusherOutcome {
        rooms_built: rooms_to_build,
        final_rooms,
        clay_gained: 2,
        reed_gained: 1,
        house: RenovationHouseMaterial::Stone,
    })
}

/// Applies C143 Stone Buyer (石買い付け人) once-per-round purchase from the
/// round after play: pay 2 food to gain 1 stone.
pub fn apply_stone_buyer_round_purchase(supply: &mut Supply) -> Result<(), String> {
    supply.pay(Good::Food, 2)?;
    supply.set(Good::Stone, supply.get(Good::Stone).saturating_add(1));
    Ok(())
}

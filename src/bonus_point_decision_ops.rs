//! #345: Shared decision foundation for the remaining 4 bonus-point cards
//! (`C098` Dice Carver, `C099` Garden Designer, `D099` Pottery Maker,
//! `A100` Patron).
//!
//! All four rule interpretations were finalized in Issue #345 (zero pending
//! human decisions):
//! - `C098`: Optional exact payment of 1 Wood + 1 Food -> +1 bonus point during
//!   each harvest field phase (requires harvest pause/resume window).
//! - `C099`: End-of-game scoring-phase allocation of Food onto empty fields,
//!   scoring 1/2/3 bonus points for placing exactly 1/4/7 Food on a field
//!   (2/3/5/6 score 0).
//! - `D099`: Requires recording the round the card was played (`played_round <= 4`);
//!   after the final harvest, may optionally pay `k` Clay (`0..=family_size`)
//!   for `k` bonus points.
//! - `A100`: In the Return Home phase, if at least 3 workers return from
//!   accumulation spaces, may pay 1 Food for +1 bonus point at most once per round.

use crate::model::{Good, Supply};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;

/// Pause/resume checkpoint during harvest or end-of-game scoring.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BonusDecisionStage {
    HarvestFieldPhase,
    AfterFinalHarvest,
    ReturnHomePhase,
    ScoringPhaseStart,
}

/// Fail-closed errors returned by bonus-point decision helpers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BonusDecisionError {
    InsufficientResource {
        good: &'static str,
        required: u32,
        available: u32,
    },
    TooManyFieldsAllocated {
        allocated: usize,
        empty_fields: usize,
    },
    InvalidC099FoodTier {
        field_index: usize,
        food: u32,
    },
    NotEligibleByPlayRound {
        played_round: Option<u8>,
        max_allowed_round: u8,
    },
    ExceedsFamilyCap {
        requested: u32,
        family_size: u32,
    },
    AlreadyUsedThisRound,
    InsufficientAccumulationWorkers {
        returned: u32,
        required: u32,
    },
    PaymentFailed(String),
}

impl fmt::Display for BonusDecisionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InsufficientResource {
                good,
                required,
                available,
            } => write!(
                f,
                "insufficient {good}: required {required}, available {available}"
            ),
            Self::TooManyFieldsAllocated {
                allocated,
                empty_fields,
            } => write!(
                f,
                "allocated {allocated} fields, but only {empty_fields} empty fields exist"
            ),
            Self::InvalidC099FoodTier { field_index, food } => write!(
                f,
                "invalid C099 food tier {food} on field {field_index} (allowed: 0, 1, 4, 7)"
            ),
            Self::NotEligibleByPlayRound {
                played_round,
                max_allowed_round,
            } => write!(
                f,
                "card played in round {played_round:?}, required <= {max_allowed_round}"
            ),
            Self::ExceedsFamilyCap {
                requested,
                family_size,
            } => write!(
                f,
                "requested {requested} bonus points exceeds family size {family_size}"
            ),
            Self::AlreadyUsedThisRound => write!(f, "once-per-round bonus already used"),
            Self::InsufficientAccumulationWorkers { returned, required } => write!(
                f,
                "returned {returned} workers from accumulation spaces, required >= {required}"
            ),
            Self::PaymentFailed(msg) => write!(f, "payment failed: {msg}"),
        }
    }
}

impl std::error::Error for BonusDecisionError {}

/// Tracks the exact round in which each `(owner_seat, card_id)` was played.
///
/// Needed for cards like `D099` (must be played in round 4 or earlier).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardPlayRoundLedger {
    played_round: BTreeMap<(usize, String), u8>,
}

impl CardPlayRoundLedger {
    pub fn record_play(&mut self, owner_seat: usize, card_id: impl Into<String>, round: u8) {
        self.played_round
            .entry((owner_seat, card_id.into()))
            .or_insert(round);
    }

    pub fn played_round(&self, owner_seat: usize, card_id: &str) -> Option<u8> {
        self.played_round
            .get(&(owner_seat, card_id.to_string()))
            .copied()
    }
}

/// Resolves `C098` (Dice Carver) optional harvest field-phase payment:
/// exact 1 Wood + 1 Food -> +1 bonus point.
///
/// Pre-validates both resources atomically so partial deduction can never occur.
pub fn resolve_c098_field_phase_payment(
    supply: &mut Supply,
    accept: bool,
) -> Result<i32, BonusDecisionError> {
    if !accept {
        return Ok(0);
    }
    let wood = supply.get(Good::Wood);
    if wood < 1 {
        return Err(BonusDecisionError::InsufficientResource {
            good: "Wood",
            required: 1,
            available: wood,
        });
    }
    let food = supply.get(Good::Food);
    if food < 1 {
        return Err(BonusDecisionError::InsufficientResource {
            good: "Food",
            required: 1,
            available: food,
        });
    }
    supply
        .pay(Good::Wood, 1)
        .map_err(BonusDecisionError::PaymentFailed)?;
    supply
        .pay(Good::Food, 1)
        .map_err(BonusDecisionError::PaymentFailed)?;
    Ok(1)
}

/// Bonus points granted by `C099` (Garden Designer) for placing `food` on a
/// single empty field: 1 -> 1 pt, 4 -> 2 pts, 7 -> 3 pts, all other values -> 0.
pub fn c099_points_for_field_food(food: u32) -> i32 {
    match food {
        1 => 1,
        4 => 2,
        7 => 3,
        _ => 0,
    }
}

/// Validates and scores a player's `C099` (Garden Designer) food allocation
/// across empty fields at scoring start.
pub fn validate_c099_allocation(
    empty_field_count: usize,
    available_food: u32,
    per_field_food: &[u32],
) -> Result<i32, BonusDecisionError> {
    if per_field_food.len() > empty_field_count {
        return Err(BonusDecisionError::TooManyFieldsAllocated {
            allocated: per_field_food.len(),
            empty_fields: empty_field_count,
        });
    }
    let mut total_food = 0u32;
    let mut total_points = 0i32;
    for (idx, &food) in per_field_food.iter().enumerate() {
        if !matches!(food, 0 | 1 | 4 | 7) {
            return Err(BonusDecisionError::InvalidC099FoodTier {
                field_index: idx,
                food,
            });
        }
        total_food = total_food.saturating_add(food);
        total_points += c099_points_for_field_food(food);
    }
    if total_food > available_food {
        return Err(BonusDecisionError::InsufficientResource {
            good: "Food",
            required: total_food,
            available: available_food,
        });
    }
    Ok(total_points)
}

/// Computes the provably optimal `C099` (Garden Designer) food allocation and
/// maximum bonus points for `empty_field_count` and `available_food`.
///
/// Placing 1 food on each empty field yields 1 pt/food; upgrading any field
/// from 1 -> 4 or 4 -> 7 yields 1 pt per 3 additional food.
pub fn optimal_c099_allocation(empty_field_count: usize, available_food: u32) -> (Vec<u32>, i32) {
    let mut alloc = vec![0u32; empty_field_count];
    let mut rem = available_food;
    let mut points = 0i32;

    for slot in &mut alloc {
        if rem >= 1 {
            *slot = 1;
            rem -= 1;
            points += 1;
        } else {
            break;
        }
    }

    for slot in &mut alloc {
        if *slot == 1 && rem >= 3 {
            *slot = 4;
            rem -= 3;
            points += 1;
        }
    }

    for slot in &mut alloc {
        if *slot == 4 && rem >= 3 {
            *slot = 7;
            rem -= 3;
            points += 1;
        }
    }

    (alloc, points)
}

/// Resolves `D099` (Pottery Maker) post-final-harvest optional payment:
/// if played in round <= 4, may pay `requested_points` Clay (`0..=family_size`)
/// for `requested_points` bonus points.
pub fn resolve_d099_post_final_harvest(
    played_round: Option<u8>,
    family_size: u32,
    requested_points: u32,
    supply: &mut Supply,
) -> Result<i32, BonusDecisionError> {
    if requested_points == 0 {
        return Ok(0);
    }
    let Some(round) = played_round else {
        return Err(BonusDecisionError::NotEligibleByPlayRound {
            played_round: None,
            max_allowed_round: 4,
        });
    };
    if round > 4 {
        return Err(BonusDecisionError::NotEligibleByPlayRound {
            played_round: Some(round),
            max_allowed_round: 4,
        });
    }
    if requested_points > family_size {
        return Err(BonusDecisionError::ExceedsFamilyCap {
            requested: requested_points,
            family_size,
        });
    }
    let clay = supply.get(Good::Clay);
    if clay < requested_points {
        return Err(BonusDecisionError::InsufficientResource {
            good: "Clay",
            required: requested_points,
            available: clay,
        });
    }
    supply
        .pay(Good::Clay, requested_points)
        .map_err(BonusDecisionError::PaymentFailed)?;
    Ok(requested_points as i32)
}

/// Resolves `A100` (Patron) Return Home phase optional payment:
/// if `workers_returned_from_accumulation >= 3`, may pay 1 Food for +1 bonus
/// point at most once per round.
pub fn resolve_a100_return_home_payment(
    workers_returned_from_accumulation: u32,
    already_used_this_round: bool,
    accept: bool,
    supply: &mut Supply,
) -> Result<i32, BonusDecisionError> {
    if !accept {
        return Ok(0);
    }
    if already_used_this_round {
        return Err(BonusDecisionError::AlreadyUsedThisRound);
    }
    if workers_returned_from_accumulation < 3 {
        return Err(BonusDecisionError::InsufficientAccumulationWorkers {
            returned: workers_returned_from_accumulation,
            required: 3,
        });
    }
    let food = supply.get(Good::Food);
    if food < 1 {
        return Err(BonusDecisionError::InsufficientResource {
            good: "Food",
            required: 1,
            available: food,
        });
    }
    supply
        .pay(Good::Food, 1)
        .map_err(BonusDecisionError::PaymentFailed)?;
    Ok(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c098_pays_atomically_and_allows_decline() {
        let mut s = Supply::default();
        s.set(Good::Wood, 1);
        // Missing food -> fails without consuming wood
        let err = resolve_c098_field_phase_payment(&mut s, true).unwrap_err();
        assert_eq!(
            err,
            BonusDecisionError::InsufficientResource {
                good: "Food",
                required: 1,
                available: 0
            }
        );
        assert_eq!(s.get(Good::Wood), 1);

        s.set(Good::Food, 1);
        assert_eq!(resolve_c098_field_phase_payment(&mut s, false).unwrap(), 0);
        assert_eq!(s.get(Good::Wood), 1);
        assert_eq!(s.get(Good::Food), 1);

        assert_eq!(resolve_c098_field_phase_payment(&mut s, true).unwrap(), 1);
        assert_eq!(s.get(Good::Wood), 0);
        assert_eq!(s.get(Good::Food), 0);
    }

    #[test]
    fn c099_validates_tiers_and_computes_optimal_allocation() {
        assert_eq!(c099_points_for_field_food(1), 1);
        assert_eq!(c099_points_for_field_food(2), 0);
        assert_eq!(c099_points_for_field_food(4), 2);
        assert_eq!(c099_points_for_field_food(7), 3);

        // 2 empty fields, 8 food -> [4, 4] or [7, 1] both yield 4 pts
        let (alloc, pts) = optimal_c099_allocation(2, 8);
        assert_eq!(pts, 4);
        assert_eq!(validate_c099_allocation(2, 8, &alloc).unwrap(), 4);

        let bad_tier = validate_c099_allocation(2, 10, &[3, 1]).unwrap_err();
        assert_eq!(
            bad_tier,
            BonusDecisionError::InvalidC099FoodTier {
                field_index: 0,
                food: 3
            }
        );
    }

    #[test]
    fn d099_enforces_play_round_and_family_cap() {
        let mut ledger = CardPlayRoundLedger::default();
        ledger.record_play(0, "D099", 4);
        ledger.record_play(1, "D099", 5);

        let mut s0 = Supply::default();
        s0.set(Good::Clay, 4);
        let pts = resolve_d099_post_final_harvest(ledger.played_round(0, "D099"), 3, 3, &mut s0)
            .expect("eligible in round 4");
        assert_eq!(pts, 3);
        assert_eq!(s0.get(Good::Clay), 1);

        let mut s1 = Supply::default();
        s1.set(Good::Clay, 4);
        let err = resolve_d099_post_final_harvest(ledger.played_round(1, "D099"), 3, 1, &mut s1)
            .unwrap_err();
        assert_eq!(
            err,
            BonusDecisionError::NotEligibleByPlayRound {
                played_round: Some(5),
                max_allowed_round: 4
            }
        );
    }

    #[test]
    fn a100_enforces_three_accumulation_workers_and_once_per_round() {
        let mut s = Supply::default();
        s.set(Good::Food, 2);

        let too_few = resolve_a100_return_home_payment(2, false, true, &mut s).unwrap_err();
        assert_eq!(
            too_few,
            BonusDecisionError::InsufficientAccumulationWorkers {
                returned: 2,
                required: 3
            }
        );

        assert_eq!(
            resolve_a100_return_home_payment(3, false, true, &mut s).unwrap(),
            1
        );
        assert_eq!(s.get(Good::Food), 1);

        let twice = resolve_a100_return_home_payment(4, true, true, &mut s).unwrap_err();
        assert_eq!(twice, BonusDecisionError::AlreadyUsedThisRound);
    }
}

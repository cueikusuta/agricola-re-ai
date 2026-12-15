//! Special housing, family growth, and newborn feeding exception rules (`t_b3b7273d`).
//!
//! Implements the remaining three cards from the housing/family/feeding exception
//! batch:
//! - **D085 (Reader / 読書家)**: live-state extra residence slot at 6 occupations
//!   (non-draft) or 7 occupations (draft variant).
//! - **E030 (Child's Toy / 子供のおもちゃ)**: <= 2 adults prerequisite (excluding
//!   newborns), 1 Wood or 1 Clay cost, 2 printed VP, and newborns require 2 Food
//!   each during harvest feeding.
//! - **E092 (Field Doctor / 村医者)**: once per game, with a 2-room house
//!   surrounded by 4 fields, allows Family Growth without a free room.

use serde::{Deserialize, Serialize};

/// Occupation threshold for D085 (Reader / 読書家) in non-draft games.
pub const D085_OCCUPATION_THRESHOLD_STANDARD: u32 = 6;
/// Occupation threshold for D085 (Reader / 読書家) in draft games (including BGA Keep 7/10).
pub const D085_OCCUPATION_THRESHOLD_DRAFT: u32 = 7;

/// Returns the number of extra residence slots granted by D085 (Reader / 読書家).
///
/// Counts all played occupations (including D085 itself): grants 1 slot once the
/// owner reaches 6 occupations in standard (non-draft) games or 7 occupations in
/// draft games; otherwise 0.
pub fn d085_reader_residence_slots(played_occupations: u32, draft_variant: bool) -> u32 {
    let threshold = if draft_variant {
        D085_OCCUPATION_THRESHOLD_DRAFT
    } else {
        D085_OCCUPATION_THRESHOLD_STANDARD
    };
    u32::from(played_occupations >= threshold)
}

/// Printed victory points for E030 (Child's Toy / 子供のおもちゃ).
pub const E030_PRINTED_POINTS: i32 = 2;
/// Maximum number of adults allowed when playing E030 (newborns do not count).
pub const E030_MAX_ADULTS_PREREQ: u32 = 2;
/// Food required per newborn during harvest feeding while E030 is active.
pub const E030_FOOD_PER_NEWBORN: u32 = 2;

/// Resource choice for paying E030's 1 Wood or 1 Clay cost.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum E030PaymentChoice {
    Wood,
    Clay,
}

/// Validates E030 (Child's Toy / 子供のおもちゃ) playability and returns the
/// updated `(wood, clay)` after paying 1 Wood or 1 Clay.
///
/// Newborns do not count toward the `<= 2 adults` prerequisite.
pub fn can_play_e030_childs_toy(
    adults: u32,
    wood: u32,
    clay: u32,
    payment: E030PaymentChoice,
) -> Result<(u32, u32), &'static str> {
    if adults > E030_MAX_ADULTS_PREREQ {
        return Err("E030 requires at most 2 adults");
    }
    match payment {
        E030PaymentChoice::Wood => {
            if wood < 1 {
                return Err("E030 requires 1 wood");
            }
            Ok((wood - 1, clay))
        }
        E030PaymentChoice::Clay => {
            if clay < 1 {
                return Err("E030 requires 1 clay");
            }
            Ok((wood, clay - 1))
        }
    }
}

/// Total food required for `newborns` during harvest feeding with E030 active
/// (2 food per newborn instead of 1).
pub fn e030_newborn_food_requirement(newborns: u32) -> u32 {
    newborns.saturating_mul(E030_FOOD_PER_NEWBORN)
}

/// Extra food above the standard 1-food-per-newborn cost caused by E030.
pub fn e030_extra_newborn_food(newborns: u32) -> u32 {
    newborns
}

/// Per-player once-per-game state for E092 (Field Doctor / 村医者).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct E092FieldDoctorState {
    pub used: bool,
}

impl E092FieldDoctorState {
    pub fn new() -> Self {
        Self { used: false }
    }

    /// Attempts to use E092's once-per-game Family Growth without a free room.
    ///
    /// Succeeds only if:
    /// - E092 has not already been used this game,
    /// - the player's house has exactly 2 rooms, and
    /// - the house is surrounded by at least 4 fields.
    pub fn try_use_family_growth_without_room(
        &mut self,
        rooms: u32,
        surrounded_by_4_fields: bool,
    ) -> Result<(), &'static str> {
        if self.used {
            return Err("E092 can only be used once per game");
        }
        if rooms != 2 {
            return Err("E092 requires a 2-room house");
        }
        if !surrounded_by_4_fields {
            return Err("E092 requires the 2-room house to be surrounded by 4 fields");
        }
        self.used = true;
        Ok(())
    }
}

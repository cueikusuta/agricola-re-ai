//! Special housing, family growth, and newborn feeding exception rules (`t_b3b7273d`).
//!
//! Implements the remaining three cards from the housing/family/feeding exception
//! batch:
//! - **D085 (Reader / 読書家)**: live-state extra residence slot at 6 occupations
//!   (non-draft) or 7 occupations (draft variant).
//! - **E030 (Child's Toy / 子供のおもちゃ)**: exactly 2 adults prerequisite
//!   (excluding newborns), 1 Wood or 1 Clay cost, 2 printed VP, and newborns
//!   require 2 Food each during harvest feeding.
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

/// Live-state residence slots granted by D085 (Reader / 読書家) for `player`
/// in a game whose card definitions are `definitions`.
///
/// The slot exists only while D085 itself is in the owner's played area and
/// the owner's played occupations (kind-checked against `definitions`, D085
/// included) reach the threshold from [`d085_reader_residence_slots`] —
/// 6 in a non-draft random-hand game, 7 in a draft-variant game (draft
/// variant includes BGA's simplified Keep 7 out of 10; BGA bug #195340).
/// This is person capacity only: it never adds a physical room tile, so
/// `Player::rooms()` (scoring, renovation cost, room-count conditions) is
/// unaffected. The check is re-read from live state at every capacity
/// query, matching the printed 「並び次第」 (as soon as … are lined up).
pub fn d085_reader_residence_slots_for_player(
    player: &crate::model::Player,
    definitions: &[crate::cards::CardDefinition],
    draft_variant: bool,
) -> u32 {
    if !player.played_cards.iter().any(|id| id == "D085") {
        return 0;
    }
    let played_occupations = crate::card_animal_hold::occupation_count(player, definitions) as u32;
    d085_reader_residence_slots(played_occupations, draft_variant)
}

/// Printed victory points for E030 (Child's Toy / 子供のおもちゃ).
pub const E030_PRINTED_POINTS: i32 = 2;
/// Number of adults the printed 「ちょうど大人2人」 prerequisite requires when
/// playing E030 (newborns do not count; 0, 1 and 3+ adults all fail). The
/// name keeps the `MAX` spelling of the PR #1530 helper batch; the recorded
/// reading is an equality, not an upper bound (spec `family_exactly
/// count:2 adults_only:true`, docs/rule-decisions.md Lane-C Batch C4-3, and
/// the PR #1530 review note flagging the old at-most-2 guard as the
/// deviation).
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
/// The prerequisite is exactly 2 adults (printed 「ちょうど大人2人」);
/// newborns do not count toward it.
pub fn can_play_e030_childs_toy(
    adults: u32,
    wood: u32,
    clay: u32,
    payment: E030PaymentChoice,
) -> Result<(u32, u32), &'static str> {
    if adults != E030_MAX_ADULTS_PREREQ {
        return Err("E030 requires exactly 2 adults");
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

/// Returns whether `adults` — family members excluding newborns — satisfies
/// E030's printed prerequisite 「ちょうど大人2人」: exactly 2 adults.
///
/// No registered `CardRequirement` vocabulary expresses an adults-only exact
/// family count (`docs/rule-decisions.md` 2026-12-14 Lane-C Batch C4-3 keeps
/// this predicate in the spec's `review.unresolved_fields`), so the shared
/// play validator judges it from this helper inside its card-specific E030
/// gate — the same shape the D048 市民のはりぼて gate uses, which keeps
/// actual payment, hints and legal-action generation on one reading.
pub fn e030_adult_prerequisite_met(adults: u32) -> bool {
    adults == E030_MAX_ADULTS_PREREQ
}

/// E030's per-newborn feeding cost in the feeding phase: the printed 1 food
/// becomes 2 (ledger card_text 「…食料1ではなく食料2が必要となる」) while the
/// card is played, and the printed 1 otherwise.
///
/// `discount` is the shared per-person feeding discount (E159 老いた守銭奴,
/// `Player::feeding_discount_per_person`); the printed 「家族1人あたり…1つ減る」
/// reduces the EFFECTIVE requirement, so it applies after the E030 inflation
/// and floors at 0 — E030+E159(discount 1) makes a newborn eat 1 food, not
/// 2, and a discount of 2 floors both adult and newborn requirements at 0.
pub fn e030_newborn_feeding_cost(e030_played: bool, discount: u32) -> u32 {
    let base = if e030_played {
        E030_FOOD_PER_NEWBORN
    } else {
        1
    };
    base.saturating_sub(discount)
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

#[cfg(test)]
mod tests {
    use super::{
        can_play_e030_childs_toy, e030_adult_prerequisite_met, e030_extra_newborn_food,
        e030_newborn_feeding_cost, e030_newborn_food_requirement, E030PaymentChoice,
    };

    #[test]
    fn e030_playability_requires_exactly_two_adults() {
        // Exactly 2 adults play, paying 1 wood or 1 clay.
        assert_eq!(
            can_play_e030_childs_toy(2, 1, 0, E030PaymentChoice::Wood),
            Ok((0, 0))
        );
        assert_eq!(
            can_play_e030_childs_toy(2, 0, 1, E030PaymentChoice::Clay),
            Ok((0, 0))
        );
        assert_eq!(
            can_play_e030_childs_toy(2, 0, 0, E030PaymentChoice::Wood).unwrap_err(),
            "E030 requires 1 wood"
        );
        // 0, 1 and 3+ adults all fail the printed ちょうど大人2人 equality —
        // the PR #1530 review note flagged the old `adults > 2` guard for
        // letting 0/1 adults through.
        for adults in [0u32, 1, 3, 4] {
            assert_eq!(
                can_play_e030_childs_toy(adults, 1, 1, E030PaymentChoice::Wood).unwrap_err(),
                "E030 requires exactly 2 adults"
            );
            assert!(!e030_adult_prerequisite_met(adults));
        }
        assert!(e030_adult_prerequisite_met(2));
    }

    #[test]
    fn e030_feeding_cost_composes_discount_after_inflation() {
        assert_eq!(
            e030_newborn_feeding_cost(false, 0),
            1,
            "the printed newborn cost"
        );
        assert_eq!(
            e030_newborn_feeding_cost(true, 0),
            2,
            "E030 inflates the newborn requirement before any discount"
        );
        assert_eq!(
            e030_newborn_feeding_cost(true, 1),
            1,
            "E159's 「1つ減る」 reads off the effective requirement"
        );
        assert_eq!(e030_newborn_feeding_cost(true, 2), 0, "floors at zero");
        assert_eq!(e030_newborn_feeding_cost(false, 2), 0);
    }

    #[test]
    fn e030_requirement_helpers_stay_consistent() {
        // The PR #1530 total/extra helpers keep agreeing with the
        // per-newborn base: the total is newborns * 2 and the extra is
        // newborns.
        for newborns in 0..5u32 {
            assert_eq!(
                e030_newborn_food_requirement(newborns),
                newborns * e030_newborn_feeding_cost(true, 0)
            );
            assert_eq!(e030_extra_newborn_food(newborns), newborns);
        }
    }
}

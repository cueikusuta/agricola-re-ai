//! Action-space-use additional-action triggers (`t_11deb5dd` / Issue #580).
//!
//! Implements the remaining four cards from the action-space-use trigger batch:
//! - **B087 (Cottager / 日雇い農夫)**: on `DayLaborer`, may additionally build
//!   at most 1 room or renovate (paying normal costs).
//! - **C028 (Teacher's Desk / 教師机)**: after `MajorImprovement` or
//!   `HouseRedevelopment`, may pay 1 Food to play 1 occupation from hand.
//!   `FarmRedevelopment` (農場の再開発) is a different space and never triggers
//!   the card (ledger `card_text`, `data/bga-card-specs/C028.json`).
//! - **C131 (Private Teacher / 個人教師)**: after `GrainSeeds` while any
//!   Lessons space (`Lessons` or `ExtraLessons`) is occupied, may pay 1 Food
//!   to play 1 occupation from hand (triggering on the current space).
//! - **D028 (Writing Desk / 書き机)**: after `Lessons` / `ExtraLessons`, may
//!   pay 2 Food to play 1 additional occupation.

use crate::model::Space;
use serde::{Deserialize, Serialize};

/// C028 教師机 charges this fixed food amount to play one occupation after
/// each use of the printed Major Improvement / House Redevelopment space.
pub const C028_OCCUPATION_FOOD_COST: u32 = 1;

/// D028 書き机 charges this fixed food amount as the occupation cost for one
/// additional occupation after each use of a Lessons space.
pub const D028_OCCUPATION_FOOD_COST: u32 = 2;

/// C131 個人教師 adds this food to the chosen occupation's own printed and
/// special costs after Grain Seeds while any Lessons space is occupied.
pub const C131_OCCUPATION_FOOD_COST: u32 = 1;

/// E131 市場長 adds this food to the chosen occupation's own printed and
/// special costs; it does not replace them (Official Appendix §4).
pub const E131_OCCUPATION_FOOD_COST: u32 = 1;

/// The printed Small Theater is the four-player Traveling Players space.
/// The designer-confirmed three-player erratum substitutes Resource Market;
/// it is a substitution, not an additional trigger in four-player games.
/// Two-player eligibility remains unresolved and fails closed.
pub fn is_e131_trigger_space(space: Space, players: usize) -> bool {
    match players {
        3 => space == Space::ResourceMarket,
        4 => space == Space::TravelingPlayers,
        _ => false,
    }
}

/// Additional action options offered by B087 (Cottager / 日雇い農夫) on `DayLaborer`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum B087CottagerAction {
    BuildSingleRoom,
    Renovate,
}

/// Offer emitted by B087 when the owner uses `Space::DayLaborer`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct B087CottagerOffer {
    pub must_pay_cost: bool,
    pub max_rooms: u32,
    pub options: [B087CottagerAction; 2],
}

/// Returns `Some(B087CottagerOffer)` when `space` is `Space::DayLaborer`.
pub fn evaluate_b087_cottager(space: Space) -> Option<B087CottagerOffer> {
    if space != Space::DayLaborer {
        return None;
    }
    Some(B087CottagerOffer {
        must_pay_cost: true,
        max_rooms: 1,
        options: [
            B087CottagerAction::BuildSingleRoom,
            B087CottagerAction::Renovate,
        ],
    })
}

/// Outcome of an optional pay-food-to-play-an-occupation space trigger
/// (shared by C028, C131, and D028).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtraOccupationResolution {
    pub triggered: bool,
    pub food_spent: u32,
    pub remaining_food: u32,
    pub extra_occupation_granted: bool,
    pub trigger_played_occ_on_current_space: bool,
}

/// Returns true if `space` is the printed 「大きい進歩」 (Major Improvement) or
/// 「家の建て直し」 (House Redevelopment) action space — C028's only trigger.
/// 「農場の再開発」 (`FarmRedevelopment`) is a separate space (renovation plus
/// fences) and is excluded: the ledger `card_text` names only the two spaces
/// above, and `data/bga-card-specs/C028.json` lists `major_improvement` and
/// `renovation` only.
pub fn is_major_or_renovation_space(space: Space) -> bool {
    matches!(space, Space::MajorImprovement | Space::HouseRedevelopment)
}

/// Returns true if `space` is any Lessons action space (`Lessons` or `ExtraLessons`).
pub fn is_lessons_space(space: Space) -> bool {
    matches!(space, Space::Lessons | Space::ExtraLessons)
}

/// Evaluate C028 (Teacher's Desk / 教師机):
/// After using Major Improvement or House Redevelopment, optionally pay 1 Food
/// to play 1 occupation from hand.
pub fn evaluate_c028_teachers_desk(
    space: Space,
    current_food: u32,
    accept: bool,
) -> Result<ExtraOccupationResolution, &'static str> {
    if !is_major_or_renovation_space(space) {
        return Ok(ExtraOccupationResolution {
            triggered: false,
            food_spent: 0,
            remaining_food: current_food,
            extra_occupation_granted: false,
            trigger_played_occ_on_current_space: false,
        });
    }
    if !accept {
        return Ok(ExtraOccupationResolution {
            triggered: true,
            food_spent: 0,
            remaining_food: current_food,
            extra_occupation_granted: false,
            trigger_played_occ_on_current_space: false,
        });
    }
    if current_food < C028_OCCUPATION_FOOD_COST {
        return Err("C028 requires 1 food");
    }
    Ok(ExtraOccupationResolution {
        triggered: true,
        food_spent: C028_OCCUPATION_FOOD_COST,
        remaining_food: current_food - C028_OCCUPATION_FOOD_COST,
        extra_occupation_granted: true,
        trigger_played_occ_on_current_space: false,
    })
}

/// Evaluate C131 (Private Teacher / 個人教師):
/// After using `GrainSeeds` while any Lessons space is occupied (by any player),
/// optionally pay 1 Food to play 1 occupation from hand, triggering it on the
/// current space.
pub fn evaluate_c131_private_teacher(
    space: Space,
    occupied_spaces: &[Space],
    current_food: u32,
    accept: bool,
) -> Result<ExtraOccupationResolution, &'static str> {
    let lessons_occupied = occupied_spaces.iter().copied().any(is_lessons_space);
    if space != Space::GrainSeeds || !lessons_occupied {
        return Ok(ExtraOccupationResolution {
            triggered: false,
            food_spent: 0,
            remaining_food: current_food,
            extra_occupation_granted: false,
            trigger_played_occ_on_current_space: false,
        });
    }
    if !accept {
        return Ok(ExtraOccupationResolution {
            triggered: true,
            food_spent: 0,
            remaining_food: current_food,
            extra_occupation_granted: false,
            trigger_played_occ_on_current_space: false,
        });
    }
    if current_food < 1 {
        return Err("C131 requires 1 food");
    }
    Ok(ExtraOccupationResolution {
        triggered: true,
        food_spent: 1,
        remaining_food: current_food - 1,
        extra_occupation_granted: true,
        trigger_played_occ_on_current_space: true,
    })
}

/// Evaluate D028 (Writing Desk / 書き机):
/// After using a Lessons action space, optionally pay 2 Food to play 1
/// additional occupation.
pub fn evaluate_d028_writing_desk(
    space: Space,
    current_food: u32,
    accept: bool,
) -> Result<ExtraOccupationResolution, &'static str> {
    if !is_lessons_space(space) {
        return Ok(ExtraOccupationResolution {
            triggered: false,
            food_spent: 0,
            remaining_food: current_food,
            extra_occupation_granted: false,
            trigger_played_occ_on_current_space: false,
        });
    }
    if !accept {
        return Ok(ExtraOccupationResolution {
            triggered: true,
            food_spent: 0,
            remaining_food: current_food,
            extra_occupation_granted: false,
            trigger_played_occ_on_current_space: false,
        });
    }
    if current_food < D028_OCCUPATION_FOOD_COST {
        return Err("D028 requires 2 food");
    }
    Ok(ExtraOccupationResolution {
        triggered: true,
        food_spent: D028_OCCUPATION_FOOD_COST,
        remaining_food: current_food - D028_OCCUPATION_FOOD_COST,
        extra_occupation_granted: true,
        trigger_played_occ_on_current_space: false,
    })
}

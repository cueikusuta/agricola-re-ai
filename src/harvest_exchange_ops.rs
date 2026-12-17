//! Renovation bonus, reveal-trigger growth, global play-limit, and post-harvest exchange helpers
//! for `B168`, `C021`, `C032`, and `C034`.
//!
//! Covered cards:
//! - `B168` 牧畜の達人 (Livestock Master): Whenever you renovate, gain 2 food, plus 1 additional
//!   animal of the type housed in each of your pastures that has a stable.
//! - `C021` 石の心臓 (Heart of Stone): Whenever a "Quarry" accumulation space is revealed, if you
//!   have an empty room in your house, you may immediately take a "Family Growth" action without
//!   placing a person.
//! - `C032` 張出便所 (Garderobe): Cannot be played if any player (including you) has 5 or more
//!   cards played in front of them.
//! - `C034` ナピアグラス培養機 (Napier Grass Cultivator): Immediately after a harvest, you may
//!   exchange exactly 1 reed for 1 bonus point.

use crate::model::{Good, Supply};

/// Livestock species housed in a pasture for `B168` 牧畜の達人 (Livestock Master).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PastureAnimal {
    Sheep,
    Boar,
    Cattle,
}

/// Snapshot of a single pasture inspected by `B168` 牧畜の達人 (Livestock Master).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PastureSnapshot {
    pub has_stable: bool,
    pub housed_animal: Option<PastureAnimal>,
}

/// Reward granted when renovating with `B168` 牧畜の達人 (Livestock Master).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LivestockMasterOutcome {
    pub food_gained: u32,
    pub extra_sheep: u32,
    pub extra_boar: u32,
    pub extra_cattle: u32,
}

/// Resolves `B168` 牧畜の達人 (Livestock Master) upon renovation: grants 2 food plus 1 extra animal
/// for each stabled pasture currently housing animals.
pub fn resolve_livestock_master_on_renovation(
    supply: &mut Supply,
    pastures: &[PastureSnapshot],
) -> LivestockMasterOutcome {
    supply.gain(Good::Food, 2);
    let mut outcome = LivestockMasterOutcome {
        food_gained: 2,
        ..LivestockMasterOutcome::default()
    };
    for pasture in pastures {
        if !pasture.has_stable {
            continue;
        }
        match pasture.housed_animal {
            Some(PastureAnimal::Sheep) => outcome.extra_sheep += 1,
            Some(PastureAnimal::Boar) => outcome.extra_boar += 1,
            Some(PastureAnimal::Cattle) => outcome.extra_cattle += 1,
            None => {}
        }
    }
    outcome
}

/// Returns `true` if `C021` 石の心臓 (Heart of Stone) allows immediate personless family growth.
pub fn heart_of_stone_can_grow_family(
    revealed_space_is_quarry: bool,
    rooms: u32,
    family_members: u32,
    max_family: u32,
) -> bool {
    revealed_space_is_quarry && rooms > family_members && family_members < max_family
}

/// Applies optional personless family growth via `C021` 石の心臓 (Heart of Stone).
/// Returns `true` if `family_members` was incremented.
pub fn apply_heart_of_stone_growth(
    revealed_space_is_quarry: bool,
    rooms: u32,
    family_members: &mut u32,
    max_family: u32,
    choose_grow: bool,
) -> bool {
    if !choose_grow
        || !heart_of_stone_can_grow_family(
            revealed_space_is_quarry,
            rooms,
            *family_members,
            max_family,
        )
    {
        return false;
    }
    *family_members += 1;
    true
}

/// Returns `true` if `C032` 張出便所 (Garderobe) may be played (no player has 5+ played cards).
pub fn can_play_garderobe(played_card_counts_all_players: &[u32]) -> bool {
    played_card_counts_all_players
        .iter()
        .all(|&count| count < 5)
}

/// Applies `C034` ナピアグラス培養機 (Napier Grass Cultivator) immediately after harvest:
/// optionally exchanges exactly 1 reed for 1 bonus point. Returns bonus points gained (`0` or `1`).
pub fn apply_napier_grass_post_harvest(
    supply: &mut Supply,
    choose_exchange: bool,
) -> Result<u32, String> {
    if !choose_exchange {
        return Ok(0);
    }
    supply.pay(Good::Reed, 1)?;
    Ok(1)
}

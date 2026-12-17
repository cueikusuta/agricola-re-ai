//! Foundation primitives for species-specific round-end extra breeding (A165 Pig Breeder pattern).
//!
//! All state lives in [`CardSpecialOpsState`] on [`crate::model::Player`] with
//! `#[serde(default, skip_serializing_if = "CardSpecialOpsState::is_empty")]`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::breeding::BirthDestination;
use crate::model::{Animal, Player, Tile};

/// Per-player state holding active special-mechanism rules.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardSpecialOpsState {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub round_end_extra_breeds: Vec<RoundEndExtraBreedRule>,
}

impl CardSpecialOpsState {
    /// Returns `true` when no special-mechanism rules are registered.
    pub fn is_empty(&self) -> bool {
        self.round_end_extra_breeds.is_empty()
    }
}

// ============================================================================
// 1. Species-Specific Round-End Extra Breeding (A165 pattern)
// ============================================================================

/// Rule granting an extra species-specific breed at the end of a specific round
/// if the owner has at least `min_animals` of that species and legal housing
/// capacity for 1 newborn (e.g. A165 Pig Breeder: round 12, boar-only, >= 2).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoundEndExtraBreedRule {
    pub card_id: String,
    pub trigger_round: u8,
    pub species: Animal,
    #[serde(default = "default_breed_min_animals")]
    pub min_animals: u32,
    /// When `true`, the extra breed still resolves even if `trigger_round` is
    /// a harvest round.
    #[serde(default = "default_true")]
    pub allow_on_harvest_round: bool,
    #[serde(default = "default_true")]
    pub once_per_game: bool,
    #[serde(default)]
    pub triggered: bool,
}

fn default_breed_min_animals() -> u32 {
    2
}

fn default_true() -> bool {
    true
}

impl RoundEndExtraBreedRule {
    /// Canonical A165 (Pig Breeder / 猪飼い) rule: at the end of round 12,
    /// breed 1 boar if the owner has >= 2 boars and housing room.
    pub fn pig_breeder_a165() -> Self {
        Self {
            card_id: "A165".to_string(),
            trigger_round: 12,
            species: Animal::Boar,
            min_animals: 2,
            allow_on_harvest_round: true,
            once_per_game: true,
            triggered: false,
        }
    }
}

/// Outcome of evaluating a single [`RoundEndExtraBreedRule`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtraBreedOutcome {
    pub card_id: String,
    pub species: Animal,
    /// `Some(dest)` when a newborn was placed, `None` when skipped (insufficient
    /// animals or no legal housing capacity).
    pub destination: Option<BirthDestination>,
}

/// Find the first legal non-discard housing destination for one animal of `species`.
pub fn find_housing_destination(player: &Player, species: Animal) -> Option<BirthDestination> {
    if let Some(pasture) = player
        .pastures
        .iter()
        .find(|p| p.animal == Some(species) && p.quantity < player.pasture_capacity(p))
    {
        return Some(BirthDestination::Pasture(pasture.id));
    }
    if let Some(pasture) = player
        .pastures
        .iter()
        .find(|p| p.animal.is_none() && p.quantity < player.pasture_capacity(p))
    {
        return Some(BirthDestination::Pasture(pasture.id));
    }
    if let Some(index) = player.farm.iter().position(|cell| {
        cell.stable && matches!(cell.tile, Tile::Empty) && cell.stable_animal.is_none()
    }) {
        return Some(BirthDestination::Stable(index));
    }
    if player.pet.is_none() {
        return Some(BirthDestination::Pet);
    }
    None
}

fn place_newborn_in_destination(
    player: &mut Player,
    species: Animal,
    dest: &BirthDestination,
) -> Result<(), String> {
    match dest {
        BirthDestination::Pasture(id) => {
            let index = player
                .pastures
                .iter()
                .position(|p| p.id == *id)
                .ok_or_else(|| format!("extra breed pasture {id} not found"))?;
            let pasture = &player.pastures[index];
            if pasture.animal.is_some() && pasture.animal != Some(species) {
                return Err("different species cannot share a pasture".into());
            }
            if pasture.quantity >= player.pasture_capacity(pasture) {
                return Err("extra breed exceeds pasture capacity".into());
            }
            let target = &mut player.pastures[index];
            target.quantity += 1;
            target.animal = Some(species);
            Ok(())
        }
        BirthDestination::Stable(index) => {
            let cell = player
                .farm
                .get_mut(*index)
                .ok_or_else(|| "invalid stable index for extra breed".to_string())?;
            if !cell.stable || !matches!(cell.tile, Tile::Empty) || cell.stable_animal.is_some() {
                return Err("unfenced stable is not empty".into());
            }
            cell.stable_animal = Some(species);
            Ok(())
        }
        BirthDestination::Pet => {
            if player.pet.is_some() {
                return Err("house already contains a pet".into());
            }
            player.pet = Some(species);
            Ok(())
        }
        BirthDestination::Discard => {
            Err("extra breed requires housing capacity; discard is not allowed".into())
        }
    }
}

/// Evaluate and apply all matching [`RoundEndExtraBreedRule`]s on `player` for `round`.
///
/// `preferred_destinations` optionally maps `card_id -> BirthDestination` when a
/// caller wants to choose a specific housing slot; omitted entries use the default
/// deterministic housing order (same-species pasture -> empty pasture -> stable -> pet).
pub fn resolve_round_end_extra_breeds(
    player: &mut Player,
    round: u8,
    is_harvest_round: bool,
    preferred_destinations: &BTreeMap<String, BirthDestination>,
) -> Result<Vec<ExtraBreedOutcome>, String> {
    let mut snapshot = player.clone();
    let rule_count = snapshot.special_ops.round_end_extra_breeds.len();
    let mut outcomes = Vec::new();

    for idx in 0..rule_count {
        let rule = snapshot.special_ops.round_end_extra_breeds[idx].clone();
        if rule.trigger_round != round {
            continue;
        }
        if rule.once_per_game && rule.triggered {
            continue;
        }
        if is_harvest_round && !rule.allow_on_harvest_round {
            continue;
        }

        let eligible = snapshot.animal_count(rule.species) >= rule.min_animals;
        if !eligible {
            outcomes.push(ExtraBreedOutcome {
                card_id: rule.card_id,
                species: rule.species,
                destination: None,
            });
            continue;
        }

        let chosen = if let Some(dest) = preferred_destinations.get(&rule.card_id) {
            place_newborn_in_destination(&mut snapshot, rule.species, dest)?;
            Some(dest.clone())
        } else if let Some(dest) = find_housing_destination(&snapshot, rule.species) {
            place_newborn_in_destination(&mut snapshot, rule.species, &dest)?;
            Some(dest)
        } else {
            None
        };

        if chosen.is_some() && rule.once_per_game {
            snapshot.special_ops.round_end_extra_breeds[idx].triggered = true;
        }
        outcomes.push(ExtraBreedOutcome {
            card_id: rule.card_id,
            species: rule.species,
            destination: chosen,
        });
    }

    *player = snapshot;
    Ok(outcomes)
}

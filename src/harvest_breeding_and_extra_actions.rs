//! Shared foundation for harvest breeding-phase tallies and pre/post-harvest extra actions (#590).
//!
//! Covers:
//! - Breeding phase newborn species-count & total-headcount tally (C071/D115/E090/E133)
//! - C024 one-shot "next harvest" trigger window
//! - C092 pre-harvest family growth with immediate newborn food obligation (+1 Food)
//! - D129 discard-excess-wood-first cost payment check
//! - A165 Round-12-end special boar breeding check
//! - E091 harvest Joinery-use plow trigger

use crate::model::{Animal, Good, Supply};
use serde::{Deserialize, Serialize};

/// Harvest rounds in Agricola Revised Edition (14-round game).
pub const HARVEST_ROUNDS: [u8; 6] = [4, 7, 9, 11, 13, 14];

/// Returns the next harvest round on or after `played_round` (used by C024).
pub fn next_harvest_round_from(played_round: u8) -> Option<u8> {
    HARVEST_ROUNDS.into_iter().find(|&r| r >= played_round)
}

/// Summary of animals actually born during a harvest's breeding phase (C071/D115/E090/E133).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BreedingPhaseTally {
    pub sheep_born: u32,
    pub boar_born: u32,
    pub cattle_born: u32,
}

impl BreedingPhaseTally {
    pub fn record_birth(&mut self, animal: Animal, count: u32) {
        match animal {
            Animal::Sheep => self.sheep_born = self.sheep_born.saturating_add(count),
            Animal::Boar => self.boar_born = self.boar_born.saturating_add(count),
            Animal::Cattle => self.cattle_born = self.cattle_born.saturating_add(count),
        }
    }

    /// Number of distinct animal species that produced at least 1 offspring (0..=3).
    pub const fn distinct_species_born(self) -> u8 {
        (self.sheep_born > 0) as u8 + (self.boar_born > 0) as u8 + (self.cattle_born > 0) as u8
    }

    /// Total number of newborn animals across all species.
    pub const fn total_animals_born(self) -> u32 {
        self.sheep_born + self.boar_born + self.cattle_born
    }
}

/// One-shot trigger scheduled for the single next harvest after `played_round` (C024).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NextHarvestOneShot {
    pub target_harvest_round: Option<u8>,
    pub consumed: bool,
}

impl NextHarvestOneShot {
    pub fn new(played_round: u8) -> Self {
        Self {
            target_harvest_round: next_harvest_round_from(played_round),
            consumed: false,
        }
    }

    /// Attempts to fire the one-shot trigger at the start of `current_round`'s harvest.
    /// Returns `true` strictly once on `target_harvest_round`.
    pub fn try_trigger(&mut self, current_round: u8) -> bool {
        if self.consumed {
            return false;
        }
        if self.target_harvest_round == Some(current_round) {
            self.consumed = true;
            true
        } else {
            false
        }
    }
}

/// C092: computes feeding-phase food required after a pre-harvest family growth adds 1 newborn.
/// Standard rule: 2 food per existing adult + 1 food per newborn (including the pre-harvest newborn).
pub const fn feeding_food_after_pre_harvest_growth(
    adults: u32,
    existing_newborns: u32,
    grew_family_before_harvest: bool,
) -> u32 {
    let added = if grew_family_before_harvest { 1 } else { 0 };
    adults * 2 + (existing_newborns + added)
}

/// Error returned when D129's post-discard payment cannot be met.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExcessWoodPaymentError {
    InsufficientWoodAfterDiscard { required: u32, remaining: u32 },
}

/// D129: first discards excess Wood above `max_wood_kept`, then pays `normal_wood_cost`.
/// Returns `(discarded_wood, remaining_wood_after_payment)`.
pub fn discard_excess_wood_then_pay(
    supply: &mut Supply,
    max_wood_kept: u32,
    normal_wood_cost: u32,
) -> Result<(u32, u32), ExcessWoodPaymentError> {
    let initial = supply.get(Good::Wood);
    let kept = initial.min(max_wood_kept);
    let discarded = initial - kept;
    if kept < normal_wood_cost {
        return Err(ExcessWoodPaymentError::InsufficientWoodAfterDiscard {
            required: normal_wood_cost,
            remaining: kept,
        });
    }
    let after_payment = kept - normal_wood_cost;
    supply.set(Good::Wood, after_payment);
    Ok((discarded, after_payment))
}

/// A165 (Pig Breeder): at the end of Round 12, boar breeds if the player has >= 2 boar
/// and at least 1 free housing slot for boar.
pub const fn can_a165_breed_boar_at_round_end(
    round: u8,
    current_boar: u32,
    free_boar_capacity: u32,
) -> bool {
    round == 12 && current_boar >= 2 && free_boar_capacity >= 1
}

/// E091: tracks whether Joinery was used during the current harvest to unlock a bonus Plow.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct JoineryHarvestPlowTracker {
    joinery_used_this_harvest: bool,
    plow_claimed: bool,
}

impl JoineryHarvestPlowTracker {
    pub const fn new() -> Self {
        Self {
            joinery_used_this_harvest: false,
            plow_claimed: false,
        }
    }

    pub fn record_joinery_used(&mut self) {
        self.joinery_used_this_harvest = true;
    }

    pub fn claim_bonus_plow(&mut self) -> bool {
        if self.joinery_used_this_harvest && !self.plow_claimed {
            self.plow_claimed = true;
            true
        } else {
            false
        }
    }

    pub fn reset_for_next_harvest(&mut self) {
        self.joinery_used_this_harvest = false;
        self.plow_claimed = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn breeding_tally_counts_distinct_species_and_total_headcount() {
        let mut tally = BreedingPhaseTally::default();
        assert_eq!(tally.distinct_species_born(), 0);
        assert_eq!(tally.total_animals_born(), 0);

        tally.record_birth(Animal::Sheep, 2);
        tally.record_birth(Animal::Cattle, 1);
        assert_eq!(tally.distinct_species_born(), 2);
        assert_eq!(tally.total_animals_born(), 3);
    }

    #[test]
    fn c024_one_shot_next_harvest_and_c092_newborn_feeding() {
        let mut c024 = NextHarvestOneShot::new(5);
        assert_eq!(c024.target_harvest_round, Some(7));
        assert!(!c024.try_trigger(4));
        assert!(c024.try_trigger(7));
        // Strictly once per game.
        assert!(!c024.try_trigger(7));
        assert!(!c024.try_trigger(9));

        // C092: 2 adults + 0 prior newborns + 1 pre-harvest newborn = 5 food required.
        assert_eq!(feeding_food_after_pre_harvest_growth(2, 0, false), 4);
        assert_eq!(feeding_food_after_pre_harvest_growth(2, 0, true), 5);
    }

    #[test]
    fn d129_excess_wood_discard_a165_boar_and_e091_joinery_plow() {
        let mut supply = Supply::default();
        supply.gain(Good::Wood, 6);
        assert_eq!(
            discard_excess_wood_then_pay(&mut supply, 2, 3),
            Err(ExcessWoodPaymentError::InsufficientWoodAfterDiscard {
                required: 3,
                remaining: 2
            })
        );
        // Supply untouched on error.
        assert_eq!(supply.get(Good::Wood), 6);

        assert_eq!(discard_excess_wood_then_pay(&mut supply, 3, 2), Ok((3, 1)));
        assert_eq!(supply.get(Good::Wood), 1);

        // A165: Round 12 only, >=2 boar and >=1 free slot.
        assert!(!can_a165_breed_boar_at_round_end(11, 2, 1));
        assert!(!can_a165_breed_boar_at_round_end(12, 1, 1));
        assert!(!can_a165_breed_boar_at_round_end(12, 2, 0));
        assert!(can_a165_breed_boar_at_round_end(12, 2, 1));

        // E091: Joinery used during harvest unlocks 1 bonus plow.
        let mut e091 = JoineryHarvestPlowTracker::new();
        assert!(!e091.claim_bonus_plow());
        e091.record_joinery_used();
        assert!(e091.claim_bonus_plow());
        assert!(!e091.claim_bonus_plow());
        e091.reset_for_next_harvest();
        assert!(!e091.claim_bonus_plow());
    }
}

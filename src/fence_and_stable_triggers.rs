//! Shared foundation for fence-enclosure and stable-construction triggers (#583).
//!
//! Covers:
//! - Newly enclosed pasture size & split-exclusion checks (A083 >=4-space pasture, B124 non-split once/work-phase)
//! - Strictly non-retroactive cumulative stable ordinal triggers (C056 4th, D168 2nd/3rd/4th, E114 1-2 Grain / 3-4 Veg)
//! - Same-turn multi-stable threshold check (D166 >=2 stables built in one turn)

use crate::model::{Animal, Good};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Whether a current pasture is genuinely new relative to the pre-action
/// pasture-cell snapshot and meets its minimum size. Splitting or extending an
/// existing pasture is not creation of a new pasture: every current cell must
/// be absent from the snapshot.
pub fn is_newly_created_pasture(
    cells: &[usize],
    previous_pasture_cells: &BTreeSet<usize>,
    min_spaces: usize,
) -> bool {
    !cells.is_empty()
        && cells.len() >= min_spaces
        && cells
            .iter()
            .all(|cell| !previous_pasture_cells.contains(cell))
}

/// Maximum stables a player can build in Agricola Revised Edition.
pub const MAX_PLAYER_STABLES: u8 = 4;

/// Summary of a single pasture enclosure created during a fence-building action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PastureEnclosureEvent {
    /// Number of farmyard spaces inside the newly formed pasture.
    pub pasture_spaces: u8,
    /// True if this pasture was formed solely by subdividing an already-fenced pasture.
    pub is_split_of_existing_pasture: bool,
}

/// A083 (Shepherd's Crook): returns the number of sheep (2) placed into a newly created pasture
/// of 4 or more spaces, or 0 otherwise.
pub const fn a083_shepherds_crook_sheep(event: PastureEnclosureEvent) -> u32 {
    if event.pasture_spaces >= 4 {
        2
    } else {
        0
    }
}

/// B124 (Trimmer): tracks once-per-work-phase trigger for newly enclosing a farmyard space
/// (strictly excluding subdivisions of existing pastures).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct B124WorkPhaseTracker {
    triggered_this_work_phase: bool,
}

impl B124WorkPhaseTracker {
    pub const fn new() -> Self {
        Self {
            triggered_this_work_phase: false,
        }
    }

    /// Evaluates whether B124 triggers for `event`, marking the current work phase used if so.
    pub fn try_trigger(&mut self, event: PastureEnclosureEvent) -> bool {
        if self.triggered_this_work_phase || event.is_split_of_existing_pasture {
            return false;
        }
        if event.pasture_spaces >= 1 {
            self.triggered_this_work_phase = true;
            true
        } else {
            false
        }
    }

    pub fn reset_for_next_work_phase(&mut self) {
        self.triggered_this_work_phase = false;
    }
}

/// Summary of stables built during a single turn, capturing both prior board count and new builds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct StableBuildTurnEvent {
    /// Number of stables the player already had on their board *before* this build (never triggers retroactively).
    pub previous_stables_on_board: u8,
    /// Number of new stables built in this single turn/action.
    pub newly_built_stables: u8,
}

impl StableBuildTurnEvent {
    /// Returns the 1-based ordinals (capped at `MAX_PLAYER_STABLES = 4`) of the stables newly built this turn.
    pub fn newly_built_ordinals(self) -> Vec<u8> {
        let start = self.previous_stables_on_board.saturating_add(1);
        let end = self
            .previous_stables_on_board
            .saturating_add(self.newly_built_stables)
            .min(MAX_PLAYER_STABLES);
        if start > end {
            Vec::new()
        } else {
            (start..=end).collect()
        }
    }
}

/// C056: returns true iff this build includes the player's 4th (final) stable (non-retroactive).
pub fn c056_triggers_on_fourth_stable(event: StableBuildTurnEvent) -> bool {
    event.newly_built_ordinals().contains(&4)
}

/// D166: returns true iff at least 2 stables were built in the same turn.
pub const fn d166_triggers_on_two_stables_same_turn(event: StableBuildTurnEvent) -> bool {
    event.newly_built_stables >= 2
}

/// D168: returns immediate animals granted for newly built 2nd/3rd/4th stables (non-retroactive).
/// Mapping: 2nd -> Cattle, 3rd -> Boar, 4th -> Sheep.
pub fn d168_animals_for_newly_built_stables(event: StableBuildTurnEvent) -> Vec<Animal> {
    event
        .newly_built_ordinals()
        .into_iter()
        .filter_map(|ord| match ord {
            2 => Some(Animal::Cattle),
            3 => Some(Animal::Boar),
            4 => Some(Animal::Sheep),
            _ => None,
        })
        .collect()
}

/// E114: returns immediate crops granted for newly built stables (non-retroactive):
/// 1st & 2nd -> Grain, 3rd & 4th -> Vegetable.
pub fn e114_goods_for_newly_built_stables(event: StableBuildTurnEvent) -> Vec<Good> {
    event
        .newly_built_ordinals()
        .into_iter()
        .filter_map(|ord| match ord {
            1 | 2 => Some(Good::Grain),
            3 | 4 => Some(Good::Vegetable),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a083_new_pasture_size_and_snapshot_boundary() {
        let previous = BTreeSet::from([0, 1, 2, 3]);

        assert!(!is_newly_created_pasture(&[], &previous, 4));
        assert!(!is_newly_created_pasture(&[8, 9, 10], &previous, 4));
        assert!(is_newly_created_pasture(&[8, 9, 10, 11], &previous, 4));
        assert!(!is_newly_created_pasture(&[0, 1, 2, 12], &previous, 4));
        assert!(!is_newly_created_pasture(&[0, 1, 2, 3], &previous, 4));
    }

    #[test]
    fn a083_and_b124_pasture_triggers() {
        let small = PastureEnclosureEvent {
            pasture_spaces: 3,
            is_split_of_existing_pasture: false,
        };
        let large = PastureEnclosureEvent {
            pasture_spaces: 4,
            is_split_of_existing_pasture: false,
        };
        let split = PastureEnclosureEvent {
            pasture_spaces: 4,
            is_split_of_existing_pasture: true,
        };

        assert_eq!(a083_shepherds_crook_sheep(small), 0);
        assert_eq!(a083_shepherds_crook_sheep(large), 2);

        let mut b124 = B124WorkPhaseTracker::new();
        // Existing pasture split must not trigger B124.
        assert!(!b124.try_trigger(split));
        // Genuine new enclosure triggers once in the work phase.
        assert!(b124.try_trigger(small));
        assert!(!b124.try_trigger(large));
        // Resets next work phase.
        b124.reset_for_next_work_phase();
        assert!(b124.try_trigger(large));
    }

    #[test]
    fn non_retroactive_stable_ordinals_c056_d168_e114_d166() {
        // Player already had 2 stables before playing cards, then builds 2 more in one turn (3rd & 4th).
        let event = StableBuildTurnEvent {
            previous_stables_on_board: 2,
            newly_built_stables: 2,
        };
        assert_eq!(event.newly_built_ordinals(), vec![3, 4]);
        assert!(c056_triggers_on_fourth_stable(event));
        assert!(d166_triggers_on_two_stables_same_turn(event));
        // Non-retroactive: 2nd stable does NOT trigger D168; only 3rd (Boar) & 4th (Sheep).
        assert_eq!(
            d168_animals_for_newly_built_stables(event),
            vec![Animal::Boar, Animal::Sheep]
        );
        // Non-retroactive: 1st & 2nd do NOT trigger E114; only 3rd & 4th (Vegetable x2).
        assert_eq!(
            e114_goods_for_newly_built_stables(event),
            vec![Good::Vegetable, Good::Vegetable]
        );

        // Single stable build (1st stable) does not trigger C056, D166, or D168, only E114 Grain.
        let first_only = StableBuildTurnEvent {
            previous_stables_on_board: 0,
            newly_built_stables: 1,
        };
        assert!(!c056_triggers_on_fourth_stable(first_only));
        assert!(!d166_triggers_on_two_stables_same_turn(first_only));
        assert!(d168_animals_for_newly_built_stables(first_only).is_empty());
        assert_eq!(
            e114_goods_for_newly_built_stables(first_only),
            vec![Good::Grain]
        );
    }
}

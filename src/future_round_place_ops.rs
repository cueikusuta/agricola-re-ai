//! Future-round resource placement card helpers for `A074`, `B043`, `B044`, and `B046`.
//!
//! Covered cards:
//! - `A074` 厩の木 (Stable Tree): Whenever you build 1 or more stables on your turn, place 1 wood
//!   on each of the next 3 round spaces; collect each wood at the start of its round.
//! - `B043` 料理店 (Chophouse): Whenever you use the "Grain Seeds" or "Vegetable Seeds" action
//!   space, place 1 food on each of the next 3 or 2 round spaces respectively; collect each food
//!   at the start of its round.
//! - `B044` ひな小屋 (Chick Stable): Add 3 and 4 to the current round and place 2 food on each of
//!   those two round spaces; collect each at the start of its round.
//! - `B046` 会館 (Club House): Place 1 food on each of the next 4 round spaces and 1 stone on
//!   the round space after that (`current_round + 5`); collect each at the start of its round.

use crate::model::{Good, Supply};

/// Maximum valid round number in Agricola Revised Edition.
pub const MAX_ROUND: u8 = 14;

/// A single resource placement scheduled for the start of a future round.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FutureRoundPlacement {
    pub round: u8,
    pub good: Good,
    pub amount: u32,
}

/// Queue of future-round resource placements collected at the start of each round.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FutureRoundSchedule {
    entries: Vec<FutureRoundPlacement>,
}

impl FutureRoundSchedule {
    /// Schedules `amount` of `good` on `round` if `1 <= round <= 14` and `amount > 0`.
    /// Returns `true` if the placement was added.
    pub fn schedule_if_valid(&mut self, round: u8, good: Good, amount: u32) -> bool {
        if round == 0 || round > MAX_ROUND || amount == 0 {
            return false;
        }
        self.entries.push(FutureRoundPlacement {
            round,
            good,
            amount,
        });
        true
    }

    /// Returns all currently pending future-round placements.
    pub fn pending(&self) -> &[FutureRoundPlacement] {
        &self.entries
    }

    /// Collects all placements due on `round`, adds them to `supply`, and returns them.
    pub fn collect_for_round(&mut self, round: u8, supply: &mut Supply) -> Vec<(Good, u32)> {
        let mut collected = Vec::new();
        let mut remaining = Vec::with_capacity(self.entries.len());
        for entry in self.entries.drain(..) {
            if entry.round == round {
                supply.gain(entry.good, entry.amount);
                collected.push((entry.good, entry.amount));
            } else {
                remaining.push(entry);
            }
        }
        self.entries = remaining;
        collected
    }
}

/// Schedules `A074` 厩の木 (Stable Tree): if at least 1 stable was built this turn, places 1 wood
/// on each of the next 3 round spaces (up to round 14). Returns the number of spaces scheduled.
pub fn schedule_stable_tree(
    schedule: &mut FutureRoundSchedule,
    current_round: u8,
    stables_built_this_turn: u32,
) -> usize {
    if stables_built_this_turn == 0 {
        return 0;
    }
    let mut added = 0;
    for offset in 1..=3 {
        let target = current_round.saturating_add(offset);
        if schedule.schedule_if_valid(target, Good::Wood, 1) {
            added += 1;
        }
    }
    added
}

/// Seed action spaces relevant to `B043` 料理店 (Restaurant).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeedActionSpace {
    /// 小麦の種 (Grain Seeds).
    GrainSeeds,
    /// 野菜の種 (Vegetable Seeds).
    VegetableSeeds,
    /// Any other action space.
    Other,
}

/// Schedules `B043` 料理店 (Chophouse): places 1 food on each of the next 3 rounds for Grain
/// Seeds, or next 2 rounds for Vegetable Seeds. Returns the number of spaces scheduled.
pub fn schedule_restaurant(
    schedule: &mut FutureRoundSchedule,
    current_round: u8,
    action: SeedActionSpace,
) -> usize {
    let span = match action {
        SeedActionSpace::GrainSeeds => 3,
        SeedActionSpace::VegetableSeeds => 2,
        SeedActionSpace::Other => return 0,
    };
    let mut added = 0;
    for offset in 1..=span {
        let target = current_round.saturating_add(offset);
        if schedule.schedule_if_valid(target, Good::Food, 1) {
            added += 1;
        }
    }
    added
}

/// Schedules `B044` ひな小屋 (Chick Stable): places 2 food on `current_round + 3` and 2 food on
/// `current_round + 4` (if `<= 14`). Returns the number of spaces scheduled.
pub fn schedule_chick_coop(schedule: &mut FutureRoundSchedule, current_round: u8) -> usize {
    let mut added = 0;
    for offset in [3_u8, 4_u8] {
        let target = current_round.saturating_add(offset);
        if schedule.schedule_if_valid(target, Good::Food, 2) {
            added += 1;
        }
    }
    added
}

/// Schedules `B046` 会館 (Club House): places 1 food on each of the next 4 rounds and 1 stone on
/// `current_round + 5` (each if `<= 14`). Returns the number of spaces scheduled.
pub fn schedule_civic_hall(schedule: &mut FutureRoundSchedule, current_round: u8) -> usize {
    let mut added = 0;
    for offset in 1..=4 {
        let target = current_round.saturating_add(offset);
        if schedule.schedule_if_valid(target, Good::Food, 1) {
            added += 1;
        }
    }
    let stone_round = current_round.saturating_add(5);
    if schedule.schedule_if_valid(stone_round, Good::Stone, 1) {
        added += 1;
    }
    added
}

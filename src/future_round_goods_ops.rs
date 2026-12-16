//! Future round-space scheduled goods placement and collection (`E119`, `E120`, `B119`, `E047`).

use crate::model::{Good, Supply};
use std::collections::BTreeMap;

/// Maximum round index in Agricola Revised Edition (1..=14).
pub const MAX_ROUND: u8 = 14;

fn add_good(supply: &mut Supply, good: Good, amount: u32) {
    let current = supply.get(good);
    supply.set(good, current.saturating_add(amount));
}

/// Per-player schedule of goods placed onto future round spaces to be collected at round start.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FutureRoundGoodsSchedule {
    entries: BTreeMap<u8, Vec<(Good, u32)>>,
}

impl FutureRoundGoodsSchedule {
    pub fn new() -> Self {
        Self::default()
    }

    /// Places `amount` of `good` onto `target_round` if `1 <= target_round <= MAX_ROUND`.
    /// Returns `true` if placed, `false` if `target_round` is out of range or `amount == 0`.
    pub fn place(&mut self, target_round: u8, good: Good, amount: u32) -> bool {
        if target_round == 0 || target_round > MAX_ROUND || amount == 0 {
            return false;
        }
        self.entries
            .entry(target_round)
            .or_default()
            .push((good, amount));
        true
    }

    /// Collects and removes all goods scheduled for `round`, adding them to `supply`.
    pub fn collect_at_round_start(&mut self, round: u8, supply: &mut Supply) -> Vec<(Good, u32)> {
        let Some(grants) = self.entries.remove(&round) else {
            return Vec::new();
        };
        for &(good, amount) in &grants {
            add_good(supply, good, amount);
        }
        grants
    }

    /// Returns scheduled goods for a given `round` without removing them.
    pub fn scheduled_for(&self, round: u8) -> &[(Good, u32)] {
        self.entries.get(&round).map_or(&[], Vec::as_slice)
    }

    /// Applies `E119` Land Heir (土地相続人) on play.
    ///
    /// If played on round 4 or earlier (`current_round <= 4`), places 4 wood and 4 clay onto
    /// round space 9. Returns `true` if the placement occurred.
    pub fn apply_e119_land_heir_on_play(&mut self, current_round: u8) -> bool {
        if current_round == 0 || current_round > 4 {
            return false;
        }
        self.place(9, Good::Wood, 4);
        self.place(9, Good::Clay, 4);
        true
    }

    /// Applies `E120` Scrap Collector (くず回収者) on play.
    ///
    /// Places 1 wood and 1 clay alternately onto the next up to 6 rounds (starting with wood
    /// on `current_round + 1`), capped at round 14. Returns the number of round spaces populated.
    pub fn apply_e120_scrap_collector_on_play(&mut self, current_round: u8) -> usize {
        let mut count = 0;
        for offset in 1..=6u8 {
            let target = current_round.saturating_add(offset);
            if target > MAX_ROUND {
                break;
            }
            let good = if offset % 2 == 1 {
                Good::Wood
            } else {
                Good::Clay
            };
            if self.place(target, good, 1) {
                count += 1;
            }
        }
        count
    }

    /// Applies `B119` Woodcutter / Forester (杣人) on play.
    ///
    /// Immediately grants 1 wood to `supply`, and places 1 wood onto each of the next
    /// `built_fences` future round spaces (capped at round 14). Returns the number of
    /// future round spaces populated.
    pub fn apply_b119_lumberjack_on_play(
        &mut self,
        current_round: u8,
        built_fences: u8,
        supply: &mut Supply,
    ) -> usize {
        add_good(supply, Good::Wood, 1);
        let mut count = 0;
        for offset in 1..=built_fences {
            let target = current_round.saturating_add(offset);
            if target > MAX_ROUND {
                break;
            }
            if self.place(target, Good::Wood, 1) {
                count += 1;
            }
        }
        count
    }

    /// Applies `E047` Sap Collector (樹液採取器) when gaining wood from an action space.
    ///
    /// Places 1 food onto the next round (`current_round + 1`) if `wood_gained > 0` and
    /// `current_round < MAX_ROUND`. Returns `true` if 1 food was placed.
    pub fn apply_e047_sap_collector_on_wood_action(
        &mut self,
        current_round: u8,
        wood_gained: u32,
    ) -> bool {
        if wood_gained == 0 || current_round == 0 || current_round >= MAX_ROUND {
            return false;
        }
        self.place(current_round + 1, Good::Food, 1)
    }
}

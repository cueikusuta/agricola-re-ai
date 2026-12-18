//! Harvest cooking-doubler, fixed-round grain, bundle-purchase, and baking-window helpers for
//! `C062`, `C065`, `C105`, and `C107`.
//!
//! Covered cards:
//! - `C062` 調理場の拡張 (Kitchen Extension): Once per harvest per cooking improvement, cooking
//!   1 animal or 1 vegetable yields double food.
//! - `C065` 穀物倉庫 (Granary): Place 1 grain on each of rounds 8, 10, and 12 that has not yet
//!   started; collect each grain at the start of its round.
//! - `C105` かご運び (Basket Carrier): Once per harvest, pay 2 food to buy 1 wood, 1 reed, and
//!   1 grain.
//! - `C107` パン職人 (Baker): When played and at the start of each harvest's feeding phase, you
//!   may take a "Bake Bread" action.

use crate::model::{Good, Supply};

/// Fixed target rounds for `C065` 穀物倉庫 (Granary).
pub const GRANARY_TARGET_ROUNDS: [u8; 3] = [8, 10, 12];

/// Per-harvest tracker for `C062` 調理場の拡張 (Kitchen Extension).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KitchenExtensionTracker {
    used_improvement_ids: Vec<String>,
}

impl KitchenExtensionTracker {
    /// Clears per-harvest usage flags at the start of a new harvest.
    pub fn reset_for_harvest(&mut self) {
        self.used_improvement_ids.clear();
    }

    /// Returns `true` if `cooking_improvement_id` has not yet used the doubling effect this harvest.
    pub fn can_double(&self, cooking_improvement_id: &str) -> bool {
        !self
            .used_improvement_ids
            .iter()
            .any(|id| id == cooking_improvement_id)
    }

    /// Applies `C062` 調理場の拡張 (Kitchen Extension) when cooking 1 animal or 1 vegetable with
    /// `cooking_improvement_id`, returning `base_food * 2` on the first use per improvement this
    /// harvest and `base_food` thereafter.
    pub fn apply_double_cooking(&mut self, cooking_improvement_id: &str, base_food: u32) -> u32 {
        if base_food == 0 {
            return 0;
        }
        if self.can_double(cooking_improvement_id) {
            self.used_improvement_ids
                .push(cooking_improvement_id.to_string());
            base_food * 2
        } else {
            base_food
        }
    }
}

/// Returns the subset of rounds `[8, 10, 12]` that have not started yet (`> current_round`) for
/// `C065` 穀物倉庫 (Granary).
pub fn granary_unstarted_rounds(current_round: u8) -> Vec<u8> {
    GRANARY_TARGET_ROUNDS
        .into_iter()
        .filter(|&round| round > current_round)
        .collect()
}

/// Applies `C105` かご運び (Basket Carrier) once per harvest: pays 2 food to gain 1 wood, 1 reed,
/// and 1 grain.
pub fn apply_basket_carrier_harvest_purchase(
    supply: &mut Supply,
    already_used_this_harvest: bool,
) -> Result<(), String> {
    if already_used_this_harvest {
        return Err("Basket Carrier can only be used once per harvest".to_string());
    }
    let mut after = supply.clone();
    after.pay(Good::Food, 2)?;
    for good in [Good::Wood, Good::Reed, Good::Grain] {
        let amount = after.get(good).checked_add(1).ok_or("resource overflow")?;
        after.set(good, amount);
    }
    *supply = after;
    Ok(())
}

/// Timing windows checked by `C107` パン職人 (Baker).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BakerTriggerWindow {
    /// Immediately when C107 is played.
    OnPlay,
    /// At the start of a harvest's feeding phase.
    FeedingPhaseStart,
    /// Any other timing window.
    Other,
}

/// Returns `true` if `C107` パン職人 (Baker) permits a "Bake Bread" action in `window`.
pub fn baker_can_bake(window: BakerTriggerWindow, has_baking_improvement: bool) -> bool {
    matches!(
        window,
        BakerTriggerWindow::OnPlay | BakerTriggerWindow::FeedingPhaseStart
    ) && has_baking_improvement
}

#[cfg(test)]
mod basket_carrier_atomic_tests {
    use super::*;

    #[test]
    fn basket_carrier_rejects_overflow_without_paying_or_partially_delivering() {
        for good in [Good::Wood, Good::Reed, Good::Grain] {
            let mut supply = Supply::default();
            supply.set(Good::Food, 2);
            supply.set(good, u32::MAX);
            let before = supply.clone();
            assert!(apply_basket_carrier_harvest_purchase(&mut supply, false).is_err());
            assert_eq!(supply, before);
        }
    }
}

/// Tracks whether this owner has already taken the C105 purchase in the current
/// harvest. The caller supplies the actual harvest round and remains responsible
/// for checking the timing window. Declining doesn't use the purchase.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BasketCarrierHarvestUse {
    used_round: Option<u8>,
}

impl BasketCarrierHarvestUse {
    pub fn can_offer(self, supply: &Supply, round: u8) -> bool {
        let mut probe = supply.clone();
        self.used_round != Some(round)
            && apply_basket_carrier_harvest_purchase(&mut probe, false).is_ok()
    }

    pub fn purchase(&mut self, supply: &mut Supply, round: u8) -> Result<(), String> {
        apply_basket_carrier_harvest_purchase(supply, self.used_round == Some(round))?;
        self.used_round = Some(round);
        Ok(())
    }
}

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

use crate::model::{Good, Improvement, Player, Supply};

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

/// Doubles one harvest feeding conversion of a C062 owner: the first
/// conversion assigned to each cooking improvement owned this harvest
/// yields the base twice, later conversions on that improvement yield
/// the base once. The best rate wins, matching the engine's cooking
/// rates: with a Cooking Hearth every used improvement doubles its own
/// first conversion at the hearth rate; with only a Fireplace its
/// first conversion doubles at the fireplace rate. A second fireplace
/// or hearth still brings its own improvement slot. Without C062 or
/// any cooking improvement, or for zero conversions, nothing changes.
/// Cooking-improvement slots available for C062 doubling, or 0 when
/// the owner has not played C062 or owns no cooking improvement.
pub fn c062_doubling_slots(owner: &Player) -> u32 {
    if !owner.played_cards.iter().any(|id| id == "C062") {
        return 0;
    }
    let mut hearth_slots = 0u32;
    let mut fireplace_slots = 0u32;
    for improvement in &owner.improvements {
        match improvement {
            Improvement::Hearth4 | Improvement::Hearth5 => hearth_slots += 1,
            Improvement::Fireplace2 | Improvement::Fireplace3 => fireplace_slots += 1,
            _ => {}
        }
    }
    if hearth_slots > 0 {
        hearth_slots
    } else {
        fireplace_slots
    }
}

pub fn c062_doubled_food(
    owner: &Player,
    conversions: u32,
    already_doubled: u32,
    base_food: u32,
) -> u32 {
    if conversions == 0 || base_food == 0 || !owner.played_cards.iter().any(|id| id == "C062") {
        return 0;
    }
    let mut hearth_slots = 0u32;
    let mut fireplace_slots = 0u32;
    for improvement in &owner.improvements {
        match improvement {
            Improvement::Hearth4 | Improvement::Hearth5 => hearth_slots += 1,
            Improvement::Fireplace2 | Improvement::Fireplace3 => fireplace_slots += 1,
            _ => {}
        }
    }
    let slots = if hearth_slots > 0 {
        hearth_slots
    } else {
        fireplace_slots
    };
    slots
        .saturating_sub(already_doubled)
        .min(conversions)
        .saturating_mul(base_food)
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
    supply.pay(Good::Food, 2)?;
    supply.gain(Good::Wood, 1);
    supply.gain(Good::Reed, 1);
    supply.gain(Good::Grain, 1);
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

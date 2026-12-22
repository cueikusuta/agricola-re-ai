//! Special action-space, play-condition, and renovation reward helpers for `C113`, `C119`, `D023`, and `D037`.
//!
//! Covered cards:
//! - `C113` 冬場の管理人 (Winter Caretaker): Immediately gain 1 grain when played; at the end of
//!   each harvest, you may pay exactly 2 food to buy 1 vegetable.
//! - `C119` 熟練改築屋 (Skillful Renovator): Immediately gain 1 wood and 1 clay when played; after
//!   each renovation, gain wood equal to the number of family members you placed this round.
//! - `D023` 開拓者の魂 (Pioneering Spirit): Owner-only action space that grants "Renovate" in
//!   rounds 3–5 and a choice of 1 vegetable, 1 boar, or 1 cattle in rounds 6–8.
//! - `D037` 彫像 (Sculpture): May only be played when the number of unplayed rounds exceeds the
//!   number of unused farmyard spaces.

use crate::model::{Good, Supply};

/// Maximum valid round number in Agricola Revised Edition.
pub const MAX_ROUND: u8 = 14;

/// Applies the immediate play reward for `C113` 冬場の管理人 (Winter Caretaker): +1 grain.
pub fn apply_winter_caretaker_on_play(supply: &mut Supply) -> u32 {
    supply.gain(Good::Grain, 1);
    1
}

/// Applies the optional end-of-harvest purchase for `C113` 冬場の管理人 (Winter Caretaker):
/// pay exactly 2 food to gain 1 vegetable. Returns vegetables gained (`0` or `1`).
pub fn apply_winter_caretaker_harvest_end(
    supply: &mut Supply,
    choose_buy: bool,
) -> Result<u32, String> {
    if !choose_buy {
        return Ok(0);
    }
    supply.pay(Good::Food, 2)?;
    supply.gain(Good::Vegetable, 1);
    Ok(1)
}

/// Applies the immediate play reward for `C119` 熟練改築屋 (Skillful Renovator): +1 wood, +1 clay.
pub fn apply_skilled_renovator_on_play(supply: &mut Supply) {
    supply.gain(Good::Wood, 1);
    supply.gain(Good::Clay, 1);
}

/// Applies the post-renovation trigger for `C119` 熟練改築屋 (Skillful Renovator): gains wood equal
/// to the number of family members placed so far in the current round. Returns wood gained.
pub fn apply_skilled_renovator_after_renovation(
    supply: &mut Supply,
    family_placed_this_round: u32,
) -> u32 {
    if family_placed_this_round > 0 {
        supply.gain(Good::Wood, family_placed_this_round);
    }
    family_placed_this_round
}

/// Active mode of the owner-only action space `D023` 開拓者の魂 (Pioneering Spirit).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PioneerSpiritMode {
    /// Outside rounds 3–8: action space has no effect.
    Inactive,
    /// Rounds 3–5: perform a Renovation action.
    Renovate,
    /// Rounds 6–8: choose 1 vegetable, 1 wild boar, or 1 cattle.
    ChooseVegetableBoarOrCattle,
}

/// Returns the active mode of `D023` 開拓者の魂 (Pioneer Spirit) for `current_round`.
pub fn pioneer_spirit_mode(current_round: u8) -> PioneerSpiritMode {
    match current_round {
        3..=5 => PioneerSpiritMode::Renovate,
        6..=8 => PioneerSpiritMode::ChooseVegetableBoarOrCattle,
        _ => PioneerSpiritMode::Inactive,
    }
}

/// Returns `true` if `actor` may use `D023` 開拓者の魂 (Pioneering Spirit) during `current_round`.
pub fn pioneer_spirit_can_use(owner: usize, actor: usize, current_round: u8) -> bool {
    owner == actor && pioneer_spirit_mode(current_round) != PioneerSpiritMode::Inactive
}

/// Returns the number of unplayed rounds remaining after `current_round`.
pub fn unplayed_rounds(current_round: u8) -> u32 {
    u32::from(MAX_ROUND.saturating_sub(current_round))
}

/// Returns `true` if `D037` 彫像 (Sculpture) may be played: unplayed rounds > unused farm spaces.
pub fn can_play_sculpture(current_round: u8, unused_farm_spaces: u32) -> bool {
    unplayed_rounds(current_round) > unused_farm_spaces
}

#[cfg(test)]
mod c119_audit_tests {
    use super::{apply_skilled_renovator_after_renovation, apply_skilled_renovator_on_play};
    use crate::model::{Good, Supply};

    // Audits the current-main helper against C119's printed on-play and
    // after-renovation payouts. A zero placement count is not a valid trigger.
    #[test]
    fn c119_pays_on_play_and_uses_current_round_worker_count() {
        let mut supply = Supply::default();
        apply_skilled_renovator_on_play(&mut supply);
        assert_eq!(supply.get(Good::Wood), 1);
        assert_eq!(supply.get(Good::Clay), 1);

        assert_eq!(apply_skilled_renovator_after_renovation(&mut supply, 0), 0);
        assert_eq!(supply.get(Good::Wood), 1, "zero workers adds no wood");
        assert_eq!(apply_skilled_renovator_after_renovation(&mut supply, 2), 2);
        assert_eq!(supply.get(Good::Wood), 3, "two placements add two wood");
        assert_eq!(supply.get(Good::Clay), 1, "renovation payout is wood only");
    }
}

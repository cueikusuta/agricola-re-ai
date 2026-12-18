//! C053 三つ足やかん (Gypsy's Crock) bonus-food helpers.
//!
//! Printed card (ledger `data/bga-card-base-ledger.csv` C053, spec
//! `data/bga-card-specs/C053.json`): cost 2 clay, 1 printed point, no
//! prerequisite. 「:鍋:進歩を使って品物2つを同時に食料に変えるたび、
//! 追加で食料1を得る。」
//!
//! Interpretation recorded with this implementation (sources: the spec JSON
//! references — BGA wiki card page ?p=3036, Unofficial Compendium v4.1
//! Fireplace/Cooking Hearth entries, BGA bug #168989 — cross-checked against
//! the project's existing 「鍋の進歩」 reading, the C052 prerequisite
//! `CardRequirement::HasCookingImprovement`):
//! - "cooking improvement" (鍋の進歩) is the bowl-icon family main already
//!   uses for C052: `crate::model::Improvement::is_cooking()` =
//!   Fireplace2/3 + Hearth4/5. Ovens and the Joinery/Pottery/Basketry
//!   workshops carry no bowl icon and never count.
//! - One "simultaneous conversion" is one use of a cooking improvement that
//!   converts several goods at once. The engine's conversion batches are:
//!   a harvest feeding phase (all vegetables/animals cooked through the
//!   improvement in that phase, including the preserve-pairs pass), one
//!   Bake Bread action restricted to cooking improvements, one
//!   `AnimalPlan::cook` group cooked at an animal market, and one
//!   `FreeAction::CookAnimal` call.
//! - A batch of `n` goods grants `n / 2` food: the printed 「2つ…1」 unit
//!   per full pair, generalized per pair the same way D056 屠畜場 counts
//!   per converted animal. A single good grants nothing. The readings for
//!   batches larger than 2 and for conversions spread across two cooking
//!   improvements in the same action remain `needs_resolution` in the spec
//!   JSON's `review.unresolved_fields`.

use crate::model::Player;

/// Card id of C053 三つ足やかん (Gypsy's Crock).
pub const GYPSYS_CROCK: &str = "C053";

/// Goods that must be converted simultaneously per printed batch (品物2つ).
pub const GOODS_PER_BATCH: u32 = 2;

/// Food granted per printed batch (追加で食料1).
pub const FOOD_PER_BATCH: u32 = 1;

/// Bonus food for one simultaneous conversion batch of `goods_converted`
/// items: the printed 「2つ…1」 unit per full pair (`C053-normal` grants 1,
/// `C053-one-good` grants 0 in `data/bga-card-tests/C053.json`).
pub fn gypsys_crock_bonus_food(goods_converted: u32) -> u32 {
    goods_converted / GOODS_PER_BATCH * FOOD_PER_BATCH
}

/// Whether `player` has C053 三つ足やかん in play.
pub fn player_has_gypsys_crock(player: &Player) -> bool {
    player.played_cards.iter().any(|id| id == GYPSYS_CROCK)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_goods_simultaneously_grant_one_food() {
        // C053-normal: converting 2 goods at the same time -> +1 food.
        assert_eq!(gypsys_crock_bonus_food(2), 1);
    }

    #[test]
    fn one_good_never_triggers() {
        // C053-one-good: converting only 1 good at a time -> +0 food.
        assert_eq!(gypsys_crock_bonus_food(1), 0);
        assert_eq!(gypsys_crock_bonus_food(0), 0);
    }

    #[test]
    fn larger_batches_count_per_pair() {
        // Recorded interpretation for batches above the printed 2 goods:
        // per-pair counting (see the module docs and the spec JSON's
        // unresolved fields for the pending primary-source confirmation).
        assert_eq!(gypsys_crock_bonus_food(3), 1);
        assert_eq!(gypsys_crock_bonus_food(4), 2);
    }

    #[test]
    fn ownership_check_follows_played_cards() {
        let mut player = Player::new(0, 0);
        assert!(!player_has_gypsys_crock(&player));
        player.played_cards.push(GYPSYS_CROCK.to_owned());
        assert!(player_has_gypsys_crock(&player));
    }
}

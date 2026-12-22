//! Priority 4 Hard Cluster 4 card mechanics (A097, B014, B022, B042, B137, B138,
//! B139, C040, C054, C099).
//!
//! These cards are intentionally kept unregistered in `band_a.rs` / `band_b.rs` /
//! `band_c.rs`: their specs (`data/bga-card-specs/*.json`) carry
//! `review.status: needs_resolution` with vocabulary/engine blockers recorded in
//! `review.unresolved_fields`, so they do not satisfy the lane-B registration
//! conditions (`docs/agents/card-worker.md` §1 and §3: no dummy or approximated
//! effects, no new `CardEffect` variants). This module ships the confirmed rule
//! parts as verified helpers with unit tests, matching the merged
//! `hard_cluster_5_ops.rs` / `hard_cluster_7_ops.rs` precedent; engine wiring is
//! deferred to the vocabulary/engine work that resolves those blockers.
//!
//! Two of the ten cards already have their engine wiring on main:
//! - `B139` 森林科学者 (Forest Scientist) is registered in `band_b.rs` through
//!   `CardEffect::RoundEndGainIfBoardWoodEmpty` with the `MinimumPlayers(3)`
//!   guard; the helpers below state the same stage table (1 food in rounds 1-4,
//!   2 food in rounds 5-14).
//! - `B137` 卸売業者 (Wholesaler) already owns verified card-stack primitives in
//!   `crate::b137_wholesaler_ops`, so they are not duplicated here; only its
//!   registration stays blocked by the V07 unordered card-storage vocabulary.
//!
//! Prerequisites recorded from the specs, to be carried by the
//! `CardEffect::Prerequisite` chain of whatever registration eventually lands:
//! - `B014` `round_lte(7)`, `B022` `family_size_lte(4)`, `B042` `round_in(1..=6)`,
//!   `C040` `occupations_played_count(0)`.
//! - `B137` and `B138` `MinimumPlayers(3)` (2-player ineligible per the BGA wiki
//!   eligibility rows; `B139` already carries that guard where it is registered).
//! - `C054` has no `cost` array: its printed cost is `return_stable`
//!   (`サプライの厩ひとつ`), which the standard cost vocabulary cannot express.
//!
//! Copyright: official PDFs, card images and card text are not reproduced here;
//! every doc comment is an own-words summary of the confirmed rule.

use crate::model::{Good, Player, Space};

/// `A097` 新入生 (Freshman): replaces one obtained Bake Bread action per turn
/// with playing an occupation without paying its occupation cost.
///
/// The official errata (Unofficial Compendium v4.1 p.26, recorded in
/// `data/bga-card-specs/A097.json`) limit the replacement to once per turn and
/// allow it for any Bake Bread action, including a card-granted one and one
/// granted without grain or an oven. `used_this_turn` is the owner's once-per-turn
/// latch: the helper consumes it and reports whether the replacement is available
/// for the Bake Bread action that is being offered now.
///
/// Blocked vocabulary: `play_occupation_without_cost` (action replacement) is not
/// a registered operation, so `A097` stays unregistered.
pub fn a097_can_replace_bake_bread(can_bake_bread: bool, used_this_turn: &mut bool) -> bool {
    if !can_bake_bread || *used_this_turn {
        return false;
    }
    *used_this_turn = true;
    true
}

/// `B014` 鷹の塔 (Hawktower): playable only up to round 7 (`round_lte(7)`).
pub fn b014_can_play(current_round: u8) -> bool {
    current_round <= 7
}

/// `B014` marker resolution at the start of round 12.
///
/// The card places a stone-room marker on round space 12 when it is played; at
/// that round's start the marker is consumed and the owner may build one room for
/// free only while living in a stone house, otherwise the marker is discarded.
/// Returns whether the free room build is offered; `marker_present` is always
/// cleared once round 12 arrives. The engine's
/// `RoundSpaceTargets::Absolute(vec![12])` + `RoundSpaceAction::BuildRoom {
/// required_house: Some(House::Stone) }` pair is the matching vocabulary, but the
/// spec still records the conditional-build contract as unresolved, so no
/// registration ships here.
pub fn b014_round_12_free_room(
    marker_present: &mut bool,
    current_round: u8,
    has_stone_house: bool,
) -> bool {
    if !*marker_present || current_round != 12 {
        return false;
    }
    *marker_present = false;
    has_stone_house
}

/// `B022` 旅行靴 (Walking Boots): playable only with at most 4 family members
/// (`family_size_lte(4)`).
pub fn b022_can_play(family_size: u8) -> bool {
    family_size <= 4
}

/// `B022` on-play resolution: gain 2 food and 1 family growth.
///
/// The growth is modelled as one newborn, the same representation
/// `hard_cluster_5_ops::d099_after_final_harvest_score` uses for people. Placement
/// limits stay with the caller: the growth here comes from playing the card, so no
/// room is required.
///
/// Blocked vocabulary: `gain_resource` with good `family_growth` has no resource
/// type, and the prerequisite has no `family_size_lte` requirement variant.
pub fn b022_on_play(player: &mut Player) -> Result<(), String> {
    if !b022_can_play(player.family) {
        return Err(format!(
            "B022 requires family size <= 4, player has {}",
            player.family
        ));
    }
    player.supply.gain(Good::Food, 2);
    player.newborns = player.newborns.saturating_add(1);
    Ok(())
}

/// `B042` 森の宿屋 (Forest Inn): playable only in rounds 1-6 (`round_in`).
pub fn b042_can_play(current_round: u8) -> bool {
    (1..=6).contains(&current_round)
}

/// `B042` public-space exchange table: pay 5 / 7 / 9 wood, keep 8 wood and gain
/// 2 / 4 / 7 food. Returns `(wood kept, food gained)`, or `None` for a payment the
/// card does not offer.
///
/// The three-way choice is the acting player's (Unofficial Compendium v4.1, see
/// `docs/rule-decisions.md`); non-owner users additionally owe the owner 1 food
/// before using the space.
///
/// Blocked vocabulary: `grant_public_action_space` and the pre-use 1-food tax are
/// not registered operations.
pub fn b042_exchange(wood_paid: u32) -> Option<(u32, u32)> {
    match wood_paid {
        5 => Some((8, 2)),
        7 => Some((8, 4)),
        9 => Some((8, 7)),
        _ => None,
    }
}

/// `B138` 森の守護者 (Forest Guardian) on play: gain 2 wood.
pub fn b138_on_play_wood() -> u32 {
    2
}

/// `B138` pre-use tax condition: another player is using a wood accumulation space
/// (`Forest` / `Copse` / `Grove`) that currently holds at least 5 wood.
pub fn b138_tax_applies(space: Space, accumulated_wood: u32) -> bool {
    matches!(space, Space::Forest | Space::Copse | Space::Grove) && accumulated_wood >= 5
}

/// `B138` mandatory tax: the acting opponent pays 1 food, the owner gains 1 food.
///
/// The payment blocks the use when the opponent has no food (the 0-food lock
/// recorded in `docs/rule-decisions.md`). The caller passes the acting player and
/// the owner; the owner using their own wood space pays nothing, so that caller
/// must not invoke the helper for the owner's own action.
///
/// Blocked vocabulary: a mandatory inter-player pre-use tax is not a registered
/// operation, so only the on-play wood gain is expressible today.
pub fn b138_collect_tax(actor: &mut Player, owner: &mut Player) -> Result<(), String> {
    actor.supply.pay(Good::Food, 1)?;
    owner.supply.gain(Good::Food, 1);
    Ok(())
}

/// `B139` 森林科学者 (Forest Scientist) stage table: 1 food in rounds 1-4, 2 food
/// in rounds 5-14, `None` outside the 14-round game.
///
/// This is exactly the `food_rounds_1_4: 1` / `food_round_5_plus: 2` pair the
/// registered `band_b.rs` definition passes to
/// `CardEffect::RoundEndGainIfBoardWoodEmpty`.
pub fn b139_food_for_round(current_round: u8) -> Option<u32> {
    match current_round {
        1..=4 => Some(1),
        5..=14 => Some(2),
        _ => None,
    }
}

/// `B139` returning-home resolution: when no wood remains on the game board's wood
/// accumulation spaces (Forest / Copse / Grove), the owner gains the stage's food.
/// Returns the food gained (0 when the condition does not hold).
///
/// The scope question the spec leaves open (whether future round-space or
/// card-based wood accumulations count) stays unresolved in
/// `data/bga-card-specs/B139.json`.
pub fn b139_returning_home(current_round: u8, board_wood_empty: bool, owner: &mut Player) -> u32 {
    if !board_wood_empty {
        return 0;
    }
    let food = match b139_food_for_round(current_round) {
        Some(food) => food,
        None => return 0,
    };
    owner.supply.gain(Good::Food, food);
    food
}

/// `C040` ズタ袋 (Canvas Sack) cost choice: pay 1 grain for 1 vegetable, or pay
/// 1 reed for 4 wood.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum C040CostChoice {
    OneGrain,
    OneReed,
}

/// `C040` prerequisite: no occupation has been played yet
/// (`occupations_played_count(0)`, the spec's `MaximumOccupations(0)` shape).
pub fn c040_can_play(occupations_played: u8) -> bool {
    occupations_played == 0
}

/// `C040` play resolution: pay the chosen alternative cost and grant its reward.
///
/// The spec's `cost_expr` is `one_of(grain 1, reed 1)` and the two on-play effects
/// are conditioned on which resource was paid, so the whole card collapses into
/// this single primitive.
///
/// Blocked vocabulary: `cost` is a fixed `(good, amount)` list and
/// `cost_paid_with` has no predicate, so the one-of cost and its conditional
/// reward cannot be expressed as a `CardDefinition` yet.
pub fn c040_play_with_choice(
    occupations_played: u8,
    choice: C040CostChoice,
    player: &mut Player,
) -> Result<(), String> {
    if !c040_can_play(occupations_played) {
        return Err(format!(
            "C040 requires 0 played occupations, player has {occupations_played}"
        ));
    }
    match choice {
        C040CostChoice::OneGrain => {
            player.supply.pay(Good::Grain, 1)?;
            player.supply.gain(Good::Vegetable, 1);
        }
        C040CostChoice::OneReed => {
            player.supply.pay(Good::Reed, 1)?;
            player.supply.gain(Good::Wood, 4);
        }
    }
    Ok(())
}

/// The four stable pieces every player owns (`stables_committed()` caps at it).
pub const C054_STABLE_SUPPLY: usize = 4;

/// `C054` 露店 (Market Stall) cost check: the owner must still hold an uncommitted
/// stable piece, because the printed cost returns one stable from the supply.
///
/// Blocked vocabulary: the standard cost vocabulary has no `return_stable` entry
/// and the engine does not track a reduced stable supply, so the cost cannot be
/// deducted by a `CardDefinition` yet.
pub fn c054_can_play(player: &Player) -> bool {
    player.stables_committed() < C054_STABLE_SUPPLY
}

/// `C054` harvest exchange: optionally pay 1 grain and 1 fence for 5 food.
///
/// The spec models the fence payment as 1 wood from the supply because fences are
/// not spendable in the engine (the same substitution its `review` records), and
/// models the "after the harvest's field phase" timing as the harvest feeding
/// window.
pub fn c054_harvest_exchange(player: &mut Player) -> Result<(), String> {
    if player.supply.get(Good::Grain) < 1 || player.supply.get(Good::Wood) < 1 {
        return Err("C054 exchange requires 1 grain and 1 wood".to_string());
    }
    player.supply.pay(Good::Grain, 1)?;
    player.supply.pay(Good::Wood, 1)?;
    player.supply.gain(Good::Food, 5);
    Ok(())
}

/// `C099` ガーデンデザイナー (Garden Designer) scoring table: a field ending the
/// game with exactly 1 / 4 / 7 food is worth 1 / 2 / 3 bonus points, and any other
/// amount is worth nothing.
pub fn c099_points_for_food_on_field(food: u32) -> i32 {
    match food {
        1 => 1,
        4 => 2,
        7 => 3,
        _ => 0,
    }
}

/// `C099` end-of-game scoring over the owner's fields, one entry per field.
///
/// Blocked vocabulary: no operation puts an arbitrary amount of food onto empty
/// fields and no scoring op reads a per-field threshold table, so the card stays
/// unregistered.
pub fn c099_score_food_fields(food_per_field: &[u32]) -> i32 {
    food_per_field
        .iter()
        .map(|&food| c099_points_for_food_on_field(food))
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Cell, Tile};

    #[test]
    fn a097_replaces_one_bake_bread_per_turn() {
        let mut used = false;
        assert!(a097_can_replace_bake_bread(true, &mut used));
        assert!(!a097_can_replace_bake_bread(true, &mut used));
        let mut other = false;
        assert!(!a097_can_replace_bake_bread(false, &mut other));
        assert!(!other);
    }

    #[test]
    fn b014_round_window_and_round_12_marker() {
        assert!(b014_can_play(1));
        assert!(b014_can_play(7));
        assert!(!b014_can_play(8));

        let mut marker = true;
        assert!(!b014_round_12_free_room(&mut marker, 11, true));
        assert!(marker);
        assert!(b014_round_12_free_room(&mut marker, 12, true));
        assert!(!marker);
        assert!(!b014_round_12_free_room(&mut marker, 12, true));

        let mut wooden = true;
        assert!(!b014_round_12_free_room(&mut wooden, 12, false));
        assert!(!wooden);
    }

    #[test]
    fn b022_grows_family_without_room_and_gains_two_food() {
        assert!(b022_can_play(4));
        assert!(!b022_can_play(5));

        let mut player = Player::new(0, 0);
        player.family = 4;
        b022_on_play(&mut player).expect("B022 is playable at family size 4");
        assert_eq!(player.family, 4);
        assert_eq!(player.newborns, 1);
        assert_eq!(player.supply.get(Good::Food), 2);

        player.family = 5;
        assert!(b022_on_play(&mut player).is_err());
    }

    #[test]
    fn b042_round_window_and_exchange_table() {
        assert!(b042_can_play(1));
        assert!(b042_can_play(6));
        assert!(!b042_can_play(7));

        assert_eq!(b042_exchange(5), Some((8, 2)));
        assert_eq!(b042_exchange(7), Some((8, 4)));
        assert_eq!(b042_exchange(9), Some((8, 7)));
        assert_eq!(b042_exchange(6), None);
    }

    #[test]
    fn b138_tax_threshold_and_payment() {
        assert_eq!(b138_on_play_wood(), 2);
        assert!(b138_tax_applies(Space::Forest, 5));
        assert!(b138_tax_applies(Space::Copse, 6));
        assert!(b138_tax_applies(Space::Grove, 9));
        assert!(!b138_tax_applies(Space::Forest, 4));
        assert!(!b138_tax_applies(Space::DayLaborer, 5));

        let mut actor = Player::new(0, 0);
        let mut owner = Player::new(1, 0);
        actor.supply.set(Good::Food, 2);
        b138_collect_tax(&mut actor, &mut owner).expect("1 food pays the tax");
        assert_eq!(actor.supply.get(Good::Food), 1);
        assert_eq!(owner.supply.get(Good::Food), 1);

        let mut broke = Player::new(2, 0);
        assert!(b138_collect_tax(&mut broke, &mut owner).is_err());
        assert_eq!(owner.supply.get(Good::Food), 1);
    }

    #[test]
    fn b139_stage_table_grants_two_food_from_round_five() {
        assert_eq!(b139_food_for_round(1), Some(1));
        assert_eq!(b139_food_for_round(4), Some(1));
        assert_eq!(b139_food_for_round(5), Some(2));
        assert_eq!(b139_food_for_round(14), Some(2));
        assert_eq!(b139_food_for_round(0), None);
        assert_eq!(b139_food_for_round(15), None);

        let mut owner = Player::new(0, 0);
        assert_eq!(b139_returning_home(3, true, &mut owner), 1);
        assert_eq!(b139_returning_home(9, true, &mut owner), 2);
        assert_eq!(b139_returning_home(9, false, &mut owner), 0);
        assert_eq!(owner.supply.get(Good::Food), 3);
    }

    #[test]
    fn c040_costs_and_conditional_rewards() {
        assert!(c040_can_play(0));
        assert!(!c040_can_play(1));

        let mut player = Player::new(0, 0);
        player.supply.set(Good::Grain, 1);
        c040_play_with_choice(0, C040CostChoice::OneGrain, &mut player)
            .expect("1 grain pays the alternative cost");
        assert_eq!(player.supply.get(Good::Grain), 0);
        assert_eq!(player.supply.get(Good::Vegetable), 1);

        player.supply.set(Good::Reed, 1);
        assert!(c040_play_with_choice(1, C040CostChoice::OneReed, &mut player).is_err());
        assert_eq!(player.supply.get(Good::Reed), 1);

        c040_play_with_choice(0, C040CostChoice::OneReed, &mut player)
            .expect("1 reed pays the alternative cost");
        assert_eq!(player.supply.get(Good::Reed), 0);
        assert_eq!(player.supply.get(Good::Wood), 4);
    }

    #[test]
    fn c054_stable_cost_and_harvest_exchange() {
        let mut player = Player::new(0, 0);
        assert!(c054_can_play(&player));

        player.farm = (0..C054_STABLE_SUPPLY)
            .map(|_| Cell {
                tile: Tile::Empty,
                stable: true,
                ..Cell::default()
            })
            .collect();
        assert!(!c054_can_play(&player));

        assert!(c054_harvest_exchange(&mut player).is_err());
        player.supply.set(Good::Grain, 1);
        player.supply.set(Good::Wood, 2);
        c054_harvest_exchange(&mut player).expect("1 grain + 1 wood buys 5 food");
        assert_eq!(player.supply.get(Good::Grain), 0);
        assert_eq!(player.supply.get(Good::Wood), 1);
        assert_eq!(player.supply.get(Good::Food), 5);
    }

    #[test]
    fn c099_scores_only_threshold_food_amounts() {
        assert_eq!(c099_points_for_food_on_field(1), 1);
        assert_eq!(c099_points_for_food_on_field(4), 2);
        assert_eq!(c099_points_for_food_on_field(7), 3);
        assert_eq!(c099_points_for_food_on_field(0), 0);
        assert_eq!(c099_points_for_food_on_field(2), 0);
        assert_eq!(c099_score_food_fields(&[1, 4, 7, 2, 0]), 6);
        assert_eq!(c099_score_food_fields(&[]), 0);
    }
}

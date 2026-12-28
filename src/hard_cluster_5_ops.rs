//! Priority 4 Hard Cluster 5 card mechanics (D022, D080, D085, D096, D097, D099, D102, D107, D113, D119).
//!
//! These cards are intentionally kept unregistered in `band_d.rs`: their specs
//! (`data/bga-card-specs/*.json`) carry `review.status: needs_resolution` with
//! vocabulary/engine blockers (V01/V02/V04/V05/V11/V13) recorded in
//! `review.unresolved_fields`, so they do not satisfy the lane-B registration
//! conditions (`docs/agents/card-worker.md` §1). This module provides verified
//! helper logic and unit tests for the confirmed rule parts; engine wiring is
//! deferred to the vocabulary/engine work that resolves those blockers.
//! D099's engine wiring already exists on main (`HarvestFinalBonusExchange`);
//! its helpers below document the same confirmed rule.

use crate::model::{Good, Player};

const BUILDING_MATERIALS: [Good; 4] = [Good::Wood, Good::Clay, Good::Stone, Good::Reed];

/// D022 Work Permit (労働許可証):
/// Returns the target round `current_round + sum(building materials in stock)` if it is `<= 14`,
/// or `None` if it exceeds round 14 (person from supply is discarded).
pub fn d022_work_permit_target_round(player: &Player, current_round: u8) -> Option<u8> {
    let total_materials: u32 = BUILDING_MATERIALS
        .iter()
        .map(|&good| player.supply.get(good))
        .sum();
    let target = u32::from(current_round).saturating_add(total_materials);
    if target <= 14 {
        Some(target as u8)
    } else {
        None
    }
}

/// D022 Work Permit prerequisite: owner has at least 1 building material in stock.
pub fn d022_has_building_material(player: &Player) -> bool {
    BUILDING_MATERIALS
        .iter()
        .any(|&good| player.supply.get(good) >= 1)
}

/// D080 Brick Hammer (レンガハンマー):
/// Play cost is 1 wood OR 1 food (player chooses), per the spec's
/// `alternative_cost_notes`; the printed base cost stays open in the spec, so
/// no cost encoding ships here. Effect: after playing an improvement whose
/// cost includes at least 2 clay, gain 1 stone.
pub fn d080_after_improvement_stone(clay_cost_paid: u32) -> u32 {
    if clay_cost_paid >= 2 {
        1
    } else {
        0
    }
}

/// D085 Reader (読書家):
/// Passive live-state check: provides 1 non-house residence slot once owner has at least
/// 6 played occupations (or 7 in draft variant), including D085 itself.
pub fn d085_grants_residence_slot(played_occupations: u32, draft_variant: bool) -> bool {
    let threshold = if draft_variant { 7 } else { 6 };
    played_occupations >= threshold
}

/// D096 Furnisher (家具調達人):
/// On play: +2 wood. After each new room built, may build a major/minor improvement for 1 wood less.
pub fn d096_on_play_wood() -> u32 {
    2
}

pub fn d096_improvement_wood_discount(just_built_room: bool) -> u32 {
    if just_built_room {
        1
    } else {
        0
    }
}

/// D097 Begging Student (無心する学生):
/// On play: gain 1 begging marker (-3 VP). At start of each harvest, may play 1 occupation from hand
/// without paying food cost (does not count as using a Lesson space, still counts as occupation played).
pub fn d097_on_play_begging_cards() -> u32 {
    1
}

pub fn d097_can_free_occupation_at_harvest_start(
    has_occupation_in_hand: bool,
    used_this_harvest: bool,
) -> bool {
    has_occupation_in_hand && !used_this_harvest
}

/// D099 Earthenware Potter (土器作り):
/// On play: marked if played in round <= 4. After final harvest, if marked, may spend up to
/// `people` clay (1 clay per person) for 1 bonus VP each.
pub fn d099_is_marked_early(played_round: u8) -> bool {
    played_round <= 4
}

pub fn d099_after_final_harvest_score(
    player: &mut Player,
    marked_early: bool,
    requested_clay: u32,
) -> u32 {
    if !marked_early {
        return 0;
    }
    let people = u32::from(player.family).saturating_add(u32::from(player.newborns));
    let max_spend = people.min(player.supply.get(Good::Clay));
    let spend = requested_clay.min(max_spend);
    if spend > 0 {
        let _ = player.supply.pay(Good::Clay, spend);
        player.bonus_points = player.bonus_points.saturating_add(spend as i32);
    }
    spend
}

/// D102 Sample Stable Maker (厩の見本作り) outcome: the returned stable yields
/// 1 wood, 1 grain, 1 food, and 1 granted minor-improvement action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct D102ReturnStableOutcome {
    pub wood: u32,
    pub grain: u32,
    pub food: u32,
    pub minor_improvement_actions: u32,
}

/// D102 Sample Stable Maker (厩の見本作り):
/// At start of returning-home phase, may return 1 stable from farm to supply to gain
/// 1 wood, 1 grain, 1 food, and 1 minor improvement action. The resource gains are
/// applied to the player; the granted minor-improvement action is reported in the
/// outcome and its engine-side action grant awaits the V05 vocabulary/engine work
/// recorded in the spec.
pub fn d102_return_stable_for_bundle(player: &mut Player) -> Option<D102ReturnStableOutcome> {
    for cell in &mut player.farm {
        if cell.stable && cell.stable_animal.is_none() {
            cell.stable = false;
            player
                .supply
                .set(Good::Wood, player.supply.get(Good::Wood) + 1);
            player
                .supply
                .set(Good::Grain, player.supply.get(Good::Grain) + 1);
            player
                .supply
                .set(Good::Food, player.supply.get(Good::Food) + 1);
            return Some(D102ReturnStableOutcome {
                wood: 1,
                grain: 1,
                food: 1,
                minor_improvement_actions: 1,
            });
        }
    }
    None
}

/// D107 Bellfounder (釣鐘鋳造師):
/// Supply-only standalone helper for the returning-home choice. The live
/// engine path also counts and discards clay stored on the owner's cards
/// through PublicState::count_owned_good_including_card_storage and
/// PublicState::discard_all_owned_good_including_card_storage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum D107Choice {
    GainThreeFood,
    GainOneBonusPoint,
}

pub fn d107_discard_all_clay(player: &mut Player, choice: D107Choice) -> bool {
    let clay = player.supply.get(Good::Clay);
    if clay == 0 {
        return false;
    }
    let _ = player.supply.pay(Good::Clay, clay);
    match choice {
        D107Choice::GainThreeFood => {
            player
                .supply
                .set(Good::Food, player.supply.get(Good::Food) + 3);
        }
        D107Choice::GainOneBonusPoint => {
            player.bonus_points = player.bonus_points.saturating_add(1);
        }
    }
    true
}

/// D113 Food Merchant (食料商人):
/// In harvest field phase, per grain harvested from fields, may buy 1 vegetable for 3 food
/// (or 2 food if it is the last grain harvested from fields).
pub fn d113_vegetable_food_cost(is_last_grain_harvested: bool) -> u32 {
    if is_last_grain_harvested {
        2
    } else {
        3
    }
}

pub fn d113_buy_vegetable(player: &mut Player, is_last_grain_harvested: bool) -> bool {
    let cost = d113_vegetable_food_cost(is_last_grain_harvested);
    if player.supply.pay(Good::Food, cost).is_ok() {
        player
            .supply
            .set(Good::Vegetable, player.supply.get(Good::Vegetable) + 1);
        true
    } else {
        false
    }
}

/// D119 Wood Barterer (森の労役者):
/// Before using a board worker space providing Build Fences or Build Rooms
/// (`fencing`, `farm_expansion`, `farm_redevelopment`; not card-granted non-space actions),
/// choose either +2 wood OR exchange 0..=2 wood for 1 reed each.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum D119Choice {
    GainTwoWood,
    ExchangeWoodForReed(u32),
}

pub fn d119_is_eligible_board_space(space_id: &str) -> bool {
    matches!(
        space_id,
        "fencing" | "farm_expansion" | "farm_redevelopment"
    )
}

pub fn d119_apply(player: &mut Player, space_id: &str, choice: D119Choice) -> bool {
    if !d119_is_eligible_board_space(space_id) {
        return false;
    }
    match choice {
        D119Choice::GainTwoWood => {
            player
                .supply
                .set(Good::Wood, player.supply.get(Good::Wood) + 2);
            true
        }
        D119Choice::ExchangeWoodForReed(req) => {
            let amount = req.min(2).min(player.supply.get(Good::Wood));
            if amount > 0 {
                let _ = player.supply.pay(Good::Wood, amount);
                player
                    .supply
                    .set(Good::Reed, player.supply.get(Good::Reed) + amount);
            }
            true
        }
    }
}

/// Helper to count non-house rooms vs regular rooms if needed.
pub fn d085_total_residence_capacity(
    house_rooms: u32,
    played_occupations: u32,
    draft_variant: bool,
) -> u32 {
    house_rooms
        + u32::from(d085_grants_residence_slot(
            played_occupations,
            draft_variant,
        ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Cell, Tile};

    #[test]
    fn d022_work_permit_round_schedule_and_overflow() {
        let mut p = Player::new(0, 0);
        assert!(!d022_has_building_material(&p));
        p.supply.set(Good::Wood, 2);
        p.supply.set(Good::Clay, 1);
        assert!(d022_has_building_material(&p));
        assert_eq!(d022_work_permit_target_round(&p, 5), Some(8));
        assert_eq!(d022_work_permit_target_round(&p, 12), None);
    }

    #[test]
    fn d080_brick_hammer_threshold() {
        assert_eq!(d080_after_improvement_stone(1), 0);
        assert_eq!(d080_after_improvement_stone(2), 1);
    }

    #[test]
    fn d085_reader_threshold_modes() {
        assert!(!d085_grants_residence_slot(5, false));
        assert!(d085_grants_residence_slot(6, false));
        assert!(!d085_grants_residence_slot(6, true));
        assert!(d085_grants_residence_slot(7, true));
        assert_eq!(d085_total_residence_capacity(2, 6, false), 3);
    }

    #[test]
    fn d096_furnisher_wood_and_discount() {
        assert_eq!(d096_on_play_wood(), 2);
        assert_eq!(d096_improvement_wood_discount(true), 1);
        assert_eq!(d096_improvement_wood_discount(false), 0);
    }

    #[test]
    fn d097_begging_student_rules() {
        assert_eq!(d097_on_play_begging_cards(), 1);
        assert!(d097_can_free_occupation_at_harvest_start(true, false));
        assert!(!d097_can_free_occupation_at_harvest_start(true, true));
    }

    #[test]
    fn d099_potter_early_mark_and_final_harvest_vp() {
        assert!(d099_is_marked_early(4));
        assert!(!d099_is_marked_early(5));
        let mut p = Player::new(0, 0);
        p.family = 3;
        p.supply.set(Good::Clay, 5);
        assert_eq!(d099_after_final_harvest_score(&mut p, true, 4), 3);
        assert_eq!(p.supply.get(Good::Clay), 2);
        assert_eq!(p.bonus_points, 3);
    }

    #[test]
    fn d102_sample_stable_maker_returns_stable() {
        let mut p = Player::new(0, 0);
        p.farm = vec![Cell {
            tile: Tile::Empty,
            stable: true,
            ..Cell::default()
        }];
        let outcome = d102_return_stable_for_bundle(&mut p);
        assert_eq!(
            outcome,
            Some(D102ReturnStableOutcome {
                wood: 1,
                grain: 1,
                food: 1,
                minor_improvement_actions: 1,
            })
        );
        assert!(!p.farm[0].stable);
        assert_eq!(p.supply.get(Good::Wood), 1);
        assert_eq!(p.supply.get(Good::Grain), 1);
        assert_eq!(p.supply.get(Good::Food), 1);

        let mut q = Player::new(0, 0);
        assert_eq!(d102_return_stable_for_bundle(&mut q), None);
    }

    #[test]
    fn d107_bellfounder_choices() {
        let mut p = Player::new(0, 0);
        p.supply.set(Good::Clay, 4);
        assert!(d107_discard_all_clay(&mut p, D107Choice::GainThreeFood));
        assert_eq!(p.supply.get(Good::Clay), 0);
        assert_eq!(p.supply.get(Good::Food), 3);

        p.supply.set(Good::Clay, 2);
        assert!(d107_discard_all_clay(&mut p, D107Choice::GainOneBonusPoint));
        assert_eq!(p.bonus_points, 1);
    }

    #[test]
    fn d113_food_merchant_pricing() {
        let mut p = Player::new(0, 0);
        p.supply.set(Good::Food, 5);
        assert!(d113_buy_vegetable(&mut p, false));
        assert_eq!(p.supply.get(Good::Food), 2);
        assert!(d113_buy_vegetable(&mut p, true));
        assert_eq!(p.supply.get(Good::Food), 0);
        assert_eq!(p.supply.get(Good::Vegetable), 2);
    }

    #[test]
    fn d119_wood_barterer_spaces_and_exchange() {
        let mut p = Player::new(0, 0);
        p.supply.set(Good::Wood, 3);
        assert!(!d119_apply(&mut p, "day_laborer", D119Choice::GainTwoWood));
        assert!(d119_apply(
            &mut p,
            "fencing",
            D119Choice::ExchangeWoodForReed(2)
        ));
        assert_eq!(p.supply.get(Good::Wood), 1);
        assert_eq!(p.supply.get(Good::Reed), 2);
        assert!(d119_apply(
            &mut p,
            "farm_expansion",
            D119Choice::GainTwoWood
        ));
        assert_eq!(p.supply.get(Good::Wood), 3);
    }
}

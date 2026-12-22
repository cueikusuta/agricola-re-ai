//! Specialized card-effect foundation primitives for A165 / B103 / B155 / D117 / E082 (#772).
//!
//! Provides composable, pure, and serde-friendly primitives for the five engine gaps
//! catalogued in Issue #772:
//! - A165: Species-specific round-end extra breeding (usable on any designated round,
//!   including harvest rounds like Round 12, checking normal `>= 2` + free capacity).
//! - B103: Voluntary skip-improvement-action compensation distinguishing Minor vs Major slots.
//! - B155: Hybrid occupation cost payment combining player supply with accumulated food
//!   on an action space (e.g. Traveling Players).
//! - D117: Bundle wood-to-food substitution (replacing up to 2 Wood with 1 Food as a
//!   single bundle across both Minor and Major improvement costs).
//! - E082: Distinct building-material exchange (`Wood` / `Clay` / `Reed` / `Stone`)
//!   with strict `pay_good != receive_good` validation and atomic rollback.

use crate::model::{Animal, Good, Supply};
use serde::{Deserialize, Serialize};

/// Evaluates whether a species-specific extra breeding triggers at the end of `current_round`
/// (e.g. A165: Boar-only extra breeding at the end of Round 12).
///
/// Unlike non-harvest-only `SpecialBreed`, this works on any designated round (harvest or not)
/// and enforces standard breeding requirements (`species_count >= 2` and `free_capacity >= 1`).
pub fn evaluate_species_specific_round_end_breed(
    current_round: u8,
    target_round: u8,
    species: Animal,
    species_count: u32,
    free_capacity: u32,
) -> Option<Animal> {
    if current_round == target_round && species_count >= 2 && free_capacity >= 1 {
        Some(species)
    } else {
        None
    }
}

/// Kind of improvement action slot that a player may voluntarily decline (B103).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ImprovementActionSlot {
    MinorOnly,
    MajorOrMinor,
}

/// Compensation policy when declining an improvement action (B103).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForgoneImprovementReward {
    pub on_forgo_minor: Vec<(Good, u32)>,
    pub on_forgo_major: Vec<(Good, u32)>,
}

/// Resolves B103-style compensation when a player declines to play an improvement.
/// Returns an empty list if the player actually played an improvement.
pub fn resolve_forgone_improvement_reward(
    slot: ImprovementActionSlot,
    played_improvement: bool,
    policy: &ForgoneImprovementReward,
) -> Vec<(Good, u32)> {
    if played_improvement {
        return Vec::new();
    }
    match slot {
        ImprovementActionSlot::MinorOnly => policy.on_forgo_minor.clone(),
        ImprovementActionSlot::MajorOrMinor => policy.on_forgo_major.clone(),
    }
}

/// Breakdown of a hybrid occupation payment combining space-accumulated food and player supply (B155).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HybridOccupationPayment {
    pub paid_from_space: u32,
    pub paid_from_player_supply: u32,
}

/// Atomically pays `required_food` for an occupation using `use_from_space` food from an
/// action space (e.g. Traveling Players) and the remainder from `player_supply` (B155).
///
/// On error, neither `space_food_available` nor `player_supply` is modified.
pub fn pay_occupation_cost_with_space_food(
    required_food: u32,
    space_food_available: &mut u32,
    use_from_space: u32,
    player_supply: &mut Supply,
) -> Result<HybridOccupationPayment, String> {
    if use_from_space > required_food {
        return Err(format!(
            "cannot pay {} from space when occupation only costs {}",
            use_from_space, required_food
        ));
    }
    if use_from_space > *space_food_available {
        return Err(format!(
            "space only has {} food, requested {}",
            *space_food_available, use_from_space
        ));
    }
    let from_player = required_food - use_from_space;
    let mut sim_supply = player_supply.clone();
    sim_supply.pay(Good::Food, from_player)?;

    *space_food_available -= use_from_space;
    *player_supply = sim_supply;
    Ok(HybridOccupationPayment {
        paid_from_space: use_from_space,
        paid_from_player_supply: from_player,
    })
}

/// Applies D117 bundle substitution to an improvement's cost list (Minor or Major):
/// when `apply_substitution` is true and the improvement costs at least 1 Wood, up to
/// `max_wood_replaced` (default 2) Wood is removed and `bundle_food_cost` (default 1) Food
/// is added as a single bundle (not 1-for-1 per wood).
pub fn apply_improvement_wood_bundle_substitution(
    base_costs: &[(Good, u32)],
    apply_substitution: bool,
    max_wood_replaced: u32,
    bundle_food_cost: u32,
) -> Vec<(Good, u32)> {
    if !apply_substitution || max_wood_replaced == 0 {
        return base_costs.to_vec();
    }
    let total_wood: u32 = base_costs
        .iter()
        .filter(|&&(g, _)| g == Good::Wood)
        .map(|&(_, amt)| amt)
        .sum();
    if total_wood == 0 {
        return base_costs.to_vec();
    }

    let mut remaining_wood_discount = total_wood.min(max_wood_replaced);
    let mut adjusted: Vec<(Good, u32)> = Vec::with_capacity(base_costs.len() + 1);
    let mut food_added = false;

    for &(good, amt) in base_costs {
        if good == Good::Wood {
            let cut = amt.min(remaining_wood_discount);
            remaining_wood_discount -= cut;
            let left = amt - cut;
            if left > 0 {
                adjusted.push((Good::Wood, left));
            }
        } else if good == Good::Food && !food_added {
            adjusted.push((Good::Food, amt + bundle_food_cost));
            food_added = true;
        } else {
            adjusted.push((good, amt));
        }
    }
    if !food_added && bundle_food_cost > 0 {
        adjusted.push((Good::Food, bundle_food_cost));
    }
    adjusted
}

/// Returns whether `good` is one of the 4 building materials (`Wood`, `Clay`, `Reed`, `Stone`).
pub fn is_building_material(good: Good) -> bool {
    matches!(good, Good::Wood | Good::Clay | Good::Reed | Good::Stone)
}

/// Atomically exchanges `amount` of `pay_good` for `amount` of `receive_good` (E082),
/// enforcing that both are distinct building materials.
pub fn exchange_distinct_building_materials(
    pay_good: Good,
    receive_good: Good,
    amount: u32,
    supply: &mut Supply,
) -> Result<(), String> {
    if amount == 0 {
        return Err("exchange amount must be greater than zero".to_string());
    }
    if !is_building_material(pay_good) || !is_building_material(receive_good) {
        return Err(format!(
            "both goods must be building materials: {:?} -> {:?}",
            pay_good, receive_good
        ));
    }
    if pay_good == receive_good {
        return Err(format!(
            "exchange goods must be distinct, both were {:?}",
            pay_good
        ));
    }
    let mut sim = supply.clone();
    sim.pay(pay_good, amount)?;
    sim.gain(receive_good, amount);
    *supply = sim;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a165_round_12_boar_only_breeding_checks_round_pair_and_capacity() {
        assert_eq!(
            evaluate_species_specific_round_end_breed(12, 12, Animal::Boar, 2, 1),
            Some(Animal::Boar)
        );
        // Wrong round
        assert_eq!(
            evaluate_species_specific_round_end_breed(11, 12, Animal::Boar, 2, 1),
            None
        );
        // Fewer than 2 boars
        assert_eq!(
            evaluate_species_specific_round_end_breed(12, 12, Animal::Boar, 1, 2),
            None
        );
        // No free capacity
        assert_eq!(
            evaluate_species_specific_round_end_breed(12, 12, Animal::Boar, 3, 0),
            None
        );
    }

    #[test]
    fn b103_forgone_improvement_distinguishes_minor_major_and_played() {
        let policy = ForgoneImprovementReward {
            on_forgo_minor: vec![(Good::Food, 1)],
            on_forgo_major: vec![(Good::Food, 2)],
        };
        assert_eq!(
            resolve_forgone_improvement_reward(ImprovementActionSlot::MinorOnly, false, &policy),
            vec![(Good::Food, 1)]
        );
        assert_eq!(
            resolve_forgone_improvement_reward(ImprovementActionSlot::MajorOrMinor, false, &policy),
            vec![(Good::Food, 2)]
        );
        assert!(resolve_forgone_improvement_reward(
            ImprovementActionSlot::MajorOrMinor,
            true,
            &policy
        )
        .is_empty());
    }

    #[test]
    fn b155_hybrid_occupation_payment_combines_space_and_player_atomically() {
        let mut space_food = 1;
        let mut supply = Supply::default();
        supply.gain(Good::Food, 1);

        // Costs 2 food: 1 from Traveling Players + 1 from player supply
        let res = pay_occupation_cost_with_space_food(2, &mut space_food, 1, &mut supply)
            .expect("hybrid payment succeeds");
        assert_eq!(res.paid_from_space, 1);
        assert_eq!(res.paid_from_player_supply, 1);
        assert_eq!(space_food, 0);
        assert_eq!(supply.get(Good::Food), 0);

        // Insufficient player supply rolls back space food too
        let mut space_food2 = 1;
        let mut supply2 = Supply::default();
        assert!(pay_occupation_cost_with_space_food(2, &mut space_food2, 1, &mut supply2).is_err());
        assert_eq!(space_food2, 1);
    }

    #[test]
    fn d117_replaces_up_to_2_wood_with_single_1_food_bundle() {
        // 3 Wood + 1 Clay -> 1 Wood + 1 Clay + 1 Food
        let adjusted = apply_improvement_wood_bundle_substitution(
            &[(Good::Wood, 3), (Good::Clay, 1)],
            true,
            2,
            1,
        );
        assert_eq!(
            adjusted,
            vec![(Good::Wood, 1), (Good::Clay, 1), (Good::Food, 1)]
        );

        // 1 Wood -> 1 Food (bundle still costs 1 Food)
        let adjusted_one =
            apply_improvement_wood_bundle_substitution(&[(Good::Wood, 1)], true, 2, 1);
        assert_eq!(adjusted_one, vec![(Good::Food, 1)]);

        // 0 Wood -> unchanged (no spurious food added)
        let no_wood = apply_improvement_wood_bundle_substitution(&[(Good::Clay, 2)], true, 2, 1);
        assert_eq!(no_wood, vec![(Good::Clay, 2)]);
    }

    #[test]
    fn e082_exchanges_distinct_building_materials_atomically() {
        let mut supply = Supply::default();
        supply.gain(Good::Wood, 2);

        exchange_distinct_building_materials(Good::Wood, Good::Stone, 1, &mut supply)
            .expect("valid distinct building-material exchange");
        assert_eq!(supply.get(Good::Wood), 1);
        assert_eq!(supply.get(Good::Stone), 1);

        // Same material rejected
        assert!(
            exchange_distinct_building_materials(Good::Wood, Good::Wood, 1, &mut supply).is_err()
        );
        // Non-building material rejected
        assert!(
            exchange_distinct_building_materials(Good::Wood, Good::Food, 1, &mut supply).is_err()
        );
        assert_eq!(supply.get(Good::Wood), 1);
    }
}

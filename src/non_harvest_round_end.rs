//! Shared foundation for non-harvest round-end / returning-home triggers
//! (Issue #589 — A084 / B053 / C084 / D064 / D167).
//!
//! Provides:
//! - Exact non-harvest round predicate (`R1, 2, 3, 5, 6, 8, 10, 12`).
//! - Special single-species breeding helper (`apply_special_single_species_breed`)
//!   that checks standard breeding eligibility (`>= 2` of a species + housing room)
//!   while explicitly marking `counts_as_breeding_phase = false` so breeding-phase
//!   exclusive card triggers do not fire (A084 / C084 / D167).
//! - Grain payment from either personal supply or a planted grain field (A084).
//! - Non-harvest end-of-round resource exchanges (B053: 1 Wood -> 2 Food or
//!   1 Stone -> 4 Food) and card-local baking rate (D064: 1 Grain -> 2 Food).

use serde::{Deserialize, Serialize};

use crate::model::{Animal, Good, Supply};

/// Returns `true` if `round` is one of the 8 non-harvest rounds in a standard
/// 14-round Agricola game (`1, 2, 3, 5, 6, 8, 10, 12`).
pub const fn is_non_harvest_round(round: u8) -> bool {
    matches!(round, 1 | 2 | 3 | 5 | 6 | 8 | 10 | 12)
}

/// Source used to pay a 1-grain cost for cards like A084 Silage.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GrainPaymentSource {
    Supply,
    PlantedField { field_index: usize },
}

/// Result of a special single-species breeding outside the Harvest breeding phase.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpecialBreedingOutcome {
    pub species: Animal,
    pub offspring_added: u32,
    /// Always `false` for non-harvest special breeding (A084 / C084 / D167),
    /// ensuring breeding-phase-only card triggers do not fire.
    pub counts_as_breeding_phase: bool,
}

/// Validates and executes a special single-species breeding on a non-harvest round.
///
/// Requires:
/// - `is_non_harvest_round(round)`
/// - `current_species_count >= 2`
/// - `remaining_housing_capacity >= 1`
pub fn apply_special_single_species_breed(
    round: u8,
    species: Animal,
    current_species_count: u32,
    remaining_housing_capacity: u32,
) -> Result<SpecialBreedingOutcome, String> {
    if !is_non_harvest_round(round) {
        return Err(format!(
            "special non-harvest breeding cannot fire on harvest/invalid round {round}"
        ));
    }
    if current_species_count < 2 {
        return Err(format!(
            "need at least 2 {species:?} to breed (have {current_species_count})"
        ));
    }
    if remaining_housing_capacity == 0 {
        return Err(format!(
            "no housing capacity available for new {species:?} offspring"
        ));
    }
    Ok(SpecialBreedingOutcome {
        species,
        offspring_added: 1,
        counts_as_breeding_phase: false,
    })
}

/// Pays 1 grain for A084 Silage from either `supply` or a planted grain field
/// (`planted_grain_on_fields[field_index] >= 1`).
pub fn pay_grain_from_supply_or_field(
    source: GrainPaymentSource,
    supply: &mut Supply,
    planted_grain_on_fields: &mut [u32],
) -> Result<(), String> {
    match source {
        GrainPaymentSource::Supply => supply.pay(Good::Grain, 1),
        GrainPaymentSource::PlantedField { field_index } => {
            let slot = planted_grain_on_fields
                .get_mut(field_index)
                .ok_or_else(|| format!("planted grain field index {field_index} out of bounds"))?;
            if *slot == 0 {
                return Err(format!(
                    "planted grain field {field_index} has 0 grain remaining"
                ));
            }
            *slot -= 1;
            Ok(())
        }
    }
}

/// Exchange choice for B053 Sculpture Course at the end of a non-harvest round.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum B053ExchangeOption {
    WoodToFood,
    StoneToFood,
}

/// Executes B053's non-harvest round-end exchange (`1 Wood -> 2 Food` or `1 Stone -> 4 Food`).
pub fn apply_b053_non_harvest_exchange(
    round: u8,
    option: B053ExchangeOption,
    supply: &mut Supply,
) -> Result<u32, String> {
    if !is_non_harvest_round(round) {
        return Err(format!(
            "B053 exchange cannot trigger on harvest/invalid round {round}"
        ));
    }
    match option {
        B053ExchangeOption::WoodToFood => {
            supply.pay(Good::Wood, 1)?;
            supply.gain(Good::Food, 2);
            Ok(2)
        }
        B053ExchangeOption::StoneToFood => {
            supply.pay(Good::Stone, 1)?;
            supply.gain(Good::Food, 4);
            Ok(4)
        }
    }
}

/// Card-local baking conversion rate (e.g. D064: 1 Grain -> 2 Food).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardLocalBakingRate {
    pub grain_cost: u32,
    pub food_gain: u32,
}

pub const fn d064_baking_rate() -> CardLocalBakingRate {
    CardLocalBakingRate {
        grain_cost: 1,
        food_gain: 2,
    }
}

/// Executes a non-harvest card-local bake (`times >= 1` conversions).
pub fn apply_non_harvest_local_bake(
    round: u8,
    rate: CardLocalBakingRate,
    times: u32,
    supply: &mut Supply,
) -> Result<u32, String> {
    if !is_non_harvest_round(round) {
        return Err(format!(
            "non-harvest local bake cannot trigger on harvest/invalid round {round}"
        ));
    }
    if times == 0 {
        return Err("bake count must be >= 1".to_string());
    }
    let total_grain = rate.grain_cost.saturating_mul(times);
    let total_food = rate.food_gain.saturating_mul(times);
    supply.pay(Good::Grain, total_grain)?;
    supply.gain(Good::Food, total_food);
    Ok(total_food)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn non_harvest_round_predicate_matches_official_schedule() {
        let non_harvest: Vec<u8> = (1..=14).filter(|&r| is_non_harvest_round(r)).collect();
        assert_eq!(non_harvest, vec![1, 2, 3, 5, 6, 8, 10, 12]);
        for harvest_round in [4u8, 7, 9, 11, 13, 14] {
            assert!(!is_non_harvest_round(harvest_round));
        }
    }

    #[test]
    fn a084_field_grain_payment_and_special_breeding_do_not_trigger_breeding_phase() {
        let mut supply = Supply::default();
        let mut fields = vec![0u32, 2u32];

        // Supply has 0 grain, so paying from planted field 1 succeeds
        pay_grain_from_supply_or_field(
            GrainPaymentSource::PlantedField { field_index: 1 },
            &mut supply,
            &mut fields,
        )
        .expect("pay grain from field 1");
        assert_eq!(fields[1], 1);

        let outcome = apply_special_single_species_breed(5, Animal::Sheep, 2, 1)
            .expect("special breed on R5");
        assert_eq!(outcome.offspring_added, 1);
        assert!(!outcome.counts_as_breeding_phase);

        // Harvest round R4 must fail
        assert!(apply_special_single_species_breed(4, Animal::Sheep, 2, 1).is_err());
        // Insufficient animals or capacity must fail
        assert!(apply_special_single_species_breed(5, Animal::Boar, 1, 2).is_err());
        assert!(apply_special_single_species_breed(5, Animal::Cattle, 2, 0).is_err());
    }

    #[test]
    fn b053_exchanges_and_d064_card_local_baking_work_on_non_harvest_rounds() {
        let mut supply = Supply {
            wood: 1,
            stone: 1,
            grain: 2,
            food: 0,
            ..Supply::default()
        };

        let f1 = apply_b053_non_harvest_exchange(3, B053ExchangeOption::WoodToFood, &mut supply)
            .expect("wood -> 2 food");
        let f2 = apply_b053_non_harvest_exchange(6, B053ExchangeOption::StoneToFood, &mut supply)
            .expect("stone -> 4 food");
        assert_eq!(f1, 2);
        assert_eq!(f2, 4);
        assert_eq!(supply.wood, 0);
        assert_eq!(supply.stone, 0);

        let baked = apply_non_harvest_local_bake(8, d064_baking_rate(), 2, &mut supply)
            .expect("D064 bake 2 grain -> 4 food");
        assert_eq!(baked, 4);
        assert_eq!(supply.grain, 0);
        assert_eq!(supply.food, 10);

        assert!(apply_non_harvest_local_bake(7, d064_baking_rate(), 1, &mut supply).is_err());
    }
}

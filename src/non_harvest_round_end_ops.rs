//! Non-harvest round-end / returning-home trigger operations (Kanban `t_e19fcf17`):
//! A084 (Silage), B053 (Sculpture Course), C084 (Perennial Rye), D064 (Baking Course),
//! and D167 (Pure Breeder).
//!
//! All special breeding helpers enforce standard breeding preconditions (>= 2 animals of the
//! chosen species plus available housing capacity) while marking `counts_as_breeding_phase = false`
//! so breeding-phase-only triggers do not fire.

use crate::model::{Animal, Cell, Crop, Good, Supply, Tile};

/// Returns `true` iff `round` is a non-harvest round in Agricola Revised (R1,2,3,5,6,8,10,12).
pub fn is_non_harvest_round(round: u8) -> bool {
    matches!(round, 1 | 2 | 3 | 5 | 6 | 8 | 10 | 12)
}

/// Outcome of a special single-species breeding effect outside the harvest breeding phase.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpecialBreedOutcome {
    pub species: Animal,
    pub offspring_gained: u32,
    /// Always `false` for A084 / C084 / D167 so breeding-phase-only triggers do not fire.
    pub counts_as_breeding_phase: bool,
}

/// Shared single-species breeding helper for A084 / C084 / D167.
/// Requires at least 2 animals of `species` and at least 1 unit of free housing capacity.
pub fn breed_single_species_outside_phase(
    species: Animal,
    current_species_count: u32,
    free_capacity_for_species: u32,
) -> Result<SpecialBreedOutcome, String> {
    if current_species_count < 2 {
        return Err(format!(
            "special breeding requires at least 2 {species:?}, found {current_species_count}"
        ));
    }
    if free_capacity_for_species < 1 {
        return Err(format!(
            "special breeding requires at least 1 free capacity for {species:?}"
        ));
    }
    Ok(SpecialBreedOutcome {
        species,
        offspring_gained: 1,
        counts_as_breeding_phase: false,
    })
}

/// Payment source for A084 (Silage / 穀物飼料): either personal supply or a planted grain field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum A084GrainPaymentSource {
    Supply,
    PlantedField { cell_idx: usize },
}

/// A084 (穀物飼料 / Silage):
/// During the returning-home phase of any non-harvest round, may pay 1 grain (from supply or
/// directly from a planted grain field) to breed exactly 1 animal species outside a breeding phase.
pub fn apply_a084_silage(
    round: u8,
    payment: A084GrainPaymentSource,
    supply: &mut Supply,
    cells: &mut [Cell],
    species: Animal,
    current_species_count: u32,
    free_capacity_for_species: u32,
) -> Result<SpecialBreedOutcome, String> {
    if !is_non_harvest_round(round) {
        return Err(format!(
            "A084 only triggers on non-harvest rounds (got round {round})"
        ));
    }
    let outcome = breed_single_species_outside_phase(
        species,
        current_species_count,
        free_capacity_for_species,
    )?;
    match payment {
        A084GrainPaymentSource::Supply => {
            if supply.grain < 1 {
                return Err("A084 requires at least 1 grain in supply".to_string());
            }
            supply.grain -= 1;
        }
        A084GrainPaymentSource::PlantedField { cell_idx } => {
            let Some(cell) = cells.get_mut(cell_idx) else {
                return Err(format!("A084 field index {cell_idx} out of bounds"));
            };
            match &mut cell.tile {
                Tile::Field {
                    crop: Some(Crop::Grain),
                    remaining,
                } if *remaining >= 1 => {
                    *remaining -= 1;
                    if *remaining == 0 {
                        cell.tile = Tile::Field {
                            crop: None,
                            remaining: 0,
                        };
                    }
                }
                _ => {
                    return Err(format!(
                        "A084 cell {cell_idx} does not contain planted grain"
                    ));
                }
            }
        }
    }
    Ok(outcome)
}

/// Exchange choice for B053 (Sculpture Course / 彫刻学科).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum B053ExchangeChoice {
    WoodForTwoFood,
    StoneForFourFood,
}

/// B053 (彫刻学科 / Sculpture Course):
/// At the end of each non-harvest round, may exchange 1 wood for 2 food OR 1 stone for 4 food.
pub fn apply_b053_sculpture_course(
    round: u8,
    choice: B053ExchangeChoice,
    supply: &mut Supply,
) -> Result<u32, String> {
    if !is_non_harvest_round(round) {
        return Err(format!(
            "B053 only triggers on non-harvest rounds (got round {round})"
        ));
    }
    match choice {
        B053ExchangeChoice::WoodForTwoFood => {
            if supply.wood < 1 {
                return Err("B053 requires at least 1 wood".to_string());
            }
            supply.wood -= 1;
            supply.food += 2;
            Ok(2)
        }
        B053ExchangeChoice::StoneForFourFood => {
            if supply.stone < 1 {
                return Err("B053 requires at least 1 stone".to_string());
            }
            supply.stone -= 1;
            supply.food += 4;
            Ok(4)
        }
    }
}

/// C084 (ライ麦飼料 / Perennial Rye):
/// At the end of each non-harvest round, may pay 1 grain from supply to breed exactly 1 animal
/// species (not considered a breeding phase).
pub fn apply_c084_perennial_rye(
    round: u8,
    supply: &mut Supply,
    species: Animal,
    current_species_count: u32,
    free_capacity_for_species: u32,
) -> Result<SpecialBreedOutcome, String> {
    if !is_non_harvest_round(round) {
        return Err(format!(
            "C084 only triggers on non-harvest rounds (got round {round})"
        ));
    }
    if supply.grain < 1 {
        return Err("C084 requires at least 1 grain in supply".to_string());
    }
    let outcome = breed_single_species_outside_phase(
        species,
        current_species_count,
        free_capacity_for_species,
    )?;
    supply.grain -= 1;
    Ok(outcome)
}

/// Result of applying D064 (Baking Course / 焼き菓子教室).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct D064BakingCourseOutcome {
    pub grain_baked: u32,
    pub food_gained: u32,
}

/// D064 (焼き菓子教室 / Baking Course):
/// At the end of each non-harvest round, grants a Bake Bread action and itself provides a
/// built-in baking rate of 1 grain -> 2 food (`food_per_grain` defaults to 2 when `None`).
pub fn apply_d064_baking_course(
    round: u8,
    grain_to_bake: u32,
    custom_food_per_grain: Option<u32>,
    supply: &mut Supply,
) -> Result<D064BakingCourseOutcome, String> {
    if !is_non_harvest_round(round) {
        return Err(format!(
            "D064 only triggers on non-harvest rounds (got round {round})"
        ));
    }
    if grain_to_bake == 0 {
        return Ok(D064BakingCourseOutcome {
            grain_baked: 0,
            food_gained: 0,
        });
    }
    if supply.grain < grain_to_bake {
        return Err(format!(
            "D064 cannot bake {grain_to_bake} grain (supply has {})",
            supply.grain
        ));
    }
    let rate = custom_food_per_grain.unwrap_or(2);
    let food_gained = grain_to_bake * rate;
    supply.grain -= grain_to_bake;
    supply.food += food_gained;
    Ok(D064BakingCourseOutcome {
        grain_baked: grain_to_bake,
        food_gained,
    })
}

/// D167 (純血種の育成者 / Pure Breeder) on-play immediate effect: gain 1 wood.
pub fn apply_d167_pure_breeder_on_play(supply: &mut Supply) -> u32 {
    supply.gain(Good::Wood, 1);
    1
}

/// D167 (純血種の育成者 / Pure Breeder) non-harvest round-end effect:
/// Breed exactly 1 animal species at no resource cost (not considered a breeding phase).
pub fn apply_d167_pure_breeder_round_end(
    round: u8,
    species: Animal,
    current_species_count: u32,
    free_capacity_for_species: u32,
) -> Result<SpecialBreedOutcome, String> {
    if !is_non_harvest_round(round) {
        return Err(format!(
            "D167 only triggers on non-harvest rounds (got round {round})"
        ));
    }
    breed_single_species_outside_phase(species, current_species_count, free_capacity_for_species)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a084_accepts_both_supply_grain_and_planted_field_grain_on_non_harvest_rounds() {
        let mut supply = Supply {
            grain: 1,
            ..Supply::default()
        };
        let mut cells = vec![Cell::default(); 15];
        cells[0].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };

        // Harvest round 4 rejected
        assert!(apply_a084_silage(
            4,
            A084GrainPaymentSource::Supply,
            &mut supply,
            &mut cells,
            Animal::Sheep,
            2,
            1,
        )
        .is_err());

        // Pay from planted grain field on non-harvest round 3 (remaining 1 -> 0 clears crop)
        let out_field = apply_a084_silage(
            3,
            A084GrainPaymentSource::PlantedField { cell_idx: 0 },
            &mut supply,
            &mut cells,
            Animal::Sheep,
            2,
            1,
        )
        .unwrap();
        assert_eq!(out_field.offspring_gained, 1);
        assert!(!out_field.counts_as_breeding_phase);
        assert_eq!(supply.grain, 1);
        assert_eq!(
            cells[0].tile,
            Tile::Field {
                crop: None,
                remaining: 0,
            }
        );

        // Pay from supply on non-harvest round 5
        let out_sup = apply_a084_silage(
            5,
            A084GrainPaymentSource::Supply,
            &mut supply,
            &mut cells,
            Animal::Boar,
            2,
            1,
        )
        .unwrap();
        assert_eq!(out_sup.species, Animal::Boar);
        assert!(!out_sup.counts_as_breeding_phase);
        assert_eq!(supply.grain, 0);
    }

    #[test]
    fn b053_exchanges_wood_or_stone_only_on_non_harvest_rounds() {
        let mut supply = Supply {
            wood: 1,
            stone: 1,
            ..Supply::default()
        };
        assert_eq!(
            apply_b053_sculpture_course(2, B053ExchangeChoice::WoodForTwoFood, &mut supply)
                .unwrap(),
            2
        );
        assert_eq!(supply.wood, 0);
        assert_eq!(supply.food, 2);

        assert_eq!(
            apply_b053_sculpture_course(6, B053ExchangeChoice::StoneForFourFood, &mut supply)
                .unwrap(),
            4
        );
        assert_eq!(supply.stone, 0);
        assert_eq!(supply.food, 6);
        assert!(
            apply_b053_sculpture_course(7, B053ExchangeChoice::WoodForTwoFood, &mut supply)
                .is_err()
        );
    }

    #[test]
    fn c084_and_d167_breed_outside_breeding_phase_and_enforce_preconditions() {
        let mut supply = Supply {
            grain: 1,
            ..Supply::default()
        };
        assert!(apply_c084_perennial_rye(8, &mut supply, Animal::Cattle, 1, 2).is_err());
        let c084 = apply_c084_perennial_rye(8, &mut supply, Animal::Cattle, 2, 1).unwrap();
        assert_eq!(c084.offspring_gained, 1);
        assert!(!c084.counts_as_breeding_phase);
        assert_eq!(supply.grain, 0);

        assert_eq!(apply_d167_pure_breeder_on_play(&mut supply), 1);
        assert_eq!(supply.wood, 1);

        let d167 = apply_d167_pure_breeder_round_end(10, Animal::Sheep, 3, 1).unwrap();
        assert_eq!(d167.offspring_gained, 1);
        assert!(!d167.counts_as_breeding_phase);
        assert!(apply_d167_pure_breeder_round_end(10, Animal::Sheep, 3, 0).is_err());
        assert!(apply_d167_pure_breeder_round_end(11, Animal::Sheep, 3, 1).is_err());
    }

    #[test]
    fn d064_bakes_with_builtin_two_food_rate_on_non_harvest_rounds() {
        let mut supply = Supply {
            grain: 3,
            ..Supply::default()
        };
        let out = apply_d064_baking_course(12, 2, None, &mut supply).unwrap();
        assert_eq!(
            out,
            D064BakingCourseOutcome {
                grain_baked: 2,
                food_gained: 4,
            }
        );
        assert_eq!(supply.grain, 1);
        assert_eq!(supply.food, 4);
        assert!(apply_d064_baking_course(14, 1, None, &mut supply).is_err());
    }
}

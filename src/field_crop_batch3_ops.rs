//! Field-crop batch-3 card operations foundation (Kanban task `t_62a1e802`):
//! C108 (skip next harvest), D070 (Straw Fertilizer), D071 (Replanting),
//! D072 (Stable Fertilizer), and E017 (Leveling Plow).
//!
//! Preserves all `LOG_VERSION=5` hash invariants and parameterizes undecided
//! timing/targeting rules fail-closed.

use crate::model::{Cell, Crop, Good, Supply, Tile};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// One-shot state for C108 (skip the next harvest including feeding).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct C108NextHarvestSkip {
    pub armed: bool,
}

impl C108NextHarvestSkip {
    /// Arms the skip when C108 is played.
    pub fn arm(&mut self) {
        self.armed = true;
    }

    /// Consumes the skip at the next harvest. Returns `true` if the harvest
    /// (field, feeding, and breeding phases) should be skipped.
    pub fn consume_on_harvest(&mut self) -> bool {
        if self.armed {
            self.armed = false;
            true
        } else {
            false
        }
    }
}

/// Fail-closed timing policy for D071 (Replanting), whose `after_harvest` window
/// is tracked as `needs_resolution` in card specs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum D071ReplantPolicy {
    /// Allowed only immediately after the field-harvest phase on fields left with 1 crop.
    AfterFieldHarvestOnly,
    /// Allowed at any free-action window for a field left with 1 crop after harvest.
    AnytimeAfterHarvest,
}

/// Fail-closed targeting policy for D072 (Stable Fertilizer) extra harvests.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum D072TargetPolicy {
    /// Each extra harvest must target a distinct planted field.
    DistinctFieldsOnly,
    /// Multiple extra harvests may target the same field while crops remain.
    AllowSameFieldMultiple,
}

/// Before harvest, make a single payment for one increment on each selected
/// planted field. Validate the whole selection before taking the payment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaidCropAddition {
    pub cost_good: Good,
    pub cost_amount: u32,
    pub crop: Crop,
    pub amount_per_field: u8,
    pub max_fields: u8,
}

pub const STRAW_FERTILIZER: PaidCropAddition = PaidCropAddition {
    cost_good: Good::Grain,
    cost_amount: 1,
    crop: Crop::Vegetable,
    amount_per_field: 1,
    max_fields: 2,
};

impl PaidCropAddition {
    pub(crate) fn validate_targets(self, fields: &[usize], size: usize) -> Result<(), String> {
        if fields.is_empty() || fields.len() > usize::from(self.max_fields) {
            return Err(format!("expected 1 to {} planted fields", self.max_fields));
        }
        let mut seen = BTreeSet::new();
        for &idx in fields {
            if idx >= size || !seen.insert(idx) {
                return Err(format!("invalid or duplicate field {idx}"));
            }
        }
        Ok(())
    }

    pub(crate) fn apply(
        self,
        farm: &mut [Cell],
        supply: &mut Supply,
        fields: &[usize],
    ) -> Result<usize, String> {
        self.validate_targets(fields, farm.len())?;
        // Keep payment provisional until the same atomic addition used by
        // farm geometry has checked every selected crop and stack size.
        let mut paid = supply.clone();
        paid.pay(self.cost_good, self.cost_amount)?;
        crate::farm_geometry::add_crop_to_matching_cells(
            farm,
            fields,
            self.crop,
            self.amount_per_field,
        )?;
        *supply = paid;
        Ok(fields.len())
    }
}

/// D070 わら肥料: pay 1 grain from supply for one vegetable on each
/// selected field before the regular field harvest.
pub fn apply_d070_straw_fertilizer(
    farm: &mut [Cell],
    supply: &mut Supply,
    veg_field_indices: &[usize],
) -> Result<usize, String> {
    STRAW_FERTILIZER.apply(farm, supply, veg_field_indices)
}

/// D071 植え替え (Replanting):
/// On a field that has exactly 1 crop remaining after harvest, discards that
/// 1 crop and immediately sows `new_crop` from `supply` onto the same field
/// (`Grain` -> 3 on field, `Vegetable` -> 2 on field).
pub fn apply_d071_replanting(
    farm: &mut [Cell],
    supply: &mut Supply,
    cell_index: usize,
    new_crop: Crop,
    is_after_field_harvest: bool,
    policy: D071ReplantPolicy,
) -> Result<u8, String> {
    if policy == D071ReplantPolicy::AfterFieldHarvestOnly && !is_after_field_harvest {
        return Err(
            "D071 restricted to immediately after field harvest under AfterFieldHarvestOnly policy"
                .to_string(),
        );
    }
    let cell = farm
        .get(cell_index)
        .ok_or_else(|| format!("cell_index {cell_index} out of bounds"))?;
    match cell.tile {
        Tile::Field {
            crop: Some(_),
            remaining: 1,
        } => {}
        _ => {
            return Err(format!(
                "cell {cell_index} must be a field with exactly 1 crop remaining"
            ));
        }
    }

    let (cost_good, planted_count) = match new_crop {
        Crop::Wood => return Err("wood requires a card field".into()),
        Crop::Grain => (Good::Grain, 3_u8),
        Crop::Vegetable => (Good::Vegetable, 2_u8),
    };
    supply.pay(cost_good, 1)?;
    farm[cell_index].tile = Tile::Field {
        crop: Some(new_crop),
        remaining: planted_count,
    };
    Ok(planted_count)
}

/// Counts unfenced stables on `farm` (stables not inside a `Tile::Pasture`).
pub fn count_unfenced_stables(farm: &[Cell]) -> usize {
    farm.iter()
        .filter(|cell| cell.stable && !matches!(cell.tile, Tile::Pasture { .. }))
        .count()
}

/// D072 厩舎肥料 (Stable Fertilizer):
/// During the field-harvest phase, harvests up to `count_unfenced_stables(farm)`
/// additional crops from `target_field_indices` into `supply`.
pub fn apply_d072_stable_fertilizer(
    farm: &mut [Cell],
    supply: &mut Supply,
    target_field_indices: &[usize],
    policy: D072TargetPolicy,
) -> Result<Vec<Crop>, String> {
    let max_extra = count_unfenced_stables(farm);
    if target_field_indices.len() > max_extra {
        return Err(format!(
            "D072 allows at most {max_extra} extra harvest(s) for unfenced stables (got {})",
            target_field_indices.len()
        ));
    }
    if policy == D072TargetPolicy::DistinctFieldsOnly {
        let mut seen = BTreeSet::new();
        for &idx in target_field_indices {
            if !seen.insert(idx) {
                return Err(format!(
                    "D072 DistinctFieldsOnly rejects duplicate cell {idx}"
                ));
            }
        }
    }

    // Validate all targets on a dry-run count before mutating farm/supply.
    let mut planned = std::collections::BTreeMap::<usize, u8>::new();
    for &idx in target_field_indices {
        let count = planned.entry(idx).or_insert(0);
        *count += 1;
        let cell = farm
            .get(idx)
            .ok_or_else(|| format!("cell_index {idx} out of bounds"))?;
        match cell.tile {
            Tile::Field {
                crop: Some(_),
                remaining,
            } if remaining >= *count => {}
            _ => {
                return Err(format!(
                    "cell {idx} lacks enough crops for {} extra harvest(s)",
                    *count
                ));
            }
        }
    }

    let mut gained = Vec::with_capacity(target_field_indices.len());
    for &idx in target_field_indices {
        if let Tile::Field {
            crop: slot_crop,
            remaining,
        } = &mut farm[idx].tile
        {
            let crop = slot_crop.ok_or_else(|| format!("cell {idx} unexpectedly empty"))?;
            *remaining -= 1;
            if *remaining == 0 {
                *slot_crop = None;
            }
            match crop {
                Crop::Wood => supply.wood += 1,
                Crop::Grain => supply.grain += 1,
                Crop::Vegetable => supply.vegetable += 1,
            }
            gained.push(crop);
        }
    }
    Ok(gained)
}

/// E017 地ならし鋤 (Leveling Plow):
/// Returns the number of fields plowed when using Farmland or Cultivation (2 instead of 1).
pub const fn e017_plow_field_count() -> usize {
    2
}

/// E017 地ならし鋤 (Leveling Plow):
/// Returns the number of crop tokens placed on a newly sown field (1 fewer than standard:
/// Grain -> 2, Vegetable -> 1).
pub const fn e017_sow_crop_count(crop: Crop) -> u8 {
    match crop {
        Crop::Grain | Crop::Wood => 2,
        Crop::Vegetable => 1,
    }
}

/// Applies E017 sowing onto an empty field `cell_index`, paying 1 seed from `supply`.
pub fn apply_e017_reduced_sow(
    farm: &mut [Cell],
    supply: &mut Supply,
    cell_index: usize,
    crop: Crop,
) -> Result<u8, String> {
    let cell = farm
        .get(cell_index)
        .ok_or_else(|| format!("cell_index {cell_index} out of bounds"))?;
    match cell.tile {
        Tile::Field {
            crop: None,
            remaining: 0,
        } => {}
        _ => return Err(format!("cell {cell_index} must be an empty field")),
    }
    let cost_good = match crop {
        Crop::Wood => return Err("wood requires a card field".into()),
        Crop::Grain => Good::Grain,
        Crop::Vegetable => Good::Vegetable,
    };
    supply.pay(cost_good, 1)?;
    let placed = e017_sow_crop_count(crop);
    farm[cell_index].tile = Tile::Field {
        crop: Some(crop),
        remaining: placed,
    };
    Ok(placed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_farm() -> Vec<Cell> {
        vec![Cell::default(); 15]
    }

    fn set_field(farm: &mut [Cell], idx: usize, crop: Option<Crop>, remaining: u8) {
        farm[idx].tile = Tile::Field { crop, remaining };
    }

    #[test]
    fn c108_skips_only_next_harvest_once() {
        let mut skip = C108NextHarvestSkip::default();
        assert!(!skip.consume_on_harvest());
        skip.arm();
        assert!(skip.consume_on_harvest());
        assert!(!skip.consume_on_harvest());
    }

    #[test]
    fn d070_overflow_on_second_target_leaves_payment_and_first_field_untouched() {
        let mut farm = empty_farm();
        set_field(&mut farm, 1, Some(Crop::Vegetable), 1);
        set_field(&mut farm, 2, Some(Crop::Vegetable), u8::MAX);
        let before = farm.clone();
        let mut supply = Supply {
            grain: 1,
            ..Supply::default()
        };
        assert!(apply_d070_straw_fertilizer(&mut farm, &mut supply, &[1, 2]).is_err());
        assert_eq!(supply.grain, 1);
        assert_eq!(farm, before);
    }

    #[test]
    fn d070_pays_one_grain_to_add_vegetable_to_up_to_two_fields() {
        let mut farm = empty_farm();
        set_field(&mut farm, 1, Some(Crop::Vegetable), 1);
        set_field(&mut farm, 2, Some(Crop::Vegetable), 2);
        let mut supply = Supply {
            grain: 1,
            ..Supply::default()
        };

        assert!(apply_d070_straw_fertilizer(&mut farm, &mut supply, &[1, 1]).is_err());
        assert_eq!(
            apply_d070_straw_fertilizer(&mut farm, &mut supply, &[1, 2]).unwrap(),
            2
        );
        assert_eq!(supply.grain, 0);
        assert_eq!(
            farm[1].tile,
            Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 2
            }
        );
        assert_eq!(
            farm[2].tile,
            Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 3
            }
        );
    }

    #[test]
    fn d071_discards_single_remaining_crop_and_sows_new_crop() {
        let mut farm = empty_farm();
        set_field(&mut farm, 1, Some(Crop::Grain), 1);
        set_field(&mut farm, 2, Some(Crop::Grain), 2);
        let mut supply = Supply {
            vegetable: 1,
            ..Supply::default()
        };

        assert!(apply_d071_replanting(
            &mut farm,
            &mut supply,
            2,
            Crop::Vegetable,
            true,
            D071ReplantPolicy::AfterFieldHarvestOnly
        )
        .is_err());
        assert!(apply_d071_replanting(
            &mut farm,
            &mut supply,
            1,
            Crop::Vegetable,
            false,
            D071ReplantPolicy::AfterFieldHarvestOnly
        )
        .is_err());

        let placed = apply_d071_replanting(
            &mut farm,
            &mut supply,
            1,
            Crop::Vegetable,
            true,
            D071ReplantPolicy::AfterFieldHarvestOnly,
        )
        .unwrap();
        assert_eq!(placed, 2);
        assert_eq!(supply.vegetable, 0);
        assert_eq!(
            farm[1].tile,
            Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 2
            }
        );
    }

    // D071 edge cases beyond the vegetable success path: a grain seed grows
    // into the sow yield of 3, a field without a standing crop is rejected,
    // and a seed the supply cannot pay is rejected without mutating state.
    #[test]
    fn d071_grain_seed_yield_and_invalid_target_or_seed_rejection() {
        // A grain seed grows into a stack of 3, paid from the supply.
        let mut farm = empty_farm();
        set_field(&mut farm, 1, Some(Crop::Vegetable), 1);
        let mut supply = Supply {
            grain: 1,
            ..Supply::default()
        };
        assert_eq!(
            apply_d071_replanting(
                &mut farm,
                &mut supply,
                1,
                Crop::Grain,
                true,
                D071ReplantPolicy::AfterFieldHarvestOnly,
            )
            .unwrap(),
            3
        );
        assert_eq!(supply.grain, 0);
        assert_eq!(
            farm[1].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 3
            }
        );

        // A field that holds no standing crop (already replanted or empty)
        // is not the "exactly 1 good remaining" state.
        let mut farm = empty_farm();
        set_field(&mut farm, 1, None, 0);
        let mut supply = Supply {
            grain: 1,
            ..Supply::default()
        };
        assert!(apply_d071_replanting(
            &mut farm,
            &mut supply,
            1,
            Crop::Grain,
            true,
            D071ReplantPolicy::AfterFieldHarvestOnly
        )
        .is_err());

        // Without a seed in the supply the sow cannot be paid: the replant
        // fails and leaves the standing good untouched.
        let mut farm = empty_farm();
        set_field(&mut farm, 1, Some(Crop::Grain), 1);
        let mut supply = Supply::default();
        assert!(apply_d071_replanting(
            &mut farm,
            &mut supply,
            1,
            Crop::Grain,
            true,
            D071ReplantPolicy::AfterFieldHarvestOnly
        )
        .is_err());
        assert_eq!(
            farm[1].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 1
            }
        );
    }

    #[test]
    fn d072_grants_extra_harvest_per_unfenced_stable_only() {
        let mut farm = empty_farm();
        farm[3].stable = true; // unfenced stable #1
        farm[4].stable = true; // unfenced stable #2
        farm[6].tile = Tile::Pasture { id: 1 };
        farm[6].stable = true; // fenced stable (must NOT count)
        set_field(&mut farm, 1, Some(Crop::Grain), 2);
        set_field(&mut farm, 2, Some(Crop::Vegetable), 1);
        let mut supply = Supply::default();

        assert_eq!(count_unfenced_stables(&farm), 2);
        assert!(apply_d072_stable_fertilizer(
            &mut farm,
            &mut supply,
            &[1, 1],
            D072TargetPolicy::DistinctFieldsOnly
        )
        .is_err());
        let gained = apply_d072_stable_fertilizer(
            &mut farm,
            &mut supply,
            &[1, 2],
            D072TargetPolicy::DistinctFieldsOnly,
        )
        .unwrap();
        assert_eq!(gained, vec![Crop::Grain, Crop::Vegetable]);
        assert_eq!(supply.grain, 1);
        assert_eq!(supply.vegetable, 1);
    }

    #[test]
    fn e017_plows_two_fields_and_sows_one_fewer_crop() {
        assert_eq!(e017_plow_field_count(), 2);
        let mut farm = empty_farm();
        set_field(&mut farm, 1, None, 0);
        set_field(&mut farm, 2, None, 0);
        let mut supply = Supply {
            grain: 1,
            vegetable: 1,
            ..Supply::default()
        };
        assert_eq!(
            apply_e017_reduced_sow(&mut farm, &mut supply, 1, Crop::Grain).unwrap(),
            2
        );
        assert_eq!(
            apply_e017_reduced_sow(&mut farm, &mut supply, 2, Crop::Vegetable).unwrap(),
            1
        );
        assert_eq!(supply.grain, 0);
        assert_eq!(supply.vegetable, 0);
    }
}

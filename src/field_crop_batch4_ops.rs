//! Field-crop batch-4 card operations foundation (Kanban task `t_2e8ff4c1`):
//! E025 (owner-only immediate field harvest), E058 (exclusive harvest skip
//! for food), E073 (single-field full harvest), and E112 (grain stays on field
//! and is gained from supply on grain harvest).
//!
//! Preserves all `LOG_VERSION=5` hash invariants and keeps unit behavior deterministic.

use crate::model::{Cell, Crop, Supply, Tile};
use serde::{Deserialize, Serialize};

/// Outcome of executing E025 (owner-only immediate field-harvest phase, no improvement action).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct E025Outcome {
    pub harvested_grain: u32,
    pub harvested_vegetable: u32,
}

/// Exclusive choice at harvest start for E058.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum E058HarvestChoice {
    /// Proceed with normal field and breeding phases (no bonus food).
    NormalHarvest,
    /// Skip both field and breeding phases (feeding still applies) and gain +1 food.
    SkipFieldAndBreedingForFood,
}

/// Result of resolving E058 at harvest start.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct E058Outcome {
    pub skip_field_phase: bool,
    pub skip_breeding_phase: bool,
    pub food_gained: u32,
}

/// Result of executing E073 (harvest all remaining crops from exactly 1 chosen field).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct E073Outcome {
    pub cell_index: usize,
    pub crop: Crop,
    pub harvested_count: u8,
}

/// E025: Immediately executes a field-harvest phase on the owner's farm only
/// (1 crop per planted field, no follow-up improvement action).
pub fn apply_e025_owner_field_harvest(farm: &mut [Cell], supply: &mut Supply) -> E025Outcome {
    let mut harvested_grain = 0;
    let mut harvested_vegetable = 0;

    for cell in farm.iter_mut() {
        if let Tile::Field {
            crop: slot_crop,
            remaining,
        } = &mut cell.tile
        {
            if let Some(crop) = *slot_crop {
                if *remaining > 0 {
                    *remaining -= 1;
                    if *remaining == 0 {
                        *slot_crop = None;
                    }
                    match crop {
                        Crop::Wood => continue,
                        Crop::Grain => {
                            supply.grain += 1;
                            harvested_grain += 1;
                        }
                        Crop::Vegetable => {
                            supply.vegetable += 1;
                            harvested_vegetable += 1;
                        }
                    }
                }
            }
        }
    }

    E025Outcome {
        harvested_grain,
        harvested_vegetable,
    }
}

/// E058: At harvest start, exclusively choose either normal harvest or skipping
/// both the field and breeding phases to gain +1 food.
pub fn apply_e058_harvest_choice(choice: E058HarvestChoice, supply: &mut Supply) -> E058Outcome {
    match choice {
        E058HarvestChoice::NormalHarvest => E058Outcome {
            skip_field_phase: false,
            skip_breeding_phase: false,
            food_gained: 0,
        },
        E058HarvestChoice::SkipFieldAndBreedingForFood => {
            supply.food += 1;
            E058Outcome {
                skip_field_phase: true,
                skip_breeding_phase: true,
                food_gained: 1,
            }
        }
    }
}

/// E073: Deterministically harvests all remaining crop tokens from exactly one
/// chosen planted field `cell_index` into `supply`.
///
/// カードプレイ時の木1コスト（play.cost）はカード定義・プレイ経路
///（`band_*.rs` / エンジン、後続PR）で処理し、本関数は収穫効果の操作のみを担う。
pub fn apply_e073_full_single_field_harvest(
    farm: &mut [Cell],
    supply: &mut Supply,
    cell_index: usize,
) -> Result<E073Outcome, String> {
    let cell = farm
        .get_mut(cell_index)
        .ok_or_else(|| format!("cell_index {cell_index} out of bounds"))?;
    match &mut cell.tile {
        Tile::Field {
            crop: slot_crop,
            remaining,
        } => {
            let crop = slot_crop
                .ok_or_else(|| format!("field {cell_index} is empty (no crop to harvest)"))?;
            if *remaining == 0 {
                return Err(format!("field {cell_index} has 0 remaining crops"));
            }
            let harvested_count = *remaining;
            *remaining = 0;
            *slot_crop = None;
            match crop {
                Crop::Wood => supply.wood += u32::from(harvested_count),
                Crop::Grain => supply.grain += u32::from(harvested_count),
                Crop::Vegetable => supply.vegetable += u32::from(harvested_count),
            }
            Ok(E073Outcome {
                cell_index,
                crop,
                harvested_count,
            })
        }
        _ => Err(format!("cell {cell_index} is not a field")),
    }
}

/// E112: When harvesting from a grain field, the grain token stays on the field
/// and +1 grain is gained from the general supply instead. Does not trigger on
/// vegetable fields.
///
/// Applies only to the fields listed in `selected_field_indices`; every other
/// field (including unselected grain fields and vegetable fields) is left
/// untouched. This matches the BGA per-grain-field granularity, where the owner
/// independently chooses any subset of their grain fields during the field
/// phase. The card-play cost/prerequisite is handled by the card-definition /
/// play path, not by this effect operation.
///
/// Returns the number of selected grain fields that were granted supply grain.
pub fn apply_e112_grain_retain_harvest(
    farm: &[Cell],
    supply: &mut Supply,
    selected_field_indices: &[usize],
) -> Result<u32, String> {
    // 境界チェックを先行し、部分適用を避ける。
    for &cell_index in selected_field_indices {
        farm.get(cell_index)
            .ok_or_else(|| format!("cell_index {cell_index} out of bounds"))?;
    }
    let mut granted = 0u32;
    for &cell_index in selected_field_indices {
        if let Tile::Field {
            crop: Some(Crop::Grain),
            remaining,
        } = farm[cell_index].tile
        {
            if remaining >= 1 {
                supply.grain += 1;
                granted += 1;
            }
        }
    }
    Ok(granted)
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
    fn e025_harvests_only_owners_planted_fields() {
        let mut farm = empty_farm();
        set_field(&mut farm, 1, Some(Crop::Grain), 1);
        set_field(&mut farm, 2, Some(Crop::Vegetable), 2);
        set_field(&mut farm, 3, None, 0);
        let mut supply = Supply::default();

        let out = apply_e025_owner_field_harvest(&mut farm, &mut supply);
        assert_eq!(out.harvested_grain, 1);
        assert_eq!(out.harvested_vegetable, 1);
        assert_eq!(supply.grain, 1);
        assert_eq!(supply.vegetable, 1);
        assert_eq!(
            farm[1].tile,
            Tile::Field {
                crop: None,
                remaining: 0
            }
        );
        assert_eq!(
            farm[2].tile,
            Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 1
            }
        );
    }

    #[test]
    fn e058_exclusive_choice_skips_field_and_breeding_for_one_food() {
        let mut supply = Supply::default();
        let normal = apply_e058_harvest_choice(E058HarvestChoice::NormalHarvest, &mut supply);
        assert!(!normal.skip_field_phase);
        assert!(!normal.skip_breeding_phase);
        assert_eq!(supply.food, 0);

        let skipped =
            apply_e058_harvest_choice(E058HarvestChoice::SkipFieldAndBreedingForFood, &mut supply);
        assert!(skipped.skip_field_phase);
        assert!(skipped.skip_breeding_phase);
        assert_eq!(skipped.food_gained, 1);
        assert_eq!(supply.food, 1);
    }

    #[test]
    fn e073_harvests_all_remaining_from_single_chosen_field() {
        let mut farm = empty_farm();
        set_field(&mut farm, 1, Some(Crop::Grain), 3);
        set_field(&mut farm, 2, Some(Crop::Vegetable), 2);
        let mut supply = Supply::default();

        assert!(apply_e073_full_single_field_harvest(&mut farm, &mut supply, 5).is_err());
        let out = apply_e073_full_single_field_harvest(&mut farm, &mut supply, 1).unwrap();
        assert_eq!(out.crop, Crop::Grain);
        assert_eq!(out.harvested_count, 3);
        assert_eq!(supply.grain, 3);
        assert_eq!(
            farm[1].tile,
            Tile::Field {
                crop: None,
                remaining: 0
            }
        );
        // Untouched second field remains intact.
        assert_eq!(
            farm[2].tile,
            Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 2
            }
        );
    }

    #[test]
    fn e112_grants_supply_grain_per_selected_grain_field_keeping_stack() {
        let mut farm = empty_farm();
        set_field(&mut farm, 1, Some(Crop::Grain), 2);
        set_field(&mut farm, 2, Some(Crop::Grain), 3);
        set_field(&mut farm, 3, Some(Crop::Vegetable), 2);
        let mut supply = Supply::default();

        // 2つの小麦畑を選択：それぞれ供給から1獲得、畑のスタックは維持
        let granted = apply_e112_grain_retain_harvest(&farm, &mut supply, &[1, 2]).unwrap();
        assert_eq!(granted, 2);
        assert_eq!(supply.grain, 2);
        assert_eq!(supply.vegetable, 0);
        assert_eq!(
            farm[1].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 2
            }
        );
        assert_eq!(
            farm[2].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 3
            }
        );
    }

    #[test]
    fn e112_applies_only_to_selected_fields_not_all_grain_fields() {
        let mut farm = empty_farm();
        set_field(&mut farm, 1, Some(Crop::Grain), 1);
        set_field(&mut farm, 2, Some(Crop::Grain), 1);
        set_field(&mut farm, 3, Some(Crop::Grain), 1);
        let mut supply = Supply::default();

        // 3畑中1畑だけ選択 → 獲得は1件のみ、未選択の2畑は変更なし
        let granted = apply_e112_grain_retain_harvest(&farm, &mut supply, &[1]).unwrap();
        assert_eq!(granted, 1);
        assert_eq!(supply.grain, 1);
        assert_eq!(
            farm[1].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 1
            }
        );
        assert_eq!(
            farm[2].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 1
            }
        );
        assert_eq!(
            farm[3].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 1
            }
        );
    }

    #[test]
    fn e112_not_triggered_on_vegetable_or_empty_field() {
        let mut farm = empty_farm();
        set_field(&mut farm, 1, Some(Crop::Vegetable), 2);
        set_field(&mut farm, 2, None, 0);
        let mut supply = Supply::default();

        let granted = apply_e112_grain_retain_harvest(&farm, &mut supply, &[1, 2]).unwrap();
        assert_eq!(granted, 0);
        assert_eq!(supply.grain, 0);
        assert_eq!(supply.vegetable, 0);
    }

    #[test]
    fn e112_out_of_bounds_field_errors_without_partial_application() {
        let mut farm = empty_farm();
        set_field(&mut farm, 1, Some(Crop::Grain), 1);
        let mut supply = Supply::default();

        assert!(apply_e112_grain_retain_harvest(&farm, &mut supply, &[1, 99]).is_err());
        // 境界外のため何も適用されない
        assert_eq!(supply.grain, 0);
    }
}

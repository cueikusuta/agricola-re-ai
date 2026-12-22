//! Field-crop batch-2 card operations foundation (Kanban task `t_81e7048a`):
//! A113 (Heretic Teacher / two-layer under-crop field), B165 (Game Catcher),
//! C018 (Turnplow), C069 (Land Consolidation), and C072 (Harvest Festival Plan).
//!
//! Keeps `LOG_VERSION=5` hash structs untouched by storing A113 under-crop
//! overlays externally in `UnderCropFieldOverlay`.

use crate::model::{Cell, Crop, Supply, Tile};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Fail-closed timing policy for anytime free-action cards (`C018`, `C069`)
/// whose exact trigger window is tracked as `needs_resolution` in card specs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AnytimeFieldActionPolicy {
    /// Allowed only during the owner's own turn.
    OwnTurnOnly,
    /// Allowed at any free-action window.
    AnytimeFreeAction,
}

/// Overlay tracking vegetable tokens placed underneath grain on two-layer fields
/// (A113 異端教師). Maps `cell_index -> vegetable_count`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnderCropFieldOverlay {
    pub under_vegetables: BTreeMap<usize, u8>,
}

/// Outcome of executing C072 (Harvest Festival Plan).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct C072Outcome {
    pub harvested_grain: u32,
    pub harvested_vegetable: u32,
    pub promoted_under_crop_cells: Vec<usize>,
    pub grant_improvement_action: bool,
}

impl UnderCropFieldOverlay {
    /// Returns `true` when no under-crop vegetables are recorded.
    pub fn is_empty(&self) -> bool {
        self.under_vegetables.is_empty()
    }

    pub(crate) fn after_last_crop(&mut self, index: usize) -> Tile {
        let count = self.under_vegetables.remove(&index).unwrap_or_default();
        Tile::Field {
            crop: (count > 0).then_some(Crop::Vegetable),
            remaining: count,
        }
    }

    /// Returns the number of under-crop vegetables placed beneath `cell_index`.
    pub fn get(&self, cell_index: usize) -> u8 {
        self.under_vegetables.get(&cell_index).copied().unwrap_or(0)
    }

    /// A113 異端教師 (Heretic Teacher):
    /// Whenever the owner uses a Lesson space, places 1 vegetable underneath each
    /// field holding `Crop::Grain` with `remaining >= 3` that does not already
    /// hold an under-crop vegetable. Returns updated cell indices.
    pub fn apply_a113_on_lesson(&mut self, farm: &[Cell]) -> Vec<usize> {
        let mut updated = Vec::new();
        for (idx, cell) in farm.iter().enumerate() {
            if let Tile::Field {
                crop: Some(Crop::Grain),
                remaining,
            } = cell.tile
            {
                if remaining >= 3 && self.get(idx) == 0 {
                    self.under_vegetables.insert(idx, 1);
                    updated.push(idx);
                }
            }
        }
        updated
    }

    /// Harvests 1 token from `cell_index` honoring A113 two-layer harvest order:
    /// top grain is harvested first; once top grain reaches 0, any under-crop
    /// vegetables are promoted onto the field as `Crop::Vegetable`.
    ///
    /// Returns `Ok(Some((crop_gained, promoted_now)))`, or `Ok(None)` if empty.
    pub fn harvest_one_with_promotion(
        &mut self,
        farm: &mut [Cell],
        supply: &mut Supply,
        cell_index: usize,
    ) -> Result<Option<(Crop, bool)>, String> {
        let cell = farm
            .get_mut(cell_index)
            .ok_or_else(|| format!("cell_index {cell_index} out of bounds"))?;
        match &mut cell.tile {
            Tile::Field {
                crop: slot_crop,
                remaining,
            } => {
                let Some(crop) = *slot_crop else {
                    return Ok(None);
                };
                if *remaining == 0 {
                    *slot_crop = None;
                    return Ok(None);
                }
                *remaining -= 1;
                match crop {
                    Crop::Grain => supply.grain += 1,
                    Crop::Vegetable => supply.vegetable += 1,
                }
                let mut promoted = false;
                if *remaining == 0 {
                    if let Some(under_veg) = self.under_vegetables.remove(&cell_index) {
                        if under_veg > 0 {
                            *slot_crop = Some(Crop::Vegetable);
                            *remaining = under_veg;
                            promoted = true;
                        } else {
                            *slot_crop = None;
                        }
                    } else {
                        *slot_crop = None;
                    }
                }
                Ok(Some((crop, promoted)))
            }
            _ => Err(format!("cell {cell_index} is not a field")),
        }
    }
}

/// B165 獲物調達人 (Game Catcher):
/// Immediately before each harvest, discard 1 grain each from 1, 3, or 4 distinct
/// grain fields to gain 1, 2, or 3 boar respectively.
/// Returns the number of boar gained.
pub fn apply_b165_game_catcher(
    farm: &mut [Cell],
    grain_field_indices: &[usize],
) -> Result<u32, String> {
    let boar_gained = match grain_field_indices.len() {
        1 => 1,
        3 => 2,
        4 => 3,
        n => {
            return Err(format!(
                "B165 requires discarding grain from 1, 3, or 4 distinct fields (got {n})"
            ));
        }
    };

    let mut seen = BTreeSet::new();
    for &idx in grain_field_indices {
        if !seen.insert(idx) {
            return Err(format!(
                "B165 requires distinct fields (duplicate cell {idx})"
            ));
        }
        let cell = farm
            .get(idx)
            .ok_or_else(|| format!("cell_index {idx} out of bounds"))?;
        match cell.tile {
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining,
            } if remaining >= 1 => {}
            _ => return Err(format!("cell {idx} is not a planted grain field")),
        }
    }

    for &idx in grain_field_indices {
        if let Tile::Field {
            crop: slot_crop,
            remaining,
        } = &mut farm[idx].tile
        {
            *remaining -= 1;
            if *remaining == 0 {
                *slot_crop = None;
            }
        }
    }
    Ok(boar_gained)
}

/// C018 回転鋤 (Turnplow):
/// If the player has at least 3 planted fields, discards all crop tokens from
/// `clear_field_index` and plows empty farm cell `plow_cell_index`.
pub fn apply_c018_turnplow(
    farm: &mut [Cell],
    clear_field_index: usize,
    plow_cell_index: usize,
    is_own_turn: bool,
    policy: AnytimeFieldActionPolicy,
) -> Result<(Crop, u8), String> {
    if policy == AnytimeFieldActionPolicy::OwnTurnOnly && !is_own_turn {
        return Err("C018 restricted to own turn under OwnTurnOnly policy".to_string());
    }
    let planted_count = farm
        .iter()
        .filter(|c| {
            matches!(
                c.tile,
                Tile::Field {
                    crop: Some(_),
                    remaining
                } if remaining >= 1
            )
        })
        .count();
    if planted_count < 3 {
        return Err(format!(
            "C018 requires at least 3 planted fields (have {planted_count})"
        ));
    }

    let discarded = match farm
        .get(clear_field_index)
        .ok_or_else(|| format!("clear_field_index {clear_field_index} out of bounds"))?
        .tile
    {
        Tile::Field {
            crop: Some(c),
            remaining,
        } if remaining >= 1 => (c, remaining),
        _ => return Err(format!("cell {clear_field_index} is not a planted field")),
    };

    let target = farm
        .get(plow_cell_index)
        .ok_or_else(|| format!("plow_cell_index {plow_cell_index} out of bounds"))?;
    if target.tile != Tile::Empty || target.stable {
        return Err(format!(
            "cell {plow_cell_index} must be an empty unbuilt farm space"
        ));
    }

    farm[clear_field_index].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    farm[plow_cell_index].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    Ok(discarded)
}

/// C069 区画整理 (Land Consolidation):
/// Replaces exactly 3 grain on a single field with 1 vegetable.
pub fn apply_c069_land_consolidation(
    farm: &mut [Cell],
    cell_index: usize,
    is_own_turn: bool,
    policy: AnytimeFieldActionPolicy,
) -> Result<(), String> {
    if policy == AnytimeFieldActionPolicy::OwnTurnOnly && !is_own_turn {
        return Err("C069 restricted to own turn under OwnTurnOnly policy".to_string());
    }
    let cell = farm
        .get_mut(cell_index)
        .ok_or_else(|| format!("cell_index {cell_index} out of bounds"))?;
    match &mut cell.tile {
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3,
        } => {
            cell.tile = Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 1,
            };
            Ok(())
        }
        _ => Err(format!(
            "cell {cell_index} must be a field with exactly 3 grain"
        )),
    }
}

/// C072 収穫祭計画 (Harvest Festival Plan):
/// On play, immediately executes a field-harvest phase across all planted fields
/// on `farm` (honoring any A113 under-crop promotions) and signals a follow-up
/// Major or Minor Improvement action.
pub fn apply_c072_harvest_festival_plan(
    farm: &mut [Cell],
    supply: &mut Supply,
    overlay: &mut UnderCropFieldOverlay,
) -> Result<C072Outcome, String> {
    let mut harvested_grain = 0;
    let mut harvested_vegetable = 0;
    let mut promoted_under_crop_cells = Vec::new();

    for idx in 0..farm.len() {
        if !matches!(farm[idx].tile, Tile::Field { .. }) {
            continue;
        }
        if let Some((crop, promoted)) = overlay.harvest_one_with_promotion(farm, supply, idx)? {
            match crop {
                Crop::Grain => harvested_grain += 1,
                Crop::Vegetable => harvested_vegetable += 1,
            }
            if promoted {
                promoted_under_crop_cells.push(idx);
            }
        }
    }

    Ok(C072Outcome {
        harvested_grain,
        harvested_vegetable,
        promoted_under_crop_cells,
        grant_improvement_action: true,
    })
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
    fn a113_places_under_vegetable_and_promotes_after_grain_harvested() {
        let mut farm = empty_farm();
        set_field(&mut farm, 1, Some(Crop::Grain), 3);
        set_field(&mut farm, 2, Some(Crop::Grain), 2);
        set_field(&mut farm, 3, Some(Crop::Vegetable), 3);
        let mut overlay = UnderCropFieldOverlay::default();
        let mut supply = Supply::default();

        assert_eq!(overlay.apply_a113_on_lesson(&farm), vec![1]);
        assert_eq!(overlay.get(1), 1);
        // Second lesson does not stack a second under-vegetable on the same field.
        assert!(overlay.apply_a113_on_lesson(&farm).is_empty());

        assert_eq!(
            overlay
                .harvest_one_with_promotion(&mut farm, &mut supply, 1)
                .unwrap(),
            Some((Crop::Grain, false))
        );
        assert_eq!(
            overlay
                .harvest_one_with_promotion(&mut farm, &mut supply, 1)
                .unwrap(),
            Some((Crop::Grain, false))
        );
        assert_eq!(
            overlay
                .harvest_one_with_promotion(&mut farm, &mut supply, 1)
                .unwrap(),
            Some((Crop::Grain, true))
        );
        assert_eq!(supply.grain, 3);
        assert_eq!(
            farm[1].tile,
            Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 1
            }
        );
        assert_eq!(
            overlay
                .harvest_one_with_promotion(&mut farm, &mut supply, 1)
                .unwrap(),
            Some((Crop::Vegetable, false))
        );
        assert_eq!(supply.vegetable, 1);
        assert_eq!(
            farm[1].tile,
            Tile::Field {
                crop: None,
                remaining: 0
            }
        );
    }

    #[test]
    fn b165_enforces_distinct_fields_and_1_3_4_tiers() {
        let mut farm = empty_farm();
        for idx in 1..=4 {
            set_field(&mut farm, idx, Some(Crop::Grain), 2);
        }
        assert!(apply_b165_game_catcher(&mut farm, &[1, 2]).is_err());
        assert!(apply_b165_game_catcher(&mut farm, &[1, 1, 2]).is_err());
        assert_eq!(apply_b165_game_catcher(&mut farm, &[1, 2, 3]).unwrap(), 2);
        assert_eq!(
            apply_b165_game_catcher(&mut farm, &[1, 2, 3, 4]).unwrap(),
            3
        );
        assert_eq!(
            farm[1].tile,
            Tile::Field {
                crop: None,
                remaining: 0
            }
        );
    }

    #[test]
    fn c018_requires_three_planted_fields_and_plows_empty_cell() {
        let mut farm = empty_farm();
        set_field(&mut farm, 1, Some(Crop::Grain), 2);
        set_field(&mut farm, 2, Some(Crop::Vegetable), 1);

        assert!(apply_c018_turnplow(
            &mut farm,
            1,
            5,
            true,
            AnytimeFieldActionPolicy::AnytimeFreeAction
        )
        .is_err());
        set_field(&mut farm, 3, Some(Crop::Grain), 1);
        assert!(apply_c018_turnplow(
            &mut farm,
            1,
            5,
            false,
            AnytimeFieldActionPolicy::OwnTurnOnly
        )
        .is_err());
        let discarded =
            apply_c018_turnplow(&mut farm, 1, 5, true, AnytimeFieldActionPolicy::OwnTurnOnly)
                .unwrap();
        assert_eq!(discarded, (Crop::Grain, 2));
        assert_eq!(
            farm[1].tile,
            Tile::Field {
                crop: None,
                remaining: 0
            }
        );
        assert_eq!(
            farm[5].tile,
            Tile::Field {
                crop: None,
                remaining: 0
            }
        );
    }

    #[test]
    fn c069_replaces_exact_three_grain_with_one_vegetable() {
        let mut farm = empty_farm();
        set_field(&mut farm, 1, Some(Crop::Grain), 2);
        set_field(&mut farm, 2, Some(Crop::Grain), 3);

        assert!(apply_c069_land_consolidation(
            &mut farm,
            1,
            true,
            AnytimeFieldActionPolicy::AnytimeFreeAction
        )
        .is_err());
        apply_c069_land_consolidation(&mut farm, 2, true, AnytimeFieldActionPolicy::OwnTurnOnly)
            .unwrap();
        assert_eq!(
            farm[2].tile,
            Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 1
            }
        );
    }

    #[test]
    fn c072_harvests_all_planted_fields_and_grants_improvement_action() {
        let mut farm = empty_farm();
        set_field(&mut farm, 1, Some(Crop::Grain), 1);
        set_field(&mut farm, 2, Some(Crop::Vegetable), 2);
        let mut overlay = UnderCropFieldOverlay::default();
        overlay.under_vegetables.insert(1, 1);
        let mut supply = Supply::default();

        let out = apply_c072_harvest_festival_plan(&mut farm, &mut supply, &mut overlay).unwrap();
        assert_eq!(out.harvested_grain, 1);
        assert_eq!(out.harvested_vegetable, 1);
        assert_eq!(out.promoted_under_crop_cells, vec![1]);
        assert!(out.grant_improvement_action);
        assert_eq!(supply.grain, 1);
        assert_eq!(supply.vegetable, 1);
        assert_eq!(
            farm[1].tile,
            Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 1
            }
        );
    }
}

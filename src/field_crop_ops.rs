//! Common field-crop manipulation foundation for Agricola: Revised Edition.
//!
//! Provides direct field-crop stack operations (`inspect`, `push`, `pop`, `move`),
//! arbitrary-timing single-field harvest helpers, per-player harvest skip/yield
//! modifiers, and deterministic card helpers for A058, A070, A071, and A072
//! (Kanban task `t_c3b557fd`).

use crate::model::{Cell, Crop, Supply, Tile};
use serde::{Deserialize, Serialize};

/// Agricola Revised Edition harvest rounds (stages 1..=6).
pub const HARVEST_ROUNDS: [u8; 6] = [4, 7, 9, 11, 13, 14];

/// Rounds on which A058 (Asparagus Knife) may trigger in the return-home phase.
pub const A058_ROUNDS: [u8; 3] = [8, 10, 12];

/// Snapshot of a single field cell's crop stack.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldCropSnapshot {
    pub cell_index: usize,
    pub crop: Option<Crop>,
    pub remaining: u8,
}

/// Per-player harvest phase skip flags (used by E058 and harvest-skip cards).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HarvestPhaseSkipFlags {
    pub skip_field_phase: bool,
    pub skip_feeding_phase: bool,
    pub skip_breeding_phase: bool,
}

/// Yield modifiers for harvesting a single field.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldYieldModifier {
    /// Extra units gained from the general supply when harvesting `Crop::Grain`.
    pub extra_grain_from_supply: u8,
    /// When true and harvesting `Crop::Grain`, keep the grain token on the field
    /// and grant 1 grain from supply instead (E112 pattern).
    pub leave_grain_on_field: bool,
    /// When true, harvest all remaining crop tokens from the chosen field at once
    /// (E073 pattern).
    pub harvest_all_remaining: bool,
}

/// Fail-closed timing policy for A071 (Turning Shovel), whose `anytime_free_action`
/// window is tracked as `needs_resolution` in card specs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum A071TimingPolicy {
    /// Allowed during the player's own turn or work phase.
    OwnTurnOnly,
    /// Allowed at any free-action window (including harvest/return-home).
    AnytimeFreeAction,
}

/// Result of applying A058 (Asparagus Knife).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct A058Outcome {
    pub cell_index: usize,
    pub food_gained: u32,
    pub bonus_points_gained: i32,
}

/// Returns `true` if `round` (1..=14) is a harvest round.
pub fn is_harvest_round(round: u8) -> bool {
    HARVEST_ROUNDS.contains(&round)
}

/// Returns `true` if `round` (1..=14) is a valid non-harvest round.
pub fn is_non_harvest_round(round: u8) -> bool {
    (1..=14).contains(&round) && !is_harvest_round(round)
}

/// Inspects all `Tile::Field` cells on `farm` in cell-index order.
pub fn inspect_fields(farm: &[Cell]) -> Vec<FieldCropSnapshot> {
    farm.iter()
        .enumerate()
        .filter_map(|(cell_index, cell)| match cell.tile {
            Tile::Field { crop, remaining } => Some(FieldCropSnapshot {
                cell_index,
                crop,
                remaining,
            }),
            _ => None,
        })
        .collect()
}

/// Pushes `count` crop tokens of type `crop` onto field `cell_index`.
///
/// Rejects non-field cells, `count == 0`, or crop mismatches on already-planted fields.
pub fn push_crop(
    farm: &mut [Cell],
    cell_index: usize,
    crop: Crop,
    count: u8,
) -> Result<u8, String> {
    if count == 0 {
        return Err("push_crop requires count >= 1".to_string());
    }
    let cell = farm
        .get_mut(cell_index)
        .ok_or_else(|| format!("cell_index {cell_index} out of bounds"))?;
    match &mut cell.tile {
        Tile::Field {
            crop: slot_crop,
            remaining,
        } => {
            if let Some(existing) = *slot_crop {
                if existing != crop {
                    return Err(format!(
                        "field {cell_index} holds {existing:?}, cannot push {crop:?}"
                    ));
                }
            } else {
                *slot_crop = Some(crop);
            }
            *remaining = remaining
                .checked_add(count)
                .ok_or_else(|| format!("field {cell_index} crop count overflow"))?;
            Ok(*remaining)
        }
        _ => Err(format!("cell {cell_index} is not a field")),
    }
}

/// Pops `count` crop tokens from field `cell_index`, clearing `crop` to `None`
/// if the field becomes empty.
pub fn pop_crop(farm: &mut [Cell], cell_index: usize, count: u8) -> Result<(Crop, u8), String> {
    if count == 0 {
        return Err("pop_crop requires count >= 1".to_string());
    }
    let cell = farm
        .get_mut(cell_index)
        .ok_or_else(|| format!("cell_index {cell_index} out of bounds"))?;
    match &mut cell.tile {
        Tile::Field {
            crop: slot_crop,
            remaining,
        } => {
            let existing = slot_crop
                .ok_or_else(|| format!("field {cell_index} is empty (no crop planted)"))?;
            if *remaining < count {
                return Err(format!(
                    "field {cell_index} has only {} crop(s), cannot pop {count}",
                    *remaining
                ));
            }
            *remaining -= count;
            if *remaining == 0 {
                *slot_crop = None;
            }
            Ok((existing, *remaining))
        }
        _ => Err(format!("cell {cell_index} is not a field")),
    }
}

/// Moves 1 crop token from a planted field (`remaining >= min_source_remaining`)
/// to an empty field (`crop: None, remaining: 0`).
pub fn move_crop(
    farm: &mut [Cell],
    from_index: usize,
    to_index: usize,
    min_source_remaining: u8,
) -> Result<Crop, String> {
    if from_index == to_index {
        return Err("source and destination field indices must differ".to_string());
    }
    let source_crop = match farm
        .get(from_index)
        .ok_or_else(|| format!("from_index {from_index} out of bounds"))?
        .tile
    {
        Tile::Field {
            crop: Some(c),
            remaining,
        } if remaining >= min_source_remaining => c,
        Tile::Field { remaining, .. } => {
            return Err(format!(
                "source field {from_index} needs at least {min_source_remaining} crop(s), has {remaining}"
            ));
        }
        _ => return Err(format!("source cell {from_index} is not a field")),
    };

    match farm
        .get(to_index)
        .ok_or_else(|| format!("to_index {to_index} out of bounds"))?
        .tile
    {
        Tile::Field {
            crop: None,
            remaining: 0,
        } => {}
        Tile::Field { .. } => {
            return Err(format!("destination field {to_index} is not empty"));
        }
        _ => return Err(format!("destination cell {to_index} is not a field")),
    }

    let _ = pop_crop(farm, from_index, 1)?;
    let _ = push_crop(farm, to_index, source_crop, 1)?;
    Ok(source_crop)
}

/// Executes a single-field harvest phase on `cell_index`, crediting `supply`.
///
/// Returns `Ok(None)` if the field is empty; otherwise returns the harvested
/// `(Crop, total_gained)`.
pub fn harvest_single_field(
    farm: &mut [Cell],
    supply: &mut Supply,
    cell_index: usize,
    modifier: &FieldYieldModifier,
) -> Result<Option<(Crop, u8)>, String> {
    let cell = farm
        .get(cell_index)
        .ok_or_else(|| format!("cell_index {cell_index} out of bounds"))?;
    let (crop, remaining) = match cell.tile {
        Tile::Field {
            crop: Some(c),
            remaining,
        } if remaining > 0 => (c, remaining),
        Tile::Field { .. } => return Ok(None),
        _ => return Err(format!("cell {cell_index} is not a field")),
    };

    let harvested = if modifier.harvest_all_remaining {
        let _ = pop_crop(farm, cell_index, remaining)?;
        remaining
    } else if modifier.leave_grain_on_field && crop == Crop::Grain {
        1
    } else {
        let _ = pop_crop(farm, cell_index, 1)?;
        1
    };

    let extra = if crop == Crop::Grain {
        modifier.extra_grain_from_supply
    } else {
        0
    };
    let total = harvested
        .checked_add(extra)
        .ok_or_else(|| "harvest total overflow".to_string())?;

    match crop {
        Crop::Wood => supply.wood += u32::from(total),
        Crop::Grain => supply.grain += u32::from(total),
        Crop::Vegetable => supply.vegetable += u32::from(total),
    }
    Ok(Some((crop, total)))
}

/// A058 アスパラガスナイフ (Asparagus Knife):
/// In the return-home phase of round 8, 10, or 12, removes 1 vegetable from a
/// planted vegetable field and immediately exchanges it for +3 food and +1 bonus point.
pub fn apply_a058_asparagus_knife(
    round: u8,
    farm: &mut [Cell],
    supply: &mut Supply,
    bonus_points: &mut i32,
    cell_index: usize,
) -> Result<A058Outcome, String> {
    if !A058_ROUNDS.contains(&round) {
        return Err(format!(
            "A058 only triggers in rounds 8, 10, 12 (got {round})"
        ));
    }
    match farm
        .get(cell_index)
        .ok_or_else(|| format!("cell_index {cell_index} out of bounds"))?
        .tile
    {
        Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining,
        } if remaining >= 1 => {}
        _ => {
            return Err(format!(
                "cell {cell_index} is not a planted vegetable field"
            ))
        }
    }
    let _ = pop_crop(farm, cell_index, 1)?;
    supply.food += 3;
    *bonus_points += 1;
    Ok(A058Outcome {
        cell_index,
        food_gained: 3,
        bonus_points_gained: 1,
    })
}

/// A070 掘り取り機 (Digging Machine):
/// At the end of a non-harvest round, moves 1 vegetable from a planted vegetable
/// field into the player's personal supply.
pub fn apply_a070_digging_machine(
    round: u8,
    farm: &mut [Cell],
    supply: &mut Supply,
    cell_index: usize,
) -> Result<u8, String> {
    if !is_non_harvest_round(round) {
        return Err(format!(
            "A070 only triggers on non-harvest rounds (got round {round})"
        ));
    }
    match farm
        .get(cell_index)
        .ok_or_else(|| format!("cell_index {cell_index} out of bounds"))?
        .tile
    {
        Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining,
        } if remaining >= 1 => {}
        _ => {
            return Err(format!(
                "cell {cell_index} is not a planted vegetable field"
            ))
        }
    }
    let (_, remaining_after) = pop_crop(farm, cell_index, 1)?;
    supply.vegetable += 1;
    Ok(remaining_after)
}

/// A071 掘り返しシャベル (Turning Shovel):
/// Moves 1 crop token from a field with at least 2 crops onto an empty field.
pub fn apply_a071_turning_shovel(
    farm: &mut [Cell],
    from_index: usize,
    to_index: usize,
    is_own_turn: bool,
    policy: A071TimingPolicy,
) -> Result<Crop, String> {
    if policy == A071TimingPolicy::OwnTurnOnly && !is_own_turn {
        return Err("A071 restricted to own turn under OwnTurnOnly policy".to_string());
    }
    move_crop(farm, from_index, to_index, 2)
}

/// Maximum tokens one field can hold per crop. Agricola's field stack cap is
/// 3 grain / 2 vegetables; `validate_state` rejects a larger stack as
/// "invalid grain stack" / "invalid vegetable stack", so every growth effect
/// must stop at this capacity.
fn crop_field_capacity(crop: Crop) -> u8 {
    match crop {
        Crop::Grain | Crop::Wood => 3,
        Crop::Vegetable => 2,
    }
}

/// A072 石灰肥料 (Calcium Fertilizers):
/// Whenever the owner uses the Quarry action space, adds +1 matching crop to
/// every field planted with a single crop type. The printed
/// 「農作物1種類だけ植えてある畑」 counts crop TYPES (1種類), not tokens, so a
/// field holding several tokens of one crop still qualifies; the engine's
/// `Tile::Field` holds exactly one crop type, which makes the target set
/// every planted field (`remaining >= 1`). Fields already at the field stack
/// cap ([`crop_field_capacity`]: 3 grain / 2 vegetables) cannot take another
/// token and are skipped instead of overflowing the state. Spec:
/// data/bga-card-specs/A072.json (`add_good_to_single_crop_type_fields`,
/// `amount_per_field: 1`, `scope: planted_fields`).
pub fn apply_a072_lime_fertilizer(farm: &mut [Cell]) -> Result<Vec<usize>, String> {
    let targets: Vec<(usize, Crop)> = farm
        .iter()
        .enumerate()
        .filter_map(|(idx, cell)| match cell.tile {
            Tile::Field {
                crop: Some(c),
                remaining,
            } if remaining >= 1 && remaining < crop_field_capacity(c) => Some((idx, c)),
            _ => None,
        })
        .collect();

    let mut updated = Vec::with_capacity(targets.len());
    for (idx, crop) in targets {
        let _ = push_crop(farm, idx, crop, 1)?;
        updated.push(idx);
    }
    Ok(updated)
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
    fn push_pop_inspect_and_empty_reset() {
        let mut farm = empty_farm();
        set_field(&mut farm, 2, None, 0);
        assert_eq!(push_crop(&mut farm, 2, Crop::Grain, 2).unwrap(), 2);
        assert!(push_crop(&mut farm, 2, Crop::Vegetable, 1).is_err());

        let snaps = inspect_fields(&farm);
        assert_eq!(snaps.len(), 1);
        assert_eq!(snaps[0].crop, Some(Crop::Grain));
        assert_eq!(snaps[0].remaining, 2);

        let (crop, rem) = pop_crop(&mut farm, 2, 2).unwrap();
        assert_eq!(crop, Crop::Grain);
        assert_eq!(rem, 0);
        assert_eq!(
            farm[2].tile,
            Tile::Field {
                crop: None,
                remaining: 0
            }
        );
    }

    #[test]
    fn a058_triggers_only_on_rounds_8_10_12_with_vegetable_field() {
        let mut farm = empty_farm();
        set_field(&mut farm, 3, Some(Crop::Vegetable), 2);
        set_field(&mut farm, 4, Some(Crop::Grain), 2);
        let mut supply = Supply::default();
        let mut bonus = 0;

        assert!(apply_a058_asparagus_knife(9, &mut farm, &mut supply, &mut bonus, 3).is_err());
        assert!(apply_a058_asparagus_knife(8, &mut farm, &mut supply, &mut bonus, 4).is_err());

        let out = apply_a058_asparagus_knife(10, &mut farm, &mut supply, &mut bonus, 3).unwrap();
        assert_eq!(out.food_gained, 3);
        assert_eq!(out.bonus_points_gained, 1);
        assert_eq!(supply.food, 3);
        assert_eq!(bonus, 1);
        assert_eq!(
            farm[3].tile,
            Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 1
            }
        );
    }

    #[test]
    fn a070_moves_vegetable_only_on_non_harvest_rounds() {
        let mut farm = empty_farm();
        set_field(&mut farm, 1, Some(Crop::Vegetable), 1);
        let mut supply = Supply::default();

        assert!(apply_a070_digging_machine(4, &mut farm, &mut supply, 1).is_err());
        let rem = apply_a070_digging_machine(5, &mut farm, &mut supply, 1).unwrap();
        assert_eq!(rem, 0);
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
    fn a071_moves_crop_from_ge2_to_empty_field_respecting_policy() {
        let mut farm = empty_farm();
        set_field(&mut farm, 1, Some(Crop::Grain), 2);
        set_field(&mut farm, 2, None, 0);
        set_field(&mut farm, 3, Some(Crop::Vegetable), 1);

        assert!(apply_a071_turning_shovel(
            &mut farm,
            3,
            2,
            true,
            A071TimingPolicy::AnytimeFreeAction
        )
        .is_err());
        assert!(
            apply_a071_turning_shovel(&mut farm, 1, 2, false, A071TimingPolicy::OwnTurnOnly)
                .is_err()
        );
        let moved =
            apply_a071_turning_shovel(&mut farm, 1, 2, false, A071TimingPolicy::AnytimeFreeAction)
                .unwrap();
        assert_eq!(moved, Crop::Grain);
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
    }

    #[test]
    fn a072_adds_one_to_every_planted_field_of_a_single_crop_type() {
        // The printed 「農作物1種類だけ植えてある畑」 is a crop-TYPE condition,
        // so the multi-token grain field also grows (contract A072-normal:
        // amount 2 -> delta 1).
        let mut farm = empty_farm();
        set_field(&mut farm, 1, Some(Crop::Grain), 1);
        set_field(&mut farm, 2, Some(Crop::Vegetable), 1);
        set_field(&mut farm, 3, Some(Crop::Grain), 2);
        set_field(&mut farm, 4, None, 0);

        let updated = apply_a072_lime_fertilizer(&mut farm).unwrap();
        assert_eq!(updated, vec![1, 2, 3]);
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
                crop: Some(Crop::Vegetable),
                remaining: 2
            }
        );
        assert_eq!(
            farm[3].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 3
            }
        );
        assert_eq!(
            farm[4].tile,
            Tile::Field {
                crop: None,
                remaining: 0
            }
        );
    }

    // The field stack cap (3 grain / 2 vegetables) bounds the growth: a field
    // already at its capacity cannot take another token (the engine's
    // `validate_state` rejects a larger stack as "invalid grain/vegetable
    // stack"), while fields below the cap still grow.
    #[test]
    fn a072_does_not_grow_fields_already_at_the_field_stack_cap() {
        let mut farm = empty_farm();
        set_field(&mut farm, 1, Some(Crop::Grain), 3);
        set_field(&mut farm, 2, Some(Crop::Vegetable), 2);
        set_field(&mut farm, 3, Some(Crop::Grain), 2);
        set_field(&mut farm, 4, Some(Crop::Vegetable), 1);

        let updated = apply_a072_lime_fertilizer(&mut farm).unwrap();
        assert_eq!(updated, vec![3, 4]);
        assert_eq!(
            farm[1].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 3
            }
        );
        assert_eq!(
            farm[2].tile,
            Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 2
            }
        );
        assert_eq!(
            farm[3].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 3
            }
        );
        assert_eq!(
            farm[4].tile,
            Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 2
            }
        );
    }

    #[test]
    fn single_field_harvest_supports_full_harvest_and_leave_grain() {
        let mut farm = empty_farm();
        set_field(&mut farm, 1, Some(Crop::Grain), 3);
        set_field(&mut farm, 2, Some(Crop::Vegetable), 2);
        let mut supply = Supply::default();

        let mod_e112 = FieldYieldModifier {
            leave_grain_on_field: true,
            ..FieldYieldModifier::default()
        };
        let res1 = harvest_single_field(&mut farm, &mut supply, 1, &mod_e112).unwrap();
        assert_eq!(res1, Some((Crop::Grain, 1)));
        assert_eq!(supply.grain, 1);
        assert_eq!(
            farm[1].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 3
            }
        );

        let mod_e073 = FieldYieldModifier {
            harvest_all_remaining: true,
            ..FieldYieldModifier::default()
        };
        let res2 = harvest_single_field(&mut farm, &mut supply, 2, &mod_e073).unwrap();
        assert_eq!(res2, Some((Crop::Vegetable, 2)));
        assert_eq!(supply.vegetable, 2);
        assert_eq!(
            farm[2].tile,
            Tile::Field {
                crop: None,
                remaining: 0
            }
        );
    }
}

//! Field crop stack manipulation, single-field harvest, and personal harvest policy
//! foundation (`t_c3b557fd` — A058 / A070 / A071 / A072).

use crate::model::{Crop, Player, Tile};

/// Personal harvest overrides for card effects that skip the field phase or
/// alter how many crops are harvested from each planted field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PersonalHarvestPolicy {
    pub skip_field_phase: bool,
    pub harvest_per_field: u8,
}

impl Default for PersonalHarvestPolicy {
    fn default() -> Self {
        Self {
            skip_field_phase: false,
            harvest_per_field: 1,
        }
    }
}

/// Inspect `(crop, remaining)` of a field cell (`Ok(None)` if not a field).
pub fn inspect_field_crop(
    player: &Player,
    cell_idx: usize,
) -> Result<Option<(Option<Crop>, u8)>, String> {
    let cell = player
        .farm
        .get(cell_idx)
        .ok_or_else(|| format!("invalid farm cell index {cell_idx}"))?;
    Ok(match cell.tile {
        Tile::Field { crop, remaining } => Some((crop, remaining)),
        _ => None,
    })
}

/// Push `amount` of `crop` onto an empty field or a field already holding the same crop.
pub fn push_field_crop(
    player: &mut Player,
    cell_idx: usize,
    crop: Crop,
    amount: u8,
) -> Result<(), String> {
    if amount == 0 {
        return Err("push amount must be positive".to_owned());
    }
    let cell = player
        .farm
        .get_mut(cell_idx)
        .ok_or_else(|| format!("invalid farm cell index {cell_idx}"))?;
    match &mut cell.tile {
        Tile::Field {
            crop: slot,
            remaining,
        } => match *slot {
            None => {
                *slot = Some(crop);
                *remaining = amount;
                Ok(())
            }
            Some(existing) if existing == crop => {
                *remaining = remaining
                    .checked_add(amount)
                    .ok_or_else(|| "field crop stack overflow".to_owned())?;
                Ok(())
            }
            Some(existing) => Err(format!(
                "field {cell_idx} already holds {existing:?}, cannot push {crop:?}"
            )),
        },
        _ => Err(format!("cell {cell_idx} is not a field")),
    }
}

/// Pop `amount` crops from a planted field. Clears `crop` to `None` when `remaining` hits 0.
pub fn pop_field_crop(player: &mut Player, cell_idx: usize, amount: u8) -> Result<Crop, String> {
    if amount == 0 {
        return Err("pop amount must be positive".to_owned());
    }
    let cell = player
        .farm
        .get_mut(cell_idx)
        .ok_or_else(|| format!("invalid farm cell index {cell_idx}"))?;
    match &mut cell.tile {
        Tile::Field {
            crop: slot,
            remaining,
        } => {
            let Some(kind) = *slot else {
                return Err(format!("field {cell_idx} is empty"));
            };
            if *remaining < amount {
                return Err(format!(
                    "field {cell_idx} only has {remaining} crops, cannot pop {amount}"
                ));
            }
            *remaining -= amount;
            if *remaining == 0 {
                *slot = None;
            }
            Ok(kind)
        }
        _ => Err(format!("cell {cell_idx} is not a field")),
    }
}

/// Move `amount` crops from `from_cell` (requiring at least `min_source_remaining`
/// before the move) onto an empty field at `to_cell`.
pub fn move_field_crop(
    player: &mut Player,
    from_cell: usize,
    to_cell: usize,
    amount: u8,
    min_source_remaining: u8,
) -> Result<Crop, String> {
    if from_cell == to_cell {
        return Err("source and destination field must differ".to_owned());
    }
    let Some((Some(crop), src_rem)) = inspect_field_crop(player, from_cell)? else {
        return Err(format!("source cell {from_cell} is not a planted field"));
    };
    if src_rem < min_source_remaining {
        return Err(format!(
            "source field {from_cell} has {src_rem} crops, requires at least {min_source_remaining}"
        ));
    }
    let Some((None, 0)) = inspect_field_crop(player, to_cell)? else {
        return Err(format!("destination cell {to_cell} is not an empty field"));
    };
    pop_field_crop(player, from_cell, amount)?;
    push_field_crop(player, to_cell, crop, amount)?;
    Ok(crop)
}

/// Harvest a single field under `policy`, returning `Some((crop, harvested))`
/// or `None` if skipped / empty.
pub fn harvest_single_field(
    player: &mut Player,
    cell_idx: usize,
    policy: &PersonalHarvestPolicy,
) -> Result<Option<(Crop, u8)>, String> {
    if policy.skip_field_phase || policy.harvest_per_field == 0 {
        return Ok(None);
    }
    let Some((Some(crop), remaining)) = inspect_field_crop(player, cell_idx)? else {
        return Ok(None);
    };
    let take = remaining.min(policy.harvest_per_field);
    if take == 0 {
        return Ok(None);
    }
    pop_field_crop(player, cell_idx, take)?;
    add_crop_to_supply(player, crop, u32::from(take));
    Ok(Some((crop, take)))
}

/// `A072` 石灰肥料: add `amount` of the same crop to every planted field on
/// `player.farm`. Returns the number of fields incremented.
pub fn add_same_crop_to_single_crop_fields(player: &mut Player, amount: u8) -> u32 {
    if amount == 0 {
        return 0;
    }
    let mut updated = 0u32;
    for cell in &mut player.farm {
        if let Tile::Field {
            crop: Some(_),
            remaining,
        } = &mut cell.tile
        {
            if *remaining > 0 {
                *remaining = remaining.saturating_add(amount);
                updated += 1;
            }
        }
    }
    updated
}

pub fn has_field_with_crop(player: &Player, crop: Crop) -> bool {
    player.farm.iter().any(|cell| {
        matches!(
            cell.tile,
            Tile::Field {
                crop: Some(found),
                remaining,
            } if found == crop && remaining > 0
        )
    })
}

/// `A070` 掘り取り機: take `amount` of `crop` from the first matching planted
/// field and move it into `player.supply`.
pub fn move_first_field_crop_to_supply(
    player: &mut Player,
    crop: Crop,
    amount: u8,
) -> Result<bool, String> {
    let Some(idx) = player.farm.iter().position(|cell| {
        matches!(
            cell.tile,
            Tile::Field {
                crop: Some(found),
                remaining,
            } if found == crop && remaining >= amount
        )
    }) else {
        return Ok(false);
    };
    pop_field_crop(player, idx, amount)?;
    add_crop_to_supply(player, crop, u32::from(amount));
    Ok(true)
}

/// `A058` アスパラガスナイフ: take 1 `crop` from `cell_idx` and immediately
/// convert it into `food_gain` food + `bonus_points` bonus points.
pub fn exchange_field_crop_for_food_and_points(
    player: &mut Player,
    cell_idx: usize,
    crop: Crop,
    food_gain: u32,
    bonus_points: i32,
) -> Result<(), String> {
    let Some((Some(found), rem)) = inspect_field_crop(player, cell_idx)? else {
        return Err(format!("cell {cell_idx} is not a planted field"));
    };
    if found != crop || rem == 0 {
        return Err(format!("field {cell_idx} does not have {crop:?}"));
    }
    pop_field_crop(player, cell_idx, 1)?;
    player.supply.food += food_gain;
    player.bonus_points = player
        .bonus_points
        .checked_add(bonus_points)
        .ok_or_else(|| "bonus points overflow".to_owned())?;
    Ok(())
}

/// `A058` helper for automated round-end dispatch on the first matching field.
pub fn exchange_first_field_crop_for_food_and_points(
    player: &mut Player,
    crop: Crop,
    food_gain: u32,
    bonus_points: i32,
) -> Result<bool, String> {
    let Some(idx) = player.farm.iter().position(|cell| {
        matches!(
            cell.tile,
            Tile::Field {
                crop: Some(found),
                remaining,
            } if found == crop && remaining > 0
        )
    }) else {
        return Ok(false);
    };
    exchange_field_crop_for_food_and_points(player, idx, crop, food_gain, bonus_points)?;
    Ok(true)
}

fn add_crop_to_supply(player: &mut Player, crop: Crop, amount: u32) {
    match crop {
        Crop::Grain => player.supply.grain += amount,
        Crop::Vegetable => player.supply.vegetable += amount,
    }
}

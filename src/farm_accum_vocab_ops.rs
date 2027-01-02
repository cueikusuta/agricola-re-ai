//! Shared engine vocabulary extensions for C001 / D001 / E004 / E005 (Kanban `t_356091d1`).
//!
//! Provides four atomic, fail-closed operations required by the BGA card specs:
//! 1. [`rebuild_fences`]: C001 オーバーホール (Overhaul) — remove all existing fences and
//!    rebuild a valid contiguous pasture layout using at most `add_up_to` extra fences
//!    without losing any existing animals.
//! 2. [`plow_field_shape`]: D001 ジグザグ鍬 (Zigzag Harrow) — plow a connected S/Z
//!    tetromino of 4 fields obeying standard farm adjacency and empty-cell rules.
//! 3. [`discard_field_grain`]: E004 落雷 (Lightning Strike) — discard sown grain from a
//!    field in exchange for a configured good reward.
//! 4. [`take_from_accumulations`]: E005 夜の戦利品 (Night Loot) — take goods from board
//!    accumulation spaces with optional distinct-type enforcement.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::model::{neighbors, pasture_border, Animal, Crop, Game, Good, Pasture, Space, Tile};

/// Maximum number of fences a player may place on their farm in Agricola Revised.
pub const MAX_FARM_FENCES: usize = 15;

/// Summary returned by [`rebuild_fences`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RebuildFencesResult {
    pub old_fences: usize,
    pub new_fences: usize,
    pub added_fences: usize,
}

/// Supported multi-cell field shapes for [`plow_field_shape`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlowShape {
    /// 4-cell S/Z tetromino in any of its 4 orthogonal orientations (D001).
    ZigzagSZ,
}

fn is_connected(cells: &BTreeSet<usize>) -> bool {
    let Some(&start) = cells.iter().next() else {
        return true;
    };
    let mut visited = BTreeSet::new();
    let mut queue = VecDeque::new();
    visited.insert(start);
    queue.push_back(start);
    while let Some(cur) = queue.pop_front() {
        for nb in neighbors(cur) {
            if cells.contains(&nb) && visited.insert(nb) {
                queue.push_back(nb);
            }
        }
    }
    visited.len() == cells.len()
}

/// C001 オーバーホール (`rebuild_fences`): remove all existing fences/pastures and build
/// `new_pastures` using at most `old_fences + add_up_to` total fences (capped at 15).
///
/// When `keep_animals` is `true`, every animal currently held in pastures, unfenced
/// stables, or the house pet slot must be re-accommodated without loss; otherwise the
/// operation fails closed with no state mutation.
pub fn rebuild_fences(
    game: &mut Game,
    player_idx: usize,
    new_pastures: &[Vec<usize>],
    add_up_to: usize,
    keep_animals: bool,
) -> Result<RebuildFencesResult, String> {
    if player_idx >= game.public.players.len() {
        return Err(format!("invalid player index {player_idx}"));
    }

    let mut next = game.public.players[player_idx].clone();
    let old_fences = next.fences.len();

    let mut animal_counts: Vec<(Animal, u32)> = [Animal::Sheep, Animal::Boar, Animal::Cattle]
        .into_iter()
        .map(|a| (a, next.animal_count(a)))
        .filter(|&(_, c)| c > 0)
        .collect();
    // Place largest herds first so greedy pasture assignment finds valid packings.
    animal_counts.sort_by_key(|&(_, count)| std::cmp::Reverse(count));

    // Clear old fences, pastures, and animal placements before building the new layout.
    next.fences.clear();
    next.pastures.clear();
    for cell in &mut next.farm {
        if matches!(cell.tile, Tile::Pasture { .. }) {
            cell.tile = Tile::Empty;
        }
        cell.stable_animal = None;
        cell.stable_extra = 0;
    }
    next.pet = None;

    let mut all_cells: BTreeSet<usize> = BTreeSet::new();
    let mut all_edges: BTreeSet<(u8, u8)> = BTreeSet::new();

    for (idx, cells) in new_pastures.iter().enumerate() {
        if cells.is_empty() {
            return Err("pasture cannot be empty".into());
        }
        let mut p_set = BTreeSet::new();
        for &c in cells {
            if c >= next.farm.len() {
                return Err(format!("cell index {c} out of bounds"));
            }
            if !p_set.insert(c) || !all_cells.insert(c) {
                return Err(format!("duplicate pasture cell {c}"));
            }
            if !matches!(next.farm[c].tile, Tile::Empty) {
                return Err(format!("cell {c} is not empty for fencing"));
            }
        }
        if !is_connected(&p_set) {
            return Err(format!("pasture {idx} is not orthogonally connected"));
        }
        let sorted_cells: Vec<usize> = p_set.into_iter().collect();
        all_edges.extend(pasture_border(&sorted_cells));
        let pid = u8::try_from(idx).map_err(|_| "too many pastures".to_string())?;
        for &c in &sorted_cells {
            next.farm[c].tile = Tile::Pasture { id: pid };
        }
        next.pastures.push(Pasture {
            id: pid,
            cells: sorted_cells,
            animal: None,
            quantity: 0,
        });
    }

    if !is_connected(&all_cells) {
        return Err("rebuilt pastures must form a single contiguous network".into());
    }

    let new_fences = all_edges.len();
    if !next.fence_layout_fits(new_fences) {
        return Err(format!(
            "rebuilt fence count {new_fences} plus spent pieces exceeds maximum {MAX_FARM_FENCES}"
        ));
    }
    let max_allowed = old_fences.saturating_add(add_up_to);
    if new_fences > max_allowed {
        return Err(format!(
            "rebuilt fence count {new_fences} exceeds old ({old_fences}) + add_up_to ({add_up_to})"
        ));
    }
    next.fences = all_edges;
    game.public.players[player_idx].rebind_b072_fields(&mut next)?;

    if keep_animals {
        for (animal, mut remaining) in animal_counts {
            // 1. Assign to empty pastures with largest capacity first.
            let mut order: Vec<usize> = (0..next.pastures.len()).collect();
            order.sort_by_key(|&idx| std::cmp::Reverse(next.pasture_capacity(&next.pastures[idx])));
            for idx in order {
                if remaining == 0 {
                    break;
                }
                if next.pastures[idx].animal.is_none() {
                    let cap = next.pasture_capacity(&next.pastures[idx]);
                    if cap > 0 {
                        let put = remaining.min(cap);
                        next.pastures[idx].animal = Some(animal);
                        next.pastures[idx].quantity = put;
                        remaining -= put;
                    }
                }
            }
            // 2. Assign to unfenced stables (capacity 1 each).
            for cell in &mut next.farm {
                if remaining == 0 {
                    break;
                }
                if matches!(cell.tile, Tile::Empty) && cell.stable && cell.stable_animal.is_none() {
                    cell.stable_animal = Some(animal);
                    remaining -= 1;
                }
            }
            // 3. Assign to house pet slot (capacity 1).
            if remaining > 0 && next.pet.is_none() {
                next.pet = Some(animal);
                remaining -= 1;
            }
            if remaining > 0 {
                return Err(format!(
                    "cannot accommodate all {animal:?} without loss ({remaining} unplaced)"
                ));
            }
        }
    }

    game.public.players[player_idx] = next;
    Ok(RebuildFencesResult {
        old_fences,
        new_fences,
        added_fences: new_fences.saturating_sub(old_fences),
    })
}

/// Validate whether `cells` matches the requested [`PlowShape`] on the 3x5 farm grid.
pub fn is_valid_plow_shape(cells: &[usize], shape: PlowShape) -> bool {
    match shape {
        PlowShape::ZigzagSZ => {
            if cells.len() != 4 {
                return false;
            }
            let mut unique = BTreeSet::new();
            let mut coords = Vec::with_capacity(4);
            for &c in cells {
                if c >= 15 || !unique.insert(c) {
                    return false;
                }
                coords.push((c / 5, c % 5));
            }
            let min_r = coords.iter().map(|&(r, _)| r).min().unwrap_or(0);
            let min_c = coords.iter().map(|&(_, col)| col).min().unwrap_or(0);
            let mut norm: Vec<(usize, usize)> = coords
                .into_iter()
                .map(|(r, col)| (r - min_r, col - min_c))
                .collect();
            norm.sort_unstable();
            matches!(
                norm.as_slice(),
                [(0, 1), (0, 2), (1, 0), (1, 1)]
                    | [(0, 0), (0, 1), (1, 1), (1, 2)]
                    | [(0, 0), (1, 0), (1, 1), (2, 1)]
                    | [(0, 1), (1, 0), (1, 1), (2, 0)]
            )
        }
    }
}

/// D001 ジグザグ鍬 (`plow_field` with `shape` param): plow a validated multi-cell field
/// shape atomically, enforcing empty/non-stable cells and standard field adjacency.
pub fn plow_field_shape(
    game: &mut Game,
    player_idx: usize,
    cells: &[usize],
    shape: PlowShape,
) -> Result<usize, String> {
    if player_idx >= game.public.players.len() {
        return Err(format!("invalid player index {player_idx}"));
    }
    if !is_valid_plow_shape(cells, shape) {
        return Err("selected cells do not match required plow shape".into());
    }
    let player = &game.public.players[player_idx];
    for &c in cells {
        if !matches!(player.farm[c].tile, Tile::Empty) || player.farm[c].stable {
            return Err(format!("cell {c} cannot be plowed"));
        }
    }
    let has_existing_field = player
        .farm
        .iter()
        .any(|cell| matches!(cell.tile, Tile::Field { .. }));
    if has_existing_field {
        let touches_existing = cells.iter().any(|&c| {
            neighbors(c)
                .into_iter()
                .any(|nb| matches!(player.farm[nb].tile, Tile::Field { .. }))
        });
        if !touches_existing {
            return Err("plowed shape must be orthogonally adjacent to an existing field".into());
        }
    }

    let player_mut = &mut game.public.players[player_idx];
    for &c in cells {
        player_mut.farm[c].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
    }
    Ok(cells.len())
}

/// E004 落雷 (`discard_field_grain`): discard `discard_amount` grain from a sown grain
/// field and grant `reward_amount` of `reward_good` atomically. Returns the remaining
/// grain count on that field.
pub fn discard_field_grain(
    game: &mut Game,
    player_idx: usize,
    cell: usize,
    discard_amount: u8,
    reward_good: Good,
    reward_amount: u32,
) -> Result<u8, String> {
    if player_idx >= game.public.players.len() {
        return Err(format!("invalid player index {player_idx}"));
    }
    if cell >= game.public.players[player_idx].farm.len() {
        return Err(format!("cell index {cell} out of bounds"));
    }
    if discard_amount == 0 {
        return Err("discard_amount must be positive".into());
    }

    let player = &game.public.players[player_idx];
    let current_rem = match player.farm[cell].tile {
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining,
        } if remaining >= discard_amount => remaining,
        _ => return Err(format!("cell {cell} does not hold enough sown grain")),
    };
    let next_supply = player
        .supply
        .get(reward_good)
        .checked_add(reward_amount)
        .ok_or_else(|| "resource overflow".to_string())?;

    let new_rem = current_rem - discard_amount;
    let player_mut = &mut game.public.players[player_idx];
    player_mut.farm[cell].tile = Tile::Field {
        crop: if new_rem == 0 {
            None
        } else {
            Some(Crop::Grain)
        },
        remaining: new_rem,
    };
    player_mut.supply.set(reward_good, next_supply);
    Ok(new_rem)
}

/// E005 夜の戦利品 (`take_from_accumulations`): take 1 good from each space in `spaces`
/// directly from `game.public.accumulations`. When `distinct_types` is `true`, every
/// taken good must be a distinct [`Good`] variant.
pub fn take_from_accumulations(
    game: &mut Game,
    player_idx: usize,
    spaces: &[Space],
    distinct_types: bool,
) -> Result<Vec<Good>, String> {
    if player_idx >= game.public.players.len() {
        return Err(format!("invalid player index {player_idx}"));
    }
    if spaces.is_empty() {
        return Err("spaces cannot be empty".into());
    }

    let players = game.config.players;
    let mut planned_decrements: BTreeMap<Space, u32> = BTreeMap::new();
    let mut planned_gains: BTreeMap<Good, u32> = BTreeMap::new();
    let mut seen_goods: BTreeSet<Good> = BTreeSet::new();
    let mut taken: Vec<Good> = Vec::with_capacity(spaces.len());

    for &space in spaces {
        let Some((good, _)) = space.accumulation_for(players) else {
            return Err(format!("space {space:?} is not a good accumulation space"));
        };
        if distinct_types && !seen_goods.insert(good) {
            return Err(format!("duplicate good type {good:?} is not allowed"));
        }
        let next_dec = planned_decrements.get(&space).copied().unwrap_or(0) + 1;
        let available = game.public.accumulations.get(&space).copied().unwrap_or(0);
        if available < next_dec {
            return Err(format!(
                "space {space:?} has insufficient accumulation ({available} < {next_dec})"
            ));
        }
        planned_decrements.insert(space, next_dec);
        *planned_gains.entry(good).or_insert(0) += 1;
        taken.push(good);
    }

    // Verify supply overflow before mutating anything.
    for (&good, &amt) in &planned_gains {
        game.public.players[player_idx]
            .supply
            .get(good)
            .checked_add(amt)
            .ok_or_else(|| "resource overflow".to_string())?;
    }

    for (space, dec) in planned_decrements {
        if let Some(entry) = game.public.accumulations.get_mut(&space) {
            *entry -= dec;
        }
    }
    let player_mut = &mut game.public.players[player_idx];
    for (good, amt) in planned_gains {
        let next_val = player_mut.supply.get(good) + amt;
        player_mut.supply.set(good, next_val);
    }

    Ok(taken)
}

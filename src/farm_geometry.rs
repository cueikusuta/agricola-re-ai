//! Shared V11 (`V11_FARM_GEOMETRY_OPS`) engine foundation primitives.
//!
//! Pure/stateless helpers operating directly on existing [`Player`] and [`Game`]
//! fields so `LOG_VERSION=5` `state_hash`, `verified_basic_card_set`, and MCTS
//! distribution digests remain 100% invariant.
//!
//! Covers:
//! - 3x5 farmyard geometry queries (orthogonal adjacency, connected components,
//!   house-adjacent unused cells, inter-room livestock gaps, L-tromino and
//!   S/Z-tetromino field shape detection).
//! - Special field operations (mandatory immediate sow, discard-last-1-crop and
//!   resow, non-depleting field harvest, crop token placement on matching/empty
//!   fields).
//! - Out-of-breeding-phase optional breeding, major-to-major improvement swaps,
//!   and direct begging card grants.

use crate::breeding::BirthDestination;
use crate::model::{Animal, Cell, Crop, Game, Good, Improvement, Player, Tile, FARM_CELLS};
use std::collections::{BTreeSet, VecDeque};

/// Number of rows on a standard Agricola Revised Edition farmyard board.
pub const FARM_ROWS: usize = 3;

/// Number of columns on a standard Agricola Revised Edition farmyard board.
pub const FARM_COLS: usize = 5;

/// Yield produced by a non-depleting field harvest.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HarvestYield {
    pub grain: u32,
    pub vegetable: u32,
}

/// Convert a 0-indexed farmyard cell (`0..15`) to `(row, col)`.
pub fn cell_coords(cell: usize) -> Option<(usize, usize)> {
    if cell >= FARM_CELLS {
        return None;
    }
    Some((cell / FARM_COLS, cell % FARM_COLS))
}

/// Convert `(row, col)` on the 3x5 farmyard grid to a 0-indexed cell (`0..15`).
pub fn coords_to_cell(row: usize, col: usize) -> Option<usize> {
    if row >= FARM_ROWS || col >= FARM_COLS {
        return None;
    }
    Some(row * FARM_COLS + col)
}

/// Bounds-checked orthogonal neighbors of `cell` on the 3x5 farmyard grid,
/// returned in ascending cell order. Returns an empty `Vec` for out-of-bounds
/// indices.
pub fn orthogonal_neighbors(cell: usize) -> Vec<usize> {
    let Some((row, col)) = cell_coords(cell) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(4);
    if row > 0 {
        out.push((row - 1) * FARM_COLS + col);
    }
    if col > 0 {
        out.push(row * FARM_COLS + (col - 1));
    }
    if col + 1 < FARM_COLS {
        out.push(row * FARM_COLS + (col + 1));
    }
    if row + 1 < FARM_ROWS {
        out.push((row + 1) * FARM_COLS + col);
    }
    out
}

/// Returns `true` iff `a` and `b` are valid farmyard cells that share an edge.
pub fn are_orthogonally_adjacent(a: usize, b: usize) -> bool {
    let (Some((ra, ca)), Some((rb, cb))) = (cell_coords(a), cell_coords(b)) else {
        return false;
    };
    ra.abs_diff(rb) + ca.abs_diff(cb) == 1
}

/// Returns `true` iff `cell` is an unused farmyard space (`Tile::Empty` and no
/// unfenced stable).
pub fn is_unused_cell(player: &Player, cell: usize) -> bool {
    player
        .farm
        .get(cell)
        .is_some_and(|c| matches!(c.tile, Tile::Empty) && !c.stable)
}

/// Returns `true` iff `cell` contains a room tile.
pub fn is_room_cell(player: &Player, cell: usize) -> bool {
    player
        .farm
        .get(cell)
        .is_some_and(|c| matches!(c.tile, Tile::Room))
}

/// Returns `true` iff `cell` contains a field tile (empty or planted).
pub fn is_field_cell(player: &Player, cell: usize) -> bool {
    player
        .farm
        .get(cell)
        .is_some_and(|c| matches!(c.tile, Tile::Field { .. }))
}

/// Returns `true` iff `cell` contains an unplanted (empty) field tile.
pub fn is_empty_field_cell(player: &Player, cell: usize) -> bool {
    player.farm.get(cell).is_some_and(|c| {
        matches!(
            c.tile,
            Tile::Field {
                crop: None,
                remaining: 0
            }
        )
    })
}

/// Partition an arbitrary set of farmyard cell indices into 4-connected
/// (orthogonal) components. Out-of-bounds indices are ignored and duplicates
/// are collapsed. Each component is sorted ascending and components are ordered
/// by their smallest cell index.
pub fn connected_components(cells: &[usize]) -> Vec<Vec<usize>> {
    let set: BTreeSet<usize> = cells.iter().copied().filter(|&c| c < FARM_CELLS).collect();
    let mut visited = BTreeSet::new();
    let mut components = Vec::new();
    for &start in &set {
        if !visited.insert(start) {
            continue;
        }
        let mut comp = Vec::new();
        let mut queue = VecDeque::new();
        queue.push_back(start);
        while let Some(curr) = queue.pop_front() {
            comp.push(curr);
            for next in orthogonal_neighbors(curr) {
                if set.contains(&next) && visited.insert(next) {
                    queue.push_back(next);
                }
            }
        }
        comp.sort_unstable();
        components.push(comp);
    }
    components
}

/// Orthogonal connected components of rooms on `player`'s farm.
pub fn room_components(player: &Player) -> Vec<Vec<usize>> {
    let rooms: Vec<usize> = (0..player.farm.len().min(FARM_CELLS))
        .filter(|&c| is_room_cell(player, c))
        .collect();
    connected_components(&rooms)
}

/// Orthogonal connected components of fields (empty or planted) on `player`'s farm.
pub fn field_components(player: &Player) -> Vec<Vec<usize>> {
    let fields: Vec<usize> = (0..player.farm.len().min(FARM_CELLS))
        .filter(|&c| is_field_cell(player, c))
        .collect();
    connected_components(&fields)
}

/// Physical fields normally form one connected region. C017 requires three
/// existing field tiles and can add one detached tile; ordinary plowing still
/// has to touch an existing field, so up to two regions can remain afterward.
pub(crate) fn field_connectivity_is_legal(player: &Player) -> bool {
    match field_components(player).as_slice() {
        [] | [_] => true,
        [first, second] => {
            first.len() + second.len() >= 4 && player.played_cards.iter().any(|id| id == "C017")
        }
        _ => false,
    }
}

/// Orthogonal connected components of unused cells on `player`'s farm.
pub fn unused_components(player: &Player) -> Vec<Vec<usize>> {
    let unused: Vec<usize> = (0..player.farm.len().min(FARM_CELLS))
        .filter(|&c| is_unused_cell(player, c))
        .collect();
    connected_components(&unused)
}

/// Returns `true` iff the farm has at least two orthogonally adjacent unused
/// farm spaces (grounded in `B031` 製陶所の敷地).
pub fn has_adjacent_unused_pair(player: &Player) -> bool {
    unused_components(player).iter().any(|comp| comp.len() >= 2)
}

/// Returns all unused cells orthogonally adjacent to at least one room on
/// `player`'s farm, sorted ascending (grounded in `B038` 建設予定地).
pub fn unused_cells_adjacent_to_house(player: &Player) -> Vec<usize> {
    (0..player.farm.len().min(FARM_CELLS))
        .filter(|&cell| {
            is_unused_cell(player, cell)
                && orthogonal_neighbors(cell)
                    .into_iter()
                    .any(|n| is_room_cell(player, n))
        })
        .collect()
}

/// Returns `true` iff every farm space not orthogonally adjacent to a room is
/// used (i.e. all remaining unused spaces touch the house; `B038` rescue check).
pub fn all_non_house_adjacent_cells_used(player: &Player) -> bool {
    (0..player.farm.len().min(FARM_CELLS))
        .filter(|&cell| is_unused_cell(player, cell))
        .all(|cell| {
            orthogonal_neighbors(cell)
                .into_iter()
                .any(|n| is_room_cell(player, n))
        })
}

/// All unordered orthogonally adjacent room pairs `(a, b)` with `a < b`
/// (grounded in `D148` 屋内飼育の専門家).
pub fn adjacent_room_gaps(player: &Player) -> Vec<(usize, usize)> {
    let mut pairs = Vec::new();
    let limit = player.farm.len().min(FARM_CELLS);
    for cell in 0..limit {
        if !is_room_cell(player, cell) {
            continue;
        }
        for other in orthogonal_neighbors(cell) {
            if other > cell && is_room_cell(player, other) {
                pairs.push((cell, other));
            }
        }
    }
    pairs
}

/// Total indoor gap livestock capacity across all orthogonally adjacent room
/// pairs (for `D148` 屋内飼育の専門家, `capacity_per_gap = 2`: 2 rooms -> 2,
/// 3 linear rooms -> 4, 2x2 rooms -> 8).
pub fn indoor_room_gap_capacity(player: &Player, capacity_per_gap: u32) -> u32 {
    (adjacent_room_gaps(player).len() as u32).saturating_mul(capacity_per_gap)
}

/// All room cells orthogonally adjacent to at least one pasture cell, sorted
/// ascending.
pub fn rooms_adjacent_to_pasture(player: &Player) -> Vec<usize> {
    (0..player.farm.len().min(FARM_CELLS))
        .filter(|&cell| {
            is_room_cell(player, cell)
                && orthogonal_neighbors(cell).into_iter().any(|n| {
                    player
                        .farm
                        .get(n)
                        .is_some_and(|c| matches!(c.tile, Tile::Pasture { .. }))
                })
        })
        .collect()
}

/// Returns `true` iff `cells` consists of 3 distinct valid farmyard cells
/// forming an L-tromino (any of the 4 rotations).
pub fn is_l_tromino(cells: &[usize]) -> bool {
    if cells.len() != 3 {
        return false;
    }
    let unique: BTreeSet<usize> = cells.iter().copied().collect();
    if unique.len() != 3 || unique.iter().any(|&c| c >= FARM_CELLS) {
        return false;
    }
    let comps = connected_components(cells);
    if comps.len() != 1 || comps[0].len() != 3 {
        return false;
    }
    let coords: Vec<(usize, usize)> = unique.iter().filter_map(|&c| cell_coords(c)).collect();
    let min_r = coords.iter().map(|&(r, _)| r).min().unwrap();
    let max_r = coords.iter().map(|&(r, _)| r).max().unwrap();
    let min_c = coords.iter().map(|&(_, c)| c).min().unwrap();
    let max_c = coords.iter().map(|&(_, c)| c).max().unwrap();
    (max_r - min_r == 1) && (max_c - min_c == 1)
}

/// Returns `true` iff `cells` consists of 4 distinct valid farmyard cells
/// forming an S or Z tetromino ("zigzag" pattern, any of the 4 orientations).
pub fn is_zigzag_tetromino(cells: &[usize]) -> bool {
    if cells.len() != 4 {
        return false;
    }
    let unique: BTreeSet<usize> = cells.iter().copied().collect();
    if unique.len() != 4 || unique.iter().any(|&c| c >= FARM_CELLS) {
        return false;
    }
    let comps = connected_components(cells);
    if comps.len() != 1 || comps[0].len() != 4 {
        return false;
    }
    let coords: Vec<(usize, usize)> = unique.iter().filter_map(|&c| cell_coords(c)).collect();
    let min_r = coords.iter().map(|&(r, _)| r).min().unwrap();
    let max_r = coords.iter().map(|&(r, _)| r).max().unwrap();
    let min_c = coords.iter().map(|&(_, c)| c).min().unwrap();
    let max_c = coords.iter().map(|&(_, c)| c).max().unwrap();
    let height = max_r - min_r + 1;
    let width = max_c - min_c + 1;

    match (height, width) {
        (2, 3) => {
            let mut row_counts = [0usize; 2];
            let mut col_counts = [0usize; 3];
            for (r, c) in coords {
                row_counts[r - min_r] += 1;
                col_counts[c - min_c] += 1;
            }
            row_counts == [2, 2] && col_counts == [1, 2, 1]
        }
        (3, 2) => {
            let mut row_counts = [0usize; 3];
            let mut col_counts = [0usize; 2];
            for (r, c) in coords {
                row_counts[r - min_r] += 1;
                col_counts[c - min_c] += 1;
            }
            col_counts == [2, 2] && row_counts == [1, 2, 1]
        }
        _ => false,
    }
}

/// All sorted 3-cell subsets of existing fields on `player`'s farm that form an
/// L-tromino (grounded in `D001` ジグザグ鍬).
pub fn field_l_trominoes(player: &Player) -> Vec<[usize; 3]> {
    let fields: Vec<usize> = (0..player.farm.len().min(FARM_CELLS))
        .filter(|&c| is_field_cell(player, c))
        .collect();
    let mut out = Vec::new();
    for i in 0..fields.len() {
        for j in (i + 1)..fields.len() {
            for k in (j + 1)..fields.len() {
                let triple = [fields[i], fields[j], fields[k]];
                if is_l_tromino(&triple) {
                    out.push(triple);
                }
            }
        }
    }
    out
}

/// Returns `true` iff the player has at least one 3-field L-tromino subset.
pub fn has_l_shaped_fields(player: &Player) -> bool {
    !field_l_trominoes(player).is_empty()
}

/// Returns `true` iff the player has an isolated connected field component of
/// size 3 forming an L-tromino (for cards/rulings requiring isolation).
pub fn has_isolated_l_shaped_fields(player: &Player) -> bool {
    field_components(player)
        .iter()
        .any(|comp| comp.len() == 3 && is_l_tromino(comp))
}

/// All sorted 4-cell subsets of existing fields on `player`'s farm that form an
/// S/Z zigzag tetromino.
pub fn field_zigzag_tetrominoes(player: &Player) -> Vec<[usize; 4]> {
    let fields: Vec<usize> = (0..player.farm.len().min(FARM_CELLS))
        .filter(|&c| is_field_cell(player, c))
        .collect();
    let mut out = Vec::new();
    for i in 0..fields.len() {
        for j in (i + 1)..fields.len() {
            for k in (j + 1)..fields.len() {
                for l in (k + 1)..fields.len() {
                    let quad = [fields[i], fields[j], fields[k], fields[l]];
                    if is_zigzag_tetromino(&quad) {
                        out.push(quad);
                    }
                }
            }
        }
    }
    out
}

/// Returns `true` iff the player has at least one 4-field S/Z zigzag tetromino.
pub fn has_zigzag_fields(player: &Player) -> bool {
    !field_zigzag_tetrominoes(player).is_empty()
}

/// Unused farmyard cells that, if plowed into a field, complete a 4-field S/Z
/// zigzag tetromino together with an existing 3-field L-tromino (grounded in
/// `D001` ジグザグ鍬). Returned sorted ascending.
pub fn zigzag_completion_candidates(player: &Player) -> Vec<usize> {
    let l_shapes = field_l_trominoes(player);
    if l_shapes.is_empty() {
        return Vec::new();
    }
    let mut candidates = BTreeSet::new();
    for cell in 0..player.farm.len().min(FARM_CELLS) {
        if !is_unused_cell(player, cell) {
            continue;
        }
        for &[a, b, c] in &l_shapes {
            if is_zigzag_tetromino(&[a, b, c, cell]) {
                candidates.insert(cell);
                break;
            }
        }
    }
    candidates.into_iter().collect()
}

/// All empty (unplanted) field cell indices on `player`'s farm.
pub fn empty_field_cells(player: &Player) -> Vec<usize> {
    (0..player.farm.len().min(FARM_CELLS))
        .filter(|&c| is_empty_field_cell(player, c))
        .collect()
}

/// All cultivated (planted with `remaining > 0`) field cell indices on `player`'s farm.
pub fn cultivated_field_cells(player: &Player) -> Vec<usize> {
    (0..player.farm.len().min(FARM_CELLS))
        .filter(|&c| {
            matches!(
                player.farm[c].tile,
                Tile::Field {
                    crop: Some(_),
                    remaining
                } if remaining > 0
            )
        })
        .collect()
}

/// All cultivated field cells planted with `crop` (`remaining > 0`).
pub fn fields_with_crop(player: &Player, crop: Crop) -> Vec<usize> {
    (0..player.farm.len().min(FARM_CELLS))
        .filter(|&c| {
            matches!(
                player.farm[c].tile,
                Tile::Field {
                    crop: Some(k),
                    remaining
                } if k == crop && remaining > 0
            )
        })
        .collect()
}

/// All planted field cells that currently hold exactly `remaining` crop tokens
/// (e.g. `remaining = 1` for `D071` 植え替え).
pub fn fields_with_exact_remaining(player: &Player, remaining: u8) -> Vec<usize> {
    if remaining == 0 {
        return empty_field_cells(player);
    }
    (0..player.farm.len().min(FARM_CELLS))
        .filter(|&c| {
            matches!(
                player.farm[c].tile,
                Tile::Field {
                    crop: Some(_),
                    remaining: r
                } if r == remaining
            )
        })
        .collect()
}

fn crop_good(crop: Crop) -> Good {
    match crop {
        Crop::Wood => Good::Wood,
        Crop::Grain => Good::Grain,
        Crop::Vegetable => Good::Vegetable,
    }
}

fn base_sow_amount(crop: Crop) -> u8 {
    match crop {
        Crop::Grain | Crop::Wood => 3,
        Crop::Vegetable => 2,
    }
}

/// Mandatory immediate sow of 1 `crop` from `player.supply` into a specific
/// empty field `cell` (grounded in `D008` シダの胞子).
///
/// Atomic on error: validates field bounds, emptiness, vegetable-only
/// restrictions, and supply before mutating `player`.
pub fn sow_into_specific_field(player: &mut Player, cell: usize, crop: Crop) -> Result<(), String> {
    if cell >= player.farm.len().min(FARM_CELLS) {
        return Err(format!("field cell {cell} is out of bounds"));
    }
    if !is_empty_field_cell(player, cell) {
        return Err(format!("cell {cell} is not an empty field"));
    }
    if crop == Crop::Grain && player.vegetable_only_fields.contains(&cell) {
        return Err(format!("cell {cell} only accepts vegetables"));
    }
    if crop == Crop::Wood {
        return Err("wood requires a card field".into());
    }
    player.supply.pay(crop_good(crop), 1)?;
    player.farm[cell].tile = Tile::Field {
        crop: Some(crop),
        remaining: base_sow_amount(crop),
    };
    Ok(())
}

/// Discard the last 1 remaining crop on `cell` (returning it to general supply,
/// NOT to `player.supply`) and immediately sow `new_crop` from `player.supply`
/// into `cell` (grounded in `D071` 植え替え and `E070` 輪作畑).
///
/// Returns the discarded [`Crop`] type on success. Atomic on error: rejects
/// out-of-bounds cells, non-fields, empty fields, fields with `remaining != 1`,
/// vegetable-only violations, or insufficient supply without mutating `player`.
pub fn discard_last_crop_and_sow(
    player: &mut Player,
    cell: usize,
    new_crop: Crop,
) -> Result<Crop, String> {
    if cell >= player.farm.len().min(FARM_CELLS) {
        return Err(format!("field cell {cell} is out of bounds"));
    }
    let old_crop = match player.farm[cell].tile {
        Tile::Field {
            crop: Some(existing),
            remaining: 1,
        } => existing,
        Tile::Field { .. } => {
            return Err(format!(
                "cell {cell} must be a field with exactly 1 crop remaining"
            ));
        }
        _ => return Err(format!("cell {cell} is not a field")),
    };
    if new_crop == Crop::Grain && player.vegetable_only_fields.contains(&cell) {
        return Err(format!("cell {cell} only accepts vegetables"));
    }
    if new_crop == Crop::Wood {
        return Err("wood requires a card field".into());
    }
    player.supply.pay(crop_good(new_crop), 1)?;
    player.farm[cell].tile = Tile::Field {
        crop: Some(new_crop),
        remaining: base_sow_amount(new_crop),
    };
    Ok(old_crop)
}

/// Harvest 1 crop from cultivated fields into `player.supply` WITHOUT depleting
/// the remaining crop counts on those fields.
///
/// - When `cells` is `None`, harvests every cultivated field (`remaining > 0`).
/// - When `cells` is `Some(indices)`, validates that every index is in bounds,
///   unique, and currently cultivated (`remaining > 0`) before mutating.
pub fn harvest_fields_without_depleting(
    player: &mut Player,
    cells: Option<&[usize]>,
) -> Result<HarvestYield, String> {
    let limit = player.farm.len().min(FARM_CELLS);
    let targets: Vec<(usize, Crop)> = match cells {
        None => (0..limit)
            .filter_map(|c| match player.farm[c].tile {
                Tile::Field {
                    crop: Some(crop),
                    remaining,
                } if remaining > 0 => Some((c, crop)),
                _ => None,
            })
            .collect(),
        Some(indices) => {
            let mut seen = BTreeSet::new();
            let mut list = Vec::with_capacity(indices.len());
            for &c in indices {
                if c >= limit {
                    return Err(format!("field cell {c} is out of bounds"));
                }
                if !seen.insert(c) {
                    return Err(format!("duplicate field cell {c}"));
                }
                match player.farm[c].tile {
                    Tile::Field {
                        crop: Some(crop),
                        remaining,
                    } if remaining > 0 => list.push((c, crop)),
                    _ => return Err(format!("cell {c} is not a cultivated field")),
                }
            }
            list
        }
    };

    let mut yield_out = HarvestYield::default();
    for (_cell, crop) in targets {
        match crop {
            Crop::Wood => continue,
            Crop::Grain => {
                player.supply.gain(Good::Grain, 1);
                yield_out.grain += 1;
            }
            Crop::Vegetable => {
                player.supply.gain(Good::Vegetable, 1);
                yield_out.vegetable += 1;
            }
        }
    }
    Ok(yield_out)
}

/// Add `amount_per_field` crop tokens to each specified field currently planted
/// with `crop` (grounded in `D070` わら肥料: add 1 vegetable to up to 2
/// vegetable fields). Atomic on error; returns total tokens added.
pub fn add_crop_to_matching_fields(
    player: &mut Player,
    cells: &[usize],
    crop: Crop,
    amount_per_field: u8,
) -> Result<u32, String> {
    add_crop_to_matching_cells(&mut player.farm, cells, crop, amount_per_field)
}

/// Slice-based entry point for effects that pay from the supply separately.
pub(crate) fn add_crop_to_matching_cells(
    farm: &mut [Cell],
    cells: &[usize],
    crop: Crop,
    amount_per_field: u8,
) -> Result<u32, String> {
    if amount_per_field == 0 {
        return Err("amount_per_field must be greater than zero".into());
    }
    let limit = farm.len().min(FARM_CELLS);
    let mut seen = BTreeSet::new();
    for &c in cells {
        if c >= limit {
            return Err(format!("field cell {c} is out of bounds"));
        }
        if !seen.insert(c) {
            return Err(format!("duplicate field cell {c}"));
        }
        match farm[c].tile {
            Tile::Field {
                crop: Some(existing),
                remaining,
            } if existing == crop && remaining > 0 => {
                if remaining.checked_add(amount_per_field).is_none() {
                    return Err(format!("crop count overflow on field {c}"));
                }
            }
            _ => {
                return Err(format!("cell {c} is not a planted {crop:?} field"));
            }
        }
    }
    let mut added = 0u32;
    for &c in cells {
        if let Tile::Field { remaining, .. } = &mut farm[c].tile {
            *remaining += amount_per_field;
            added += u32::from(amount_per_field);
        }
    }
    Ok(added)
}

/// Place `amount` crop tokens directly onto an empty field without spending
/// from `player.supply` (for special field-placement effects).
pub fn place_crop_on_empty_field(
    player: &mut Player,
    cell: usize,
    crop: Crop,
    amount: u8,
) -> Result<(), String> {
    if amount == 0 {
        return Err("amount must be greater than zero".into());
    }
    if cell >= player.farm.len().min(FARM_CELLS) {
        return Err(format!("field cell {cell} is out of bounds"));
    }
    if !is_empty_field_cell(player, cell) {
        return Err(format!("cell {cell} is not an empty field"));
    }
    if crop == Crop::Grain && player.vegetable_only_fields.contains(&cell) {
        return Err(format!("cell {cell} only accepts vegetables"));
    }
    player.farm[cell].tile = Tile::Field {
        crop: Some(crop),
        remaining: amount,
    };
    Ok(())
}

fn breeding_threshold(player: &Player, species: Animal) -> u32 {
    if species == Animal::Sheep {
        player.sheep_breeding_threshold()
    } else {
        2
    }
}

/// Find a legal destination for a single newborn of `species` outside the
/// breeding phase (same-species pasture -> empty pasture -> empty unfenced
/// stable -> pet slot), or `None` if ineligible or no capacity exists.
pub fn find_out_of_phase_birth_destination(
    player: &Player,
    species: Animal,
) -> Option<BirthDestination> {
    if player.animal_count(species) < breeding_threshold(player, species) {
        return None;
    }
    if let Some(pasture) = player
        .pastures
        .iter()
        .find(|p| p.animal == Some(species) && p.quantity < player.pasture_capacity(p))
    {
        return Some(BirthDestination::Pasture(pasture.id));
    }
    if let Some(pasture) = player
        .pastures
        .iter()
        .find(|p| p.animal.is_none() && p.quantity < player.pasture_capacity(p))
    {
        return Some(BirthDestination::Pasture(pasture.id));
    }
    if let Some(index) = player.farm.iter().position(|cell| {
        cell.stable && matches!(cell.tile, Tile::Empty) && cell.stable_animal.is_none()
    }) {
        return Some(BirthDestination::Stable(index));
    }
    if player.pet.is_none() {
        return Some(BirthDestination::Pet);
    }
    None
}

/// Returns `true` iff `player` may breed `species` outside the breeding phase
/// (grounded in `D167` 純血種の育成者 and `C084` ライ麦飼料): meets the species
/// count threshold and has farm capacity to house the newborn.
pub fn can_breed_out_of_phase(player: &Player, species: Animal) -> bool {
    find_out_of_phase_birth_destination(player, species).is_some()
}

/// Execute an out-of-breeding-phase optional breeding of 1 newborn of `species`
/// (grounded in `D167` 純血種の育成者 and `C084` ライ麦飼料).
///
/// This is NOT a breeding phase: it does not invoke breeding-phase triggers and
/// requires available capacity for the newborn (`BirthDestination::Discard` is
/// rejected). When `destination` is `None`, selects a legal destination via
/// [`find_out_of_phase_birth_destination`].
pub fn execute_out_of_phase_breeding(
    player: &mut Player,
    species: Animal,
    destination: Option<BirthDestination>,
) -> Result<BirthDestination, String> {
    let required = breeding_threshold(player, species);
    let owned = player.animal_count(species);
    if owned < required {
        return Err(format!(
            "cannot breed {species:?}: have {owned}, need at least {required}"
        ));
    }
    let dest = match destination {
        Some(d) => d,
        None => find_out_of_phase_birth_destination(player, species)
            .ok_or_else(|| format!("no available livestock capacity for newborn {species:?}"))?,
    };
    match &dest {
        BirthDestination::Pasture(id) => {
            let index = player
                .pastures
                .iter()
                .position(|p| p.id == *id)
                .ok_or_else(|| format!("birth pasture {id} not found"))?;
            let pasture = &player.pastures[index];
            if pasture.animal.is_some() && pasture.animal != Some(species) {
                return Err("different species cannot share a pasture".into());
            }
            if pasture.quantity >= player.pasture_capacity(pasture) {
                return Err("birth exceeds pasture capacity".into());
            }
            let target = &mut player.pastures[index];
            target.quantity += 1;
            target.animal = Some(species);
        }
        BirthDestination::Stable(index) => {
            let cell = player
                .farm
                .get_mut(*index)
                .ok_or_else(|| format!("invalid stable index {index}"))?;
            if !cell.stable || !matches!(cell.tile, Tile::Empty) || cell.stable_animal.is_some() {
                return Err("unfenced stable is not empty".into());
            }
            cell.stable_animal = Some(species);
        }
        BirthDestination::Pet => {
            if player.pet.is_some() {
                return Err("house already contains a pet".into());
            }
            player.pet = Some(species);
        }
        BirthDestination::Card(card_id) => {
            let definitions = crate::cards::card_set_full_catalog().definitions;
            crate::card_animal_hold::place(player, card_id, species, &definitions)
                .map_err(|e| format!("cannot place newborn on card {card_id}: {e}"))?;
        }
        BirthDestination::Discard => {
            return Err("out-of-phase breeding requires available livestock capacity".into());
        }
    }
    Ok(dest)
}

/// Swap one major improvement owned by `player_idx` with an available major
/// improvement in `game.public.improvement_market`.
///
/// Atomic on error: validates player index, distinctness, ownership, and market
/// availability before mutating `game`.
pub fn swap_major_improvement(
    game: &mut Game,
    player_idx: usize,
    return_major: Improvement,
    take_major: Improvement,
) -> Result<(), String> {
    if player_idx >= game.public.players.len() {
        return Err(format!("invalid player index {player_idx}"));
    }
    if return_major == take_major {
        return Err("cannot swap a major improvement for itself".into());
    }
    let owned_pos = game.public.players[player_idx]
        .improvements
        .iter()
        .position(|&imp| imp == return_major)
        .ok_or_else(|| format!("player {player_idx} does not own {return_major:?}"))?;
    let market_pos = game
        .public
        .improvement_market
        .iter()
        .position(|&imp| imp == take_major)
        .ok_or_else(|| format!("{take_major:?} is not available in the improvement market"))?;

    game.public.players[player_idx]
        .improvements
        .remove(owned_pos);
    game.public.improvement_market.remove(market_pos);
    game.public.players[player_idx]
        .improvements
        .push(take_major);
    game.public.improvement_market.push(return_major);
    Ok(())
}

/// Directly grant `count` begging cards to `player`, returning the updated
/// total `player.begging` count (grounded in direct begging-card effects).
pub fn grant_begging_cards(player: &mut Player, count: u32) -> Result<u32, String> {
    let updated = player
        .begging
        .checked_add(count)
        .ok_or_else(|| "begging card counter overflow".to_string())?;
    player.begging = updated;
    Ok(updated)
}

//! Common farmyard geometry, room-gap capacity, special field-crop operations,
//! out-of-phase breeding, and major-improvement swap infrastructure
//! (`V11_FARM_GEOMETRY_OPS`).
//!
//! Covers the canonical V11 vocabulary in `docs/bga-card-effect-vocabulary.md`
//! (21 impacted cards; 4 solo blockers: `C084`, `C117`, `D148`, `D167`):
//! - Farm geometry predicates: [`is_cell_unused`], [`is_orthogonally_adjacent_to`],
//!   [`unused_spaces_adjacent_to_house`], [`largest_connected_unused_component`],
//!   [`has_adjacent_unused_spaces_at_least`], [`is_zigzag_s_z_tetromino`] (`D001`),
//!   and [`between_room_gaps_count`] / [`between_room_capacity`] (`D148`).
//! - Special field operations: [`discard_last_field_good_and_sow`] (`D070`, `D071`)
//!   and [`gain_grain_without_removing_from_field`] (`E112`).
//! - Out-of-phase optional breeding (`counts_as_breeding_phase: false`):
//!   [`OutOfPhaseBreedSpec`], [`eligible_out_of_phase_breed_animals`], and
//!   [`validate_out_of_phase_breed_selection`] (`C084`, `D167`).
//! - Other farm operations: [`swap_major_improvement`] (`B015`) and
//!   [`gain_begging_markers`] (`D027`, `D085`, `E159`).
//!
//! Pure module over existing [`Player`] and [`PublicState`] fields — adds zero
//! serialized state and preserves `LOG_VERSION=5` `state_hash()`.

use crate::model::{
    neighbors, Animal, Crop, Good, Improvement, Player, PublicState, Tile, FARM_CELLS,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, VecDeque};

/// Farmyard grid dimensions (3 rows × 5 columns = 15 cells).
pub const FARM_COLS: usize = 5;

/// Craft major improvements (`Joinery` / `Pottery` / `Basketry`) for `B015` 工作台.
pub const CRAFT_MAJOR_IMPROVEMENTS: [Improvement; 3] = [
    Improvement::Joinery,
    Improvement::Pottery,
    Improvement::Basketry,
];

/// Feature classification of a farmyard cell for adjacency queries.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FarmFeatureKind {
    Room,
    Field,
    Pasture,
    Stable,
    Unused,
}

/// Returns `true` iff `cell` is a valid farmyard index that is completely unused
/// (empty tile, no stable, and not inside any pasture).
pub fn is_cell_unused(player: &Player, cell: usize) -> bool {
    if cell >= FARM_CELLS {
        return false;
    }
    let c = &player.farm[cell];
    matches!(c.tile, Tile::Empty)
        && !c.stable
        && !player.pastures.iter().any(|p| p.cells.contains(&cell))
}

/// Returns `true` iff `cell` matches `feature`.
pub fn cell_has_feature(player: &Player, cell: usize, feature: FarmFeatureKind) -> bool {
    if cell >= FARM_CELLS {
        return false;
    }
    match feature {
        FarmFeatureKind::Room => matches!(player.farm[cell].tile, Tile::Room),
        FarmFeatureKind::Field => matches!(player.farm[cell].tile, Tile::Field { .. }),
        FarmFeatureKind::Pasture => player.pastures.iter().any(|p| p.cells.contains(&cell)),
        FarmFeatureKind::Stable => player.farm[cell].stable,
        FarmFeatureKind::Unused => is_cell_unused(player, cell),
    }
}

/// Returns `true` iff `cell` is orthogonally adjacent to at least one cell
/// matching `target` (`orthogonally_adjacent_to`).
pub fn is_orthogonally_adjacent_to(player: &Player, cell: usize, target: FarmFeatureKind) -> bool {
    if cell >= FARM_CELLS {
        return false;
    }
    neighbors(cell)
        .into_iter()
        .any(|nbr| cell_has_feature(player, nbr, target))
}

/// Return all unused farmyard cells orthogonally adjacent to at least one room
/// (`unused_spaces_adjacent_to_house` for `B038`, `D033`).
pub fn unused_spaces_adjacent_to_house(player: &Player) -> Vec<usize> {
    (0..FARM_CELLS)
        .filter(|&i| {
            is_cell_unused(player, i)
                && is_orthogonally_adjacent_to(player, i, FarmFeatureKind::Room)
        })
        .collect()
}

/// Size of the largest orthogonally connected component of unused farmyard cells.
pub fn largest_connected_unused_component(player: &Player) -> usize {
    let mut visited = [false; FARM_CELLS];
    let mut best = 0usize;
    for start in 0..FARM_CELLS {
        if visited[start] || !is_cell_unused(player, start) {
            continue;
        }
        let mut queue = VecDeque::new();
        queue.push_back(start);
        visited[start] = true;
        let mut count = 0usize;
        while let Some(cur) = queue.pop_front() {
            count += 1;
            for nbr in neighbors(cur) {
                if !visited[nbr] && is_cell_unused(player, nbr) {
                    visited[nbr] = true;
                    queue.push_back(nbr);
                }
            }
        }
        best = best.max(count);
    }
    best
}

/// Returns `true` iff the player has at least `min` orthogonally connected
/// unused farmyard spaces (`adjacent_unused_spaces_min` for `B031`).
pub fn has_adjacent_unused_spaces_at_least(player: &Player, min: usize) -> bool {
    largest_connected_unused_component(player) >= min
}

/// Returns `true` iff `cells` consists of exactly 4 distinct farmyard cells
/// forming an S- or Z-shaped zigzag tetromino (`field_shape_is("zigzag_s_z")`
/// for `D001` ジグザグ鍬) in any of the 4 orthogonal orientations.
pub fn is_zigzag_s_z_tetromino(cells: &[usize]) -> bool {
    if cells.len() != 4 {
        return false;
    }
    let unique: BTreeSet<usize> = cells.iter().copied().collect();
    if unique.len() != 4 || unique.iter().any(|&c| c >= FARM_CELLS) {
        return false;
    }
    let coords: Vec<(usize, usize)> = unique
        .iter()
        .map(|&c| (c / FARM_COLS, c % FARM_COLS))
        .collect();
    let min_r = coords.iter().map(|&(r, _)| r).min().unwrap_or(0);
    let min_c = coords.iter().map(|&(_, c)| c).min().unwrap_or(0);
    let mut norm: Vec<(usize, usize)> = coords
        .into_iter()
        .map(|(r, c)| (r - min_r, c - min_c))
        .collect();
    norm.sort_unstable();

    const ZIGZAG_SHAPES: [[(usize, usize); 4]; 4] = [
        // Horizontal S: .XX / XX.
        [(0, 1), (0, 2), (1, 0), (1, 1)],
        // Horizontal Z: XX. / .XX
        [(0, 0), (0, 1), (1, 1), (1, 2)],
        // Vertical S: X. / XX / .X
        [(0, 0), (1, 0), (1, 1), (2, 1)],
        // Vertical Z: .X / XX / X.
        [(0, 1), (1, 0), (1, 1), (2, 0)],
    ];
    ZIGZAG_SHAPES.iter().any(|shape| norm.as_slice() == shape)
}

/// Count unordered orthogonally adjacent pairs of `Tile::Room` cells on the
/// player's farmyard (`D148` 屋内飼育の専門家: gaps between adjacent rooms).
pub fn between_room_gaps_count(player: &Player) -> usize {
    let mut gaps = 0usize;
    for i in 0..FARM_CELLS {
        if !matches!(player.farm[i].tile, Tile::Room) {
            continue;
        }
        for nbr in neighbors(i) {
            if nbr > i && matches!(player.farm[nbr].tile, Tile::Room) {
                gaps += 1;
            }
        }
    }
    gaps
}

/// Total animal capacity provided by gaps between adjacent rooms
/// (`scope: "pasture_capacity_between_rooms"` for `D148`).
pub fn between_room_capacity(player: &Player, capacity_per_gap: u32) -> u32 {
    (between_room_gaps_count(player) as u32).saturating_mul(capacity_per_gap)
}

/// Discard the last remaining crop good (`remaining == 1`) from `cell` and
/// immediately sow `new_crop` on that field (`discard_last_field_good_and_sow`
/// for `D070` わら肥料 / `D071` 植え替え). Returns the discarded [`Crop`].
pub fn discard_last_field_good_and_sow(
    player: &mut Player,
    cell: usize,
    new_crop: Crop,
    extra: bool,
) -> Result<Crop, String> {
    if cell >= FARM_CELLS {
        return Err("field cell out of range".into());
    }
    let discarded_crop = match player.farm[cell].tile {
        Tile::Field {
            crop: Some(c),
            remaining: 1,
        } => c,
        _ => return Err("field must contain exactly 1 crop good".into()),
    };
    if new_crop == Crop::Grain && player.vegetable_only_fields.contains(&cell) {
        return Err("only vegetables may be planted on this field".into());
    }
    let pay_good = match new_crop {
        Crop::Grain => Good::Grain,
        Crop::Vegetable => Good::Vegetable,
    };
    let extra_qty = if extra && player.extra_sow_crop_per_field > 0 {
        1u32
    } else {
        0u32
    };
    player.supply.pay(pay_good, 1 + extra_qty)?;
    let base = match new_crop {
        Crop::Grain => 3u8,
        Crop::Vegetable => 2u8,
    };
    player.farm[cell].tile = Tile::Field {
        crop: Some(new_crop),
        remaining: base + extra_qty as u8,
    };
    Ok(discarded_crop)
}

/// Gain `amount` grain into `player.supply` from a sown grain field `cell`
/// WITHOUT removing goods from the field (`gain_grain_without_removing_from_field`
/// for `E112` 穀物泥棒).
pub fn gain_grain_without_removing_from_field(
    player: &mut Player,
    cell: usize,
    amount: u32,
) -> Result<(), String> {
    if cell >= FARM_CELLS {
        return Err("field cell out of range".into());
    }
    if amount == 0 {
        return Err("amount must be > 0".into());
    }
    match player.farm[cell].tile {
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining,
        } if remaining > 0 => {
            player.supply.gain(Good::Grain, amount);
            Ok(())
        }
        _ => Err("cell must be a sown grain field".into()),
    }
}

/// Specification for an out-of-phase optional breeding effect (`breed_animal`,
/// `counts_as_breeding_phase: false`, e.g. `C084` ライ麦飼料, `D167` 純血種の育成者).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutOfPhaseBreedSpec {
    pub allowed_animals: Vec<Animal>,
    pub exact_types_count: usize,
    pub counts_as_breeding_phase: bool,
}

impl OutOfPhaseBreedSpec {
    /// Breed exactly `exact_types_count` species out of Sheep/Boar/Cattle outside the breeding phase.
    pub fn any_species(exact_types_count: usize) -> Self {
        Self {
            allowed_animals: vec![Animal::Sheep, Animal::Boar, Animal::Cattle],
            exact_types_count,
            counts_as_breeding_phase: false,
        }
    }
}

/// Return all animal species in `spec.allowed_animals` that `player` currently
/// has enough animals to breed (honoring `sheep_breeding_threshold()`).
pub fn eligible_out_of_phase_breed_animals(
    player: &Player,
    spec: &OutOfPhaseBreedSpec,
) -> Vec<Animal> {
    spec.allowed_animals
        .iter()
        .copied()
        .filter(|&animal| {
            let threshold = match animal {
                Animal::Sheep => player.sheep_breeding_threshold(),
                Animal::Boar | Animal::Cattle => 2,
            };
            player.animal_count(animal) >= threshold
        })
        .collect()
}

/// Validate a player's chosen species for an out-of-phase breed effect.
pub fn validate_out_of_phase_breed_selection(
    player: &Player,
    spec: &OutOfPhaseBreedSpec,
    chosen: &[Animal],
) -> Result<(), String> {
    if chosen.len() != spec.exact_types_count {
        return Err(format!(
            "must breed exactly {} animal type(s), got {}",
            spec.exact_types_count,
            chosen.len()
        ));
    }
    let mut seen = BTreeSet::new();
    let eligible = eligible_out_of_phase_breed_animals(player, spec);
    for &animal in chosen {
        if !seen.insert(animal) {
            return Err("duplicate animal species in breed selection".into());
        }
        if !eligible.contains(&animal) {
            return Err("chosen animal species is not eligible to breed".into());
        }
    }
    Ok(())
}

/// Swap an owned major improvement `give` with an unowned major improvement
/// `take` currently in `public.improvement_market` (`swap_major_improvement`,
/// e.g. `B015` 工作台 with `Some(&CRAFT_MAJOR_IMPROVEMENTS)`).
pub fn swap_major_improvement(
    public: &mut PublicState,
    player_id: usize,
    give: Improvement,
    take: Improvement,
    allowed_pool: Option<&[Improvement]>,
) -> Result<(), String> {
    if give == take {
        return Err("cannot swap a major improvement with itself".into());
    }
    if let Some(pool) = allowed_pool {
        if !pool.contains(&give) || !pool.contains(&take) {
            return Err("major improvement is outside the allowed swap pool".into());
        }
    }
    let Some(player) = public.players.get_mut(player_id) else {
        return Err("invalid player index".into());
    };
    let Some(owned_pos) = player.improvements.iter().position(|&imp| imp == give) else {
        return Err("player does not own the improvement to give".into());
    };
    let Some(market_pos) = public
        .improvement_market
        .iter()
        .position(|&imp| imp == take)
    else {
        return Err("requested improvement is not available in the market".into());
    };
    player.improvements[owned_pos] = take;
    public.improvement_market[market_pos] = give;
    Ok(())
}

/// Directly add `count` begging markers to `player` (`gain_begging_marker` for
/// `D027`, `D085`, `E159`).
pub fn gain_begging_markers(player: &mut Player, count: u32) {
    player.begging = player.begging.saturating_add(count);
}

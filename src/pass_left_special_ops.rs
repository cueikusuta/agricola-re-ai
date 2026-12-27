//! Pass-left minor improvement special operations (Issue #577 / Kanban t_cb002165):
//! - `C001` オーバーホール (Overhaul): raze all fences, add up to 3 free fences (max 15 total),
//!   rebuild pastures while preserving all animals (fail closed if animals cannot be housed).
//! - `C008` 植物性肥料 (Plant Fertilizer): add 1 good of the same type to each field with
//!   exactly 1 good remaining.
//! - `D001` ジグザグ鍬 (Zigzag Plow): requires 3 fields in an L-shape; optionally plow 1 empty
//!   cell completing a 4-field S/Z zigzag tetromino.
//! - `E003` 脱穀棒 (Flail): requires owner's worker on Grain Utilization; return that worker
//!   home so it can be placed again this round.
//! - `E004` 落雷 (Lightning Strike): requires >= 1 sown grain field; discard all grain from one
//!   grain field to gain 2 wood per discarded grain.
//! - `E005` 夜の戦利品 (Night Loot): take 1 each of 2 distinct building resources (Wood/Clay/Reed/Stone)
//!   from accumulation spaces with stock >= 1.

use std::collections::{BTreeMap, BTreeSet};

use crate::model::{Animal, Crop, Good, Pasture, Player, Space, Tile};

const FARM_ROWS: usize = 3;
const FARM_COLS: usize = 5;
const MAX_FENCES: usize = 15;

fn add_good(player: &mut Player, good: Good, amount: u32) {
    if amount == 0 {
        return;
    }
    let cur = player.supply.get(good);
    player.supply.set(good, cur + amount);
}

fn orthogonal_neighbors(idx: usize) -> Vec<usize> {
    let r = idx / FARM_COLS;
    let c = idx % FARM_COLS;
    let mut out = Vec::with_capacity(4);
    if r > 0 {
        out.push((r - 1) * FARM_COLS + c);
    }
    if r + 1 < FARM_ROWS {
        out.push((r + 1) * FARM_COLS + c);
    }
    if c > 0 {
        out.push(r * FARM_COLS + (c - 1));
    }
    if c + 1 < FARM_COLS {
        out.push(r * FARM_COLS + (c + 1));
    }
    out
}

fn is_field(player: &Player, idx: usize) -> bool {
    idx < player.farm.len() && matches!(player.farm[idx].tile, Tile::Field { .. })
}

/// Returns `true` if `player` has at least one L-tromino of 3 orthogonally connected fields.
pub fn has_l_shaped_three_fields(player: &Player) -> bool {
    for r in 0..FARM_ROWS {
        for c in 0..FARM_COLS {
            let idx = r * FARM_COLS + c;
            if !is_field(player, idx) {
                continue;
            }
            let has_vert = (r > 0 && is_field(player, (r - 1) * FARM_COLS + c))
                || (r + 1 < FARM_ROWS && is_field(player, (r + 1) * FARM_COLS + c));
            let has_horiz = (c > 0 && is_field(player, r * FARM_COLS + (c - 1)))
                || (c + 1 < FARM_COLS && is_field(player, r * FARM_COLS + (c + 1)));
            if has_vert && has_horiz {
                return true;
            }
        }
    }
    false
}

/// Returns sorted empty farmyard cell indices that, if plowed, complete a 4-field S/Z zigzag
/// tetromino together with 3 existing `Tile::Field` cells (`D001` ジグザグ鍬).
pub fn zigzag_plow_candidates(player: &Player) -> Vec<usize> {
    // 4 orientations of S/Z tetrominoes relative to (r0, c0):
    const SHAPES: [[(usize, usize); 4]; 4] = [
        [(0, 0), (0, 1), (1, 1), (1, 2)], // horizontal Z
        [(1, 0), (1, 1), (0, 1), (0, 2)], // horizontal S
        [(0, 0), (1, 0), (1, 1), (2, 1)], // vertical S
        [(0, 1), (1, 1), (1, 0), (2, 0)], // vertical Z
    ];

    let mut candidates = BTreeSet::new();
    for shape in &SHAPES {
        let max_dr = shape.iter().map(|&(dr, _)| dr).max().unwrap_or(0);
        let max_dc = shape.iter().map(|&(_, dc)| dc).max().unwrap_or(0);
        for r0 in 0..FARM_ROWS.saturating_sub(max_dr) {
            for c0 in 0..FARM_COLS.saturating_sub(max_dc) {
                let cells: [usize; 4] = [
                    (r0 + shape[0].0) * FARM_COLS + (c0 + shape[0].1),
                    (r0 + shape[1].0) * FARM_COLS + (c0 + shape[1].1),
                    (r0 + shape[2].0) * FARM_COLS + (c0 + shape[2].1),
                    (r0 + shape[3].0) * FARM_COLS + (c0 + shape[3].1),
                ];
                let mut field_count = 0usize;
                let mut empty_target = None;
                for &idx in &cells {
                    if is_field(player, idx) {
                        field_count += 1;
                    } else if idx < player.farm.len()
                        && player.farm[idx].tile == Tile::Empty
                        && !player.farm[idx].stable
                        && !crate::cards::future_site_locked(player, idx)
                    {
                        empty_target = Some(idx);
                    }
                }
                if field_count == 3 {
                    if let Some(target) = empty_target {
                        candidates.insert(target);
                    }
                }
            }
        }
    }
    candidates.into_iter().collect()
}

/// Ploughs a specific cell for `D001` ジグザグ鍬 if it completes a zigzag tetromino.
pub fn apply_d001_zigzag_plow_at(player: &mut Player, cell_idx: usize) -> Result<(), String> {
    if !zigzag_plow_candidates(player).contains(&cell_idx) {
        return Err(format!(
            "cell {cell_idx} does not form a valid D001 zigzag field"
        ));
    }
    // C037: this is a newly placed physical field tile, even though
    // the shape is special and the surrounding card passes left.
    player.pay_field_tile_food_cost()?;
    player.farm[cell_idx].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    Ok(())
}

/// Optional auto-plow for `D001` ジグザグ鍬: plows the first valid zigzag candidate if payable.
pub fn apply_d001_zigzag_plow(player: &mut Player) -> Option<usize> {
    let target = zigzag_plow_candidates(player).into_iter().next()?;
    apply_d001_zigzag_plow_at(player, target).ok()?;
    Some(target)
}

/// `C008` 植物性肥料 (Plant Fertilizer): adds 1 good of the same crop to every field with
/// `remaining == 1`. Returns the number of fields incremented.
pub fn apply_c008_plant_fertilizer(player: &mut Player) -> usize {
    let mut updated = 0usize;
    for cell in &mut player.farm {
        if let Tile::Field {
            crop: Some(_),
            remaining,
        } = &mut cell.tile
        {
            if *remaining == 1 {
                *remaining = 2;
                updated += 1;
            }
        }
    }
    updated
}

/// Returns the number of fields currently holding at least 1 grain (`E004` prerequisite).
pub fn sown_grain_field_count(player: &Player) -> usize {
    player
        .farm
        .iter()
        .filter(|cell| {
            matches!(
                cell.tile,
                Tile::Field {
                    crop: Some(Crop::Grain),
                    remaining,
                } if remaining >= 1
            )
        })
        .count()
}

/// `E004` 落雷 (Lightning Strike) targeting a specific grain field cell.
pub fn apply_e004_lightning_strike_at(
    player: &mut Player,
    cell_idx: usize,
    wood_per_grain: u32,
) -> Result<u32, String> {
    if cell_idx >= player.farm.len() {
        return Err("invalid field cell index".into());
    }
    let discarded = match &mut player.farm[cell_idx].tile {
        Tile::Field {
            crop: crop @ Some(Crop::Grain),
            remaining,
        } if *remaining >= 1 => {
            let n = u32::from(*remaining);
            *crop = None;
            *remaining = 0;
            n
        }
        _ => return Err("target cell is not a sown grain field".into()),
    };
    let wood_gained = discarded * wood_per_grain;
    add_good(player, Good::Wood, wood_gained);
    Ok(wood_gained)
}

/// `E004` 落雷 (Lightning Strike) auto-selection: picks the sown grain field with the highest
/// remaining grain (tie-break by lowest index) and grants `discarded * wood_per_grain` wood.
pub fn apply_e004_lightning_strike(
    player: &mut Player,
    wood_per_grain: u32,
) -> Result<u32, String> {
    let best = player
        .farm
        .iter()
        .enumerate()
        .filter_map(|(idx, cell)| match cell.tile {
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining,
            } if remaining >= 1 => Some((idx, remaining)),
            _ => None,
        })
        .max_by(|(idx_a, rem_a), (idx_b, rem_b)| rem_a.cmp(rem_b).then_with(|| idx_b.cmp(idx_a)));

    let Some((target_idx, _)) = best else {
        return Err("E004 requires at least one sown grain field".into());
    };
    apply_e004_lightning_strike_at(player, target_idx, wood_per_grain)
}

/// Returns `true` if `player` currently has a worker placed on `space` (`E003` prerequisite).
pub fn has_worker_on_space(
    used_by_player: &[BTreeSet<Space>],
    player: usize,
    space: Space,
) -> bool {
    used_by_player
        .get(player)
        .is_some_and(|spaces| spaces.contains(&space))
}

/// `E003` 脱穀棒 (Flail): returns `player`'s worker from `space` back home so it can be placed
/// again in the current round.
pub fn apply_e003_return_worker(
    used: &mut BTreeSet<Space>,
    used_by_player: &mut [BTreeSet<Space>],
    workers_placed: &mut [u8],
    player: usize,
    space: Space,
) -> Result<(), String> {
    let Some(player_spaces) = used_by_player.get_mut(player) else {
        return Err("invalid player index".into());
    };
    if !player_spaces.remove(&space) {
        return Err("player does not have a worker on the required action space".into());
    }
    let occupied_by_other = used_by_player
        .iter()
        .enumerate()
        .any(|(idx, spaces)| idx != player && spaces.contains(&space));
    if !occupied_by_other {
        used.remove(&space);
    }
    if let Some(placed) = workers_placed.get_mut(player) {
        *placed = placed.saturating_sub(1);
    }
    Ok(())
}

fn is_building_resource(good: Good) -> bool {
    matches!(good, Good::Wood | Good::Clay | Good::Reed | Good::Stone)
}

/// Counts distinct building resource types currently having stock >= 1 on accumulation spaces.
pub fn distinct_building_resource_types(
    accumulations: &BTreeMap<Space, u32>,
    players: usize,
) -> usize {
    let mut types = BTreeSet::new();
    for (&space, &stock) in accumulations {
        if stock >= 1 {
            if let Some((good, _)) = space.accumulation_for(players) {
                if is_building_resource(good) {
                    types.insert(good);
                }
            }
        }
    }
    types.len()
}

/// `E005` 夜の戦利品 (Night Loot) with explicit chosen building resources.
/// Validates that `chosen_goods` has exactly `count` (2) distinct building resources and that
/// each has at least 1 stock on an accumulation space; fails closed without partial mutation.
pub fn apply_e005_night_loot_selected(
    player: &mut Player,
    accumulations: &mut BTreeMap<Space, u32>,
    players: usize,
    chosen_goods: &[Good],
    count: usize,
) -> Result<Vec<(Space, Good)>, String> {
    if chosen_goods.len() != count {
        return Err(format!(
            "E005 requires exactly {count} distinct building resources"
        ));
    }
    let mut seen = BTreeSet::new();
    for &good in chosen_goods {
        if !is_building_resource(good) {
            return Err("E005 only permits building resources (Wood/Clay/Reed/Stone)".into());
        }
        if !seen.insert(good) {
            return Err("E005 requires different building resource types".into());
        }
    }

    let mut selections = Vec::with_capacity(count);
    for &good in chosen_goods {
        let best_space = accumulations
            .iter()
            .filter_map(|(&space, &stock)| {
                if stock >= 1 {
                    let (space_good, _) = space.accumulation_for(players)?;
                    if space_good == good {
                        return Some((space, stock));
                    }
                }
                None
            })
            .max_by(|(s_a, stock_a), (s_b, stock_b)| {
                stock_a.cmp(stock_b).then_with(|| s_b.cmp(s_a))
            })
            .map(|(space, _)| space)
            .ok_or_else(|| format!("no accumulation space has stock >= 1 for {good:?}"))?;
        selections.push((best_space, good));
    }

    for &(space, good) in &selections {
        if let Some(stock) = accumulations.get_mut(&space) {
            *stock -= 1;
        }
        add_good(player, good, 1);
    }
    Ok(selections)
}

/// `E005` 夜の戦利品 (Night Loot) auto-selection: selects `count` distinct building resource
/// types available on accumulation spaces (prefers Stone > Reed > Clay > Wood) and takes 1 each.
pub fn apply_e005_night_loot_auto(
    player: &mut Player,
    accumulations: &mut BTreeMap<Space, u32>,
    players: usize,
    count: usize,
) -> Result<Vec<(Space, Good)>, String> {
    const PRIORITY: [Good; 4] = [Good::Stone, Good::Reed, Good::Clay, Good::Wood];
    let mut chosen = Vec::with_capacity(count);
    for good in PRIORITY {
        let has_stock = accumulations.iter().any(|(&space, &stock)| {
            stock >= 1
                && space
                    .accumulation_for(players)
                    .is_some_and(|(g, _)| g == good)
        });
        if has_stock {
            chosen.push(good);
            if chosen.len() == count {
                break;
            }
        }
    }
    if chosen.len() < count {
        return Err("insufficient distinct building resource types on accumulation spaces".into());
    }
    apply_e005_night_loot_selected(player, accumulations, players, &chosen, count)
}

fn regions_form_single_cluster(regions: &[Vec<usize>]) -> bool {
    if regions.len() <= 1 {
        return true;
    }
    let mut visited = BTreeSet::from([0usize]);
    loop {
        let before = visited.len();
        for (idx, region) in regions.iter().enumerate() {
            if visited.contains(&idx) {
                continue;
            }
            let touches = region.iter().any(|&cell| {
                orthogonal_neighbors(cell).into_iter().any(|adj| {
                    regions
                        .iter()
                        .enumerate()
                        .any(|(j, other)| visited.contains(&j) && other.contains(&adj))
                })
            });
            if touches {
                visited.insert(idx);
            }
        }
        if visited.len() == before {
            break;
        }
    }
    visited.len() == regions.len()
}

fn assign_animals_to_pastures(
    pastures: &mut [Pasture],
    capacities: &[u32],
    species_counts: &[(Animal, u32)],
    idx: usize,
) -> bool {
    if idx == species_counts.len() {
        return true;
    }
    let (animal, mut remaining) = species_counts[idx];
    if remaining == 0 {
        return assign_animals_to_pastures(pastures, capacities, species_counts, idx + 1);
    }

    // Try greedy packing into empty pastures sorted by capacity descending for this species,
    // using backtracking across candidate subsets when multiple species exist.
    let mut empty_indices: Vec<usize> = pastures
        .iter()
        .enumerate()
        .filter_map(|(i, p)| p.animal.is_none().then_some(i))
        .collect();
    empty_indices.sort_by(|&a, &b| capacities[b].cmp(&capacities[a]));

    let mut assigned = Vec::new();
    for p_idx in empty_indices {
        if remaining == 0 {
            break;
        }
        let take = remaining.min(capacities[p_idx]);
        if take > 0 {
            pastures[p_idx].animal = Some(animal);
            pastures[p_idx].quantity = take;
            remaining -= take;
            assigned.push(p_idx);
        }
    }
    if remaining == 0 && assign_animals_to_pastures(pastures, capacities, species_counts, idx + 1) {
        return true;
    }
    for p_idx in assigned {
        pastures[p_idx].animal = None;
        pastures[p_idx].quantity = 0;
    }
    false
}

/// `C001` オーバーホール (Overhaul): raze all existing fences, add up to `free_fences` free
/// fences from supply (max 15 total), and rebuild pastures to `new_regions`.
/// Existing animals in pastures (and any stables newly enclosed in pastures) are preserved;
/// fails closed without mutating `player` if the rebuilt layout cannot house them or exceeds
/// the fence budget. Returns the final fence count.
pub fn apply_c001_overhaul_with_regions(
    player: &mut Player,
    free_fences: usize,
    new_regions: &[Vec<usize>],
) -> Result<usize, String> {
    if new_regions.is_empty() {
        return Err("C001 rebuild requires at least one pasture region".into());
    }
    if !regions_form_single_cluster(new_regions) {
        return Err("C001 rebuilt pastures must form a single orthogonal cluster".into());
    }

    let fence_budget = (player.fences.len() + free_fences).min(MAX_FENCES);
    let mut working = player.clone();

    // Collect animals from existing pastures.
    let mut animal_totals: BTreeMap<Animal, u32> = BTreeMap::new();
    for pasture in &working.pastures {
        if let Some(animal) = pasture.animal {
            *animal_totals.entry(animal).or_insert(0) += pasture.quantity;
        }
    }

    // Raze all existing fences and pasture tiles.
    working.fences.clear();
    working.pastures.clear();
    for cell in &mut working.farm {
        if matches!(cell.tile, Tile::Pasture { .. }) {
            cell.tile = Tile::Empty;
        }
    }

    // Validate regions and compute rebuilt fence edges via canonical fencing geometry.
    let edges = crate::engine::fence_edges(&working, new_regions)
        .ok_or_else(|| "invalid C001 pasture layout".to_string())?;
    if edges.len() > fence_budget {
        return Err(format!(
            "C001 fence budget exceeded: need {}, budget {}",
            edges.len(),
            fence_budget
        ));
    }

    // Any unfenced stable that becomes enclosed moves its animals into the pasture pool.
    for region in new_regions {
        for &cell_idx in region {
            if let Some(animal) = working.farm[cell_idx].stable_animal.take() {
                let extra = std::mem::take(&mut working.farm[cell_idx].stable_extra);
                *animal_totals.entry(animal).or_insert(0) += 1 + extra;
            }
        }
    }

    // Assign IDs, then bind sown B072 fields to the same physical regions
    // before calculating where animals fit.
    for (idx, region) in new_regions.iter().enumerate() {
        let id = (idx + 1) as u8;
        for &cell_idx in region {
            working.farm[cell_idx].tile = Tile::Pasture { id };
        }
        working.pastures.push(Pasture {
            id,
            cells: region.clone(),
            animal: None,
            quantity: 0,
        });
    }
    player.rebind_b072_fields(&mut working)?;
    let capacities: Vec<_> = working
        .pastures
        .iter()
        .map(|pasture| {
            if working.b072_field(pasture).is_some() {
                // Apply the same capacity and modifiers as normal play.
                // Preserve the pre-existing capacity calculation elsewhere.
                return working.pasture_capacity(pasture);
            }
            let stables = pasture
                .cells
                .iter()
                .filter(|&&cell| working.farm[cell].stable)
                .count();
            (pasture.cells.len() as u32) * 2 * (1u32 << stables)
        })
        .collect();

    let mut species_counts: Vec<(Animal, u32)> = animal_totals
        .into_iter()
        .filter(|&(_, count)| count > 0)
        .collect();
    species_counts.sort_by_key(|&(_, count)| std::cmp::Reverse(count));

    if !assign_animals_to_pastures(&mut working.pastures, &capacities, &species_counts, 0) {
        return Err("C001 rebuilt pastures cannot house existing animals".into());
    }

    working.fences = edges;
    let final_fences = working.fences.len();
    *player = working;
    Ok(final_fences)
}

/// Auto-rebuild for `C001` オーバーホール when played without an explicit custom layout:
/// attempts to expand an existing pasture by 1 adjacent empty cell using up to `free_fences`
/// free fences (within the 15-fence cap). If no expansion is legal (e.g. 0 existing pastures),
/// leaves the farmyard intact and returns the current fence count.
pub fn apply_c001_overhaul_auto(player: &mut Player, free_fences: usize) -> Result<usize, String> {
    if player.pastures.is_empty() {
        return Ok(player.fences.len());
    }
    let base_regions: Vec<Vec<usize>> = player.pastures.iter().map(|p| p.cells.clone()).collect();
    for p_idx in 0..base_regions.len() {
        let mut adj_candidates = BTreeSet::new();
        for &cell in &base_regions[p_idx] {
            for nb in orthogonal_neighbors(cell) {
                if player.farm[nb].tile == Tile::Empty
                    && !crate::cards::future_site_locked(player, nb)
                {
                    adj_candidates.insert(nb);
                }
            }
        }
        for nb in adj_candidates {
            let mut trial = base_regions.clone();
            trial[p_idx].push(nb);
            if let Ok(new_fences) = apply_c001_overhaul_with_regions(player, free_fences, &trial) {
                return Ok(new_fences);
            }
        }
    }
    Ok(player.fences.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c008_increments_only_single_remaining_fields() {
        let mut p = Player::new(0, 0);
        p.farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        p.farm[2].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        p.farm[3].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        p.farm[4].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };

        assert_eq!(apply_c008_plant_fertilizer(&mut p), 2);
        assert_eq!(
            p.farm[1].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 2
            }
        );
        assert_eq!(
            p.farm[2].tile,
            Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 2
            }
        );
        assert_eq!(
            p.farm[3].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 2
            }
        );
        assert_eq!(
            p.farm[4].tile,
            Tile::Field {
                crop: None,
                remaining: 0
            }
        );
    }

    #[test]
    fn d001_l_shape_prereq_and_zigzag_plow_candidates() {
        let mut p = Player::new(0, 0);
        // 3 collinear fields in row 0 (cells 1, 2, 3) -> NOT an L-shape
        for idx in [1, 2, 3] {
            p.farm[idx].tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
        }
        assert!(!has_l_shaped_three_fields(&p));

        // Change to L-shape: (0,1)=1, (0,2)=2, (1,2)=7 -> corner at (0,2)
        p.farm[3].tile = Tile::Empty;
        p.farm[7].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        assert!(has_l_shaped_three_fields(&p));

        let candidates = zigzag_plow_candidates(&p);
        // Completing horizontal Z: (1,3)=8, or vertical Z: (1,1)=6 -> wait:
        // {1,2,7,8} = [(0,1),(0,2),(1,2),(1,3)] -> horizontal Z!
        // {1,2,7,11}: not S/Z; {2,7,6,11}: needs 6 and 11.
        assert!(candidates.contains(&8));
        apply_d001_zigzag_plow_at(&mut p, 8).unwrap();
        assert!(matches!(p.farm[8].tile, Tile::Field { .. }));
    }

    #[test]
    fn e003_returns_worker_from_grain_utilization() {
        let mut used = BTreeSet::from([Space::GrainUtilization, Space::MeetingPlace]);
        let mut used_by_player = vec![
            BTreeSet::from([Space::GrainUtilization, Space::MeetingPlace]),
            BTreeSet::new(),
        ];
        let mut workers_placed = vec![2u8, 0u8];

        assert!(has_worker_on_space(
            &used_by_player,
            0,
            Space::GrainUtilization
        ));
        assert!(!has_worker_on_space(
            &used_by_player,
            1,
            Space::GrainUtilization
        ));

        apply_e003_return_worker(
            &mut used,
            &mut used_by_player,
            &mut workers_placed,
            0,
            Space::GrainUtilization,
        )
        .unwrap();
        assert!(!used.contains(&Space::GrainUtilization));
        assert!(!used_by_player[0].contains(&Space::GrainUtilization));
        assert_eq!(workers_placed[0], 1);
    }

    #[test]
    fn e004_discards_grain_field_for_double_wood() {
        let mut p = Player::new(0, 0);
        assert!(apply_e004_lightning_strike(&mut p, 2).is_err());

        p.farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        p.farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3,
        };
        assert_eq!(sown_grain_field_count(&p), 2);
        let wood = apply_e004_lightning_strike(&mut p, 2).unwrap();
        assert_eq!(wood, 6);
        assert_eq!(p.supply.get(Good::Wood), 6);
        assert_eq!(
            p.farm[2].tile,
            Tile::Field {
                crop: None,
                remaining: 0
            }
        );
        assert_eq!(
            p.farm[1].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 1
            }
        );
    }

    #[test]
    fn e005_night_loot_normal_same_type_and_insufficient_types() {
        // Mirrors data/bga-card-tests/E005.json (E005-normal, E005-same-type, E005-insufficient-types)
        let mut p = Player::new(0, 0);
        let mut acc = BTreeMap::from([(Space::Forest, 3u32), (Space::ClayPit, 1u32)]);

        // E005-same-type: rejected without mutation
        assert!(
            apply_e005_night_loot_selected(&mut p, &mut acc, 2, &[Good::Wood, Good::Wood], 2)
                .is_err()
        );
        assert_eq!(acc[&Space::Forest], 3);

        // E005-normal: wood + clay succeeds and decrements both spaces
        let taken =
            apply_e005_night_loot_selected(&mut p, &mut acc, 2, &[Good::Wood, Good::Clay], 2)
                .unwrap();
        assert_eq!(taken.len(), 2);
        assert_eq!(p.supply.get(Good::Wood), 1);
        assert_eq!(p.supply.get(Good::Clay), 1);
        assert_eq!(acc[&Space::Forest], 2);
        assert_eq!(acc[&Space::ClayPit], 0);

        // E005-insufficient-types: now only Forest (Wood) has stock >= 1 -> rejected
        assert_eq!(distinct_building_resource_types(&acc, 2), 1);
        assert!(apply_e005_night_loot_auto(&mut p, &mut acc, 2, 2).is_err());
    }

    #[test]
    fn c001_overhaul_rebuilds_pastures_with_free_fences_and_preserves_animals() {
        let mut p = Player::new(0, 0);
        // Existing 1-cell pasture at cell 2 (4 fences) holding 2 sheep
        p.farm[2].tile = Tile::Pasture { id: 1 };
        p.pastures.push(Pasture {
            id: 1,
            cells: vec![2],
            animal: Some(Animal::Sheep),
            quantity: 2,
        });
        p.fences = crate::engine::fence_edges(&Player::new(0, 0), &[vec![2]]).unwrap();
        assert_eq!(p.fences.len(), 4);

        // Rebuild into a 2-cell pasture at [3, 4] (needs 6 fences <= 4 + 3 = 7)
        let final_fences = apply_c001_overhaul_with_regions(&mut p, 3, &[vec![3, 4]]).unwrap();
        assert_eq!(final_fences, 6);
        assert_eq!(p.farm[2].tile, Tile::Empty);
        assert_eq!(p.pastures.len(), 1);
        assert_eq!(p.pastures[0].animal, Some(Animal::Sheep));
        assert_eq!(p.pastures[0].quantity, 2);

        // Exceeding fence budget (6 + 3 = 9; a 2x2 + split or 3 disjoint? Try 10-fence shape)
        // 4 cells in a 1x4 row [1,2,3,4] needs 10 fences > 6 + 3 = 9 -> rejected
        assert!(apply_c001_overhaul_with_regions(&mut p, 3, &[vec![1, 2, 3, 4]]).is_err());
        assert_eq!(p.fences.len(), 6);
    }
}

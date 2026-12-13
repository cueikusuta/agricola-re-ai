use super::*;

/// B149 屋外飼育人 (Open Air Farmer): build a pasture on exactly `region`
/// (the caller validated two adjacent empty cells), paying `wood` flat for the
/// fences as the card text demands (not per fence segment).
pub(crate) fn build_specified_pasture(p: &mut Player, region: &[usize], wood: u32) -> Result<()> {
    p.supply.pay(Good::Wood, wood)?;
    p.fences.extend(crate::model::pasture_border(region));
    let id = p.pastures.iter().map(|q| q.id).max().map_or(0, |n| n + 1);
    for &i in region {
        p.farm[i].tile = Tile::Pasture { id };
    }
    p.pastures.push(crate::model::Pasture {
        id,
        cells: region.to_vec(),
        animal: None,
        quantity: 0,
    });
    take_clay_from_cells(p, region);
    Ok(())
}

/// Canonical fence segments, 6x4 lattice vertices. 5x3 cell grid.
fn border(i: usize) -> [(u8, u8); 4] {
    let x = (i % 5) as u8;
    let y = (i / 5) as u8;
    let pts = [
        y * 6 + x,
        y * 6 + x + 1,
        (y + 1) * 6 + x,
        (y + 1) * 6 + x + 1,
    ];
    [
        (pts[0], pts[1]),
        (pts[2], pts[3]),
        (pts[0], pts[2]),
        (pts[1], pts[3]),
    ]
}

pub(super) fn boundary(cells: &[usize]) -> BTreeSet<(u8, u8)> {
    let mut edges = BTreeSet::new();
    for &cell in cells {
        for edge in border(cell) {
            if !edges.insert(edge) {
                edges.remove(&edge);
            }
        }
    }
    edges
}

/// Legal one-cell pasture option used by the default detail policy.
/// Check fresh fence cost, the 15 fence limit, and adjacency.
pub fn single_cell_pasture(p: &Player) -> Option<usize> {
    (0..FARM_CELLS).find(|&i| {
        if !matches!(p.farm[i].tile, Tile::Empty) {
            return false;
        }
        if crate::cards::future_site_locked(p, i) {
            return false;
        }
        if !p.pastures.is_empty()
            && !neighbors(i)
                .iter()
                .any(|&j| matches!(p.farm[j].tile, Tile::Pasture { .. }))
        {
            return false;
        }
        let edges = boundary(&[i]);
        let extra = edges.difference(&p.fences).count();
        extra <= p.fence_material_budget() as usize && p.fences.len() + extra <= 15
    })
}

pub(super) fn connected(cells: &[usize]) -> bool {
    if cells.is_empty() {
        return false;
    }
    let set: BTreeSet<_> = cells.iter().copied().collect();
    let mut found = BTreeSet::new();
    let mut q = VecDeque::from([cells[0]]);
    while let Some(i) = q.pop_front() {
        if found.insert(i) {
            for j in neighbors(i) {
                if set.contains(&j) {
                    q.push_back(j)
                }
            }
        }
    }
    found.len() == set.len()
}

/// Free single-cell pasture build (B002 小牧場 Mini Pasture): fence one empty
/// farmyard cell into a pasture at no wood cost.
///
/// Rule constraints mirrored from `build_pastures` (2016 Lookout fencing):
/// the cell must be an empty farmyard cell (no room/field), a stable on the
/// cell is rejected so animal conservation never enters the picture, the new
/// border segments must stay within the 15-segment fence limit, and the cell
/// becomes a fresh empty pasture (`animal: None, quantity: 0`). Placement
/// (which cell) is a detail decision made by the caller, not by this rule.
pub(crate) fn build_free_single_cell_pasture(p: &mut Player, cell: usize) -> Result<()> {
    if cell >= FARM_CELLS {
        return Err("pasture cell out of range".into());
    }
    if !matches!(p.farm[cell].tile, Tile::Empty) {
        return Err("a pasture can only be fenced on an empty farmyard cell".into());
    }
    if p.farm[cell].stable {
        return Err("a stable cannot be fenced in by a free pasture build".into());
    }
    let edges = boundary(&[cell]);
    if p.fences.len() + edges.iter().filter(|e| !p.fences.contains(*e)).count() > 15 {
        return Err("fence limit 15".into());
    }
    let id = p.pastures.iter().map(|q| q.id).max().map_or(0, |n| {
        n.checked_add(1).ok_or("pasture id overflow").unwrap()
    });
    p.farm[cell].tile = Tile::Pasture { id };
    p.pastures.push(Pasture {
        id,
        cells: vec![cell],
        animal: None,
        quantity: 0,
    });
    p.fences.extend(edges);
    Ok(())
}

/// Empty farmyard cells a free single-cell pasture (B002) may legally fence:
/// empty, unstabled, and — when the player already owns a pasture — touching
/// an existing pasture (2016 Lookout: new fences extend the fence network).
pub(crate) fn free_single_cell_pasture_candidates(p: &Player) -> Vec<usize> {
    (0..FARM_CELLS)
        .filter(|&i| {
            matches!(p.farm[i].tile, Tile::Empty)
                && !p.farm[i].stable
                && (p.pastures.is_empty()
                    || neighbors(i)
                        .iter()
                        .any(|&j| matches!(p.farm[j].tile, Tile::Pasture { .. })))
        })
        .collect()
}

/// A deterministic candidate for an *empty* pasture split. An occupied
/// pasture can also be split, but must provide a detailed animal allocation.
pub fn split_candidate(p: &Player) -> Option<Vec<Vec<usize>>> {
    if p.fences.len() >= 15 {
        return None;
    }
    for pasture in &p.pastures {
        if pasture.cells.len() < 2 || pasture.quantity > 0 {
            continue;
        }
        for &one in &pasture.cells {
            let rest = pasture
                .cells
                .iter()
                .copied()
                .filter(|&i| i != one)
                .collect::<Vec<_>>();
            if !connected(&rest) {
                continue;
            }
            let cost = boundary(&[one])
                .union(&boundary(&rest))
                .filter(|e| !p.fences.contains(e))
                .count();
            if cost <= p.fence_material_budget() as usize && p.fences.len() + cost <= 15 {
                return Some(vec![rest, vec![one]]);
            }
        }
    }
    None
}

/// An occupied pasture may legally be divided by an internal fence.
/// Supply an explicit, capacity-safe distribution of its existing animals.
/// Exhaustive but bounded fallback for a pasture whose valid split is not
/// obtained by isolating a single cell (e.g. two 2x2 components joined at one edge).
/// Called only when the cheaper, common-case candidates fail.
pub fn general_split_candidate(
    player: &Player,
) -> Option<(Vec<Vec<usize>>, Vec<PastureOccupancy>)> {
    if player.fences.len() >= 15 || player.fence_material_budget() == 0 {
        return None;
    }
    for pasture in &player.pastures {
        let count = pasture.cells.len();
        if count < 2 {
            continue;
        }
        for mask in 1..((1usize << count) - 1) {
            // One orientation per unordered partition.
            if mask & 1 == 0 {
                continue;
            }
            let (first, second): (Vec<_>, Vec<_>) = pasture
                .cells
                .iter()
                .copied()
                .enumerate()
                .partition::<Vec<_>, _>(|&(i, _)| mask & (1usize << i) != 0);
            let first = first.into_iter().map(|(_, cell)| cell).collect::<Vec<_>>();
            let second = second.into_iter().map(|(_, cell)| cell).collect::<Vec<_>>();
            if first.is_empty() || second.is_empty() || !connected(&first) || !connected(&second) {
                continue;
            }
            let mut edges = boundary(&first);
            edges.extend(boundary(&second));
            let added = edges.difference(&player.fences).count();
            if player.fences.len() + added > 15 || added > player.fence_material_budget() as usize {
                continue;
            }
            let first_capacity = player.pasture_capacity(&Pasture {
                id: pasture.id,
                cells: first.clone(),
                animal: pasture.animal,
                quantity: 0,
            });
            let second_capacity = player.pasture_capacity(&Pasture {
                id: pasture.id,
                cells: second.clone(),
                animal: pasture.animal,
                quantity: 0,
            });
            let a = pasture.quantity.min(first_capacity);
            let b = pasture.quantity - a;
            if b > second_capacity {
                continue;
            }
            let allocations = [a, b]
                .into_iter()
                .map(|quantity| PastureOccupancy {
                    animal: if quantity == 0 { None } else { pasture.animal },
                    quantity,
                })
                .collect();
            return Some((vec![first, second], allocations));
        }
    }
    None
}

pub fn split_occupied_candidate(p: &Player) -> Option<(Vec<Vec<usize>>, Vec<PastureOccupancy>)> {
    if p.fences.len() >= 15 {
        return None;
    }
    for pasture in &p.pastures {
        if pasture.cells.len() < 2 || pasture.quantity == 0 {
            continue;
        }
        let species = pasture.animal?;
        for &isolated in &pasture.cells {
            let rest = pasture
                .cells
                .iter()
                .copied()
                .filter(|&cell| cell != isolated)
                .collect::<Vec<_>>();
            if !connected(&rest) {
                continue;
            }
            let new_edges = boundary(&[isolated])
                .union(&boundary(&rest))
                .copied()
                .collect::<BTreeSet<_>>();
            let additional = new_edges.difference(&p.fences).count();
            if p.fences.len() + additional > 15 || additional > p.fence_material_budget() as usize {
                continue;
            }
            let remaining_area = Pasture {
                id: pasture.id,
                cells: rest.clone(),
                animal: Some(species),
                quantity: 0,
            };
            let single_area = Pasture {
                id: pasture.id,
                cells: vec![isolated],
                animal: Some(species),
                quantity: 0,
            };
            let capacity_rest = p.pasture_capacity(&remaining_area);
            let capacity_single = p.pasture_capacity(&single_area);
            let amount_rest = pasture.quantity.min(capacity_rest);
            let amount_single = pasture.quantity - amount_rest;
            if amount_single > capacity_single {
                continue;
            }
            let occupancy = [amount_rest, amount_single]
                .into_iter()
                .map(|quantity| PastureOccupancy {
                    animal: if quantity == 0 { None } else { Some(species) },
                    quantity,
                })
                .collect::<Vec<_>>();
            return Some((vec![rest, vec![isolated]], occupancy));
        }
    }
    None
}

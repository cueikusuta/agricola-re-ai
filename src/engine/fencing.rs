use super::*;

pub(super) fn can_fence(p: &Player) -> bool {
    single_cell_pasture(p).is_some()
        || split_candidate(p).is_some()
        || split_occupied_candidate(p).is_some()
        || general_split_candidate(p).is_some()
}

/// Whether a fence edge borders at least one field tile (C016 畑の柵).
fn edge_touches_field(p: &Player, edge: (u8, u8)) -> bool {
    (0..FARM_CELLS).any(|i| {
        matches!(p.farm[i].tile, Tile::Field { .. }) && crate::model::cell_edges(i).contains(&edge)
    })
}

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

/// Fence segments implied by the changed regions plus every unchanged pasture,
/// matching `build_pastures`. Rejects disconnected/out-of-bounds/overlapping
/// regions and any construction that would demolish fencing.
pub(crate) fn fence_edges(p: &Player, regions: &[Vec<usize>]) -> Option<BTreeSet<(u8, u8)>> {
    let mut edges = BTreeSet::new();
    let mut affected = BTreeSet::new();
    let mut covered = BTreeSet::new();
    for region in regions {
        if region.is_empty() || region.iter().any(|&i| i >= FARM_CELLS) || !connected(region) {
            return None;
        }
        for &i in region {
            if !covered.insert(i) {
                return None;
            }
            if let Tile::Pasture { id } = p.farm[i].tile {
                affected.insert(id);
            }
        }
        edges.extend(boundary(region));
    }
    for old in &p.pastures {
        if affected.contains(&old.id) && old.cells.iter().any(|cell| !covered.contains(cell)) {
            return None;
        }
    }
    for pasture in p.pastures.iter().filter(|q| !affected.contains(&q.id)) {
        edges.extend(boundary(&pasture.cells));
    }
    if edges.len() > 15 || !p.fences.is_subset(&edges) {
        return None;
    }
    Some(edges)
}

/// Fence segments the player still has to pay for after their free fence
/// wood (A088 生け垣管理人) is applied. Only the NEW segments of one fencing
/// action count; existing fence segments are never charged.
pub(crate) fn fence_due(p: &Player, segments: u32) -> u32 {
    segments.saturating_sub(p.free_fence_wood)
}

/// Whether the player can pay for `segments` NEW fence segments right now.
/// `fence_due` already subtracts `free_fence_wood` (A088). Without A016 the
/// due must be covered by wood alone; with the substitution the due may be
/// split freely between wood and clay (e.g. due 3 as wood 2 + clay 1), so the
/// check is whether *some* split is affordable: `wood + clay >= due`. The two
/// materials are never both charged beyond the due.
pub(crate) fn fence_affordable(p: &Player, segments: u32) -> bool {
    let due = fence_due(p, segments);
    if p.fence_material_substitution {
        p.supply.wood + p.supply.clay >= due
    } else {
        p.supply.wood >= due
    }
}

/// Pay for `segments` NEW fence segments: free fence wood first (via
/// `fence_due`), then the owner's chosen wood/clay split.
///
/// `clay_segments` is how many of the due segments the owner pays in clay;
/// `due - clay_segments` is paid in wood. `0` means the default split: wood
/// first, clay only for the remainder wood cannot cover — clay is never
/// automatically consumed ahead of wood. With the split fixed, this never
/// deducts more than `due` in total and never deducts both materials for the
/// same segment. Without the substitution `clay_segments` must be `0`:
/// the full due is paid in wood.
fn pay_fence_segments(p: &mut Player, segments: u32, clay_segments: u32) -> Result<()> {
    let due = fence_due(p, segments);
    if clay_segments > due {
        return Err(format!(
            "clay fence payment {clay_segments} exceeds the due {due}"
        ));
    }
    if p.fence_material_substitution {
        // Default split (clay_segments == 0): use wood first, clay only for
        // the part wood cannot cover. An explicit choice is honoured as-is.
        let clay = if clay_segments == 0 {
            due.saturating_sub(p.supply.wood).min(p.supply.clay)
        } else {
            clay_segments
        };
        let wood = due - clay;
        if clay > p.supply.clay {
            return Err(format!(
                "insufficient clay for fence payment: need {clay}, have {}",
                p.supply.clay
            ));
        }
        if wood > p.supply.wood {
            return Err(format!(
                "insufficient wood for fence payment: need {wood}, have {}",
                p.supply.wood
            ));
        }
        p.supply.pay(Good::Clay, clay)?;
        p.supply.pay(Good::Wood, wood)?;
    } else {
        // Without the A016 substitution there is no clay share: the full
        // due is paid in wood.
        if clay_segments > 0 {
            return Err("clay fence payment requires the A016 substitution".into());
        }
        if due > p.supply.wood {
            return Err(format!(
                "insufficient wood for fence payment: need {due}, have {}",
                p.supply.wood
            ));
        }
        p.supply.pay(Good::Wood, due)?;
    }
    Ok(())
}

/// A priced fencing proposal, or `None` if it is unaffordable or over the
/// 15-segment limit.
pub(super) fn fence_proposal(
    p: &Player,
    regions: Vec<Vec<usize>>,
    occupancy: Option<Vec<PastureOccupancy>>,
    kind: &str,
) -> Option<crate::hints::FenceProposal> {
    let edges = fence_edges(p, &regions)?;
    let cost = edges.difference(&p.fences).count() as u32;
    if cost == 0
        || (!fence_affordable(p, cost) && cost > p.fence_material_budget())
        || p.fences.len() + cost as usize > 15
    {
        return None;
    }
    Some(crate::hints::FenceProposal {
        pastures: regions,
        occupancy,
        cost_wood: cost,
        kind: kind.into(),
    })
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
        (fence_affordable(p, extra as u32) || extra <= p.fence_material_budget() as usize)
            && p.fences.len() + extra <= 15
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

/// A fencing action supplies the *complete new regions* of every affected
/// pasture, not merely the newly fenced cells. Existing fence segments cannot
/// be removed. A split with animals requires explicit occupancy decisions.
pub(super) fn build_pastures(
    p: &mut Player,
    regions: &[Vec<usize>],
    occupancy: Option<&[PastureOccupancy]>,
    clay_segments: u32,
) -> Result<()> {
    if regions.is_empty() {
        return Err("must add or split a pasture".into());
    }
    if let Some(values) = occupancy {
        if values.len() != regions.len() {
            return Err("one occupancy per changed pasture required".into());
        }
    }
    let previous_animals = [Animal::Sheep, Animal::Boar, Animal::Cattle].map(|a| p.animal_count(a));
    let mut visited = BTreeSet::new();
    let mut affected = BTreeSet::new();
    for region in regions {
        if region.is_empty() || region.iter().any(|&i| i >= FARM_CELLS) || !connected(region) {
            return Err("invalid/disconnected pasture region".into());
        }
        for &i in region {
            if !visited.insert(i) {
                return Err("overlapping proposed pastures".into());
            }
            if crate::cards::future_site_locked(p, i) {
                return Err("future building site locks this space".into());
            }
            match p.farm[i].tile {
                Tile::Empty => {}
                Tile::Pasture { id } => {
                    affected.insert(id);
                }
                _ => return Err("room or field cannot be fenced".into()),
            }
        }
    }
    // Cover all cells of a modified pasture. In particular, a subset of an
    // existing occupied pasture cannot simply be deleted.
    for original in &p.pastures {
        if affected.contains(&original.id) && original.cells.iter().any(|c| !visited.contains(c)) {
            return Err("changed pasture must account for every old cell".into());
        }
    }
    // Every newly proposed region must connect to an existing pasture, or
    // (if there are none) to the other regions built in this single action.
    let existing: BTreeSet<_> = p
        .pastures
        .iter()
        .flat_map(|q| q.cells.iter().copied())
        .collect();
    if !existing.is_empty() {
        let mut connected_regions = regions
            .iter()
            .enumerate()
            .filter(|(_, r)| r.iter().any(|i| existing.contains(i)))
            .map(|(i, _)| i)
            .collect::<BTreeSet<_>>();
        loop {
            let old_len = connected_regions.len();
            for (idx, region) in regions.iter().enumerate() {
                if !connected_regions.contains(&idx)
                    && region.iter().any(|i| {
                        neighbors(*i).into_iter().any(|adj| {
                            existing.contains(&adj)
                                || regions.iter().enumerate().any(|(j, r)| {
                                    connected_regions.contains(&j) && r.contains(&adj)
                                })
                        })
                    })
                {
                    connected_regions.insert(idx);
                }
            }
            if connected_regions.len() == old_len {
                break;
            }
        }
        if connected_regions.len() != regions.len() {
            return Err("new pasture is not adjacent to existing pasture".into());
        }
    } else if regions.len() > 1 {
        let mut connected_regions = BTreeSet::from([0usize]);
        loop {
            let n = connected_regions.len();
            for (idx, r) in regions.iter().enumerate() {
                if !connected_regions.contains(&idx)
                    && r.iter().any(|i| {
                        neighbors(*i).into_iter().any(|adj| {
                            regions
                                .iter()
                                .enumerate()
                                .any(|(j, v)| connected_regions.contains(&j) && v.contains(&adj))
                        })
                    })
                {
                    connected_regions.insert(idx);
                }
            }
            if n == connected_regions.len() {
                break;
            }
        }
        if connected_regions.len() != regions.len() {
            return Err("new pastures must be adjacent".into());
        }
    }
    let unchanged = p
        .pastures
        .iter()
        .filter(|q| !affected.contains(&q.id))
        .cloned()
        .collect::<Vec<_>>();
    let mut edges = BTreeSet::new();
    for region in &unchanged {
        edges.extend(boundary(&region.cells));
    }
    for region in regions {
        edges.extend(boundary(region));
    }
    if !p.fences.is_subset(&edges) {
        return Err("fences cannot be demolished".into());
    }
    let new_edges: Vec<(u8, u8)> = edges.difference(&p.fences).copied().collect();
    if new_edges.is_empty() {
        return Err("fencing must place at least one new fence".into());
    }
    if edges.len() > 15 {
        return Err("fence limit 15".into());
    }
    // Fence cost depends on edge attributes:
    // - C016 畑の柵 (one-shot flag): an edge bordering a field tile costs nothing.
    // - E016 茨の垣根: an outer-perimeter edge costs nothing.
    // - B030 棒杭柵: an outer-perimeter edge accepts 2 wood from stock instead
    //   of a fence piece and is worth 1 bonus point at scoring.
    let field_free = p.free_field_fences_once;
    p.free_field_fences_once = false;
    let mut wood = 0u32;
    // First pass: calculate base wood cost (1 wood per edge, free edges skipped)
    let mut perimeter_edges = Vec::new();
    for &edge in &new_edges {
        if field_free && edge_touches_field(p, edge) {
            continue;
        }
        if crate::model::is_perimeter_edge(edge) {
            if p.free_outer_edge_fences {
                continue;
            }
            if p.palisade_perimeter_fences {
                perimeter_edges.push(edge);
                wood += 1;
                continue;
            }
        }
        wood += 1;
    }

    if p.palisade_perimeter_fences && !perimeter_edges.is_empty() {
        let mut substitutions = 0;
        for _ in perimeter_edges {
            let extra_wood = 1;
            let total_wood_with_sub = wood + extra_wood;
            let effective_cost = total_wood_with_sub.saturating_sub(p.free_fence_wood);
            if p.supply.get(Good::Wood) >= effective_cost {
                wood += extra_wood;
                substitutions += 1;
            } else {
                break;
            }
        }
        p.perimeter_fence_wood_substitutions += substitutions;
    }

    // Pay the computed wood cost. Holders of the legacy A016 flag (or an
    // explicit `clay_segments` choice) go through the shared fence-payment
    // helper, which factors free fence wood in via `fence_due` (`wood` here
    // is the segment count the helper expects: due = wood - free_fence_wood).
    // Everyone else pays through the generic FenceBuilding substitution
    // resolution so edge-attribute costs and SubstituteCost rules compose.
    if p.fence_material_substitution || clay_segments > 0 {
        pay_fence_segments(p, wood, clay_segments)?;
    } else {
        let effective_wood = wood.saturating_sub(p.free_fence_wood);
        p.pay_with_substitutions(
            crate::model::CostSubstitutionScope::FenceBuilding,
            &BTreeMap::from([(Good::Wood, effective_wood)]),
        )?;
    }
    let mut next_id = p.pastures.iter().map(|q| q.id).max().map_or(0, |n| n + 1);
    let mut assigned_ids = BTreeSet::new();
    let mut updated = Vec::new();
    for (ix, region) in regions.iter().enumerate() {
        let old_ids = region
            .iter()
            .filter_map(|&i| match p.farm[i].tile {
                Tile::Pasture { id } => Some(id),
                _ => None,
            })
            .collect::<BTreeSet<_>>();
        let id = if old_ids.len() == 1
            && !assigned_ids.contains(old_ids.iter().next().expect("one id"))
        {
            *old_ids.iter().next().expect("one id")
        } else {
            let new_id = next_id;
            next_id = next_id.checked_add(1).ok_or("pasture id overflow")?;
            new_id
        };
        assigned_ids.insert(id);
        let mut animal = None;
        let mut quantity = 0;
        if let Some(values) = occupancy {
            animal = values[ix].animal;
            quantity = values[ix].quantity;
            if (quantity == 0) != animal.is_none() {
                return Err("occupancy species/count mismatch".into());
            }
        } else {
            // Automatic relocation is allowed only if the old animal-holding
            // pasture is assigned in its entirety to a unique destination.
            for old in &p.pastures {
                if old.quantity == 0 || !old.cells.iter().any(|i| region.contains(i)) {
                    continue;
                }
                if !old.cells.iter().all(|i| region.contains(i)) {
                    return Err("split with animals needs explicit allocation".into());
                }
                if animal.is_some() && animal != old.animal {
                    return Err("species conflict in pasture".into());
                }
                animal = old.animal;
                quantity += old.quantity;
            }
            for &i in region {
                if let Some(species) = p.farm[i].stable_animal {
                    if animal.is_some() && animal != Some(species) {
                        return Err("stable animal species conflict".into());
                    }
                    animal = Some(species);
                    quantity += 1;
                }
            }
        }
        updated.push(Pasture {
            id,
            cells: region.clone(),
            animal,
            quantity,
        });
    }
    for pasture in &updated {
        for &i in &pasture.cells {
            p.farm[i].tile = Tile::Pasture { id: pasture.id };
            p.farm[i].stable_animal = None;
        }
    }
    p.pastures = unchanged.into_iter().chain(updated).collect();
    p.fences = edges;
    for pasture in &p.pastures {
        if pasture.quantity > p.pasture_capacity(pasture) {
            return Err("overfull pasture after fencing".into());
        }
    }
    let afterward = [Animal::Sheep, Animal::Boar, Animal::Cattle].map(|a| p.animal_count(a));
    if afterward != previous_animals {
        return Err("fencing must conserve existing animals".into());
    }
    // A040 陶工の中庭: newly fenced (used) spaces hand their clay over.
    take_clay_from_cells(p, &visited.iter().copied().collect::<Vec<_>>());
    Ok(())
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
            if (fence_affordable(p, cost as u32) || cost <= p.fence_material_budget() as usize)
                && p.fences.len() + cost <= 15
            {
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
    // A016 substitution holders can pay a new fence segment in clay (via
    // either the legacy flag or a generic FenceBuilding substitution, both
    // reflected in fence_material_budget / the clay check), so only a player
    // who cannot pay for any segment at all is excluded here.
    if player.fences.len() >= 15
        || (player.fence_material_budget() == 0
            && !(player.fence_material_substitution && player.supply.clay > 0))
    {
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
            if player.fences.len() + added > 15
                || (!fence_affordable(player, added as u32)
                    && added > player.fence_material_budget() as usize)
            {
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
            if p.fences.len() + additional > 15
                || (!fence_affordable(p, additional as u32)
                    && additional > p.fence_material_budget() as usize)
            {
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

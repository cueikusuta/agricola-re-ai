use super::*;

pub(crate) fn can_fence(p: &Player) -> bool {
    single_cell_pasture(p).is_some()
        || split_candidate(p).is_some()
        || split_occupied_candidate(p).is_some()
        || general_split_candidate(p).is_some()
}

/// C016's field edges can make a plan payable even when the ordinary raw
/// material budget is too small. Validate the ordinary split and single-cell
/// candidates, then enumerate connected empty subsets only when a field exists
/// and those candidates were not affordable. The farm has 15 cells, so this
/// is bounded and only runs for this one-shot offer.
pub(crate) fn can_fence_with_field_discount(p: &Player) -> bool {
    if !p.free_field_fences_once {
        return false;
    }
    // Include occupied splits and discounts such as C088, even with no wood.
    if general_split_candidate(p).is_some() {
        return true;
    }
    let empty = (0..FARM_CELLS)
        .filter(|&i| {
            matches!(p.farm[i].tile, Tile::Empty) && !crate::cards::future_site_locked(p, i)
        })
        .collect::<Vec<_>>();
    if empty
        .iter()
        .any(|&i| discounted_fence_wood(p, &[vec![i]], None).is_some())
    {
        return true;
    }
    if !p
        .farm
        .iter()
        .any(|cell| matches!(cell.tile, Tile::Field { .. }))
        || !empty.iter().any(|&i| {
            neighbors(i)
                .iter()
                .any(|&j| matches!(p.farm[j].tile, Tile::Field { .. }))
        })
    {
        return false;
    }
    for mask in 1usize..(1usize << empty.len()) {
        let region = empty
            .iter()
            .enumerate()
            .filter_map(|(index, &i)| (mask & (1usize << index) != 0).then_some(i))
            .collect::<Vec<_>>();
        if region.len() < 2 || !connected(&region) {
            continue;
        }
        if !region.iter().any(|&i| {
            neighbors(i)
                .iter()
                .any(|&j| matches!(p.farm[j].tile, Tile::Field { .. }))
        }) {
            continue;
        }
        let edges = boundary(&region);
        if !p.fence_layout_fits(p.fences.union(&edges).count()) {
            continue;
        }
        if discounted_fence_wood(p, &[region], None).is_some() {
            return true;
        }
    }
    false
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
    if region.len() != 2
        || region
            .iter()
            .any(|&i| i >= FARM_CELLS || !matches!(p.farm[i].tile, Tile::Empty) || p.farm[i].stable)
    {
        return Err("specified pasture requires two empty unstabled cells".into());
    }
    let layout = validate_fence_layout(p, &[region.to_vec()])?;
    let edges = layout.edges;
    p.supply.pay(Good::Wood, wood)?;
    p.fences.extend(edges);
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

pub fn boundary(cells: &[usize]) -> BTreeSet<(u8, u8)> {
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
/// regions, totals over the 15-fence personal supply, and any construction
/// that would demolish fencing.
pub(crate) fn fence_edges(p: &Player, regions: &[Vec<usize>]) -> Option<BTreeSet<(u8, u8)>> {
    validate_fence_layout(p, regions)
        .ok()
        .map(|layout| layout.edges)
}

/// One geometric certificate shared by previews, ordinary fencing and
/// card-granted construction. The new layout is closed, preserves every old
/// cell and edge, and keeps all pastures in one edge-connected network.
struct FenceLayout {
    visited: BTreeSet<usize>,
    unchanged: Vec<Pasture>,
    edges: BTreeSet<(u8, u8)>,
    new_edges: Vec<(u8, u8)>,
}

fn validate_fence_layout(p: &Player, regions: &[Vec<usize>]) -> Result<FenceLayout> {
    if regions.is_empty() {
        return Err("must add or split a pasture".into());
    }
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
        // A B072 pasture is also one field. Until subdivision is ruled,
        // do not move the field or its capacity penalty to a new region.
        if affected.contains(&original.id)
            && p.b072_field(original).is_some()
            && !regions.iter().any(|cells| original.has_same_cells(cells))
        {
            return Err("fencing cannot change the boundaries of a B072 field".into());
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
    if !p.fence_layout_fits(edges.len()) {
        return Err("fence limit 15".into());
    }
    Ok(FenceLayout {
        visited,
        unchanged,
        edges,
        new_edges,
    })
}

/// A granted fencing action can stack discounts that cannot be expressed
/// as a raw segment budget. Quote exactly what the actual action would pay.
fn discounted_fence_wood(
    p: &Player,
    regions: &[Vec<usize>],
    occupancy: Option<&[PastureOccupancy]>,
) -> Option<u32> {
    let mut trial = p.clone();
    build_pastures_inner(
        &mut trial,
        regions,
        occupancy,
        None,
        Some(Space::Fencing),
        None,
    )
    .ok()?;
    Some(p.supply.wood.saturating_sub(trial.supply.wood))
}

/// A priced fencing proposal, or `None` if it is unaffordable or over the
/// 15-segment limit.
pub(super) fn fence_proposal(
    p: &Player,
    budget: u32,
    regions: Vec<Vec<usize>>,
    occupancy: Option<Vec<PastureOccupancy>>,
    kind: &str,
) -> Option<crate::hints::FenceProposal> {
    let cost = if p.free_field_fences_once || p.free_outer_edge_fences {
        discounted_fence_wood(p, &regions, occupancy.as_deref())?
    } else {
        let edges = fence_edges(p, &regions)?;
        let cost = edges.difference(&p.fences).count() as u32;
        if cost == 0 || cost > budget {
            return None;
        }
        cost
    };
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
        if p.free_outer_edge_fences {
            return discounted_fence_wood(p, &[vec![i]], None).is_some();
        }
        extra <= p.fence_material_budget() as usize && p.fence_budget_used() + extra <= 15
    })
}

/// E149 真夜中の柵作り: find a legal single-cell pasture site for the
/// midnight fence building effect. This is similar to `single_cell_pasture`
/// but respects `allow_over_15_fences` and ignores the fence material budget
/// (since the fences are built for free from stolen materials).
/// Returns the first legal cell in farm order, or None if no site exists.
pub fn find_free_fence_site_for_e149(p: &Player, allow_over_15_fences: bool) -> Option<usize> {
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
        if extra == 0 {
            return false; // no new fence segments needed
        }
        // Check material budget (ignored for E149 since fences are free)
        // Check 15-fence limit
        if !allow_over_15_fences && p.fence_budget_used() + extra > 15 {
            return false;
        }
        true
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
#[cfg(test)]
pub(super) fn build_pastures(
    p: &mut Player,
    regions: &[Vec<usize>],
    occupancy: Option<&[PastureOccupancy]>,
) -> Result<()> {
    build_pastures_with_plan(p, regions, occupancy, None)
}

pub(crate) fn build_pastures_with_plan(
    p: &mut Player,
    regions: &[Vec<usize>],
    occupancy: Option<&[PastureOccupancy]>,
    substitution_plan: Option<&crate::model::CostSubstitutionPlan>,
) -> Result<()> {
    build_pastures_with_plan_on_space(p, regions, occupancy, substitution_plan, None)
}

pub(crate) fn build_pastures_with_plan_on_space(
    p: &mut Player,
    regions: &[Vec<usize>],
    occupancy: Option<&[PastureOccupancy]>,
    substitution_plan: Option<&crate::model::CostSubstitutionPlan>,
    active_space: Option<crate::model::Space>,
) -> Result<()> {
    // C016's one-shot discount must survive a rejected fencing choice. The
    // ordinary builder can fail after payment/occupancy checks, so discard
    // all trial changes when that card's discount is active.
    if p.free_field_fences_once {
        let mut trial = p.clone();
        build_pastures_inner(
            &mut trial,
            regions,
            occupancy,
            substitution_plan,
            active_space,
            None,
        )?;
        *p = trial;
        return Ok(());
    }
    build_pastures_inner(p, regions, occupancy, substitution_plan, active_space, None)
}

/// A card grants fencing at a printed flat wood price instead of the ordinary
/// per-segment charge (E088 柵作りの達人: 2 wood for 3 fences or 3 wood for 4
/// fences). The geometry, the animal conservation and the 15-segment limit stay
/// the canonical [`build_pastures_inner`] checks; only the wood charge is
/// replaced, and the layout must add exactly `fences` new segments. Fence
/// discounts, free-fence credit and substitution plans do not apply because the
/// card prints the whole price.
pub(crate) fn build_pastures_at_printed_fence_price(
    p: &mut Player,
    regions: &[Vec<usize>],
    occupancy: Option<&[PastureOccupancy]>,
    wood: u32,
    fences: u32,
) -> Result<()> {
    // Atomic for card effects: a rejected printed-price build must not leave a
    // payment or a partially applied layout behind.
    let mut trial = p.clone();
    build_pastures_inner(
        &mut trial,
        regions,
        occupancy,
        None,
        None,
        Some((wood, fences)),
    )?;
    *p = trial;
    Ok(())
}

fn build_pastures_inner(
    p: &mut Player,
    regions: &[Vec<usize>],
    occupancy: Option<&[PastureOccupancy]>,
    substitution_plan: Option<&crate::model::CostSubstitutionPlan>,
    active_space: Option<crate::model::Space>,
    printed_price: Option<(u32, u32)>,
) -> Result<()> {
    if let Some(values) = occupancy {
        if values.len() != regions.len() {
            return Err("one occupancy per changed pasture required".into());
        }
    }
    let previous_animals = [Animal::Sheep, Animal::Boar, Animal::Cattle].map(|a| p.animal_count(a));
    let FenceLayout {
        visited,
        unchanged,
        edges,
        new_edges,
    } = validate_fence_layout(p, regions)?;
    // Fence cost depends on edge attributes:
    // - C016 畑の柵 (one-shot flag): an edge bordering a field tile costs nothing.
    // - E016 茨の垣根: an outer-perimeter edge costs nothing.
    // - B030 棒杭柵: an outer-perimeter edge accepts 2 wood from stock instead
    //   of a fence piece and is worth 1 bonus point at scoring.
    let field_free = printed_price.is_none() && p.free_field_fences_once;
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

    if printed_price.is_none() && p.palisade_perimeter_fences && !perimeter_edges.is_empty() {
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

    let c088_free = if p.played_cards.iter().any(|id| id == "C088") {
        (p.fences.len() + new_edges.len()).saturating_sub(12.max(p.fences.len())) as u32
    } else {
        0
    };
    let wood_after_c088 = wood.saturating_sub(c088_free);
    let scoped_wood = if p.space_scoped_discounts.is_empty() {
        wood_after_c088
    } else {
        let base_map = BTreeMap::from([(Good::Wood, wood_after_c088)]);
        let discounted = crate::field_sow_occ_ops::apply_space_scoped_discounts(
            &base_map,
            &p.space_scoped_discounts,
            active_space,
            crate::field_sow_occ_ops::DiscountTarget::FenceBuilding,
        );
        discounted.get(&Good::Wood).copied().unwrap_or(0)
    };
    let effective_wood = match printed_price {
        // A printed flat price covers exactly the printed number of segments and
        // ignores fence discounts, free-fence credit and substitutions.
        Some((printed_wood, printed_fences)) => {
            if new_edges.len() != printed_fences as usize {
                return Err(format!(
                    "printed price covers {printed_fences} fences but the layout adds {}",
                    new_edges.len()
                ));
            }
            printed_wood
        }
        None => scoped_wood.saturating_sub(p.free_fence_wood),
    };
    if printed_price.is_some() {
        p.supply.pay(Good::Wood, effective_wood)?;
    } else {
        let sub_result = p.pay_with_substitution_plan(
            crate::model::CostSubstitutionScope::FenceBuilding,
            &BTreeMap::from([(Good::Wood, effective_wood)]),
            substitution_plan,
        );
        if let Err(err) = sub_result {
            // An empty plan explicitly declines all substitutions.
            if !p.flexible_cost_substitutions.is_empty() && substitution_plan.is_none() {
                let costs = BTreeMap::from([(Good::Wood, effective_wood)]);
                let payment = crate::field_sow_occ_ops::resolve_flexible_cost(
                    &p.supply,
                    &costs,
                    &p.flexible_cost_substitutions,
                    crate::field_sow_occ_ops::FlexibleCostScope::FenceBuilding,
                )
                .ok_or_else(|| err.clone())?;
                for (good, amount) in payment {
                    p.supply.pay(good, amount)?;
                }
            } else {
                return Err(err);
            }
        }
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
                    // An unfenced stable may hold several animals of one
                    // species (E012 / C089); fencing takes all of them into the
                    // new pasture, not just the first.
                    animal = Some(species);
                    // E012 permits multiple same-species animals in one
                    // unfenced stable. Transfer the entire physical holding.
                    quantity += 1 + p.farm[i].stable_extra;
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
            // The stable keeps standing inside the new pasture, but its animals
            // now count against the pasture, so both the species and the extra
            // head count must be cleared (`stable_extra` without a species is an
            // invalid layout).
            p.farm[i].stable_animal = None;
            p.farm[i].stable_extra = 0;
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
    if printed_price.is_none() {
        p.free_field_fences_once = false;
    }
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
/// Per the printed B002 card (Mini Pasture), when the player already owns a
/// pasture the new pasture must touch an existing pasture; with no pasture
/// yet there is no adjacency requirement. The adjacency rule is enforced
/// here in the legality check itself, not only in the candidate selection.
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
    if !p.pastures.is_empty()
        && !neighbors(cell)
            .iter()
            .any(|&j| matches!(p.farm[j].tile, Tile::Pasture { .. }))
    {
        return Err("a free pasture must be adjacent to an existing pasture".into());
    }
    let edges = boundary(&[cell]);
    if p.fence_budget_used() + edges.iter().filter(|e| !p.fences.contains(*e)).count() > 15 {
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

/// E149 真夜中の柵作り: build one single-cell pasture for free from the
/// taken unbuilt fence materials. Mirrors `build_free_single_cell_pasture`
/// but the 15-segment fence limit may be exceeded when
/// `allow_over_15_fences` is set, per the printed card.
pub(crate) fn build_free_single_cell_pasture_for_e149(
    p: &mut Player,
    cell: usize,
    allow_over_15_fences: bool,
) -> Result<()> {
    if cell >= FARM_CELLS {
        return Err("pasture cell out of range".into());
    }
    if !matches!(p.farm[cell].tile, Tile::Empty) {
        return Err("a pasture can only be fenced on an empty farmyard cell".into());
    }
    if p.farm[cell].stable {
        return Err("a stable cannot be fenced in by a free pasture build".into());
    }
    if !p.pastures.is_empty()
        && !neighbors(cell)
            .iter()
            .any(|&j| matches!(p.farm[j].tile, Tile::Pasture { .. }))
    {
        return Err("a free pasture must be adjacent to an existing pasture".into());
    }
    let edges = boundary(&[cell]);
    let extra = edges.iter().filter(|e| !p.fences.contains(*e)).count();
    if extra == 0 {
        return Err("fencing must place at least one new fence".into());
    }
    if !allow_over_15_fences && p.fence_budget_used() + extra > 15 {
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
    if p.fence_budget_used() >= 15 {
        return None;
    }
    for pasture in &p.pastures {
        if pasture.cells.len() < 2 || pasture.quantity > 0 || p.b072_field(pasture).is_some() {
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
            if cost <= p.fence_material_budget() as usize && p.fence_budget_used() + cost <= 15 {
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
    let budget = player.fence_material_budget() as usize;
    let discounted = player.free_field_fences_once;
    if player.fence_budget_used() >= 15 || (!discounted && budget == 0) {
        return None;
    }
    for pasture in &player.pastures {
        let count = pasture.cells.len();
        if count < 2 || player.b072_field(pasture).is_some() {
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
            if player.fence_budget_used() + added > 15 || (!discounted && added > budget) {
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
                .collect::<Vec<_>>();
            let regions = vec![first, second];
            if discounted {
                let quote = discounted_fence_wood(player, &regions, Some(&allocations));
                if quote.is_none() {
                    continue;
                }
            }
            return Some((regions, allocations));
        }
    }
    None
}

pub fn split_occupied_candidate(p: &Player) -> Option<(Vec<Vec<usize>>, Vec<PastureOccupancy>)> {
    if p.fence_budget_used() >= 15 {
        return None;
    }
    for pasture in &p.pastures {
        if pasture.cells.len() < 2 || pasture.quantity == 0 || p.b072_field(pasture).is_some() {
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
            if p.fence_budget_used() + additional > 15
                || additional > p.fence_material_budget() as usize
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

#[cfg(test)]
mod b002_free_pasture_legality_tests {
    use super::*;

    fn player_with_pasture_at(cell: usize) -> Player {
        let mut p = Player::new(0, 0);
        p.farm[cell].tile = Tile::Pasture { id: 1 };
        p.pastures.push(Pasture {
            id: 1,
            cells: vec![cell],
            animal: None,
            quantity: 0,
        });
        p
    }

    #[test]
    fn b002_first_pasture_needs_no_adjacent_pasture() {
        let mut p = Player::new(0, 0);
        // Cell 14 has no pasture anywhere on the farm yet.
        build_free_single_cell_pasture(&mut p, 14).expect("first free pasture must build");
        assert_eq!(p.pastures.len(), 1);
    }

    #[test]
    fn b002_rejects_non_adjacent_cell_when_pasture_exists() {
        let mut p = player_with_pasture_at(0);
        let err = build_free_single_cell_pasture(&mut p, 14)
            .expect_err("non-adjacent free pasture must be rejected");
        assert!(err.contains("adjacent"), "unexpected error: {err}");
        assert_eq!(p.pastures.len(), 1, "rejected build must not add a pasture");
    }

    #[test]
    fn b002_accepts_adjacent_cell_when_pasture_exists() {
        let mut p = player_with_pasture_at(0);
        build_free_single_cell_pasture(&mut p, 1).expect("adjacent cell must be legal");
        assert_eq!(p.pastures.len(), 2);
    }
}

#[cfg(test)]
mod b072_pasture_boundary_tests {
    use super::*;

    fn fence(pastures: Vec<Vec<usize>>) -> Action {
        Action {
            space: Space::Fencing,
            detail: Detail::Fence { pastures },
        }
    }

    #[test]
    fn b072_fencing_keeps_the_sown_region_in_both_split_orders() {
        use crate::cards::{card_set_for_game, CardKind};

        let set = card_set_for_game(2, true);
        assert!(set.definition("B072").is_some());
        let mut hands = vec![vec!["B072".to_owned()], Vec::new()];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut filler = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != "B072");
            for (seat, hand) in hands.iter_mut().enumerate() {
                let take = if seat == 0 && kind == CardKind::MinorImprovement {
                    6
                } else {
                    7
                };
                hand.extend(filler.by_ref().take(take).map(|card| card.id.clone()));
            }
        }
        let config = Config {
            players: 2,
            seed: 1,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards_and_hands_with_start_player(
            config.clone(),
            set.clone(),
            hands.clone(),
            0,
        )
        .unwrap();
        let plain = |space| Action {
            space,
            detail: Detail::None,
        };
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "B072".into(),
            },
        })
        .unwrap();
        for space in [Space::ReedBank, Space::GrainSeeds, Space::ClayPit] {
            game.apply(plain(space)).unwrap();
        }
        for round in 2..4 {
            assert_eq!(game.public.round, round);
            for space in [
                Space::Forest,
                Space::Fishing,
                Space::DayLaborer,
                Space::ClayPit,
            ] {
                game.apply(plain(space)).unwrap();
            }
        }
        assert_eq!(game.public.round, 4);
        game.apply(fence(vec![vec![6, 7]])).unwrap();
        game.apply(plain(Space::ReedBank)).unwrap();
        game.apply(Action {
            space: Space::GrainUtilization,
            detail: Detail::Sow {
                plantings: vec![Plant {
                    cell: 7,
                    crop: Crop::Grain,
                    extra: false,
                }],
                bake: 0,
            },
        })
        .unwrap();
        game.apply(plain(Space::ClayPit)).unwrap();
        assert_eq!(game.public.round, 5);
        let owner = &game.public.players[0];
        assert_eq!(owner.pasture_capacity(&owner.pastures[0]), 2);
        assert_eq!(owner.fields(), 1);
        assert!(owner.b072_field(&owner.pastures[0]).unwrap().slots[0].is_some());
        assert!(split_candidate(owner).is_none());
        assert!(general_split_candidate(owner).is_none());
        let before = game.save_json().unwrap();
        for regions in [vec![vec![6], vec![7]], vec![vec![7], vec![6]]] {
            let mut branch = game.clone();
            assert!(branch
                .apply(fence(regions))
                .unwrap_err()
                .contains("B072 field"));
            assert_eq!(branch.save_json().unwrap(), before);
        }

        // Adding a separate pasture remains legal, even if the full layout
        // repeats the original region in its reverse cell order.
        game.apply(fence(vec![vec![8], vec![7, 6]])).unwrap();
        let owner = &game.public.players[0];
        let sown = owner
            .pastures
            .iter()
            .find(|p| p.cells.contains(&7))
            .unwrap();
        let other = owner.pastures.iter().find(|p| p.cells == vec![8]).unwrap();
        assert_eq!(owner.pasture_capacity(sown), 2);
        assert!(owner.b072_field(sown).unwrap().slots[0].is_some());
        assert_eq!(owner.pasture_capacity(other), 2);
        assert!(owner.b072_field(other).is_none());
        assert_eq!(owner.fields(), 1);

        let loaded = Game::load_json(&game.save_json().unwrap()).unwrap();
        assert_eq!(loaded.public, game.public);
        let replay = Game::replay_with_setup_and_start_player(
            config,
            set,
            Some(hands),
            Some(0),
            &game.log.events,
        )
        .unwrap();
        assert_eq!(replay.public, game.public);

        // C001 may rebuild the same regions with fresh numeric pasture IDs.
        // It must remap the field by geometry, not move it to the first ID.
        for regions in [vec![vec![8], vec![7, 6]], vec![vec![6, 7], vec![8]]] {
            let mut rebuilt = owner.clone();
            for pasture in &mut rebuilt.pastures {
                pasture.animal = Some(Animal::Sheep);
                pasture.quantity = if pasture.cells.contains(&7) { 1 } else { 2 };
            }
            crate::pass_left_special_ops::apply_c001_overhaul_with_regions(
                &mut rebuilt,
                3,
                &regions,
            )
            .unwrap();
            let sown = rebuilt
                .pastures
                .iter()
                .find(|p| p.cells.contains(&7))
                .unwrap();
            let other = rebuilt
                .pastures
                .iter()
                .find(|p| p.cells == vec![8])
                .unwrap();
            assert_eq!(rebuilt.pasture_capacity(sown), 2);
            assert_eq!(rebuilt.fields(), 1);
            assert!(rebuilt.b072_field(sown).unwrap().slots[0].is_some());
            assert!(rebuilt.b072_field(other).is_none());
            assert_eq!(rebuilt.animal_count(Animal::Sheep), 3);
            assert!(rebuilt
                .pastures
                .iter()
                .all(|pasture| pasture.quantity <= rebuilt.pasture_capacity(pasture)));
        }
        let mut rebuilt = owner.clone();
        assert!(
            crate::pass_left_special_ops::apply_c001_overhaul_with_regions(
                &mut rebuilt,
                3,
                &[vec![6], vec![7], vec![8]],
            )
            .unwrap_err()
            .contains("B072 field")
        );
        assert_eq!(&rebuilt, owner);
    }

    #[test]
    fn b072_same_shape_rebuild_keeps_the_normal_modified_capacity() {
        let mut player = Player::new(0, 0);
        player.supply.wood = 4;
        build_pastures(&mut player, &[vec![6]], None).unwrap();
        player.played_cards.push("B072".into());
        player.lawn_fertilizer_size_one = true;
        player.supply.grain = 1;
        sow(
            &mut player,
            &[Plant {
                cell: 6,
                crop: Crop::Grain,
                extra: false,
            }],
        )
        .unwrap();
        player.pastures[0].animal = Some(Animal::Sheep);
        player.pastures[0].quantity = 2;
        assert_eq!(player.pasture_capacity(&player.pastures[0]), 2);

        crate::pass_left_special_ops::apply_c001_overhaul_with_regions(&mut player, 0, &[vec![6]])
            .unwrap();
        assert_eq!(player.pasture_capacity(&player.pastures[0]), 2);
        assert_eq!(player.pastures[0].quantity, 2);
        assert!(player.b072_field(&player.pastures[0]).unwrap().slots[0].is_some());
    }
}

#[cfg(test)]
mod canonical_pasture_layout_tests {
    use super::*;

    #[test]
    fn geometry_quote_commit_and_card_pasture_reject_the_same_disconnected_cells() {
        let mut player = Player::new(0, 0);
        player.supply.wood = 30;
        build_pastures_with_plan(&mut player, &[vec![6, 7]], None, None).unwrap();
        let before = player.clone();
        for illegal in [
            vec![vec![14]],
            vec![vec![13, 14]],
            vec![vec![7]],
            vec![vec![0]],
            vec![vec![6, 7, 8]],
        ] {
            assert!(fence_edges(&player, &illegal).is_none(), "{illegal:?}");
            let mut trial = player.clone();
            assert!(build_pastures_with_plan(&mut trial, &illegal, None, None).is_err());
            assert_eq!(trial, before);
        }
        assert!(build_specified_pasture(&mut player, &[13, 14], 2).is_err());
        assert_eq!(player, before);
        let split = vec![vec![6], vec![7]];
        let expected = fence_edges(&player, &split).unwrap();
        assert!(player.fences.is_subset(&expected));
        build_pastures_with_plan(&mut player, &split, None, None).unwrap();
        assert_eq!(player.fences, expected);
        assert_eq!(player.pastures.len(), 2);
        let before_wood = player.supply.wood;
        build_specified_pasture(&mut player, &[8, 9], 2).unwrap();
        assert_eq!(player.supply.wood, before_wood - 2);
        assert_eq!(player.pastures.len(), 3);
    }
}

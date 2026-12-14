use super::*;

pub(super) fn room_material(p: &Player) -> Good {
    match p.house {
        House::Wood => Good::Wood,
        House::Clay => Good::Clay,
        House::Stone => Good::Stone,
    }
}

fn next_house(h: House, has_conservator: bool) -> Option<(House, Good)> {
    match h {
        House::Wood => {
            if has_conservator {
                Some((House::Stone, Good::Stone))
            } else {
                Some((House::Clay, Good::Clay))
            }
        }
        House::Clay => Some((House::Stone, Good::Stone)),
        House::Stone => None,
    }
}

/// Renovation target and extra stone discount for `p`, honoring C013 Wood
/// Slide Hammer: the first renovation from a wooden house with at least
/// `min_wooden_rooms` rooms may go directly to stone, paying `discount` less
/// stone. The condition (`house == Wood && rooms >= min_wooden_rooms`) is
/// evaluated at renovation time and no longer holds after the renovation, so
/// no use-count ledger is kept. `extra_discount` only applies when the
/// effective target is stone (i.e. `direct_to_stone` fired).
pub(crate) fn renovation_target(p: &Player) -> Option<(House, Good, u32)> {
    let mut target = next_house(p.house, p.has_conservator)?;
    let mut extra_discount = 0;
    if p.house == House::Wood {
        if let Some(sh) = p.first_renovation_stone {
            if (p.rooms() as u32) >= sh.min_wooden_rooms && sh.direct_to_stone {
                target = (House::Stone, Good::Stone);
                extra_discount = sh.discount;
            }
        }
    }
    Some((target.0, target.1, extra_discount))
}

fn renovation_target_for(p: &Player, target_house: Option<House>) -> Option<(House, Good, u32)> {
    match target_house {
        None => renovation_target(p),
        Some(House::Clay) if p.house == House::Wood => Some((House::Clay, Good::Clay, 0)),
        Some(House::Stone) => {
            let (new, g, extra) = renovation_target(p)?;
            (new == House::Stone).then_some((new, g, extra))
        }
        Some(_) => None,
    }
}

fn renovation_payment(
    p: &Player,
    cost_mode: crate::cards::RenovateCost,
    target_house: Option<House>,
) -> Option<(House, Good, u32, u32, u32)> {
    let (new, g, extra_discount) = renovation_target_for(p, target_house)?;
    let a123_active = p.frame_builder_substitution && matches!(g, Good::Clay | Good::Stone);
    match cost_mode {
        crate::cards::RenovateCost::FreeBuildingResources => Some((new, g, 0, 0, 0)),
        crate::cards::RenovateCost::Normal => {
            let material_cost = (p.rooms() as u32)
                .saturating_sub(if g == Good::Stone {
                    p.stone_cost_discount
                } else {
                    0
                })
                .saturating_sub(extra_discount);
            // D081 屋根梯子: the reed due on one renovation is discounted by the
            // accumulated `renovation_reed_discount` (saturates at 0).
            let reed_cost = renovation_reed_cost(p);
            if p.supply.get(g) >= material_cost && p.supply.reed >= reed_cost {
                Some((new, g, material_cost, 0, reed_cost))
            } else if a123_active
                && material_cost >= 2
                && p.supply.get(g) >= material_cost - 2
                && p.supply.wood >= 1
                && p.supply.reed >= reed_cost
            {
                Some((new, g, material_cost - 2, 1, reed_cost))
            } else {
                None
            }
        }
        crate::cards::RenovateCost::DiscountOneBuildingResource => {
            let material_cost = (p.rooms() as u32)
                .saturating_sub(if g == Good::Stone {
                    p.stone_cost_discount
                } else {
                    0
                })
                .saturating_sub(extra_discount);
            let reed_cost = renovation_reed_cost(p);
            if material_cost > 0 {
                let discounted_material = material_cost - 1;
                if p.supply.get(g) >= discounted_material && p.supply.reed >= reed_cost {
                    return Some((new, g, discounted_material, 0, reed_cost));
                }
            }
            if reed_cost > 0 {
                let discounted_reed = reed_cost - 1;
                if p.supply.get(g) >= material_cost && p.supply.reed >= discounted_reed {
                    return Some((new, g, material_cost, 0, discounted_reed));
                }
            }
            if a123_active && material_cost >= 3 {
                let discounted_material = material_cost - 1;
                if p.supply.get(g) >= discounted_material - 2
                    && p.supply.wood >= 1
                    && p.supply.reed >= reed_cost
                {
                    return Some((new, g, discounted_material - 2, 1, reed_cost));
                }
            }
            if a123_active && reed_cost > 0 && material_cost >= 2 {
                let discounted_reed = reed_cost - 1;
                if p.supply.get(g) >= material_cost - 2
                    && p.supply.wood >= 1
                    && p.supply.reed >= discounted_reed
                {
                    return Some((new, g, material_cost - 2, 1, discounted_reed));
                }
            }
            if material_cost == 0 && reed_cost == 0 {
                return Some((new, g, 0, 0, 0));
            }
            None
        }
    }
}

pub(crate) fn can_renovate_with_cost(
    p: &Player,
    cost_mode: crate::cards::RenovateCost,
    target_house: Option<House>,
) -> bool {
    renovation_payment(p, cost_mode, target_house).is_some()
}

pub(super) fn can_renovate(p: &Player) -> bool {
    can_renovate_with_cost(p, crate::cards::RenovateCost::Normal, None)
}

/// Reed due on one house renovation. The base payment is exactly 1 reed;
/// D081 屋根梯子 (Roof Ladder) makes each renovation cost 1 reed less, so the
/// discount saturates at zero and never turns the payment negative.
pub(crate) fn renovation_reed_cost(p: &Player) -> u32 {
    1u32.saturating_sub(p.renovation_reed_discount)
}

pub(crate) fn room_build_site_available(p: &Player, i: usize) -> bool {
    i < FARM_CELLS
        && matches!(p.farm[i].tile, Tile::Empty)
        && !p.farm[i].stable
        && !crate::cards::future_site_locked(p, i)
        && neighbors(i)
            .iter()
            .any(|&j| matches!(p.farm[j].tile, Tile::Room))
}

fn available_room(p: &Player) -> bool {
    (0..FARM_CELLS).any(|i| room_build_site_available(p, i))
}

pub(super) fn available_field(p: &Player) -> bool {
    p.farm.iter().enumerate().any(|(i, c)| {
        matches!(c.tile, Tile::Empty)
            && !c.stable
            && !crate::cards::future_site_locked(p, i)
            && (!p.farm.iter().any(|x| matches!(x.tile, Tile::Field { .. }))
                || neighbors(i)
                    .iter()
                    .any(|&j| matches!(p.farm[j].tile, Tile::Field { .. })))
    })
}

pub(super) fn room_build_cost(p: &Player) -> u32 {
    let normal = p.room_material_cost.unwrap_or(5);
    if p.house == House::Wood {
        normal.min(p.wooden_room_cost.unwrap_or(5))
    } else if p.house == House::Stone {
        normal.saturating_sub(p.stone_cost_discount)
    } else {
        normal
    }
}

/// Candidate farm cells that can become room sites during one sequential
/// Build Rooms action. Initially legal sites come first; later cells are
/// reachable by building through the connected empty area from the existing
/// house. The pending resolver still checks adjacency after every placement.
pub(crate) fn room_build_candidates(p: &Player) -> Vec<usize> {
    let mut reachable = [false; FARM_CELLS];
    let mut queue = VecDeque::new();
    for (i, cell) in p.farm.iter().enumerate() {
        if matches!(cell.tile, Tile::Room) {
            reachable[i] = true;
            queue.push_back(i);
        }
    }

    let mut candidates = Vec::new();
    while let Some(cell) = queue.pop_front() {
        for neighbor in neighbors(cell) {
            if reachable[neighbor] {
                continue;
            }
            let farm_cell = &p.farm[neighbor];
            if matches!(farm_cell.tile, Tile::Room) {
                reachable[neighbor] = true;
                queue.push_back(neighbor);
            } else if matches!(farm_cell.tile, Tile::Empty) && !farm_cell.stable {
                reachable[neighbor] = true;
                candidates.push(neighbor);
                queue.push_back(neighbor);
            }
        }
    }

    let mut initially_legal: Vec<_> = candidates
        .iter()
        .copied()
        .filter(|&i| room_build_site_available(p, i))
        .collect();
    for site in candidates {
        if !initially_legal.contains(&site) {
            initially_legal.push(site);
        }
    }
    initially_legal
}

fn single_room_payment(
    p: &Player,
    reed_discount_per_room: u32,
    prefer_frame_builder: bool,
) -> Option<(Good, u32, u32, u32)> {
    let material = room_material(p);
    let material_cost = room_build_cost(p);
    let reed_cost = 2u32.saturating_sub(reed_discount_per_room);
    if p.supply.reed < reed_cost {
        return None;
    }
    let a123_ok = p.frame_builder_substitution
        && matches!(material, Good::Clay | Good::Stone)
        && material_cost >= 2;
    if prefer_frame_builder
        && a123_ok
        && p.supply.get(material) >= material_cost - 2
        && p.supply.wood >= 1
    {
        return Some((material, material_cost - 2, 1, reed_cost));
    }
    if p.supply.get(material) >= material_cost {
        return Some((material, material_cost, 0, reed_cost));
    }
    if a123_ok && p.supply.get(material) >= material_cost - 2 && p.supply.wood >= 1 {
        return Some((material, material_cost - 2, 1, reed_cost));
    }
    None
}

/// Whether one room can be built now, applying a per-room reed discount to
/// the ordinary room cost. The discount is local to this granted action; the
/// player's normal Farm Expansion costs are not changed.
pub(crate) fn can_build_room_with_reed_discount(p: &Player, reed_discount_per_room: u32) -> bool {
    single_room_payment(p, reed_discount_per_room, false).is_some() && available_room(p)
}

/// Build one room with a one-action per-room reed discount, planning A123
/// Frame Builder substitution across `remaining_rooms` in the same action.
pub(crate) fn build_room_with_reed_discount_for_batch(
    p: &mut Player,
    i: usize,
    reed_discount_per_room: u32,
    remaining_rooms: usize,
) -> Result<()> {
    build_room_inner(p, i, reed_discount_per_room, remaining_rooms, 0, false)
}

/// Build one room with a one-action per-room reed discount. All material and
/// site checks stay shared with ordinary room construction.
pub(crate) fn build_room_with_reed_discount(
    p: &mut Player,
    i: usize,
    reed_discount_per_room: u32,
) -> Result<()> {
    build_room_with_reed_discount_for_batch(p, i, reed_discount_per_room, 1)
}

fn build_room_inner(
    p: &mut Player,
    i: usize,
    reed_discount_per_room: u32,
    remaining_rooms: usize,
    reserved_wood: u32,
    collect_cell_clay: bool,
) -> Result<()> {
    if !room_build_site_available(p, i) {
        return Err("room location illegal".into());
    }
    let material = room_material(p);
    let material_cost = room_build_cost(p);
    let reed_cost = 2u32.saturating_sub(reed_discount_per_room);
    let prefer_frame_builder = remaining_rooms > 1
        && p.supply.get(material) < material_cost.saturating_mul(remaining_rooms as u32)
        && p.supply.wood.saturating_sub(reserved_wood) >= 1;
    if let Some((mat, mat_cost, wood_cost, r_cost)) =
        single_room_payment(p, reed_discount_per_room, prefer_frame_builder)
    {
        let mut supply = p.supply.clone();
        supply.pay(mat, mat_cost)?;
        supply.pay(Good::Wood, wood_cost)?;
        supply.pay(Good::Reed, r_cost)?;
        p.supply = supply;
    } else {
        let mut supply = p.supply.clone();
        supply.pay(material, material_cost)?;
        supply.pay(Good::Reed, reed_cost)?;
        p.supply = supply;
    }
    p.farm[i].tile = Tile::Room;
    if collect_cell_clay {
        take_clay_from_cells(p, &[i]);
    }
    Ok(())
}

/// Deterministic legal default for the headless one-shot API: build rooms in
/// farm-cell order until no further room is affordable or reachable. Interactive
/// callers can still choose any legal non-empty sequence from the candidates.
pub(crate) fn default_room_build_sites(p: &Player, reed_discount_per_room: u32) -> Vec<usize> {
    let mut projected = p.clone();
    let mut sites = Vec::new();
    loop {
        if !can_build_room_with_reed_discount(&projected, reed_discount_per_room) {
            break;
        }
        let Some(site) = (0..FARM_CELLS).find(|&i| room_build_site_available(&projected, i)) else {
            break;
        };
        if build_room_with_reed_discount(&mut projected, site, reed_discount_per_room).is_err() {
            break;
        }
        sites.push(site);
    }
    sites
}

/// A stable does not occupy a room/field tile. A fenced pasture is still
/// a legal site (2016 Lookout revised rulebook, p. 8).
/// This predicate checks the site and stable supply, but not wood payment.
pub(crate) fn stable_site_available(p: &Player, i: usize) -> bool {
    i < FARM_CELLS
        && p.stables_committed() < 4
        && !p.farm[i].stable
        && matches!(p.farm[i].tile, Tile::Empty | Tile::Pasture { .. })
        && !crate::cards::future_site_locked(p, i)
}

/// Build one stable for a card effect (A001 雨除け / C002 厩 / E001 簡易納屋),
/// paying `wood_cost` wood per stable (0 for these cards: the stable itself
/// is free while the card cost is still paid). Legality mirrors the ordinary
/// "Build Stables" action (`stable_site_available`): the farm holds at most
/// 4 stables, the cell must be an empty farmyard cell or a pasture cell, and
/// no stable may already stand there. Placement (which cell) is a detail
/// decision made by the caller, not by this rule.
pub(crate) fn build_free_stable(p: &mut Player, cell: usize, wood_cost: u32) -> Result<()> {
    if !stable_site_available(p, cell) {
        return Err("stable location illegal".into());
    }
    p.supply.pay(Good::Wood, wood_cost)?;
    p.farm[cell].stable = true;
    Ok(())
}

/// Legal cells for a card-driven free stable build, in farm order: every
/// legal stable site, narrowed to `scope` (A001 雨除け: the cell of a fenced
/// pasture spanning exactly `pasture_size` cells — "1農場スペースだけの牧場").
pub(crate) fn free_stable_site_candidates(
    p: &Player,
    scope: crate::cards::StablePlacementScope,
) -> Vec<usize> {
    use crate::cards::StablePlacementScope::{AnySite, OneCellPasture};
    (0..FARM_CELLS)
        .filter(|&i| {
            stable_site_available(p, i)
                && match scope {
                    AnySite => true,
                    OneCellPasture { pasture_size } => {
                        matches!(p.farm[i].tile, Tile::Pasture { id }
                        if p.pastures.iter().any(|q| {
                            q.id == id
                                && q.cells.len() == usize::from(pasture_size)
                                && q.cells.contains(&i)
                        }))
                    }
                }
        })
        .collect()
}

pub(super) fn can_build(p: &Player) -> bool {
    can_build_room_with_reed_discount(p, 0)
        || (p.supply.wood >= 2 && (0..FARM_CELLS).any(|i| stable_site_available(p, i)))
}

pub(super) fn build_room_for_batch(
    p: &mut Player,
    i: usize,
    remaining_rooms: usize,
    reserved_wood: u32,
) -> Result<()> {
    if i >= FARM_CELLS
        || !matches!(p.farm[i].tile, Tile::Empty)
        || p.farm[i].stable
        || !neighbors(i)
            .iter()
            .any(|&j| matches!(p.farm[j].tile, Tile::Room))
    {
        return Err("room location illegal".into());
    }
    if crate::cards::future_site_locked(p, i) {
        return Err("future building site locks this space".into());
    }
    build_room_inner(p, i, 0, remaining_rooms, reserved_wood, true)
}

#[cfg_attr(not(test), allow(dead_code))]
pub(super) fn build_room(p: &mut Player, i: usize) -> Result<()> {
    build_room_for_batch(p, i, 1, 0)
}

pub(super) fn build_stable(p: &mut Player, i: usize) -> Result<()> {
    build_stable_with_wood(p, i, 2)
}

/// Build one stable at an explicit wood cost (site legality unchanged). The
/// ordinary Farm Expansion stable keeps the printed 2 wood; B016 解体ハンマー
/// pays 0 wood through its renovation follow-up decision.
pub(crate) fn build_stable_with_wood(p: &mut Player, i: usize, wood: u32) -> Result<()> {
    if !stable_site_available(p, i) {
        return Err("stable location illegal".into());
    }
    if crate::cards::future_site_locked(p, i) {
        return Err("future building site locks this space".into());
    }
    p.supply.pay(Good::Wood, wood)?;
    p.farm[i].stable = true;
    take_clay_from_cells(p, &[i]);
    Ok(())
}

/// A040 陶工の中庭 (Potter's Yard): when a farm space carrying clay becomes
/// used, the clay is taken into the owner's supply and may be exchanged
/// for 2 food. This implementation automatically exchanges for food,
/// which is the typical optimal choice.
pub(crate) fn take_clay_from_cells(p: &mut Player, cells: &[usize]) {
    for &i in cells {
        if i < FARM_CELLS && p.farm[i].clay_tokens > 0 {
            let taken = p.farm[i].clay_tokens;
            p.farm[i].clay_tokens = 0;
            // A040: may exchange clay for 2 food. Auto-exchange as it's
            // almost always optimal (2 food > 1 clay for most situations).
            if p.played_cards.iter().any(|id| id == "A040") {
                p.supply.gain(Good::Food, taken * 2);
            } else {
                p.supply.gain(Good::Clay, taken);
            }
        }
    }
}

pub(crate) fn renovate_with_cost(
    p: &mut Player,
    cost_mode: crate::cards::RenovateCost,
    target_house: Option<House>,
) -> Result<()> {
    if renovation_target_for(p, target_house).is_none() {
        return Err("stone is final house".into());
    }
    let (new, g, material_cost, wood_cost, reed_cost) =
        renovation_payment(p, cost_mode, target_house).ok_or("not enough resources to renovate")?;
    p.supply.pay(g, material_cost)?;
    p.supply.pay(Good::Wood, wood_cost)?;
    // D081 屋根梯子's printed discount is consumed here, so the legality gate
    // (`can_renovate`) and the payment can never disagree about the reed due.
    p.supply.pay(Good::Reed, reed_cost)?;
    p.house = new;
    if new == House::Stone && p.timber_shingle_maker {
        // C132 こけら葺き職人: place up to 1 wood from the personal supply on
        // each room when renovating to a stone house. The engine applies the
        // maximum placement (wood on rooms is worth 1 bonus point each); the
        // per-room choice is not modelled interactively.
        for i in 0..p.farm.len() {
            if matches!(p.farm[i].tile, Tile::Room)
                && p.farm[i].wood_on_room == 0
                && p.supply.get(Good::Wood) > 0
            {
                let _ = p.supply.pay(Good::Wood, 1);
                p.farm[i].wood_on_room = 1;
            }
        }
    }
    Ok(())
}

pub(super) fn renovate(p: &mut Player) -> Result<()> {
    renovate_with_cost(p, crate::cards::RenovateCost::Normal, None)
}

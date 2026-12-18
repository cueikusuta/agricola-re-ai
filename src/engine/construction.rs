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
    if p.renovation_forbidden {
        return None;
    }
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
    if p.renovation_forbidden {
        return None;
    }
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

pub(crate) fn check_wood_sites(sites: &[usize], wood_sites: &[usize]) -> Result<()> {
    if wood_sites.is_empty()
        || wood_sites
            .iter()
            .enumerate()
            .any(|(n, s)| !sites.contains(s) || wood_sites[..n].contains(s))
    {
        return Err("wood payment requires unique chosen room sites".into());
    }
    Ok(())
}

/// A123 replaces exactly two units of the material due. Unlike the
/// shortfall solver, one missing unit is not a payable exchange.
fn a123_frame_builder_payment(player: &Player, material: Good, due: u32) -> Result<(Player, u32)> {
    if !player.played_cards.iter().any(|id| id == "A123") {
        return Err("Frame Builder is not in play".into());
    }
    if !matches!(material, Good::Clay | Good::Stone) || due < 2 {
        return Err("Frame Builder needs two clay or two stone in the cost".into());
    }
    let mut charged = player.clone();
    charged.supply.pay(Good::Wood, 1)?;
    Ok((charged, due - 2))
}

fn construction_charge(
    player: &Player,
    material: Good,
    amount: u32,
    reed_due: u32,
    scope: crate::field_sow_occ_ops::FlexibleCostScope,
    selected: Option<&crate::cards::CardSet>,
) -> Result<Supply> {
    use crate::field_sow_occ_ops::{resolve_flexible_cost, FlexibleCostSubstitutionRule};
    let mut after = player.supply.clone();
    let Some(set) = selected else {
        if player.flexible_cost_substitutions.is_empty() {
            after.pay(material, amount)?;
            after.pay(Good::Reed, reed_due)?;
            return Ok(after);
        }
        let costs = BTreeMap::from([(material, amount), (Good::Reed, reed_due)]);
        let payment = resolve_flexible_cost(
            &player.supply,
            &costs,
            &player.flexible_cost_substitutions,
            scope,
        )
        .ok_or("cannot afford the chosen construction payment")?;
        for (good, qty) in payment {
            after.pay(good, qty)?;
        }
        return Ok(after);
    };
    let allowed = player.played_cards.iter().any(|id| {
        set.definition(id).is_some_and(|def| {
            def.effects.contains(&crate::cards::CardEffect::Passive {
                rule: crate::cards::PassiveRule::ConstructionReedForWood,
            })
        })
    });
    if !allowed || !(1..=2).contains(&reed_due) {
        return Err("no payable reed may be replaced here".into());
    }
    // The standard solver consumes primary goods first. An explicit choice replaces
    // the entire reed component, even when the owner could pay all the reed.
    let mut available = player.supply.clone();
    available.reed = 0;
    let costs = BTreeMap::from([(material, amount), (Good::Reed, reed_due)]);
    let mut rules = FlexibleCostSubstitutionRule::b145_brushwood_collector();
    rules.extend(player.flexible_cost_substitutions.iter().cloned());
    let payment = resolve_flexible_cost(&available, &costs, &rules, scope)
        .ok_or("cannot afford the chosen construction payment")?;
    for (good, qty) in payment {
        after.pay(good, qty)?;
    }
    Ok(after)
}

fn renovation_payment(
    p: &Player,
    cost_mode: crate::cards::RenovateCost,
    target_house: Option<House>,
    selected: Option<&crate::cards::CardSet>,
) -> Option<(House, Supply)> {
    renovation_payment_with_frame(p, cost_mode, target_house, selected, false)
}

fn renovation_payment_with_frame(
    p: &Player,
    cost_mode: crate::cards::RenovateCost,
    target_house: Option<House>,
    selected: Option<&crate::cards::CardSet>,
    frame: bool,
) -> Option<(House, Supply)> {
    use crate::cards::RenovateCost::*;
    if crate::persistent_effects::is_renovation_forbidden(p) {
        return None;
    }
    let (new, g, extra) = renovation_target_for(p, target_house)?;
    let has_c122 = p.played_cards.iter().any(|id| id == "C122");
    let has_d121 = p.played_cards.iter().any(|id| id == "D121");
    let has_d154 = p.played_cards.iter().any(|id| id == "D154");
    let base_material = if new == House::Clay && has_d121 {
        1
    } else {
        p.rooms() as u32
    };
    let card_discount = match g {
        Good::Clay if has_c122 => 1,
        Good::Stone if has_d154 => p.stone_cost_discount.saturating_add(2),
        Good::Stone => p.stone_cost_discount,
        _ => 0,
    };
    let material = base_material
        .saturating_sub(card_discount)
        .saturating_sub(extra);
    let reed = if new == House::Clay && has_d121 {
        crate::persistent_effects::apply_cost_waivers(
            p,
            crate::persistent_effects::CostWaiverScope::Renovation,
            Good::Reed,
            1,
        )
    } else {
        renovation_reed_cost(p)
    };
    let quote = |amount, due| {
        let charged;
        let (payer, amount) = if frame {
            let (after, adjusted) = a123_frame_builder_payment(p, g, amount).ok()?;
            charged = after;
            (&charged, adjusted)
        } else {
            (p, amount)
        };
        construction_charge(
            payer,
            g,
            amount,
            due,
            crate::field_sow_occ_ops::FlexibleCostScope::Renovation,
            selected,
        )
        .ok()
        .map(|s| (new, s))
    };
    match cost_mode {
        FreeBuildingResources => quote(0, 0),
        Normal => quote(material, reed),
        DiscountOneBuildingResource if material == 0 && reed == 0 => quote(0, 0),
        DiscountOneBuildingResource => material
            .checked_sub(1)
            .and_then(|m| quote(m, reed))
            .or_else(|| reed.checked_sub(1).and_then(|r| quote(material, r))),
    }
}

pub(crate) fn renovation_offer(
    p: &Player,
    set: &crate::cards::CardSet,
    source: &str,
    cost: crate::cards::RenovateCost,
    target_house: Option<House>,
) -> Option<crate::pending::PendingKind> {
    use crate::pending::PendingKind;
    let ordinary = can_renovate_with_cost(p, cost, target_house);
    if renovation_payment(p, cost, target_house, Some(set)).is_some()
        || (source == "D002"
            && [None, Some(set)].into_iter().any(|choice| {
                renovation_payment_with_frame(p, cost, target_house, choice, true).is_some()
            }))
    {
        Some(PendingKind::RenovationPayment {
            source_card: source.into(),
            cost,
            target_house,
            ordinary,
        })
    } else {
        ordinary.then(|| PendingKind::Renovate {
            source_card: source.into(),
            cost,
            target_house,
        })
    }
}

pub(crate) fn can_renovate_with_cost(
    p: &Player,
    cost_mode: crate::cards::RenovateCost,
    target_house: Option<House>,
) -> bool {
    renovation_payment(p, cost_mode, target_house, None).is_some()
}

pub(super) fn can_renovate(p: &Player) -> bool {
    can_renovate_with_cost(p, crate::cards::RenovateCost::Normal, None)
}

/// Reed due on one house renovation. The base payment is exactly 1 reed;
/// D081 屋根梯子 (Roof Ladder) makes each renovation cost 1 reed less, so the
/// discount saturates at zero and never turns the payment negative.
pub(crate) fn renovation_reed_cost(p: &Player) -> u32 {
    crate::persistent_effects::effective_renovation_reed_cost(p)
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
    room_build_cost_for_round(p, None)
}

pub(super) fn room_build_cost_for_round(p: &Player, round: Option<u8>) -> u32 {
    let normal = p.room_material_cost.unwrap_or(5);
    match p.house {
        House::Wood => {
            let mut cost = normal.min(p.wooden_room_cost.unwrap_or(5));
            if p.played_cards.iter().any(|id| id == "C128") {
                let c128_wood = match round {
                    Some(1..=5) | None => 5,
                    Some(6..=7) => 4,
                    Some(_) => 3,
                };
                cost = cost.min(c128_wood);
            }
            if p.played_cards.iter().any(|id| id == "C088") {
                cost = cost.saturating_sub(2);
            }
            cost
        }
        House::Clay => {
            let mut cost = if p.played_cards.iter().any(|id| id == "D121") {
                normal.min(3)
            } else {
                normal
            };
            if p.played_cards.iter().any(|id| id == "C122") {
                cost = cost.saturating_sub(2);
            }
            cost
        }
        House::Stone => normal.saturating_sub(p.stone_cost_discount),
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

/// Whether one room can be built now, applying a per-room reed discount to
/// the ordinary room cost. The discount is local to this granted action; the
/// player's normal Farm Expansion costs are not changed.
pub(crate) fn can_build_room_with_reed_discount(p: &Player, reed_discount_per_room: u32) -> bool {
    available_room(p) && room_charge(p, reed_discount_per_room, None).is_ok()
}

fn room_charge(
    p: &Player,
    discount: u32,
    selected: Option<&crate::cards::CardSet>,
) -> Result<Supply> {
    room_charge_for_round(p, discount, selected, None)
}

fn room_charge_for_round(
    p: &Player,
    discount: u32,
    selected: Option<&crate::cards::CardSet>,
    round: Option<u8>,
) -> Result<Supply> {
    construction_charge(
        p,
        room_material(p),
        room_build_cost_for_round(p, round),
        crate::persistent_effects::effective_room_reed_cost_for_round(p, discount, round),
        crate::field_sow_occ_ops::FlexibleCostScope::RoomBuilding,
        selected,
    )
}

/// Carpenter's Hammer applies to a single action, never to the lifetime
/// number of rooms. No ordinary room is charged at its undiscounted price first.
fn has_room_bundle_discount(p: &Player, rooms: usize) -> bool {
    rooms >= 2 && p.played_cards.iter().any(|id| id == "A014")
}

pub(crate) fn build_room_bundle(
    p: &mut Player,
    sites: &[usize],
    wood_sites: &[usize],
    reed_discount_per_room: u32,
    set: Option<&crate::cards::CardSet>,
    round: Option<u8>,
    collect_clay: bool,
) -> Result<()> {
    build_room_bundle_with_frame(
        p,
        sites,
        wood_sites,
        reed_discount_per_room,
        set,
        round,
        collect_clay,
        &[],
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn build_room_bundle_with_frame(
    p: &mut Player,
    sites: &[usize],
    wood_sites: &[usize],
    reed_discount_per_room: u32,
    set: Option<&crate::cards::CardSet>,
    round: Option<u8>,
    collect_clay: bool,
    frame_sites: &[usize],
) -> Result<()> {
    let mut next = p.clone();
    let material = room_material(p);
    let mut material_reduction = if has_room_bundle_discount(p, sites.len()) {
        match p.house {
            House::Wood => 2,
            House::Clay => 3,
            House::Stone => 4,
        }
    } else {
        0
    };
    let mut reed_reduction: u32 = if has_room_bundle_discount(p, sites.len()) {
        2
    } else {
        0
    };
    // Apply the reed reduction against ordinary reed payments first; an
    // explicit substitution is used only for reed still due on that room.
    let room_reed = crate::persistent_effects::effective_room_reed_cost_for_round(
        p,
        reed_discount_per_room,
        round,
    );
    let mut reeds = vec![room_reed; sites.len()];
    for use_wood in [false, true] {
        for (&site, reed) in sites.iter().zip(&mut reeds) {
            if wood_sites.contains(&site) == use_wood {
                let reduction = (*reed).min(reed_reduction);
                *reed -= reduction;
                reed_reduction -= reduction;
            }
        }
    }
    let unit_material = room_build_cost_for_round(p, round);
    for (&site, reed_due) in sites.iter().zip(reeds) {
        if !room_build_site_available(&next, site) {
            return Err("room location illegal".into());
        }
        let reduction = material_reduction.min(unit_material);
        material_reduction -= reduction;
        let selected = if wood_sites.contains(&site) {
            Some(set.ok_or("construction payment requires a card set")?)
        } else {
            None
        };
        if let Some(cards) = selected {
            if !next.played_cards.iter().any(|id| {
                cards.definition(id).is_some_and(|def| {
                    def.effects.contains(&crate::cards::CardEffect::Passive {
                        rule: crate::cards::PassiveRule::ConstructionReedForWood,
                    })
                })
            }) {
                return Err("no payable reed may be replaced here".into());
            }
        }
        let mut due = unit_material - reduction;
        if frame_sites.contains(&site) {
            let (charged, adjusted) = a123_frame_builder_payment(&next, material, due)?;
            next = charged;
            due = adjusted;
        }
        next.supply = construction_charge(
            &next,
            material,
            due,
            reed_due,
            crate::field_sow_occ_ops::FlexibleCostScope::RoomBuilding,
            selected.filter(|_| reed_due > 0 || room_reed == 0),
        )?;
        next.farm[site].tile = Tile::Room;
        if collect_clay {
            take_clay_from_cells(&mut next, &[site]);
        }
    }
    *p = next;
    Ok(())
}

/// Produce a connected path without assuming each intermediate prefix can pay.
fn adjacent_room_prefix(p: &Player, limit: usize) -> Vec<usize> {
    let mut path = Vec::with_capacity(limit);
    let mut projected = p.clone();
    while path.len() < limit {
        let Some(site) = (0..FARM_CELLS).find(|&i| room_build_site_available(&projected, i)) else {
            break;
        };
        projected.farm[site].tile = Tile::Room;
        path.push(site);
    }
    path
}

/// A one-room prefix may be unaffordable even when two rooms are affordable.
pub(crate) fn affordable_room_bundle(
    p: &Player,
    discount: u32,
    round: Option<u8>,
) -> Option<Vec<usize>> {
    if !has_room_bundle_discount(p, 2) {
        return None;
    }
    let sites = adjacent_room_prefix(p, 2);
    if sites.len() != 2 {
        return None;
    }
    let mut projected = p.clone();
    build_room_bundle(&mut projected, &sites, &[], discount, None, round, false)
        .ok()
        .map(|()| sites)
}

pub(crate) fn can_pay_room_with_wood(
    p: &Player,
    discount: u32,
    set: &crate::cards::CardSet,
) -> bool {
    available_room(p) && room_charge(p, discount, Some(set)).is_ok()
}

/// Human-readable breakdown for one payable alternative. The settlement
/// still comes exclusively from the engine, never from client amounts.
#[derive(Clone, serde::Serialize)]
pub(crate) struct ConstructionQuote {
    material: Good,
    amount: u32,
    reed: u32,
    wood: u32,
    ordinary: bool,
}

#[derive(Clone, serde::Serialize)]
pub(crate) struct FramePaymentQuote {
    material: Good,
    ordinary: bool,
    pub(crate) frame: Option<ConstructionQuote>,
    pub(crate) combined: Option<ConstructionQuote>,
}

pub(crate) fn frame_payment_quote(
    p: &Player,
    set: &crate::cards::CardSet,
    round: u8,
    renovation: bool,
) -> Option<FramePaymentQuote> {
    frame_payment_quote_with_discount(p, set, round, renovation, 0)
}

pub(crate) fn frame_payment_quote_with_discount(
    p: &Player,
    set: &crate::cards::CardSet,
    round: u8,
    renovation: bool,
    reed_discount: u32,
) -> Option<FramePaymentQuote> {
    if !p.played_cards.iter().any(|id| id == "A123") {
        return None;
    }
    let material = if renovation {
        renovation_target_for(p, None)?.1
    } else {
        room_material(p)
    };
    if !matches!(material, Good::Clay | Good::Stone) {
        return None;
    }
    let normal = crate::cards::RenovateCost::Normal;
    let pay = |frame, selected| {
        if renovation {
            return renovation_payment_with_frame(p, normal, None, selected, frame)
                .map(|(_, supply)| supply);
        }
        let due = room_build_cost_for_round(p, Some(round));
        let charged;
        let (payer, due) = if frame {
            let (after, due) = a123_frame_builder_payment(p, material, due).ok()?;
            charged = after;
            (&charged, due)
        } else {
            (p, due)
        };
        construction_charge(
            payer,
            material,
            due,
            crate::persistent_effects::effective_room_reed_cost_for_round(
                p,
                reed_discount,
                Some(round),
            ),
            crate::field_sow_occ_ops::FlexibleCostScope::RoomBuilding,
            selected,
        )
        .ok()
    };
    let ordinary = pay(false, None).is_some();
    let to_quote = |after: Supply| ConstructionQuote {
        material,
        ordinary,
        amount: p.supply.get(material) - after.get(material),
        reed: p.supply.reed - after.reed,
        wood: p.supply.wood - after.wood,
    };
    let frame = pay(true, None).map(to_quote);
    let combined = pay(true, Some(set)).map(to_quote);
    (frame.is_some() || combined.is_some()).then_some(FramePaymentQuote {
        material,
        ordinary,
        frame,
        combined,
    })
}

pub(crate) fn room_quote(
    p: &Player,
    discount: u32,
    set: &crate::cards::CardSet,
) -> Option<ConstructionQuote> {
    let material = room_material(p);
    let amount = room_build_cost(p);
    let after = room_charge(p, discount, Some(set)).ok()?;
    Some(ConstructionQuote {
        material,
        amount,
        reed: crate::persistent_effects::effective_room_reed_cost(p, discount),
        wood: p.supply.wood - after.wood - if material == Good::Wood { amount } else { 0 },
        ordinary: room_charge(p, discount, None).is_ok(),
    })
}

pub(crate) fn renovation_quote(
    p: &Player,
    set: &crate::cards::CardSet,
) -> Option<ConstructionQuote> {
    use crate::cards::RenovateCost::Normal;
    let (_, material, _) = renovation_target_for(p, None)?;
    let (_, after) = renovation_payment(p, Normal, None, Some(set))?;
    Some(ConstructionQuote {
        material,
        amount: p.supply.get(material) - after.get(material),
        reed: renovation_reed_cost(p),
        wood: p.supply.wood - after.wood,
        ordinary: can_renovate_with_cost(p, Normal, None),
    })
}

pub(crate) fn build_room_with_reed_discount(
    p: &mut Player,
    i: usize,
    reed_discount_per_room: u32,
) -> Result<()> {
    build_room_with_payment(p, i, reed_discount_per_room, None)
}

pub(crate) fn build_room_with_payment(
    p: &mut Player,
    i: usize,
    discount: u32,
    selected: Option<&crate::cards::CardSet>,
) -> Result<()> {
    if !room_build_site_available(p, i) {
        return Err("room location illegal".into());
    }
    p.supply = room_charge(p, discount, selected)?;
    p.farm[i].tile = Tile::Room;
    Ok(())
}

/// Deterministic legal default for the headless one-shot API: build rooms in
/// farm-cell order until no further room is affordable or reachable. Interactive
/// callers can still choose any legal non-empty sequence from the candidates.
pub(crate) fn default_room_build_sites(
    p: &Player,
    reed_discount_per_room: u32,
    round: Option<u8>,
) -> Vec<usize> {
    if has_room_bundle_discount(p, 2) {
        let mut sites = adjacent_room_prefix(p, FARM_CELLS);
        while !sites.is_empty() {
            if build_room_bundle(
                &mut p.clone(),
                &sites,
                &[],
                reed_discount_per_room,
                None,
                if sites.len() >= 2 { round } else { None },
                false,
            )
            .is_ok()
            {
                return sites;
            }
            sites.pop();
        }
        return sites;
    }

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

pub(crate) fn can_frame_room_grant(
    p: &Player,
    set: &crate::cards::CardSet,
    discount: u32,
    round: u8,
) -> bool {
    let Some(site) = room_build_candidates(p).first().copied() else {
        return false;
    };
    [vec![], vec![site]].into_iter().any(|wood_sites| {
        build_room_bundle_with_frame(
            &mut p.clone(),
            &[site],
            &wood_sites,
            discount,
            Some(set),
            Some(round),
            false,
            &[site],
        )
        .is_ok()
    })
}

pub(crate) fn preferred_frame_tender(
    p: &Player,
    set: &crate::cards::CardSet,
    round: u8,
    renovation: bool,
) -> Option<bool> {
    if !renovation && !available_room(p) {
        return None;
    }
    let quote = frame_payment_quote(p, set, round, renovation)?;
    if quote.ordinary {
        None
    } else if quote.frame.is_some() {
        Some(false)
    } else if quote.combined.is_some() {
        Some(true)
    } else {
        None
    }
}

pub(super) fn can_build(p: &Player) -> bool {
    let reed_cost = crate::persistent_effects::effective_room_reed_cost(p, 0);
    let has_c056 = p.played_cards.iter().any(|id| id == "C056");
    (p.supply.reed >= reed_cost
        && p.supply.get(room_material(p)) >= room_build_cost(p)
        && available_room(p))
        || ((p.supply.wood >= 2 || (has_c056 && p.supply.clay >= 1))
            && (0..FARM_CELLS).any(|i| stable_site_available(p, i)))
}

#[allow(dead_code)]
pub(super) fn build_room(p: &mut Player, i: usize) -> Result<()> {
    build_room_paid(p, i, None)
}

#[allow(dead_code)]
pub(super) fn build_room_paid(
    p: &mut Player,
    i: usize,
    selected: Option<&crate::cards::CardSet>,
) -> Result<()> {
    build_room_paid_at_round(p, i, selected, None)
}

pub(super) fn build_room_paid_at_round(
    p: &mut Player,
    i: usize,
    selected: Option<&crate::cards::CardSet>,
    round: Option<u8>,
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
    p.supply = room_charge_for_round(p, 0, selected, round)?;
    p.farm[i].tile = Tile::Room;
    take_clay_from_cells(p, &[i]);
    Ok(())
}

pub(super) fn build_stable(p: &mut Player, i: usize) -> Result<()> {
    let wood = if p.played_cards.iter().any(|id| id == "C088") && p.occupied_stables() >= 2 {
        1
    } else {
        2
    };
    build_stable_with_wood(p, i, wood)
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
    if !p.flexible_cost_substitutions.is_empty() && wood > 0 {
        let costs = BTreeMap::from([(Good::Wood, wood)]);
        if let Some(payment) = crate::field_sow_occ_ops::resolve_flexible_cost(
            &p.supply,
            &costs,
            &p.flexible_cost_substitutions,
            crate::field_sow_occ_ops::FlexibleCostScope::StableBuilding,
        ) {
            for (good, amount) in payment {
                p.supply.pay(good, amount)?;
            }
        } else {
            p.supply.pay(Good::Wood, wood)?;
        }
    } else {
        p.supply.pay(Good::Wood, wood)?;
    }
    p.farm[i].stable = true;
    take_clay_from_cells(p, &[i]);
    Ok(())
}
pub(crate) fn build_stable_with_clay(p: &mut Player, i: usize, clay: u32) -> Result<()> {
    if !stable_site_available(p, i) {
        return Err("stable location illegal".into());
    }
    if crate::cards::future_site_locked(p, i) {
        return Err("future building site locks this space".into());
    }
    p.supply.pay(Good::Clay, clay)?;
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

pub(crate) fn settle_renovation_decision(
    p: &mut Player,
    set: &crate::cards::CardSet,
    cost: crate::cards::RenovateCost,
    target_house: Option<House>,
    choice: &crate::pending::PendingResolution,
) -> Result<()> {
    use crate::pending::PendingResolution;
    match choice {
        PendingResolution::Renovate { confirmed: false } => Ok(()),
        PendingResolution::Renovate { confirmed: true } => {
            renovate_with_cost(p, cost, target_house)
        }
        PendingResolution::RenovateWithWood => {
            renovate_with_payment(p, cost, target_house, Some(set))
        }
        PendingResolution::RenovateWithFrame { replace_reed } => {
            renovate_with_frame_payment(p, cost, target_house, replace_reed.then_some(set), true)
        }
        _ => Err("not a renovation decision".into()),
    }
}

pub(crate) fn renovate_with_cost(
    p: &mut Player,
    cost_mode: crate::cards::RenovateCost,
    target_house: Option<House>,
) -> Result<()> {
    renovate_with_payment(p, cost_mode, target_house, None)
}

pub(crate) fn renovate_with_payment(
    p: &mut Player,
    cost_mode: crate::cards::RenovateCost,
    target_house: Option<House>,
    selected: Option<&crate::cards::CardSet>,
) -> Result<()> {
    renovate_with_frame_payment(p, cost_mode, target_house, selected, false)
}

pub(crate) fn renovate_with_frame_payment(
    p: &mut Player,
    cost_mode: crate::cards::RenovateCost,
    target_house: Option<House>,
    selected: Option<&crate::cards::CardSet>,
    frame: bool,
) -> Result<()> {
    if p.renovation_forbidden {
        return Err("renovation is forbidden by a played card".into());
    }
    if renovation_target_for(p, target_house).is_none() {
        return Err("stone is final house".into());
    }
    let (new, supply) = renovation_payment_with_frame(p, cost_mode, target_house, selected, frame)
        .ok_or("not enough resources to renovate")?;
    p.supply = supply;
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

pub(super) fn renovate_for_action(
    p: &mut Player,
    set: &crate::cards::CardSet,
    with_wood: bool,
    frame: bool,
) -> Result<()> {
    if frame {
        renovate_with_frame_payment(
            p,
            crate::cards::RenovateCost::Normal,
            None,
            with_wood.then_some(set),
            true,
        )
    } else if with_wood {
        renovate_with_payment(p, crate::cards::RenovateCost::Normal, None, Some(set))
    } else {
        renovate(p)
    }
}

pub(super) fn renovate(p: &mut Player) -> Result<()> {
    renovate_with_cost(p, crate::cards::RenovateCost::Normal, None)
}

#[cfg(test)]
mod a014_bundle_tests {
    use super::*;

    #[test]
    fn a014_only_charges_the_discounted_total_for_the_multi_room_action() {
        for (house, good, discount) in [
            (House::Wood, Good::Wood, 2),
            (House::Clay, Good::Clay, 3),
            (House::Stone, Good::Stone, 4),
        ] {
            for rooms in [1, 2, 3] {
                let mut p = Player::new(0, 0);
                p.house = house;
                p.played_cards.push("A014".to_owned());
                p.supply.set(
                    good,
                    rooms as u32 * 5 - if rooms > 1 { discount } else { 0 },
                );
                p.supply.reed = rooms as u32 * 2 - if rooms > 1 { 2 } else { 0 };
                let sites = adjacent_room_prefix(&p, rooms);
                let mut invalid = sites.clone();
                *invalid.last_mut().unwrap() = FARM_CELLS;
                let before = serde_json::to_vec(&p).unwrap();
                assert!(build_room_bundle(&mut p, &invalid, &[], 0, None, None, false).is_err());
                assert_eq!(serde_json::to_vec(&p).unwrap(), before);
                build_room_bundle(&mut p, &sites, &[], 0, None, None, false).unwrap();
                assert_eq!(p.supply.get(good), 0);
                assert_eq!(p.supply.reed, 0);
                assert_eq!(p.rooms(), 2 + rooms);
            }
        }
    }

    #[test]
    fn a014_reed_discount_preserves_explicit_b145_tender_without_overcharging() {
        let set = crate::cards::card_set_for_game(4, true);
        let mut p = Player::new(0, 0);
        p.played_cards = vec!["A014".into(), "B145".into()];
        p.supply.wood = 10;
        let sites = adjacent_room_prefix(&p, 2);
        // Discount waives the ordinary room's 2 reed; the marked room
        // still replaces 2 reed with 1 wood.
        let mut mixed = p.clone();
        build_room_bundle(&mut mixed, &sites, &sites[..1], 0, Some(&set), None, false).unwrap();
        assert_eq!(mixed.supply.wood, 1);
        // With A149 each base room costs 1 reed, both of which are waived.
        let mut waived = p.clone();
        build_room_bundle(&mut waived, &sites, &sites, 1, Some(&set), None, false).unwrap();
        assert_eq!(waived.supply.wood, 2);
        p.played_cards.pop();
        let before = serde_json::to_vec(&p).unwrap();
        assert!(build_room_bundle(&mut p, &sites, &sites, 1, Some(&set), None, false).is_err());
        assert_eq!(serde_json::to_vec(&p).unwrap(), before);
    }

    #[test]
    fn a014_c128_granted_rooms_use_the_real_round_price() {
        for (round, wood) in [(5, 8), (6, 6), (7, 6), (8, 4)] {
            let mut p = Player::new(0, 0);
            p.played_cards = vec!["A014".into(), "A149".into(), "C128".into()];
            p.supply.wood = wood;
            let sites = adjacent_room_prefix(&p, 2);
            assert_eq!(default_room_build_sites(&p, 1, Some(round)), sites);
            if round >= 6 {
                assert!(default_room_build_sites(&p, 1, None).len() < 2);
            }
            build_room_bundle(&mut p, &sites, &[], 1, None, Some(round), false).unwrap();
            assert_eq!(p.supply.wood, 0);
            assert_eq!(p.supply.reed, 0);
        }
    }

    #[test]
    fn a014_granted_build_can_be_affordable_without_a_one_room_payment() {
        let mut p = Player::new(0, 0);
        p.played_cards.push("A014".to_owned());
        p.supply.wood = 8;
        let sites = adjacent_room_prefix(&p, 2);
        assert!(!can_build_room_with_reed_discount(&p, 1));
        assert_eq!(affordable_room_bundle(&p, 1, None), Some(sites.clone()));
        assert_eq!(default_room_build_sites(&p, 1, None), sites);
        assert!(affordable_room_bundle(&p, 0, None).is_none());
    }
}

#[cfg(test)]
mod frame_builder_payment_tests {
    use super::*;

    #[test]
    fn a123_pays_wood_and_removes_exactly_two_without_mutating_quote() {
        let mut owner = Player::new(0, 0);
        owner.played_cards.push("A123".into());
        owner.supply.wood = 1;
        owner.supply.clay = 3;
        owner.supply.stone = 3;
        owner.supply.reed = 2;
        for material in [Good::Clay, Good::Stone] {
            let (paid, due) = a123_frame_builder_payment(&owner, material, 5).unwrap();
            let final_supply = construction_charge(
                &paid,
                material,
                due,
                2,
                crate::field_sow_occ_ops::FlexibleCostScope::RoomBuilding,
                None,
            )
            .unwrap();
            assert_eq!(final_supply.get(material), 0);
            assert_eq!(final_supply.wood, 0);
            assert_eq!(final_supply.reed, 0);
            assert_eq!(owner.supply.wood, 1);
            assert_eq!(owner.supply.get(material), 3);
        }
        assert!(a123_frame_builder_payment(&owner, Good::Clay, 1).is_err());
        assert!(a123_frame_builder_payment(&owner, Good::Wood, 5).is_err());
        owner.supply.wood = 0;
        assert!(a123_frame_builder_payment(&owner, Good::Stone, 2).is_err());
        owner.supply.wood = 1;
        owner.played_cards.clear();
        assert!(a123_frame_builder_payment(&owner, Good::Clay, 2).is_err());
    }
}

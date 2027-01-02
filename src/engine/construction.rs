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

#[derive(Clone, Copy, PartialEq, Eq)]
enum A123ChargeMode {
    /// Ordinary payment; use A123 only as an automatic fallback when the
    /// ordinary payment is unaffordable.
    Automatic,
    /// Room-building batch planning: try A123 before the ordinary charge,
    /// while preserving E123 stack priority and the ordinary fallback.
    Prefer,
    /// Explicit A123 payment: pay the printed 1 wood substitution or fail.
    Force,
    /// Quote only the pure ordinary payment (no A123 fallback).
    Disabled,
}

fn construction_charge(
    player: &Player,
    material: Good,
    amount: u32,
    reed_due: u32,
    scope: crate::field_sow_occ_ops::FlexibleCostScope,
    selected: Option<&crate::cards::CardSet>,
) -> Result<Supply> {
    construction_charge_with_a123_preference(
        None,
        None,
        player,
        material,
        amount,
        reed_due,
        scope,
        selected,
        A123ChargeMode::Automatic,
    )
}

/// A123 梁打ち (Frame Builder): exactly 2 clay or 2 stone may be replaced by
/// 1 wood, once per room / once per renovation action. The amount here is
/// the already-discounted material due, so a due below 2 can never trigger it.
fn frame_builder_substitution_applies(player: &Player, material: Good, amount: u32) -> bool {
    player.frame_builder_substitution && matches!(material, Good::Clay | Good::Stone) && amount >= 2
}

fn frame_builder_charge(
    player: &Player,
    material: Good,
    amount: u32,
    reed_due: u32,
) -> Result<Supply> {
    let mut after = player.supply.clone();
    after.pay(material, amount.saturating_sub(2))?;
    after.pay(Good::Wood, 1)?;
    after.pay(Good::Reed, reed_due)?;
    Ok(after)
}

/// D015 レンガの柱 (Clay Supports): building a clay room may pay clay 2 +
/// wood 1 + reed 1 instead of clay 5 + reed 2 (spec
/// `data/bga-card-specs/D015.json`; see docs/rule-decisions.md, 2026-12-06
/// batch). Fixed-cost overrides do not stack with D121 on the same room:
/// the ordinary charge already reflects D121 (clay 3) via
/// `room_build_cost_for_round`, and D015 is only tried when that charge is
/// unaffordable, so the two bundles never combine on one room. The clay /
/// reed components are capped at the override's 2 clay / 1 reed against
/// the already-discounted amounts due, so earlier relative discounts and
/// reed waivers are never overcharged. Room building only: renovations to
/// clay keep the ordinary renovation charge. Like A123, the automatic
/// charge pays the standard cost whenever it is affordable (the spec's
/// `optional: true` decline case) and falls back to the override bundle.
fn clay_supports_applies(
    player: &Player,
    material: Good,
    scope: crate::field_sow_occ_ops::FlexibleCostScope,
) -> bool {
    scope == crate::field_sow_occ_ops::FlexibleCostScope::RoomBuilding
        && material == Good::Clay
        && player.played_cards.iter().any(|id| id == "D015")
}

fn clay_supports_charge(player: &Player, amount: u32, reed_due: u32) -> Result<Supply> {
    let mut after = player.supply.clone();
    after.pay(Good::Clay, amount.min(2))?;
    after.pay(Good::Wood, 1)?;
    after.pay(Good::Reed, reed_due.min(1))?;
    Ok(after)
}

/// D015's fixed bundle can also draw consecutive due goods from E123's
/// ordered pile. The pile is only a payment source; it does not change the
/// printed bundle or its discount caps.
fn clay_supports_charge_with_e123_stack(
    player: &Player,
    amount: u32,
    reed_due: u32,
    stacks: Option<&mut crate::card_stack::CardStackRegistry>,
) -> Result<Supply> {
    if let Some(registry) = stacks {
        let costs = BTreeMap::from([
            (Good::Clay, amount.min(2)),
            (Good::Wood, 1),
            (Good::Reed, reed_due.min(1)),
        ]);
        let mut stack_supply = player.supply.clone();
        if crate::cards::per_card_generated::e123::try_pay_with_e123(
            registry,
            player,
            &mut stack_supply,
            &costs,
        )
        .unwrap_or(false)
        {
            return Ok(stack_supply);
        }
    }
    clay_supports_charge(player, amount, reed_due)
}

/// D015's printed substitute bundle for one clay room.
#[derive(Clone, serde::Serialize)]
pub(crate) struct ClaySupportsQuote {
    clay: u32,
    wood: u32,
    reed: u32,
}

/// The optional D015 substitute for a clay room, quoted for the Web form.
pub(crate) fn clay_supports_room_quote(p: &Player, round: Option<u8>) -> Option<ClaySupportsQuote> {
    if !clay_supports_applies(
        p,
        room_material(p),
        crate::field_sow_occ_ops::FlexibleCostScope::RoomBuilding,
    ) {
        return None;
    }
    let amount = room_build_cost_for_round(p, round);
    let reed = crate::persistent_effects::effective_room_reed_cost_for_round(p, 0, round);
    clay_supports_charge(p, amount, reed).ok()?;
    Some(ClaySupportsQuote {
        clay: amount.min(2),
        wood: 1,
        reed: reed.min(1),
    })
}

/// Whether the explicit D015 site list is a unique subset of the built rooms
/// and the card can pay a clay-room construction for this player.
pub(crate) fn check_clay_supports_sites(
    p: &Player,
    sites: &[usize],
    clay_supports_sites: &[usize],
) -> Result<()> {
    if clay_supports_sites.is_empty()
        || clay_supports_sites
            .iter()
            .enumerate()
            .any(|(n, s)| !sites.contains(s) || clay_supports_sites[..n].contains(s))
    {
        return Err("clay supports requires unique chosen room sites".into());
    }
    if !clay_supports_applies(
        p,
        room_material(p),
        crate::field_sow_occ_ops::FlexibleCostScope::RoomBuilding,
    ) {
        return Err("D015 clay supports cannot pay this construction".into());
    }
    Ok(())
}

/// Batch planning for A123: prefer the substitution on an early room when
/// paying the ordinary material due for every remaining room is impossible
/// but a wood (not reserved for stables in the same action) is available.
fn frame_builder_preferred(
    p: &Player,
    material: Good,
    material_cost: u32,
    remaining_rooms: usize,
    reserved_wood: u32,
) -> bool {
    remaining_rooms > 1
        && frame_builder_substitution_applies(p, material, material_cost)
        && p.supply.get(material) < material_cost.saturating_mul(remaining_rooms as u32)
        && p.supply.wood.saturating_sub(reserved_wood) >= 1
}

#[allow(clippy::too_many_arguments)]
fn construction_charge_with_a123_preference(
    keys: Option<&crate::card_stack::CardStackKey>,
    stacks: Option<&mut crate::card_stack::CardStackRegistry>,
    player: &Player,
    material: Good,
    amount: u32,
    reed_due: u32,
    scope: crate::field_sow_occ_ops::FlexibleCostScope,
    selected: Option<&crate::cards::CardSet>,
    a123_mode: A123ChargeMode,
) -> Result<Supply> {
    use crate::field_sow_occ_ops::{resolve_flexible_cost, FlexibleCostSubstitutionRule};
    let mut after = player.supply.clone();
    // `selected` is the explicit B145 reed-for-wood payment choice, not a
    // general affordability probe. Validate it before considering E123: an
    // E123 pile can pay the ordinary charge even when this player does not
    // own B145, and must never turn that ordinary payment into a `wood`
    // choice. The same guard is kept below for the non-stack settlement path.
    if let Some(set) = selected {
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
    }
    // An explicit A123 payment is valid only when its own substitution
    // applies. Check this before E123 so a pile cannot accidentally make an
    // inapplicable A123 choice legal.
    if a123_mode == A123ChargeMode::Force
        && !frame_builder_substitution_applies(player, material, amount)
    {
        return Err("A123 substitution is not applicable to this payment".into());
    }
    // E123 資材ためこみ屋: when the owner enters with an ordered pile, the
    // charge first pops consecutive top goods that are due (already-
    // discounted amounts) and pays the remainder from personal supply,
    // atomically. For an explicit B145 choice the due cost is the substituted
    // one (the material plus one wood, with no reed). For an explicit A123
    // choice it is the remaining material plus one wood and the ordinary reed
    // component. Thus E123 can fund either optional substitution without
    // silently turning it into an ordinary payment. `try_pay_with_e123`
    // returns `false` for owners without the card or without a live stack, and
    // the charge below runs unchanged in that case. The mutated stack is
    // committed here because the charge result itself is the committed payment
    // (callers execute on a transaction clone).
    if let (Some(key), Some(registry)) = (keys, stacks) {
        let mut costs = BTreeMap::new();
        if a123_mode == A123ChargeMode::Force {
            let remaining_material = amount.saturating_sub(2);
            if remaining_material > 0 {
                costs.insert(material, remaining_material);
            }
            *costs.entry(Good::Wood).or_insert(0) += 1;
            if reed_due > 0 {
                costs.insert(Good::Reed, reed_due);
            }
        } else {
            if amount > 0 {
                costs.insert(material, amount);
            }
            if reed_due > 0 {
                if selected.is_some() {
                    // B145 covers the whole one-or-two-reed component with one
                    // wood. Add it to the material cost rather than paying reed.
                    *costs.entry(Good::Wood).or_insert(0) += 1;
                } else {
                    *costs.entry(Good::Reed).or_insert(0) += reed_due;
                }
            }
        }
        let mut stack_supply = player.supply.clone();
        let key = key.clone();
        if crate::cards::per_card_generated::e123::try_pay_with_e123(
            registry,
            player,
            &mut stack_supply,
            &costs,
        )
        .unwrap_or(false)
        {
            let _ = key;
            return Ok(stack_supply);
        }
    }
    let Some(set) = selected else {
        match a123_mode {
            A123ChargeMode::Force => {
                if !frame_builder_substitution_applies(player, material, amount) {
                    return Err("A123 substitution is not applicable to this payment".into());
                }
                return frame_builder_charge(player, material, amount, reed_due)
                    .map_err(|_| "cannot afford the A123 1 wood substitution".into());
            }
            A123ChargeMode::Prefer => {
                if frame_builder_substitution_applies(player, material, amount) {
                    let preferred = frame_builder_charge(player, material, amount, reed_due);
                    if let Ok(preferred) = preferred {
                        return Ok(preferred);
                    }
                }
            }
            A123ChargeMode::Automatic | A123ChargeMode::Disabled => {}
        }
        let a123_applies = a123_mode != A123ChargeMode::Disabled
            && frame_builder_substitution_applies(player, material, amount);
        let ordinary: Result<Supply> = (|| {
            let mut after = player.supply.clone();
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
            Ok(after)
        })();
        return match ordinary {
            Ok(after) => Ok(after),
            Err(e) => {
                // D015 first: on a clay room its bundle is never combined
                // with D121's ordinary bundle, and trying it before A123
                // keeps the cheaper reed component when both cards apply.
                if a123_mode != A123ChargeMode::Disabled
                    && clay_supports_applies(player, material, scope)
                {
                    if let Ok(after) = clay_supports_charge(player, amount, reed_due) {
                        return Ok(after);
                    }
                }
                if a123_applies {
                    match frame_builder_charge(player, material, amount, reed_due) {
                        Ok(after) => Ok(after),
                        Err(_) => Err(e),
                    }
                } else {
                    Err(e)
                }
            }
        };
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
    renovation_payment_with_e123_stack(p, cost_mode, target_house, selected, None)
}

pub(crate) fn renovation_payment_with_e123_stack(
    p: &Player,
    cost_mode: crate::cards::RenovateCost,
    target_house: Option<House>,
    selected: Option<&crate::cards::CardSet>,
    stacks: Option<&mut crate::card_stack::CardStackRegistry>,
) -> Option<(House, Supply)> {
    renovation_payment_with_explicit_discount_mode(
        p,
        cost_mode,
        target_house,
        selected,
        stacks,
        None,
        A123ChargeMode::Automatic,
    )
}

/// Pure ordinary renovation payment, used by Web quotes so an A123 fallback
/// is never mislabeled as the ordinary payment.
fn renovation_payment_without_a123_fallback(
    p: &Player,
    cost_mode: crate::cards::RenovateCost,
    target_house: Option<House>,
    selected: Option<&crate::cards::CardSet>,
) -> Option<(House, Supply)> {
    renovation_payment_with_explicit_discount_mode(
        p,
        cost_mode,
        target_house,
        selected,
        None,
        None,
        A123ChargeMode::Disabled,
    )
}

/// A123 梁打ち (Frame Builder): quote/pay a renovation that explicitly uses
/// the printed 1 wood substitution for 2 clay/2 stone.
pub(crate) fn renovation_payment_with_frame_builder(
    p: &Player,
    cost_mode: crate::cards::RenovateCost,
    target_house: Option<House>,
    stacks: Option<&mut crate::card_stack::CardStackRegistry>,
) -> Option<(House, Supply)> {
    renovation_payment_with_explicit_discount_mode(
        p,
        cost_mode,
        target_house,
        None,
        stacks,
        None,
        A123ChargeMode::Force,
    )
}

fn renovation_payment_with_explicit_discount(
    p: &Player,
    cost_mode: crate::cards::RenovateCost,
    target_house: Option<House>,
    selected: Option<&crate::cards::CardSet>,
    stacks: Option<&mut crate::card_stack::CardStackRegistry>,
    e087_choice: Option<crate::work_phase_end_triggers::E087RenovationChoice>,
) -> Option<(House, Supply)> {
    renovation_payment_with_explicit_discount_mode(
        p,
        cost_mode,
        target_house,
        selected,
        stacks,
        e087_choice,
        A123ChargeMode::Automatic,
    )
}

fn renovation_payment_with_explicit_discount_mode(
    p: &Player,
    cost_mode: crate::cards::RenovateCost,
    target_house: Option<House>,
    selected: Option<&crate::cards::CardSet>,
    stacks: Option<&mut crate::card_stack::CardStackRegistry>,
    e087_choice: Option<crate::work_phase_end_triggers::E087RenovationChoice>,
    a123_mode: A123ChargeMode,
) -> Option<(House, Supply)> {
    use crate::cards::RenovateCost::*;
    if crate::persistent_effects::is_renovation_forbidden(p) {
        return None;
    }
    let (new, g, extra) = renovation_target_for(p, target_house)?;
    let has_c122 = p.played_cards.iter().any(|id| id == "C122");
    let has_d121 = p.played_cards.iter().any(|id| id == "D121");
    let has_d154 = p.played_cards.iter().any(|id| id == "D154");
    // D121 overrides only the clay renovation *material* amount (1 clay for
    // any room count); the printed reed of an ordinary renovation is already
    // 1, so D121 leaves the reed base alone. Read it through the same helper
    // as every other renovation so relative reed discounts (D081 屋根梯子:
    // "each renovation costs 1 less reed") and waivers (C014) apply on top of
    // the overridden base, exactly like C122's clay discount does (BGA
    // #51354: base override first, relative discount second). A separate
    // base of 1 here made the Web quote (`renovation_quote`, which uses
    // `renovation_reed_cost`) and the settlement disagree whenever a reed
    // discount was in play.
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
    let reed = renovation_reed_cost(p);
    let variants: Vec<(u32, u32)> = if let Some(choice) = e087_choice {
        use crate::work_phase_end_triggers::E087RenovationChoice::*;
        if cost_mode != DiscountOneBuildingResource {
            return None;
        }
        match choice {
            Decline => return None,
            Material => vec![(material.checked_sub(1)?, reed)],
            Reed => vec![(material, reed.checked_sub(1)?)],
            NoResourceCost if material == 0 && reed == 0 => vec![(0, 0)],
            NoResourceCost => return None,
        }
    } else {
        match cost_mode {
            FreeBuildingResources => vec![(0, 0)],
            Normal => vec![(material, reed)],
            DiscountOneBuildingResource if material == 0 && reed == 0 => vec![(0, 0)],
            DiscountOneBuildingResource => [
                material.checked_sub(1).map(|m| (m, reed)),
                reed.checked_sub(1).map(|r| (material, r)),
            ]
            .into_iter()
            .flatten()
            .collect(),
            // B128 配管工 (Plumber): the granted renovation pays `amount` fewer
            // building resources, so the material saturates at zero while the
            // reed keeps its normal amount (the printed text discounts only the
            // building material; no reed fallback, unlike E087 above).
            MaterialDiscount { amount } => vec![(material.saturating_sub(amount), reed)],
        }
    };
    // E123 資材ためこみ屋: quote each discounted variant against a cloned
    // trial registry so a failed variant (or a rejected follow-up choice
    // in the caller, which snapshots/restores) never spends pile goods.
    // The trial registry is committed only for the variant that actually
    // pays, matching the atomic stack payment in the charge itself.
    let key = crate::card_stack::CardStackKey {
        player: p.id,
        card_id: "E123".to_owned(),
    };
    let mut stacks = stacks;
    for (amount, due) in variants {
        let mut trial: Option<crate::card_stack::CardStackRegistry> =
            stacks.as_ref().map(|registry| (**registry).clone());
        let (stacks_key, stacks_mut): (
            Option<&crate::card_stack::CardStackKey>,
            Option<&mut crate::card_stack::CardStackRegistry>,
        ) = match trial.as_mut() {
            Some(registry) if registry.get(&key).is_some() => (Some(&key), Some(registry)),
            _ => (None, None),
        };
        if let Ok(supply) = construction_charge_with_a123_preference(
            stacks_key,
            stacks_mut,
            p,
            g,
            amount,
            due,
            crate::field_sow_occ_ops::FlexibleCostScope::Renovation,
            if a123_mode == A123ChargeMode::Force {
                None
            } else {
                selected
            },
            a123_mode,
        ) {
            if let (Some(original), Some(trial_registry)) = (stacks.as_mut(), trial) {
                **original = trial_registry;
            }
            return Some((new, supply));
        }
    }
    None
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
    if renovation_payment(p, cost, target_house, Some(set)).is_some() {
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
    action_renovation_payment(p, None, None).is_some()
}

/// D014 ハンマー破砕機 (Hammer Crusher): a clay-house owner with the card in
/// play gains 2 clay and 1 reed immediately before renovating to stone, then
/// may take a Build Rooms action before the renovation payment.
pub(crate) fn hammer_crusher_bonus_applies(p: &Player) -> bool {
    p.house == House::Clay
        && !p.renovation_forbidden
        && p.played_cards.iter().any(|id| id == "D014")
}

pub(crate) fn apply_hammer_crusher_gain(p: &mut Player) {
    let clay = p.supply.clay.saturating_add(2);
    let reed = p.supply.reed.saturating_add(1);
    p.supply.set(Good::Clay, clay);
    p.supply.set(Good::Reed, reed);
}

pub(crate) fn hammer_crusher_boosted(p: &Player) -> std::borrow::Cow<'_, Player> {
    if hammer_crusher_bonus_applies(p) {
        let mut boosted = p.clone();
        apply_hammer_crusher_gain(&mut boosted);
        std::borrow::Cow::Owned(boosted)
    } else {
        std::borrow::Cow::Borrowed(p)
    }
}

fn hammer_crusher_requested_target(detail: &crate::engine::Detail) -> Option<Option<House>> {
    use crate::engine::Detail;
    let renovation_detail = matches!(
        detail,
        Detail::Renovate { .. }
            | Detail::RenovateDetailed { .. }
            | Detail::BakeWithSources { .. }
            | Detail::SubstituteBakeBread
            | Detail::RenovateAndPlayMinor { .. }
    );
    if renovation_detail {
        return Some(None);
    }
    match detail {
        Detail::WithConstructionPayment { detail, payment } => {
            let detail = detail.as_ref();
            let renovation_detail = matches!(
                detail,
                Detail::Renovate { .. }
                    | Detail::RenovateDetailed { .. }
                    | Detail::BakeWithSources { .. }
                    | Detail::SubstituteBakeBread
                    | Detail::RenovateAndPlayMinor { .. }
            );
            if !renovation_detail {
                return None;
            }
            match payment {
                crate::engine::ConstructionPayment::Renovation => Some(None),
                crate::engine::ConstructionPayment::RenovationTo { target, .. } => {
                    Some(Some(target.house()))
                }
                _ => None,
            }
        }
        _ => None,
    }
}

pub(crate) fn hammer_crusher_before_stone_renovation(
    action: &crate::engine::Action,
    p: &Player,
) -> bool {
    if !matches!(
        action.space,
        Space::HouseRedevelopment | Space::FarmRedevelopment
    ) || !hammer_crusher_bonus_applies(p)
    {
        return false;
    }
    let Some(requested) = hammer_crusher_requested_target(&action.detail) else {
        return false;
    };
    renovation_target_for(p, requested).is_some_and(|(new, _, _)| new == House::Stone)
}

/// Legal room sites and the headless default for D014's Build Rooms action.
/// The default builds the maximum affordable rooms that still leave the
/// Clay -> Stone renovation payable; it falls back to declining the build.
pub(crate) fn hammer_crusher_room_offer(
    p_after_bonus: &Player,
    set: &crate::cards::CardSet,
    round: u8,
) -> (Vec<usize>, Vec<usize>) {
    let valid_sites = room_build_candidates(p_after_bonus);
    let mut default_sites = default_room_build_sites(p_after_bonus, 0, Some(round));
    while !default_sites.is_empty() {
        let mut built = p_after_bonus.clone();
        let built_ok =
            if default_sites.len() >= 2 && built.played_cards.iter().any(|id| id == "A014") {
                build_room_bundle(
                    &mut built,
                    &default_sites,
                    &[],
                    0,
                    Some(set),
                    Some(round),
                    false,
                )
                .is_ok()
            } else {
                default_sites.iter().enumerate().all(|(idx, &site)| {
                    can_build_room_with_reed_discount(&built, 0)
                        && build_room_with_reed_discount_for_batch(
                            &mut built,
                            site,
                            0,
                            default_sites.len() - idx,
                        )
                        .is_ok()
                })
            };
        if built_ok
            && can_renovate_with_cost(
                &built,
                crate::cards::RenovateCost::Normal,
                Some(House::Stone),
            )
        {
            return (valid_sites, default_sites);
        }
        default_sites.pop();
    }
    (valid_sites, default_sites)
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

pub(crate) fn available_field(p: &Player) -> bool {
    // C037 Dwelling Mound: a field tile the owner cannot pay the mandatory
    // food cost for cannot be placed, so no cell counts as available.
    p.supply.food >= p.field_tile_food_cost_per_tile
        && p.farm.iter().enumerate().any(|(i, c)| {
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
        House::Stone => normal
            .saturating_sub(p.stone_cost_discount)
            .saturating_sub(p.stone_room_cost_discount),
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
    room_charge_for_round_preference(p, discount, selected, round, false)
}

fn room_charge_for_round_preference(
    p: &Player,
    discount: u32,
    selected: Option<&crate::cards::CardSet>,
    round: Option<u8>,
    prefer_frame_builder: bool,
) -> Result<Supply> {
    room_charge_for_round_with_e123_stack(
        p,
        discount,
        selected,
        round,
        prefer_frame_builder,
        None,
        None,
    )
}

fn room_charge_for_round_with_e123_stack(
    p: &Player,
    discount: u32,
    selected: Option<&crate::cards::CardSet>,
    round: Option<u8>,
    prefer_frame_builder: bool,
    stacks_key: Option<&crate::card_stack::CardStackKey>,
    stacks: Option<&mut crate::card_stack::CardStackRegistry>,
) -> Result<Supply> {
    let a123_mode = if prefer_frame_builder {
        A123ChargeMode::Prefer
    } else {
        A123ChargeMode::Automatic
    };
    room_charge_for_round_mode_with_e123_stack(
        p, discount, selected, round, stacks_key, stacks, a123_mode,
    )
}

fn room_charge_for_round_mode_with_e123_stack(
    p: &Player,
    discount: u32,
    selected: Option<&crate::cards::CardSet>,
    round: Option<u8>,
    stacks_key: Option<&crate::card_stack::CardStackKey>,
    stacks: Option<&mut crate::card_stack::CardStackRegistry>,
    a123_mode: A123ChargeMode,
) -> Result<Supply> {
    construction_charge_with_a123_preference(
        stacks_key,
        stacks,
        p,
        room_material(p),
        room_build_cost_for_round(p, round),
        crate::persistent_effects::effective_room_reed_cost_for_round(p, discount, round),
        crate::field_sow_occ_ops::FlexibleCostScope::RoomBuilding,
        selected,
        a123_mode,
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
    build_room_bundle_with_clay_supports(
        p,
        sites,
        wood_sites,
        &[],
        reed_discount_per_room,
        set,
        round,
        collect_clay,
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn build_room_bundle_with_clay_supports(
    p: &mut Player,
    sites: &[usize],
    wood_sites: &[usize],
    clay_supports_sites: &[usize],
    reed_discount_per_room: u32,
    set: Option<&crate::cards::CardSet>,
    round: Option<u8>,
    collect_clay: bool,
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
        next.supply = if clay_supports_sites.contains(&site) {
            clay_supports_charge(&next, unit_material - reduction, reed_due)?
        } else {
            construction_charge(
                &next,
                material,
                unit_material - reduction,
                reed_due,
                crate::field_sow_occ_ops::FlexibleCostScope::RoomBuilding,
                selected.filter(|_| reed_due > 0 || room_reed == 0),
            )?
        };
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

#[derive(serde::Serialize)]
pub(crate) struct RenovationTargetQuote {
    pub target: super::RenovationTarget,
    ordinary: Option<ConstructionQuote>,
    wood: Option<ConstructionQuote>,
    /// Whether the offered `wood` quote is A123's 1-wood substitution for 2
    /// clay/2 stone (true) rather than B145's wood-for-reed substitution.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    wood_frame_builder: bool,
    /// B145's separate wood-for-reed quote when A123 also offers a wood
    /// quote for the same renovation. Both are legal, distinct payments.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    b145_wood: Option<ConstructionQuote>,
}

pub(crate) fn work_renovation_quotes(
    p: &Player,
    set: &crate::cards::CardSet,
) -> Vec<RenovationTargetQuote> {
    use super::RenovationTarget;
    use crate::cards::RenovateCost::Normal;
    [RenovationTarget::Clay, RenovationTarget::Stone]
        .into_iter()
        .filter_map(|target| {
            let house = Some(target.house());
            let (_, material, _) = renovation_target_for(p, house)?;
            let plain = renovation_payment_without_a123_fallback(p, Normal, house, None);
            let quote = |after: Supply| ConstructionQuote {
                material,
                amount: p.supply.get(material) - after.get(material),
                reed: p.supply.reed - after.reed,
                wood: p.supply.wood - after.wood,
                ordinary: plain.is_some(),
            };
            let b145_wood = renovation_payment_without_a123_fallback(p, Normal, house, Some(set))
                .filter(|(_, after)| plain.as_ref().is_none_or(|(_, ordinary)| ordinary != after))
                .map(|(_, after)| quote(after))
                .filter(|cost| cost.wood > 0);
            let a123_wood = renovation_payment_with_frame_builder(p, Normal, house, None)
                .filter(|(_, after)| plain.as_ref().is_none_or(|(_, ordinary)| ordinary != after))
                .map(|(_, after)| quote(after))
                .filter(|cost| cost.wood > 0);
            let wood_frame_builder = a123_wood.is_some();
            let b145_separate = if wood_frame_builder {
                b145_wood.clone()
            } else {
                None
            };
            let with_wood = a123_wood.or(b145_wood);
            let ordinary = plain.map(|(_, after)| ConstructionQuote {
                material,
                amount: p.supply.get(material) - after.get(material),
                reed: p.supply.reed - after.reed,
                wood: p.supply.wood - after.wood,
                ordinary: true,
            });
            (ordinary.is_some() || with_wood.is_some()).then_some(RenovationTargetQuote {
                target,
                ordinary,
                wood: with_wood,
                wood_frame_builder,
                b145_wood: b145_separate,
            })
        })
        .collect()
}

pub(crate) fn build_room_with_reed_discount(
    p: &mut Player,
    i: usize,
    reed_discount_per_room: u32,
) -> Result<()> {
    build_room_with_payment(p, i, reed_discount_per_room, None)
}

/// Build one room with a one-action per-room reed discount, planning A123
/// Frame Builder substitution across `remaining_rooms` in the same action.
pub(crate) fn build_room_with_reed_discount_for_batch(
    p: &mut Player,
    i: usize,
    reed_discount_per_room: u32,
    remaining_rooms: usize,
) -> Result<()> {
    let prefer_frame_builder =
        frame_builder_preferred(p, room_material(p), room_build_cost(p), remaining_rooms, 0);
    build_room_with_payment_preference(p, i, reed_discount_per_room, None, prefer_frame_builder)
}

pub(crate) fn build_room_with_payment(
    p: &mut Player,
    i: usize,
    discount: u32,
    selected: Option<&crate::cards::CardSet>,
) -> Result<()> {
    build_room_with_payment_preference(p, i, discount, selected, false)
}

fn build_room_with_payment_preference(
    p: &mut Player,
    i: usize,
    discount: u32,
    selected: Option<&crate::cards::CardSet>,
    prefer_frame_builder: bool,
) -> Result<()> {
    if !room_build_site_available(p, i) {
        return Err("room location illegal".into());
    }
    p.supply = room_charge_for_round_preference(p, discount, selected, None, prefer_frame_builder)?;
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
        && p.stables_budget_used() < 4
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
    let has_c056 = p.played_cards.iter().any(|id| id == "C056");
    can_build_room_with_reed_discount(p, 0)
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
    build_room_paid_at_round_preference(p, i, selected, round, false)
}

/// Build one ordinary Farm Expansion room, planning A123 substitution across
/// `remaining_rooms` while reserving wood for stables in the same action.
pub(super) fn build_room_for_batch(
    p: &mut Player,
    i: usize,
    remaining_rooms: usize,
    reserved_wood: u32,
    round: Option<u8>,
) -> Result<()> {
    build_room_for_batch_with_e123_stack(
        p,
        i,
        remaining_rooms,
        reserved_wood,
        round,
        &mut Default::default(),
    )
}

pub(super) fn build_room_for_batch_with_e123_stack(
    p: &mut Player,
    i: usize,
    remaining_rooms: usize,
    reserved_wood: u32,
    round: Option<u8>,
    stacks: &mut crate::card_stack::CardStackRegistry,
) -> Result<()> {
    let prefer_frame_builder = frame_builder_preferred(
        p,
        room_material(p),
        room_build_cost_for_round(p, round),
        remaining_rooms,
        reserved_wood,
    );
    build_room_paid_at_round_preference_with_e123_stack(
        p,
        i,
        None,
        round,
        prefer_frame_builder,
        stacks,
    )
}

fn build_room_paid_at_round_preference(
    p: &mut Player,
    i: usize,
    selected: Option<&crate::cards::CardSet>,
    round: Option<u8>,
    prefer_frame_builder: bool,
) -> Result<()> {
    build_room_paid_at_round_preference_with_e123_stack(
        p,
        i,
        selected,
        round,
        prefer_frame_builder,
        &mut Default::default(),
    )
}

pub(crate) fn build_room_paid_at_round_preference_with_e123_stack(
    p: &mut Player,
    i: usize,
    selected: Option<&crate::cards::CardSet>,
    round: Option<u8>,
    prefer_frame_builder: bool,
    stacks: &mut crate::card_stack::CardStackRegistry,
) -> Result<()> {
    let a123_mode = if prefer_frame_builder {
        A123ChargeMode::Prefer
    } else {
        A123ChargeMode::Automatic
    };
    build_room_paid_at_round_mode_with_e123_stack(p, i, selected, round, a123_mode, stacks)
}

fn build_room_paid_at_round_mode_with_e123_stack(
    p: &mut Player,
    i: usize,
    selected: Option<&crate::cards::CardSet>,
    round: Option<u8>,
    a123_mode: A123ChargeMode,
    stacks: &mut crate::card_stack::CardStackRegistry,
) -> Result<()> {
    let key = crate::card_stack::CardStackKey {
        player: p.id,
        card_id: "E123".to_owned(),
    };
    let has_e123 = stacks.get(&key).is_some();
    let (stacks_key, stacks_mut): (
        Option<&crate::card_stack::CardStackKey>,
        Option<&mut crate::card_stack::CardStackRegistry>,
    ) = if has_e123 {
        (Some(&key), Some(stacks))
    } else {
        (None, None)
    };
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
    p.supply = room_charge_for_round_mode_with_e123_stack(
        p, 0, selected, round, stacks_key, stacks_mut, a123_mode,
    )?;
    p.farm[i].tile = Tile::Room;
    take_clay_from_cells(p, &[i]);
    Ok(())
}

/// Build one room paying the explicit D015 substitute bundle.
pub(super) fn build_room_clay_supports_at_round(
    p: &mut Player,
    i: usize,
    round: Option<u8>,
) -> Result<()> {
    build_room_clay_supports_at_round_with_stacks(p, i, round, None)
}

fn build_room_clay_supports_at_round_with_stacks(
    p: &mut Player,
    i: usize,
    round: Option<u8>,
    stacks: Option<&mut crate::card_stack::CardStackRegistry>,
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
    if !clay_supports_applies(
        p,
        room_material(p),
        crate::field_sow_occ_ops::FlexibleCostScope::RoomBuilding,
    ) {
        return Err("D015 clay supports cannot pay this construction".into());
    }
    let amount = room_build_cost_for_round(p, round);
    let reed = crate::persistent_effects::effective_room_reed_cost_for_round(p, 0, round);
    p.supply = clay_supports_charge_with_e123_stack(p, amount, reed, stacks)?;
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

#[allow(dead_code)]
pub(crate) fn settle_renovation_decision(
    p: &mut Player,
    set: &crate::cards::CardSet,
    cost: crate::cards::RenovateCost,
    target_house: Option<House>,
    choice: &crate::pending::PendingResolution,
) -> Result<()> {
    settle_renovation_decision_with_e123_stack(
        p,
        set,
        cost,
        target_house,
        choice,
        &mut Default::default(),
    )
}

pub(crate) fn settle_renovation_decision_with_e123_stack(
    p: &mut Player,
    set: &crate::cards::CardSet,
    cost: crate::cards::RenovateCost,
    target_house: Option<House>,
    choice: &crate::pending::PendingResolution,
    stacks: &mut crate::card_stack::CardStackRegistry,
) -> Result<()> {
    use crate::pending::PendingResolution;
    match choice {
        PendingResolution::Renovate { confirmed: false } => Ok(()),
        PendingResolution::Renovate { confirmed: true } => {
            renovate_with_payment_with_e123_stack(p, cost, target_house, None, stacks)
        }
        PendingResolution::RenovateWithWood => {
            renovate_with_payment_with_e123_stack(p, cost, target_house, Some(set), stacks)
        }
        _ => Err("not a renovation decision".into()),
    }
}

/// The payment choices exposed by a granted construction action. Each
/// substitution is explicit: an E123-funded ordinary charge is not B145 wood,
/// and an automatic A123/D015 fallback is not an ordinary payment choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GrantedConstructionPayment {
    Ordinary,
    ReedForWood,
    FrameBuilder,
    ClaySupports,
}

impl GrantedConstructionPayment {
    fn a123_mode(self) -> A123ChargeMode {
        match self {
            Self::FrameBuilder => A123ChargeMode::Force,
            _ => A123ChargeMode::Disabled,
        }
    }
}

/// A canonical payment candidate, including the exact projected state produced
/// by the engine's normal settlement kernel. Offer probes and the eventual
/// commit use the same constructor so they cannot disagree about a payment.
#[derive(Clone, Debug)]
pub(crate) struct GrantedConstructionCandidate {
    pub payment: GrantedConstructionPayment,
    pub player: Player,
    pub stacks: crate::card_stack::CardStackRegistry,
}

pub(crate) fn room_payment_candidate(
    p: &Player,
    site: usize,
    round: Option<u8>,
    set: &crate::cards::CardSet,
    stacks: &crate::card_stack::CardStackRegistry,
    payment: GrantedConstructionPayment,
) -> Option<GrantedConstructionCandidate> {
    let mut projected = p.clone();
    let mut projected_stacks = stacks.clone();
    if payment == GrantedConstructionPayment::ClaySupports {
        build_room_clay_supports_at_round_with_stacks(
            &mut projected,
            site,
            round,
            Some(&mut projected_stacks),
        )
        .ok()?;
        return Some(GrantedConstructionCandidate {
            payment,
            player: projected,
            stacks: projected_stacks,
        });
    }
    let selected = match payment {
        GrantedConstructionPayment::ReedForWood => Some(set),
        _ => None,
    };
    build_room_paid_at_round_mode_with_e123_stack(
        &mut projected,
        site,
        selected,
        round,
        payment.a123_mode(),
        &mut projected_stacks,
    )
    .ok()?;
    Some(GrantedConstructionCandidate {
        payment,
        player: projected,
        stacks: projected_stacks,
    })
}

pub(crate) fn renovation_payment_candidate(
    p: &Player,
    set: &crate::cards::CardSet,
    stacks: &crate::card_stack::CardStackRegistry,
    payment: GrantedConstructionPayment,
) -> Option<GrantedConstructionCandidate> {
    let mut projected = p.clone();
    let mut projected_stacks = stacks.clone();
    let (new, supply) = match payment {
        GrantedConstructionPayment::Ordinary => renovation_payment_with_explicit_discount_mode(
            p,
            crate::cards::RenovateCost::Normal,
            None,
            None,
            Some(&mut projected_stacks),
            None,
            A123ChargeMode::Disabled,
        ),
        GrantedConstructionPayment::ReedForWood => renovation_payment_with_explicit_discount_mode(
            p,
            crate::cards::RenovateCost::Normal,
            None,
            Some(set),
            Some(&mut projected_stacks),
            None,
            A123ChargeMode::Disabled,
        ),
        GrantedConstructionPayment::FrameBuilder => renovation_payment_with_frame_builder(
            p,
            crate::cards::RenovateCost::Normal,
            None,
            Some(&mut projected_stacks),
        ),
        GrantedConstructionPayment::ClaySupports => return None,
    }?;
    finish_renovation(&mut projected, new, supply);
    Some(GrantedConstructionCandidate {
        payment,
        player: projected,
        stacks: projected_stacks,
    })
}

/// Estimate every distinct legal payment candidate for one room site. Two
/// names are not separate choices when they produce the same player and stack.
pub(crate) fn room_payment_candidates(
    p: &Player,
    site: usize,
    round: Option<u8>,
    set: &crate::cards::CardSet,
    stacks: &crate::card_stack::CardStackRegistry,
) -> Vec<GrantedConstructionCandidate> {
    let mut candidates: Vec<GrantedConstructionCandidate> = Vec::new();
    for payment in [
        GrantedConstructionPayment::Ordinary,
        GrantedConstructionPayment::ReedForWood,
        GrantedConstructionPayment::FrameBuilder,
        GrantedConstructionPayment::ClaySupports,
    ] {
        let Some(candidate) = room_payment_candidate(p, site, round, set, stacks, payment) else {
            continue;
        };
        let distinct = candidates.iter().all(|existing| {
            existing.player != candidate.player || existing.stacks != candidate.stacks
        });
        if distinct {
            candidates.push(candidate);
        }
    }
    candidates
}

/// Estimate every distinct legal renovation payment candidate with the same
/// canonical settlement used by `apply_b087_build_or_renovate`.
pub(crate) fn renovation_payment_candidates(
    p: &Player,
    set: &crate::cards::CardSet,
    stacks: &crate::card_stack::CardStackRegistry,
) -> Vec<GrantedConstructionCandidate> {
    let mut candidates: Vec<GrantedConstructionCandidate> = Vec::new();
    for payment in [
        GrantedConstructionPayment::Ordinary,
        GrantedConstructionPayment::ReedForWood,
        GrantedConstructionPayment::FrameBuilder,
    ] {
        let Some(candidate) = renovation_payment_candidate(p, set, stacks, payment) else {
            continue;
        };
        let distinct = candidates.iter().all(|existing| {
            existing.player != candidate.player || existing.stacks != candidate.stacks
        });
        if distinct {
            candidates.push(candidate);
        }
    }
    candidates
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
    renovate_with_payment_impl(
        p,
        cost_mode,
        target_house,
        selected,
        &mut Default::default(),
    )
}

pub(crate) fn renovate_with_payment_with_e123_stack(
    p: &mut Player,
    cost_mode: crate::cards::RenovateCost,
    target_house: Option<House>,
    selected: Option<&crate::cards::CardSet>,
    stacks: &mut crate::card_stack::CardStackRegistry,
) -> Result<()> {
    renovate_with_payment_impl(p, cost_mode, target_house, selected, stacks)
}

fn renovate_with_payment_impl(
    p: &mut Player,
    cost_mode: crate::cards::RenovateCost,
    target_house: Option<House>,
    selected: Option<&crate::cards::CardSet>,
    stacks: &mut crate::card_stack::CardStackRegistry,
) -> Result<()> {
    if p.renovation_forbidden {
        return Err("renovation is forbidden by a played card".into());
    }
    if renovation_target_for(p, target_house).is_none() {
        return Err("stone is final house".into());
    }
    let (new, supply) =
        renovation_payment_with_e123_stack(p, cost_mode, target_house, selected, Some(stacks))
            .ok_or("not enough resources to renovate")?;
    finish_renovation(p, new, supply);
    Ok(())
}

pub(crate) fn e087_renovation_quote(
    p: &Player,
    choice: crate::work_phase_end_triggers::E087RenovationChoice,
    target: House,
    stacks: &mut crate::card_stack::CardStackRegistry,
) -> Option<(House, Supply)> {
    renovation_payment_with_explicit_discount(
        p,
        crate::cards::RenovateCost::DiscountOneBuildingResource,
        Some(target),
        None,
        Some(stacks),
        Some(choice),
    )
}

pub(crate) fn settle_e087_renovation(
    p: &mut Player,
    choice: crate::work_phase_end_triggers::E087RenovationChoice,
    target: Option<House>,
    stacks: &mut crate::card_stack::CardStackRegistry,
) -> Result<()> {
    if matches!(
        choice,
        crate::work_phase_end_triggers::E087RenovationChoice::Decline
    ) {
        return if target.is_none() {
            Ok(())
        } else {
            Err("E087 decline cannot specify a target house".into())
        };
    }
    let target = target.ok_or("E087 requires a target house")?;
    let (house, supply) = e087_renovation_quote(p, choice, target, stacks)
        .ok_or("E087 selected renovation discount is unavailable")?;
    finish_renovation(p, house, supply);
    Ok(())
}

fn finish_renovation(p: &mut Player, new: House, supply: Supply) {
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
}

/// Keep successful legacy work actions on their original target. The
/// ordinary clay alternative is tried only if the default was unaffordable.
/// Explicit targets are never silently changed.
pub(crate) fn action_renovation_payment(
    p: &Player,
    requested: Option<super::RenovationTarget>,
    selected: Option<&crate::cards::CardSet>,
) -> Option<(House, Supply)> {
    action_renovation_payment_with_e123_stack(p, requested, selected, None)
}

pub(crate) fn action_renovation_payment_with_e123_stack(
    p: &Player,
    requested: Option<super::RenovationTarget>,
    selected: Option<&crate::cards::CardSet>,
    stacks: Option<&mut crate::card_stack::CardStackRegistry>,
) -> Option<(House, Supply)> {
    use crate::cards::RenovateCost::Normal;
    if let Some(target) = requested {
        return renovation_payment_with_e123_stack(
            p,
            Normal,
            Some(target.house()),
            selected,
            stacks,
        );
    }
    // Try the default target on a cloned trial registry so the clay
    // fallback below can still spend from the original pile.
    let mut stacks = stacks;
    let default_payment =
        renovation_payment_with_e123_stack(p, Normal, None, selected, stacks.as_deref_mut());
    default_payment.or_else(|| {
        (p.house == House::Wood && renovation_target(p)?.0 == House::Stone)
            .then(|| {
                renovation_payment_with_e123_stack(p, Normal, Some(House::Clay), selected, stacks)
            })
            .flatten()
    })
}

pub(crate) fn renovate_for_action(
    p: &mut Player,
    set: &crate::cards::CardSet,
    with_wood: bool,
    requested: Option<super::RenovationTarget>,
) -> Result<()> {
    renovate_for_action_with_e123_stack(p, set, with_wood, requested, &mut Default::default())
}

pub(crate) fn renovate_for_action_with_e123_stack(
    p: &mut Player,
    set: &crate::cards::CardSet,
    with_wood: bool,
    requested: Option<super::RenovationTarget>,
    stacks: &mut crate::card_stack::CardStackRegistry,
) -> Result<()> {
    renovate_for_action_with_choice(p, set, with_wood, false, requested, stacks)
}

/// A123 梁打ち (Frame Builder): renovate using the explicit 1 wood
/// substitution for 2 clay/2 stone (once per action).
pub(crate) fn renovate_for_action_with_frame_builder(
    p: &mut Player,
    set: &crate::cards::CardSet,
    with_wood: bool,
    requested: Option<super::RenovationTarget>,
    stacks: &mut crate::card_stack::CardStackRegistry,
) -> Result<()> {
    renovate_for_action_with_choice(p, set, with_wood, true, requested, stacks)
}

fn renovate_for_action_with_choice(
    p: &mut Player,
    set: &crate::cards::CardSet,
    with_wood: bool,
    frame_builder: bool,
    requested: Option<super::RenovationTarget>,
    stacks: &mut crate::card_stack::CardStackRegistry,
) -> Result<()> {
    if crate::persistent_effects::is_renovation_forbidden(p) {
        return Err("renovation is forbidden by a played card".into());
    }
    let payment = if frame_builder {
        action_renovation_payment_frame_builder(p, requested, Some(stacks))
    } else {
        action_renovation_payment_with_e123_stack(
            p,
            requested,
            with_wood.then_some(set),
            Some(stacks),
        )
    };
    let (house, supply) = payment
        .filter(|(_, after)| {
            frame_builder || requested.is_none() || !with_wood || after.wood < p.supply.wood
        })
        .ok_or("not enough resources for this renovation target or payment")?;
    finish_renovation(p, house, supply);
    Ok(())
}

fn action_renovation_payment_frame_builder(
    p: &Player,
    requested: Option<super::RenovationTarget>,
    stacks: Option<&mut crate::card_stack::CardStackRegistry>,
) -> Option<(House, Supply)> {
    use crate::cards::RenovateCost::Normal;
    if let Some(target) = requested {
        return renovation_payment_with_frame_builder(p, Normal, Some(target.house()), stacks);
    }
    let mut stacks = stacks;
    let default_payment =
        renovation_payment_with_frame_builder(p, Normal, None, stacks.as_deref_mut());
    default_payment.or_else(|| {
        (p.house == House::Wood && renovation_target(p)?.0 == House::Stone)
            .then(|| renovation_payment_with_frame_builder(p, Normal, Some(House::Clay), stacks))
            .flatten()
    })
}

#[cfg(test)]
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

    #[test]
    fn a014_does_not_trigger_without_the_card_or_for_a_single_room() {
        // Two rooms without the played card cost the undiscounted 10 wood and
        // 4 reed, even though the bundle meets the room-count threshold.
        let mut without_card = Player::new(0, 0);
        without_card.supply.wood = 10;
        without_card.supply.reed = 4;
        let sites = adjacent_room_prefix(&without_card, 2);
        build_room_bundle(&mut without_card, &sites, &[], 0, None, None, false).unwrap();
        assert_eq!(without_card.supply.wood, 0);
        assert_eq!(without_card.supply.reed, 0);

        // With the card, one room is still outside the printed condition. The
        // discounted-looking shortage must fail atomically rather than waive
        // any of the ordinary 5 wood + 2 reed cost.
        let mut one_room = Player::new(0, 0);
        one_room.played_cards.push("A014".to_owned());
        one_room.supply.wood = 3;
        let one_site = adjacent_room_prefix(&one_room, 1);
        let before = serde_json::to_vec(&one_room).unwrap();
        assert!(build_room_bundle(&mut one_room, &one_site, &[], 0, None, None, false).is_err());
        assert_eq!(serde_json::to_vec(&one_room).unwrap(), before);
    }

    #[test]
    fn a014_counts_rooms_per_action_not_across_separate_actions() {
        let mut p = Player::new(0, 0);
        p.played_cards.push("A014".to_owned());
        p.supply.wood = 10;
        p.supply.reed = 4;

        for _ in 0..2 {
            let site = adjacent_room_prefix(&p, 1);
            build_room_bundle(&mut p, &site, &[], 0, None, None, false).unwrap();
        }

        // The player now has built two rooms, but neither one-room action
        // qualified for the once-per-action discount.
        assert_eq!(p.supply.wood, 0);
        assert_eq!(p.supply.reed, 0);
        assert_eq!(p.rooms(), 4);
    }

    #[test]
    fn a014_only_applies_after_play_and_only_to_the_later_eligible_action() {
        let mut p = Player::new(0, 0);
        p.supply.wood = 13;
        p.supply.reed = 4;

        // The first room is built before A014 is in play and pays full price.
        let first_site = adjacent_room_prefix(&p, 1);
        build_room_bundle(&mut p, &first_site, &[], 0, None, None, false).unwrap();
        assert_eq!(p.supply.wood, 8);
        assert_eq!(p.supply.reed, 2);

        // After play, a two-room action receives the printed total reduction:
        // 10 wood + 4 reed becomes 8 wood + 2 reed.
        p.played_cards.push("A014".to_owned());
        let later_sites = adjacent_room_prefix(&p, 2);
        build_room_bundle(&mut p, &later_sites, &[], 0, None, None, false).unwrap();
        assert_eq!(p.supply.wood, 0);
        assert_eq!(p.supply.reed, 0);
        assert_eq!(p.rooms(), 5);
    }

    #[test]
    fn a014_requires_the_entire_discounted_total_to_be_payable() {
        for (house, good, material_discount) in [
            (House::Wood, Good::Wood, 2),
            (House::Clay, Good::Clay, 3),
            (House::Stone, Good::Stone, 4),
        ] {
            let mut p = Player::new(0, 0);
            p.house = house;
            p.played_cards.push("A014".to_owned());
            p.supply.set(good, 10 - material_discount - 1);
            p.supply.reed = 2;
            let sites = adjacent_room_prefix(&p, 2);
            let before = serde_json::to_vec(&p).unwrap();
            assert!(build_room_bundle(&mut p, &sites, &[], 0, None, None, false).is_err());
            assert_eq!(serde_json::to_vec(&p).unwrap(), before);
        }
    }
}

#[cfg(test)]
mod renovation_target_quote_tests {
    use super::*;

    #[test]
    fn clay_renovation_with_only_wood_tender_has_no_ordinary_tender() {
        let set = crate::cards::CardSet {
            definitions: crate::cards::verified_band_b_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("B145".into());
        p.supply.clay = 2;
        p.supply.reed = 0;
        p.supply.wood = 1;
        let quotes = work_renovation_quotes(&p, &set);
        assert_eq!(quotes.len(), 1);
        let quote = &quotes[0];
        assert_eq!(quote.target, super::super::RenovationTarget::Clay);
        assert!(quote.ordinary.is_none());
        assert_eq!(quote.wood.as_ref().unwrap().wood, 1);
    }

    #[test]
    fn a123_and_b145_keep_both_distinct_wood_quotes() {
        let set = crate::cards::CardSet {
            definitions: [
                crate::cards::verified_band_a_cards(),
                crate::cards::verified_band_b_cards(),
            ]
            .concat(),
        };
        let mut p = Player::new(0, 0);
        p.house = House::Wood;
        p.played_cards = vec!["A123".into(), "B145".into()];
        p.frame_builder_substitution = true;
        p.supply.clay = 2;
        p.supply.reed = 1;
        p.supply.wood = 2;
        let quotes = work_renovation_quotes(&p, &set);
        let quote = quotes
            .iter()
            .find(|q| q.target == super::super::RenovationTarget::Clay)
            .expect("clay renovation quote");
        let a123 = quote.wood.as_ref().expect("A123 wood quote");
        assert!(quote.wood_frame_builder);
        assert_eq!((a123.amount, a123.reed, a123.wood), (0, 1, 1));
        let b145 = quote.b145_wood.as_ref().expect("separate B145 wood quote");
        assert_eq!((b145.amount, b145.reed, b145.wood), (2, 0, 1));
    }

    #[test]
    fn a123_only_affordable_renovation_quote_is_an_explicit_wood_option() {
        let set = crate::cards::CardSet {
            definitions: crate::cards::verified_band_a_cards(),
        };
        let mut p = Player::new(0, 0);
        p.house = House::Wood;
        p.played_cards = vec!["A123".into()];
        p.frame_builder_substitution = true;
        p.supply.clay = 0;
        p.supply.reed = 1;
        p.supply.wood = 1;
        let quotes = work_renovation_quotes(&p, &set);
        let quote = quotes
            .iter()
            .find(|q| q.target == super::super::RenovationTarget::Clay)
            .expect("A123-only clay renovation quote");
        assert!(quote.ordinary.is_none());
        assert!(quote.wood_frame_builder);
        let wood = quote.wood.as_ref().expect("explicit A123 wood quote");
        assert_eq!((wood.amount, wood.reed, wood.wood), (0, 1, 1));
    }
}

#[cfg(test)]
mod uncapped_physical_room_tests {
    use super::*;

    #[test]
    fn six_rooms_built_with_actual_resources_are_legal_and_replayable() {
        let mut game = Game::new(Config {
            seed: 82,
            players: 2,
            additional_action_space_enabled: false,
        });
        let seat = game.public.active_player;
        for round in 1..=7 {
            assert_eq!(game.public.round, round);
            for space in [
                Space::Forest,
                Space::Fishing,
                Space::ReedBank,
                Space::DayLaborer,
            ] {
                game.apply(Action {
                    space,
                    detail: Detail::None,
                })
                .unwrap();
            }
        }
        assert_eq!(game.public.round, 8);
        game.apply(Action {
            space: Space::ReedBank,
            detail: Detail::None,
        })
        .unwrap();
        game.apply(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .unwrap();
        let owner = &game.public.players[seat];
        assert_eq!(owner.rooms(), 2);
        assert_eq!(owner.supply.wood, 21);
        assert_eq!(owner.supply.reed, 8);
        game.apply(Action {
            space: Space::FarmExpansion,
            detail: Detail::Build {
                rooms: vec![1, 6, 2, 7],
                stables: vec![],
            },
        })
        .unwrap();
        let owner = &game.public.players[seat];
        assert_eq!(owner.rooms(), 6);
        assert_eq!(owner.family, 2);
        assert_eq!(owner.supply.wood, 1);
        assert_eq!(owner.supply.reed, 0);
        game.validate().unwrap();
        let save = game.save_json().unwrap();
        assert_eq!(
            Game::load_json(&save).unwrap().state_hash(),
            game.state_hash()
        );
    }
}

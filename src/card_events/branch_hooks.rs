//! Handlers for the card-effect variants carried by PR #823's branch
//! (`d114-rebase`): on-play remaining-round gains, single-good field
//! fertilising, automatic family growth, the round-start gain chapter
//! (C157/C159/D048/E168), and the round-end food-or-begging payment.
//! Ported onto main's split `card_events` module layout; handlers that
//! needed branch-only dispatcher state fail closed (grant nothing) on
//! dispatch paths that cannot supply it, matching the branch contracts.

use super::*;

/// Grow the family by one newborn when the printed room gate holds.
/// The family cap and the empty-room gate mirror the branch
/// `Player::grow_family(true)` contract, except that a missing room is a
/// no-op here instead of an error: the condition scan already gates on
/// the room, and a chosen-order replay that lost the room to an earlier
/// effect must not fail the whole dispatch.
fn grow_family_if_room(player: &mut Player) -> EffectResult {
    if player.family >= 5 || !player.has_room_for_family_growth() {
        return EffectResult::Resolved;
    }
    player.family += 1;
    player.newborns += 1;
    EffectResult::Resolved
}

pub(super) fn handle_on_play_gain_by_remaining_rounds(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    good: &Good,
    rows: &[(u8, u32)],
) -> Result<EffectResult, String> {
    let remaining = crate::cards::remaining_rounds(ctx.round);
    let amount = crate::cards::remaining_rounds_gain(rows, remaining);
    if amount == 0 {
        return Ok(EffectResult::Resolved);
    }
    let p = &mut ctx.player;
    let next = p
        .supply
        .get(*good)
        .checked_add(amount)
        .ok_or("resource overflow")?;
    p.supply.set(*good, next);
    Ok(EffectResult::Resolved)
}

pub(super) fn handle_on_play_gain_points_per_remaining_round(
    ctx: &mut DispatchContext<'_>,
    points_per_round: u32,
    round: u8,
) -> Result<EffectResult, String> {
    let remaining_rounds = crate::cards::remaining_rounds(round);
    let gain = points_per_round
        .checked_mul(u32::from(remaining_rounds))
        .ok_or("bonus points overflow")?;
    let p = &mut ctx.player;
    let next = p
        .bonus_points
        .checked_add(i32::try_from(gain).map_err(|_| "bonus points overflow")?)
        .ok_or("bonus points overflow")?;
    p.bonus_points = next;
    Ok(EffectResult::Resolved)
}

pub(super) fn handle_on_play_plow_up_to_fields(
    ctx: &mut DispatchContext<'_>,
    fields: u32,
    adjacent: bool,
) -> Result<EffectResult, String> {
    crate::engine::auto_plow_up_to_fields(ctx.player, fields, adjacent)?;
    Ok(EffectResult::Resolved)
}

/// Shared C008 arithmetic: every field holding exactly one good gets
/// `amount` more goods of its own crop. Fail-closed on per-field counter
/// overflow; a farm with no single-good field is a legal no-op.
pub(crate) fn add_good_to_single_good_fields(
    farm: &mut [crate::model::Cell],
    amount: u32,
) -> Result<(), String> {
    if amount == 0 {
        return Ok(());
    }
    for cell in farm.iter_mut() {
        if let Tile::Field {
            crop: Some(_),
            ref mut remaining,
        } = cell.tile
        {
            if *remaining == 1 {
                let grown = u32::from(*remaining)
                    .checked_add(amount)
                    .ok_or("plant fertilizer: field goods overflow")?;
                if grown > u32::from(u8::MAX) {
                    return Err("plant fertilizer: field goods exceed the per-field cap".into());
                }
                *remaining = grown as u8;
            }
        }
    }
    Ok(())
}

pub(super) fn handle_on_play_add_good_to_single_good_fields(
    ctx: &mut DispatchContext<'_>,
    amount: u32,
) -> Result<EffectResult, String> {
    add_good_to_single_good_fields(&mut ctx.player.farm, amount)?;
    Ok(EffectResult::Resolved)
}

pub(super) fn handle_after_worker_space_family_growth_if_room(
    ctx: &mut DispatchContext<'_>,
    space: &Space,
    min_round: u8,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.site != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    if trigger.space != Some(*space) {
        return Ok(EffectResult::Resolved);
    }
    if ctx.round < min_round {
        return Ok(EffectResult::Resolved);
    }
    Ok(grow_family_if_room(ctx.player))
}

pub(super) fn handle_start_round_family_growth_if_revealed(
    ctx: &mut DispatchContext<'_>,
    round_cards: &[crate::model::RoundCard],
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.site != EventKind::RoundStart {
        return Ok(EffectResult::Resolved);
    }
    let Some(revealed) = trigger.revealed_round_cards.last() else {
        return Ok(EffectResult::Resolved);
    };
    if !round_cards.contains(revealed) {
        return Ok(EffectResult::Resolved);
    }
    Ok(grow_family_if_room(ctx.player))
}

pub(super) fn handle_after_worker_space_gain_if_unused_used(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    good: Good,
    amount: u32,
    _trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    ctx.player.supply.gain(good, amount);
    Ok(EffectResult::Resolved)
}

pub(super) fn handle_start_round_gain_if_building_resources_exceed_all(
    ctx: &mut DispatchContext<'_>,
    goods: &[Good],
    min_distinct_types: u8,
    good: &Good,
    amount: u32,
    all_players: &[Player],
) -> Result<EffectResult, String> {
    let owner = ctx.player.id;
    let mut others = all_players.iter().filter(|other| other.id != owner);
    let Some(first_other) = others.next() else {
        return Ok(EffectResult::Resolved);
    };
    let mut rivals: Vec<u32> = goods.iter().map(|g| first_other.supply.get(*g)).collect();
    for other in others {
        for (index, g) in goods.iter().enumerate() {
            rivals[index] = rivals[index].max(other.supply.get(*g));
        }
    }
    let leading = goods
        .iter()
        .enumerate()
        .filter(|(index, g)| {
            let own = ctx.player.supply.get(**g);
            own > 0 && own > rivals[*index]
        })
        .count();
    if leading < usize::from(min_distinct_types) {
        return Ok(EffectResult::Resolved);
    }
    let p = &mut ctx.player;
    let next = p
        .supply
        .get(*good)
        .checked_add(amount)
        .ok_or("round-start resource comparison overflow")?;
    p.supply.set(*good, next);
    Ok(EffectResult::Resolved)
}

pub(super) fn handle_start_round_gain_accumulation_difference(
    ctx: &mut DispatchContext<'_>,
    space_a: Space,
    space_b: Space,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    let Some(accumulations) = ctx.accumulations.as_deref() else {
        return Ok(EffectResult::Resolved);
    };
    let higher = accumulations.get(&space_a).copied().unwrap_or(0);
    let lower = accumulations.get(&space_b).copied().unwrap_or(0);
    let difference = higher.saturating_sub(lower);
    if difference == 0 {
        return Ok(EffectResult::Resolved);
    }
    let bonus = difference
        .checked_mul(amount)
        .ok_or("round-start accumulation difference overflow")?;
    let p = &mut ctx.player;
    let next = p
        .supply
        .get(*good)
        .checked_add(bonus)
        .ok_or("round-start accumulation difference overflow")?;
    p.supply.set(*good, next);
    Ok(EffectResult::Resolved)
}

pub(super) fn handle_start_round_gain_if_hand_occupations_exceed_improvements(
    ctx: &mut DispatchContext<'_>,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    // The hand that counts is the CARD OWNER's, not the acting player's:
    // the round-start dispatcher acts for the start player while it
    // resolves every seat's cards.
    let owner = ctx.card_owner;
    let Some(hand) = ctx.cards.hands.get(owner) else {
        return Ok(EffectResult::Resolved);
    };
    let mut occupations = 0usize;
    let mut improvements = 0usize;
    for id in hand {
        match ctx.card_set.definition(id).map(|card| card.kind) {
            Some(crate::cards::CardKind::Occupation) => occupations += 1,
            Some(crate::cards::CardKind::MinorImprovement) => improvements += 1,
            None => {}
        }
    }
    if occupations <= improvements {
        return Ok(EffectResult::Resolved);
    }
    let p = &mut ctx.player;
    let next = p
        .supply
        .get(*good)
        .checked_add(amount)
        .ok_or("round-start hand-count overflow")?;
    p.supply.set(*good, next);
    Ok(EffectResult::Resolved)
}

pub(super) fn handle_start_round_gain_animal_per_empty_room(
    ctx: &mut DispatchContext<'_>,
) -> Result<EffectResult, String> {
    let animal = match ctx.player.house {
        crate::model::House::Wood => Animal::Sheep,
        crate::model::House::Clay => Animal::Boar,
        crate::model::House::Stone => Animal::Cattle,
    };
    let empty_rooms = ctx
        .player
        .rooms()
        .saturating_sub(usize::from(ctx.player.family));
    if empty_rooms == 0 {
        return Ok(EffectResult::Resolved);
    }
    let plan = auto_animal_plan(ctx.player, animal, empty_rooms as u32);
    crate::engine::place_animals(
        ctx.player,
        &plan,
        empty_rooms as u32,
        &ctx.card_set.definitions,
    )
    .map_err(|e| format!("round-start animal placement failed: {e}"))?;
    crate::card_events::award_animal_acquisition_bonuses(ctx.card_set, ctx.player)?;
    Ok(EffectResult::Resolved)
}

pub(super) fn handle_round_end_pay_food_or_begging(
    ctx: &mut DispatchContext<'_>,
    amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.site != EventKind::RoundEnd || crate::model::HARVEST_ROUNDS.contains(&ctx.round) {
        return Ok(EffectResult::Resolved);
    }
    let p = &mut ctx.player;
    if p.supply.food >= amount {
        p.supply.pay(Good::Food, amount)?;
    } else {
        p.begging += 1;
    }
    Ok(EffectResult::Resolved)
}

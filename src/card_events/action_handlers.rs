//! Sow, clay-construction, renovation, fireplace, round-end, and bake handlers.
//! Split from `src/card_events.rs` with no behavior changes.

use super::*;

/// Handle the legacy A065 gain effect when called by a sow-timing adapter.
/// Normal engine work now applies it before sow payment in `sow_hooks`.
pub(super) fn handle_after_sow_gain(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    good: &Good,
    amount: u32,
    _trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    // Condition already checked in effect_condition_holds; trigger.space is a sow space
    // and sow_detail confirms unconditional sow.
    let p = &mut ctx.player;
    let next = p
        .supply
        .get(*good)
        .checked_add(amount)
        .ok_or("resource overflow")?;
    p.supply.set(*good, next);
    Ok(EffectResult::Resolved)
}

// Handle AfterSowGainPerDistinctCrop: gain `amount` food per distinct crop type
// sown in the action.
pub(super) fn handle_after_sow_gain_per_distinct_crop(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    let distinct_crops = if trigger.site == EventKind::AfterSow {
        let sow = ctx
            .player
            .last_sow_payload
            .as_ref()
            .ok_or("missing sow payload")?;
        u32::try_from(sow.distinct_crop_types).map_err(|_| "too many sown crop types")?
    } else {
        count_distinct_sown_crops(trigger.sow_detail.as_ref())
    };
    if distinct_crops == 0 {
        return Ok(EffectResult::Resolved);
    }
    let total = distinct_crops
        .checked_mul(amount)
        .ok_or("resource overflow")?;
    let p = &mut ctx.player;
    let next = p
        .supply
        .get(Good::Food)
        .checked_add(total)
        .ok_or("resource overflow")?;
    p.supply.set(Good::Food, next);
    Ok(EffectResult::Resolved)
}

/// A040 陶工の中庭 (Potter's Yard): place 1 clay on every unused farm space
/// (empty tile, no stable). Spaces that are already used are not affected.
pub(super) fn handle_place_clay_on_unused_farmyard(
    ctx: &mut DispatchContext<'_>,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    for cell in &mut p.farm {
        if matches!(cell.tile, Tile::Empty) && !cell.stable && cell.clay_tokens == 0 {
            cell.clay_tokens = 1;
        }
    }
    Ok(EffectResult::Resolved)
}

/// B149 屋外飼育人 (Open Air Farmer): remove 3 stables from the farm, pay 2
/// wood, and build one pasture covering exactly 2 farm spaces. The engine picks
/// the first legal pair of adjacent empty spaces (an interactive cell choice is
/// not modelled); the farm must contain at least 3 stables and two adjacent
/// empty, unlocked spaces.
pub(super) fn handle_open_air_farmer(
    ctx: &mut DispatchContext<'_>,
) -> Result<EffectResult, String> {
    // Removing the stables is part of the same transaction: do not charge
    // or mutate the owner if no legal adjoining pasture can be completed.
    let mut prepared = ctx.player.clone();
    if prepared.occupied_stables() < 3 {
        return Err("open air farmer requires 3 stables".into());
    }
    let mut removed = 0;
    for cell in &mut prepared.farm {
        if cell.stable && removed < 3 {
            cell.stable = false;
            cell.stable_animal = None;
            removed += 1;
        }
    }
    let completed = (0..crate::model::FARM_CELLS)
        .find_map(|i| {
            if !matches!(prepared.farm[i].tile, Tile::Empty)
                || prepared.farm[i].stable
                || future_site_locked(&prepared, i)
            {
                return None;
            }
            crate::model::neighbors(i).into_iter().find_map(|j| {
                let mut trial = prepared.clone();
                crate::engine::build_specified_pasture(&mut trial, &[i, j], 2)
                    .ok()
                    .map(|()| trial)
            })
        })
        .ok_or("no legal adjacent two-cell pasture for open air farmer")?;
    *ctx.player = completed;
    Ok(EffectResult::Resolved)
}

/// Count distinct crop types (Grain/Vegetable) in a sow detail.
// Count distinct crop types (Grain/Vegetable) in a sow detail.
pub(super) fn count_distinct_sown_crops(detail: Option<&Detail>) -> u32 {
    use crate::engine::Detail;
    let mut crops = std::collections::BTreeSet::new();
    match detail {
        Some(Detail::Sow { plantings, .. }) | Some(Detail::SowDetailed { plantings, .. }) => {
            for planting in plantings {
                crops.insert(planting.crop);
            }
        }
        Some(Detail::Cultivate { plantings, .. } | Detail::CultivateTwo { plantings, .. }) => {
            for planting in plantings {
                crops.insert(planting.crop);
            }
        }
        _ => {}
    }
    crops.len() as u32
}

/// Gain `amount` of `good` on the card owner. Shared by the handlers below.
pub(super) fn gain_good(
    ctx: &mut DispatchContext<'_>,
    good: Good,
    amount: u32,
) -> Result<EffectResult, String> {
    gain_good_for_player(ctx.player, good, amount)?;
    if good == Good::Grain {
        settle_grain_receipt(
            ctx.player,
            ctx.card_accumulations,
            ctx.card_uses_game,
            ctx.round,
            amount,
            crate::trigger_phase::GainSource::CardEffect,
        )?;
    }
    Ok(EffectResult::Resolved)
}

pub(super) fn gain_good_for_player(
    player: &mut Player,
    good: Good,
    amount: u32,
) -> Result<(), String> {
    let next = player
        .supply
        .get(good)
        .checked_add(amount)
        .ok_or("resource overflow")?;
    player.supply.set(good, next);
    Ok(())
}

/// Use the successful construction's room delta, not the requested cells
/// or the number of times the action fired. The same pre-action snapshot
/// is retained across a paused trigger order.
pub(super) fn rooms_built_of_material(previous: &Player, player: &Player, house: House) -> u32 {
    if previous.id != player.id || previous.house != house || player.house != house {
        return 0;
    }
    player.rooms().saturating_sub(previous.rooms()) as u32
}

pub(super) fn award_room_build_gain(
    previous: &Player,
    player: &mut Player,
    house: House,
    good: Good,
    amount: u32,
) -> Result<(), String> {
    let rooms = rooms_built_of_material(previous, player, house);
    if rooms != 0 {
        let total = amount.checked_mul(rooms).ok_or("room reward overflow")?;
        gain_good_for_player(player, good, total)?;
    }
    Ok(())
}

/// An extra BuildRooms action (A149) resolves during AfterWorker, after the
/// ordinary construction phase. Apply just the room rewards to its fully
/// paid projection; replaying the whole phase would repeat unrelated effects.
pub(crate) fn award_pending_room_build_gains(
    card_set: &CardSet,
    previous: &Player,
    projected: &mut Player,
) -> Result<(), String> {
    for id in &previous.played_cards {
        let Some(card) = card_set.definition(id) else {
            continue;
        };
        for effect in &card.effects {
            if let CardEffect::AfterRoomBuildGain {
                house,
                good,
                amount,
            } = effect
            {
                award_room_build_gain(previous, projected, *house, *good, *amount)?;
            }
        }
    }
    Ok(())
}

pub(super) fn handle_after_clay_construction_gain(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    good: &Good,
    amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    let Some(prev) = &trigger.previous_player else {
        return Ok(EffectResult::Resolved);
    };
    let current = &ctx.player;
    // The clay-construction condition is house material + a change in rooms or
    // an upgrade to stone. It does NOT require that an improvement was bought
    // in this action: the legacy cards::after_clay_construction fired on the
    // condition alone, and the equivalence tests pin that behaviour.
    let qualifies = (prev.house == House::Clay && current.rooms() > prev.rooms())
        || (prev.house == House::Clay && current.house == House::Stone);
    let _ = &trigger.improvement;
    if qualifies {
        let p = &mut ctx.player;
        let next = p
            .supply
            .get(*good)
            .checked_add(amount)
            .ok_or("resource overflow")?;
        p.supply.set(*good, next);
    }
    Ok(EffectResult::Resolved)
}

// True when the clay-construction event was a RENOVATION: the house changed
// material during this action (`engine::renovate` is the only writer of
// `Player::house`, so Wood -> Clay and Clay -> Stone are exactly the two
// renovations the 2016 rules define). Shared by the trigger condition
// (`effect_condition_holds`) and the D081/B016 handlers so the gate can never
// disagree with the execution.
pub(super) fn renovation_qualifies(
    player: &crate::model::Player,
    trigger: &PhaseTriggerData,
) -> bool {
    trigger.site == EventKind::ClayConstruction
        && trigger
            .previous_player
            .as_ref()
            .is_some_and(|prev| prev.house != player.house)
}

// D081 屋根梯子 (Roof Ladder): gain `amount` of `good` (printed card: 1
// stone) at the end of each renovation. The printed gain is fixed and
// unconditional once the renovation condition holds, so it applies directly.
pub(super) fn handle_after_renovation_food_and_points_if_round_in_range(
    ctx: &mut DispatchContext<'_>,
    min_round: u8,
    max_round: u8,
    food: u32,
    points: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if !renovation_qualifies(ctx.player, trigger) {
        return Ok(EffectResult::Resolved);
    }
    if ctx.player.house != crate::model::House::Stone
        || !(min_round..=max_round).contains(&ctx.round)
    {
        return Ok(EffectResult::Resolved);
    }
    let next_food = ctx
        .player
        .supply
        .get(Good::Food)
        .checked_add(food)
        .ok_or("resource overflow")?;
    ctx.player.supply.set(Good::Food, next_food);
    let next_points = ctx
        .player
        .bonus_points
        .checked_add(i32::try_from(points).map_err(|_| "bonus points overflow")?)
        .ok_or("bonus points overflow")?;
    ctx.player.bonus_points = next_points;
    Ok(EffectResult::Resolved)
}

pub(super) fn fireplace_upgrade_qualifies(
    player: &crate::model::Player,
    trigger: &PhaseTriggerData,
) -> bool {
    use crate::model::Improvement;
    let count_fireplaces = |improvements: &[Improvement]| {
        improvements
            .iter()
            .filter(|i| matches!(i, Improvement::Fireplace2 | Improvement::Fireplace3))
            .count()
    };
    let count_hearths = |improvements: &[Improvement]| {
        improvements
            .iter()
            .filter(|i| matches!(i, Improvement::Hearth4 | Improvement::Hearth5))
            .count()
    };
    trigger.site == EventKind::ClayConstruction
        && trigger.previous_player.as_ref().is_some_and(|prev| {
            let fireplace_delta = count_fireplaces(&prev.improvements)
                .saturating_sub(count_fireplaces(&player.improvements));
            let hearth_delta = count_hearths(&player.improvements)
                .saturating_sub(count_hearths(&prev.improvements));
            fireplace_delta == 1 && hearth_delta == 1
        })
}

pub(super) fn handle_after_fireplace_upgrade_gain(
    ctx: &mut DispatchContext<'_>,
    wood: u32,
    vegetable: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if !fireplace_upgrade_qualifies(ctx.player, trigger) {
        return Ok(EffectResult::Resolved);
    }
    let p = &mut ctx.player;
    for (good, amount) in [(Good::Wood, wood), (Good::Vegetable, vegetable)] {
        let next = p
            .supply
            .get(good)
            .checked_add(amount)
            .ok_or("resource overflow")?;
        p.supply.set(good, next);
    }
    Ok(EffectResult::Resolved)
}

pub(super) fn handle_after_renovation_gain(
    ctx: &mut DispatchContext<'_>,
    good: &Good,
    amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if !renovation_qualifies(ctx.player, trigger) {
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

/// B168 牧畜の達人 (Pasture Master): after each renovation, gain 1 extra
/// animal of the species currently kept in each of the owner's pastures that
/// has a stable (printed 「さらに、厩のある牧場1つにつき、そこで飼っている家畜を1頭ずつ
/// 追加で得る」, ledger `data/bga-card-base-ledger.csv` row B168). The extra
/// animal is placed in the same stabled pasture it duplicates — the species
/// is unchanged, so the mixed-pasture rule never triggers — and the grant is
/// bounded by that pasture's live capacity, the deterministic automatic
/// animal-gain convention shared with A083's after-fence sheep placement and
/// the pig-market overflow discard. A stabled pasture without animals grants
/// nothing (nothing is "kept there"), and unfenced stables are not pastures.
/// The printed food-2 half is the shared `AfterRenovationGain` effect.
pub(super) fn handle_after_renovation_gain_per_stabled_pasture(
    ctx: &mut DispatchContext<'_>,
    animals_per_pasture: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if !renovation_qualifies(ctx.player, trigger) {
        return Ok(EffectResult::Resolved);
    }
    for idx in 0..ctx.player.pastures.len() {
        let housed = match ctx.player.pastures[idx].animal {
            Some(animal) => animal,
            None => continue,
        };
        let has_stable = ctx.player.pastures[idx]
            .cells
            .iter()
            .any(|&cell| ctx.player.farm[cell].stable);
        if !has_stable {
            continue;
        }
        let capacity = ctx.player.pasture_capacity(&ctx.player.pastures[idx]);
        let current = ctx.player.pastures[idx].quantity;
        let add = animals_per_pasture.min(capacity.saturating_sub(current));
        if add > 0 {
            ctx.player.pastures[idx].animal = Some(housed);
            ctx.player.pastures[idx].quantity = current + add;
        }
    }
    Ok(EffectResult::Resolved)
}

/// B076 天井 (Ceilings): at the owner's next renovation, remove every
/// delivery this card placed on future round spaces. Entries are tagged
/// with the placing card, so only this card's own markers are dropped and
/// other cards' deliveries on the same rounds survive; rounds left empty
/// are removed from the schedule entirely. Fires at most once in practice:
/// the card places its deliveries only on play, so after the first
/// renovation removes them there is nothing left to remove.
pub(super) fn handle_after_renovation_cancel_own_round_space_deliveries(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if !renovation_qualifies(ctx.player, trigger) {
        return Ok(EffectResult::Resolved);
    }
    ctx.player.round_space_deliveries.retain(|_, entries| {
        entries.retain(|delivery| delivery.card_id != card_id);
        !entries.is_empty()
    });
    Ok(EffectResult::Resolved)
}

pub(super) fn handle_after_renovation_place_on_round_spaces(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    good: &Good,
    amount: u32,
    rounds: u8,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if !renovation_qualifies(ctx.player, trigger) || ctx.player.house == House::Wood {
        return Ok(EffectResult::Resolved);
    }
    if ctx.card_uses_game.get(card_id).copied().unwrap_or(0) >= 1 {
        return Ok(EffectResult::Resolved);
    }
    *ctx.card_uses_game.entry(card_id.to_string()).or_insert(0) += 1;
    schedule_next_round_goods(ctx, card_id, *good, amount, rounds);
    Ok(EffectResult::Resolved)
}

pub(super) fn schedule_next_round_goods(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    good: Good,
    amount: u32,
    rounds: u8,
) {
    let current = ctx.round;
    for target in current.saturating_add(1)..=current.saturating_add(rounds).min(14) {
        ctx.player.schedule_round_space_delivery(
            target,
            card_id,
            crate::model::RoundSpacePayload::Good { good, amount },
        );
    }
}

pub(super) fn handle_after_renovation_place_on_round_spaces_repeating(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    good: &Good,
    amount: u32,
    rounds: u8,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if !renovation_qualifies(ctx.player, trigger) || ctx.player.house == House::Wood {
        return Ok(EffectResult::Resolved);
    }
    let current = ctx.round;
    for offset in 1..=rounds {
        ctx.player.schedule_round_space_delivery(
            current + offset,
            card_id,
            crate::model::RoundSpacePayload::Good {
                good: *good,
                amount,
            },
        );
    }
    Ok(EffectResult::Resolved)
}

pub(super) fn handle_special_breed(
    ctx: &mut DispatchContext<'_>,
    grain: u32,
    allow_field_grain: bool,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.site != EventKind::RoundEnd || crate::model::HARVEST_ROUNDS.contains(&ctx.round) {
        return Ok(EffectResult::Resolved);
    }
    let bred = crate::breeding::special_breed_one(ctx.player, grain, allow_field_grain);
    // A153/B154: a special-breed birth is an animal acquisition too — the
    // spec trigger `after_animal_acquisition` evaluates after every birth
    // route (harvest breeding, D167/A084/C084 special breed), not only the
    // breeding phase. The once-per-game guard lives in the bonus tracker.
    if bred.is_some() {
        crate::card_events::award_animal_acquisition_bonuses(ctx.card_set, ctx.player)?;
    }
    Ok(EffectResult::Resolved)
}

pub(super) fn handle_non_harvest_round_end_choose_exchange(
    ctx: &mut DispatchContext<'_>,
    options: &[(crate::model::Good, u32, crate::model::Good, u32)],
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.site != EventKind::RoundEnd || crate::model::HARVEST_ROUNDS.contains(&ctx.round) {
        return Ok(EffectResult::Resolved);
    }
    let best = options
        .iter()
        .filter(|(give, give_amt, _, _)| ctx.player.supply.get(*give) >= *give_amt)
        .max_by_key(|(_, _, _, recv_amt)| *recv_amt);
    if let Some(&(give, give_amt, recv, recv_amt)) = best {
        let cur_give = ctx.player.supply.get(give);
        ctx.player.supply.set(give, cur_give - give_amt);
        let cur_recv = ctx.player.supply.get(recv);
        ctx.player
            .supply
            .set(recv, cur_recv.saturating_add(recv_amt));
    }
    Ok(EffectResult::Resolved)
}

pub(super) fn handle_non_harvest_round_end_bake_bread(
    ctx: &mut DispatchContext<'_>,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.site != EventKind::RoundEnd || crate::model::HARVEST_ROUNDS.contains(&ctx.round) {
        return Ok(EffectResult::Resolved);
    }
    if crate::engine::can_bake_bread(ctx.player) {
        crate::engine::bake_bread_max(ctx.player)?;
    }
    Ok(EffectResult::Resolved)
}

/// A058 アスパラガスナイフ (Asparagus Knife): at the return-home phase of
/// rounds 8, 10 and 12 the owner may take 1 vegetable from one planted
/// vegetable field and immediately exchange it for 3 food and 1 bonus point
/// (ledger card_text; spec `data/bga-card-specs/A058.json`).
///
/// The round-end dispatcher resolves every player with `pause_permitted:
/// false`, so the optional offer cannot pause for the field choice (B053
/// 彫刻学科 precedent). It resolves positively whenever a planted vegetable
/// field exists — the exchange (3 food + 1 point for one field vegetable) is
/// the value-dominant use — picking the planted vegetable field with the most
/// crop tokens (ties: lowest cell index) so the take leaves every other field
/// planted, and declining when no planted vegetable field exists. The take
/// and the fixed 3-food/1-point exchange run through the shared
/// `field_crop_ops::apply_a058_asparagus_knife` helper.
pub(super) fn handle_non_harvest_round_end_take_vegetable_from_field_exchange(
    ctx: &mut DispatchContext<'_>,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.site != EventKind::RoundEnd
        || !crate::field_crop_ops::A058_ROUNDS.contains(&ctx.round)
    {
        return Ok(EffectResult::Resolved);
    }
    let round = ctx.round;
    let target = ctx
        .player
        .farm
        .iter()
        .enumerate()
        .filter_map(|(idx, cell)| match cell.tile {
            Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining,
            } if remaining >= 1 => Some((idx, remaining)),
            _ => None,
        })
        .max_by(|(idx_a, rem_a), (idx_b, rem_b)| rem_a.cmp(rem_b).then_with(|| idx_b.cmp(idx_a)));
    let Some((target_idx, _)) = target else {
        return Ok(EffectResult::Resolved);
    };
    let player = &mut *ctx.player;
    crate::field_crop_ops::apply_a058_asparagus_knife(
        round,
        &mut player.farm,
        &mut player.supply,
        &mut player.bonus_points,
        target_idx,
    )?;
    Ok(EffectResult::Resolved)
}

/// A070 掘り取り機 (Lifting Machine): at the end of a non-harvest round the
/// owner lifts 1 vegetable from exactly one own planted vegetable field
/// into their personal supply; the move never counts as a field phase. The
/// printed player choice (whether to lift, and which field) is substituted
/// deterministically: lift whenever a source exists, from the lowest-index
/// planted vegetable field (the same substitution family as A003's
/// ID-sorted-first policy); without a source the offer declines. The
/// non-harvest round gate is re-checked here so the handler stays correct
/// for every call site, mirroring B053/D064. The mechanical move itself
/// rides the existing card helper
/// `crate::field_crop_ops::apply_a070_digging_machine`.
pub(super) fn handle_non_harvest_round_end_move_field_vegetable_to_supply(
    ctx: &mut DispatchContext<'_>,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.site != EventKind::RoundEnd || crate::model::HARVEST_ROUNDS.contains(&ctx.round) {
        return Ok(EffectResult::Resolved);
    }
    let index = ctx.player.farm.iter().position(|cell| {
        matches!(
            cell.tile,
            Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 1..,
            }
        )
    });
    let Some(index) = index else {
        return Ok(EffectResult::Resolved);
    };
    let round = ctx.round;
    let player = &mut *ctx.player;
    crate::field_crop_ops::apply_a070_digging_machine(
        round,
        &mut player.farm,
        &mut player.supply,
        index,
    )?;
    Ok(EffectResult::Resolved)
}

/// Shared helper to grant `goods` and `points` (`Player::bonus_points`) for
/// `predicate: round_in` effects.
pub(super) fn grant_goods_and_points(
    player: &mut Player,
    goods: &[(Good, u32)],
    points: u32,
) -> Result<(), String> {
    for &(good, amount) in goods {
        let next = player
            .supply
            .get(good)
            .checked_add(amount)
            .ok_or("resource overflow")?;
        player.supply.set(good, next);
    }
    if points > 0 {
        let add = i32::try_from(points).map_err(|_| "bonus points overflow")?;
        player.bonus_points = player
            .bonus_points
            .checked_add(add)
            .ok_or("bonus points overflow")?;
    }
    Ok(())
}

/// Reusable `after_renovation` + `predicate: round_in` handler (e.g., B134
/// 名家録の編纂者 / Housebook Master).
#[allow(clippy::too_many_arguments)]
pub(super) fn handle_after_renovation_in_rounds(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    rounds: &crate::cards::RoundFilter,
    house: Option<House>,
    goods: &[(Good, u32)],
    points: u32,
    once_per_game: bool,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if !renovation_qualifies(ctx.player, trigger) || !rounds.matches(ctx.round) {
        return Ok(EffectResult::Resolved);
    }
    if let Some(required_house) = house {
        if ctx.player.house != required_house {
            return Ok(EffectResult::Resolved);
        }
    }
    if once_per_game {
        let use_key = format!("{card_id}:after_renovation_in_rounds");
        if ctx.card_uses_game.get(&use_key).copied().unwrap_or(0) >= 1 {
            return Ok(EffectResult::Resolved);
        }
        ctx.card_uses_game.insert(use_key, 1);
    }
    grant_goods_and_points(ctx.player, goods, points)?;
    Ok(EffectResult::Resolved)
}

// B054 肥料運搬車 (Tumbrel): the after-sow per-stable gain. The condition
// scan already gated the site to `EventKind::AfterSow`; this handler counts
// the owner's standing stables (fenced or not — the printed card pays per
// stable on the farm) and grants `amount * stables` of `good`. Zero stables
// grant nothing.
pub(super) fn handle_after_sow_gain_per_stable(
    ctx: &mut DispatchContext<'_>,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    let stables = ctx.player.occupied_stables();
    if stables == 0 {
        return Ok(EffectResult::Resolved);
    }
    let total = amount
        .checked_mul(stables as u32)
        .ok_or("after-sow gain overflow")?;
    let p = &mut ctx.player;
    let next = p
        .supply
        .get(*good)
        .checked_add(total)
        .ok_or("resource overflow")?;
    p.supply.set(*good, next);
    Ok(EffectResult::Resolved)
}

// D058 Gritter: the condition scan already gated this action to a sow
// that planted at least one vegetable field. Count every vegetable field
// standing after the sow resolves -- farm tiles plus virtual card fields
// holding a vegetable -- including fields sown by this very action, and
// grant `amount` of `good` (printed: 1 food) per such field.
pub(super) fn handle_after_sow_gain_per_vegetable_field(
    ctx: &mut DispatchContext<'_>,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    let fields = ctx.player.vegetable_field_count();
    if fields == 0 {
        return Ok(EffectResult::Resolved);
    }
    let total = amount
        .checked_mul(fields as u32)
        .ok_or("after-sow gain overflow")?;
    let p = &mut ctx.player;
    let next = p
        .supply
        .get(*good)
        .checked_add(total)
        .ok_or("resource overflow")?;
    p.supply.set(*good, next);
    Ok(EffectResult::Resolved)
}

// A079 園芸用くわ (Garden Hoe): the condition scan already gated the
// payload to an unconditional Sow with >= 1 vegetable field; grant the
// printed bundle (1 clay + 1 stone) once per Sow action.
pub(super) fn handle_after_sow_gain_if_vegetable_sown(
    ctx: &mut DispatchContext<'_>,
    gains: &[(Good, u32)],
) -> Result<EffectResult, String> {
    for &(good, amount) in gains {
        let p = &mut ctx.player;
        let next = p
            .supply
            .get(good)
            .checked_add(amount)
            .ok_or("resource overflow")?;
        p.supply.set(good, next);
    }
    Ok(EffectResult::Resolved)
}

// C073 海藻肥料 (Seaweed Fertilizer): grant the primary good before
// `alternate_from_round` and the alternate good from that round on
// (printed: 1 grain, from round 11 instead 1 vegetable). The round is
// the dispatcher's public round; the after-sow dispatcher cannot pause
// for the printed grain-or-vegetable choice (see the variant doc).
#[allow(clippy::too_many_arguments)]
pub(super) fn handle_after_sow_gain_with_round_alternative(
    ctx: &mut DispatchContext<'_>,
    primary_good: &Good,
    primary_amount: u32,
    alternate_good: &Good,
    alternate_amount: u32,
    alternate_from_round: u8,
) -> Result<EffectResult, String> {
    if ctx.round >= alternate_from_round && ctx.pause_permitted && ctx.pending.is_none() {
        let decision = PendingDecision::new(
            0,
            ctx.actor,
            crate::pending::PendingKind::ChooseGain {
                source_card: "C073".to_owned(),
                options: vec![
                    crate::pending::GainOption {
                        good: *primary_good,
                        amount: primary_amount,
                    },
                    crate::pending::GainOption {
                        good: *alternate_good,
                        amount: alternate_amount,
                    },
                ],
            },
            String::new(),
            serde_json::json!({ "card": "C073" }),
        );
        return Ok(EffectResult::Pending(Box::new(decision)));
    }
    let (good, amount) = if ctx.round >= alternate_from_round {
        (alternate_good, alternate_amount)
    } else {
        (primary_good, primary_amount)
    };
    let p = &mut ctx.player;
    let next = p
        .supply
        .get(*good)
        .checked_add(amount)
        .ok_or("resource overflow")?;
    p.supply.set(*good, next);
    Ok(EffectResult::Resolved)
}

// E079 土起こしシャベル (Field Spade): the after-sow stone gain. The
// condition scan already gated the site to `EventKind::AfterSow` and (when
// a rich payload is present) the sown-field count to `>= min_fields`; a
// legacy payload-less dispatch grants like `AfterSowGainPerStable`'s
// fallback. Unlike `AfterSowGain` this variant does not require an
// unconditional sow (printed: each time at least 1 field is sown).
pub(super) fn handle_after_sow_gain_if_sown_at_least(
    ctx: &mut DispatchContext<'_>,
    good: &Good,
    amount: u32,
    min_fields: u32,
) -> Result<EffectResult, String> {
    if let Some(payload) = ctx.player.last_sow_payload.as_ref() {
        if (payload.sown_field_count as u32) < min_fields {
            return Ok(EffectResult::Resolved);
        }
    }
    gain_good(ctx, *good, amount)
}

// E071 牛糞 (Cow Patty): place `amount` additional crops of the planted
// type on each sown field orthogonally adjacent to a pasture. The rich
// payload's per-field records carry the adjacency computed at sow time;
// a record only pays when the field still holds the planted crop, so a
// stale payload can never invent crops on an unrelated tile. No record
// (legacy payload-less dispatch) places nothing.
pub(super) fn handle_after_sow_extra_crop_on_pasture_adjacent(
    ctx: &mut DispatchContext<'_>,
    amount: u32,
) -> Result<EffectResult, String> {
    let Some(payload) = ctx.player.last_sow_payload.clone() else {
        return Ok(EffectResult::Resolved);
    };
    for record in payload.sown_fields.iter().filter(|r| r.adjacent_to_pasture) {
        let cell = ctx
            .player
            .farm
            .get_mut(record.cell)
            .ok_or("after-sow extra crop: cell out of range")?;
        if let Tile::Field { crop, remaining } = &mut cell.tile {
            if *crop == Some(record.crop) {
                let extra = u8::try_from(amount).map_err(|_| "after-sow extra crop overflow")?;
                *remaining = remaining
                    .checked_add(extra)
                    .ok_or("after-sow extra crop overflow")?;
            }
        }
    }
    Ok(EffectResult::Resolved)
}
// B016 解体ハンマー (Mining Hammer): after each renovation the owner MAY build
// up to `free_stables` stables without paying wood. The construction is
// optional, so the handler asks the player through a
// `PendingKind::AfterRenovationBuildStable` decision whenever this dispatch
// can represent a pause carries it (main's chosen-order / single-effect pause
// machinery); the one-shot headless path declines the optional build via `PendingKind::default_resolution`, recorded as a real
// `pending_resolution` event so replay stays exact.
pub(super) fn handle_after_renovation_build_stable(
    ctx: &mut DispatchContext<'_>,
    free_stables: u32,
    trigger: &PhaseTriggerData,
    source_card: &str,
) -> Result<EffectResult, String> {
    if !renovation_qualifies(ctx.player, trigger) {
        return Ok(EffectResult::Resolved);
    }
    // Legal stable sites at decision time. The engine already caps a farm at
    // 4 stables, so an empty list means there is nothing to build and the
    // optional effect resolves without a decision.
    let cells: Vec<usize> = (0..crate::model::FARM_CELLS)
        .filter(|&i| crate::engine::stable_site_available(ctx.player, i))
        .collect();
    if free_stables == 0 || cells.is_empty() || !ctx.pause_permitted {
        return Ok(EffectResult::Resolved);
    }
    let decision = PendingDecision::new(
        0, // stamped by the engine when it actually pauses
        ctx.card_owner,
        crate::pending::PendingKind::AfterRenovationBuildStable {
            source_card: source_card.to_owned(),
            free_stables,
            cells,
        },
        String::new(), // stamped by the engine
        serde_json::json!({ "card": source_card }),
    );
    Ok(EffectResult::Pending(Box::new(decision)))
}

// E111 世捨て人: shared gain logic for its round-start and harvest-start
// halves. The no-minor-improvements condition needs card definitions, so it
// is checked here rather than in the generic condition scan.
pub(super) fn handle_gain_if_no_minor_played(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    let played = ctx.player.played_cards.clone();
    let condition = played.iter().all(|id| {
        ctx.card_set
            .definition(id)
            .is_none_or(|card| card.kind != crate::cards::CardKind::MinorImprovement)
    });
    if condition {
        let p = &mut ctx.player;
        let next = p
            .supply
            .get(*good)
            .checked_add(amount)
            .ok_or("resource overflow")?;
        p.supply.set(*good, next);
    }
    Ok(EffectResult::Resolved)
}

// ============================================================================
// Chapter 1 round-start cards (A090/A151/A152/B097/B106/B135/C064)
//
// B106 applies for real (unconditional when goods sit on the revealed round
// spaces). The optional cards stay dormant: a round-start PendingDecision has
// no resolution window (`GameState::start_round` discards the dispatch
// Transition and several owners would overwrite one shared `pending` slot),
// which is the PR #385 finding (c) brick pattern. Applying them needs a
// round-start plan channel carrying the player's choice; the trigger
// vocabulary, dispatch wiring and condition predicates are already in place.
// ============================================================================

// Legacy compatibility functions (kept for equivalence testing).
// These are the original implementations from cards.rs, renamed with _legacy suffix.
/// Apply `CardEffect::BeforeBakeGainPerAccumulationWorker` effects for `player`
/// immediately before a Bake Bread action executes (e.g. B067 手押し台車).
pub fn apply_before_bake_gains(
    card_set: &CardSet,
    player: &mut Player,
    workers_on_accumulation_spaces: u32,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    mut after_gain: impl FnMut(&mut Player, Good, u32) -> Result<(), String>,
) -> Result<(), String> {
    if !card_set.enabled() || workers_on_accumulation_spaces == 0 {
        return Ok(());
    }
    let played = player.played_cards.clone();
    for card_id in &played {
        let Some(card) = card_set.definition(card_id) else {
            continue;
        };
        for effect in &card.effects {
            if let CardEffect::BeforeBakeGainPerAccumulationWorker { good, amount } = effect {
                if *amount == 0 {
                    continue;
                }
                consume_budget(event_budget)?;
                let limit = card_use_limits.get(card_id).copied().unwrap_or(u32::MAX);
                check_card_use(card_uses, card_id, EventKind::BeforeBakeBread, limit)?;
                let received = *amount * workers_on_accumulation_spaces;
                player.supply.gain(*good, received);
                after_gain(player, *good, received)?;
            }
        }
    }
    Ok(())
}

use super::*;

/// Count the rooms a Farm Expansion build detail builds (0 when the detail is
/// absent or builds stables only). Used by E052 小部屋's per-room placement.
pub(super) fn room_count_in_detail(detail: Option<&Detail>) -> u32 {
    match detail {
        Some(Detail::Build { rooms, .. }) => rooms.len() as u32,
        Some(Detail::WithCostSubstitution { detail, .. })
        | Some(Detail::WithConstructionPayment { detail, .. }) => {
            room_count_in_detail(Some(detail))
        }
        _ => 0,
    }
}

/// C075 薪's printed set: fireplace, cooking hearth and kiln. The engine's
/// kilns are the two ovens, which `Improvement::is_cooking` does not cover, so
/// the card's own gate accepts both.
pub(super) fn is_fireplace_hearth_or_kiln(imp: crate::model::Improvement) -> bool {
    imp.is_cooking()
        || matches!(
            imp,
            crate::model::Improvement::ClayOven | crate::model::Improvement::StoneOven
        )
}

/// Ledger key for the boar C148 泥だらけの入居者 keeps ON the card. The
/// ledger is keyed by (player, card id, Good) and `Good` carries no animal
/// variant, so the boar slot lives under its own synthetic card-id key; the
/// clay counter of the real card id is untouched by it.
fn boar_slot_key(card_id: &str) -> String {
    format!("{card_id}_boar_on_card")
}

/// Handle a real positive stock receipt from a committed game operation.
/// The amount belongs to one event, not one event per resource token.
pub(crate) fn react_to_stock_receipt(
    player: &mut Player,
    card_accumulations: &mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    card_uses_game: &mut BTreeMap<String, u32>,
    event: crate::trigger_phase::PhaseEvent,
) -> Result<bool, String> {
    use crate::trigger_phase::PhaseEvent;
    let PhaseEvent::AfterGoodGain {
        good: Good::Grain,
        amount,
        ..
    } = event
    else {
        return Ok(false);
    };
    if amount == 0 {
        return Ok(false);
    }

    // C120 pays one clay for EACH grain credited into the owner's supply,
    // not each receipt event or each sow action. Keep B021's per-receipt
    // semantics independent.
    if amount > 0 && player.played_cards.iter().any(|card| card == "C120") {
        let seat = player.id;
        let current = get_card_counter(card_accumulations, seat, "C120", Good::Clay);
        let received = current.min(amount);
        if received > 0 {
            let clay = player
                .supply
                .clay
                .checked_add(received)
                .ok_or("resource overflow")?;
            set_card_counter(
                card_accumulations,
                seat,
                "C120",
                Good::Clay,
                current - received,
            );
            player.supply.set(Good::Clay, clay);
        }
    }
    if !player.played_cards.iter().any(|card| card == "B021") {
        return Ok(false);
    }
    let seat = player.id;
    let remaining = get_card_counter(card_accumulations, seat, "B021", Good::Food);
    if remaining == 0 {
        return Ok(false);
    }
    let food = player
        .supply
        .food
        .checked_add(1)
        .ok_or("resource overflow")?;
    set_card_counter(card_accumulations, seat, "B021", Good::Food, remaining - 1);
    player.supply.set(Good::Food, food);
    if remaining == 1 {
        let key = format!("B021:empty_trigger:Food:{seat}");
        if let std::collections::btree_map::Entry::Vacant(entry) = card_uses_game.entry(key) {
            entry.insert(1);
            return Ok(true);
        }
    }
    Ok(false)
}

/// Settle one authoritative grain acquisition after stock has been credited.
pub(crate) fn settle_grain_receipt(
    player: &mut Player,
    card_accumulations: &mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    card_uses_game: &mut BTreeMap<String, u32>,
    round: u8,
    amount: u32,
    source: crate::trigger_phase::GainSource,
) -> Result<(), String> {
    if react_to_stock_receipt(
        player,
        card_accumulations,
        card_uses_game,
        crate::trigger_phase::PhaseEvent::AfterGoodGain {
            good: Good::Grain,
            amount,
            source,
        },
    )? {
        // The fourth receipt consumes the token even when family growth is blocked.
        let _ = crate::engine::grow(player, false, round);
    }
    Ok(())
}

/// Apply a credited receipt and immediately notify growth listeners before the
/// resolved choice can advance any other part of the turn or harvest.
pub(crate) fn settle_game_grain_receipt(
    game: &mut crate::model::Game,
    seat: usize,
    amount: u32,
    source: crate::trigger_phase::GainSource,
) -> Result<(), String> {
    if amount == 0 {
        return Ok(());
    }
    let player = &mut game.public.players[seat];
    let before = player.family;
    settle_grain_receipt(
        player,
        &mut game.public.card_accumulations,
        &mut game.public.card_uses_game,
        game.public.round,
        amount,
        source,
    )?;
    super::settle_family_growth(game, seat, before)
}

/// Helper to get a card's counter for a specific good.
fn get_card_counter(
    card_accumulations: &BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    player_idx: usize,
    card_id: &str,
    good: Good,
) -> u32 {
    card_accumulations
        .get(&player_idx)
        .and_then(|card_map| card_map.get(card_id))
        .and_then(|good_map| good_map.get(&good))
        .copied()
        .unwrap_or(0)
}

pub(crate) fn card_field_tiles(
    counters: &BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    player: usize,
    card_id: &str,
) -> u32 {
    get_card_counter(counters, player, card_id, Good::Food)
}

pub(crate) fn consume_card_field_tile(
    counters: &mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    player: usize,
    card_id: &str,
) -> Result<(), String> {
    if card_field_tiles(counters, player, card_id) == 0 {
        return Err(format!("{card_id} has no field tiles left"));
    }
    remove_card_counter(counters, player, card_id, Good::Food, 1);
    Ok(())
}

/// Helper to set a card's counter for a specific good.
fn set_card_counter(
    card_accumulations: &mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    player_idx: usize,
    card_id: &str,
    good: Good,
    amount: u32,
) {
    if amount == 0 {
        // Remove zero entries to keep the ledger clean
        if let Some(card_map) = card_accumulations.get_mut(&player_idx) {
            if let Some(good_map) = card_map.get_mut(card_id) {
                good_map.remove(&good);
                if good_map.is_empty() {
                    card_map.remove(card_id);
                }
            }
            if card_map.is_empty() {
                card_accumulations.remove(&player_idx);
            }
        }
    } else {
        card_accumulations
            .entry(player_idx)
            .or_default()
            .entry(card_id.to_string())
            .or_default()
            .insert(good, amount);
    }
}

/// Helper to add to a card's counter.
fn add_card_counter(
    card_accumulations: &mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    player_idx: usize,
    card_id: &str,
    good: Good,
    amount: u32,
) {
    let current = get_card_counter(card_accumulations, player_idx, card_id, good);
    set_card_counter(
        card_accumulations,
        player_idx,
        card_id,
        good,
        current.saturating_add(amount),
    );
}

/// Helper to remove from a card's counter (saturating at 0).
fn remove_card_counter(
    card_accumulations: &mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    player_idx: usize,
    card_id: &str,
    good: Good,
    amount: u32,
) -> u32 {
    let current = get_card_counter(card_accumulations, player_idx, card_id, good);
    let removed = current.min(amount);
    let new_amount = current - removed;
    set_card_counter(card_accumulations, player_idx, card_id, good, new_amount);
    removed
}

pub(super) fn handle_on_play_place_on_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    // Place counter from general supply onto the card
    add_card_counter(
        ctx.card_accumulations,
        ctx.card_owner,
        card_id,
        *good,
        amount,
    );
    Ok(EffectResult::Resolved)
}

/// Place a counter on this card each time a specific worker space is used.
/// The counter comes from the general supply (not the player's supply).
pub(super) fn handle_after_worker_place_on_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    space: Space,
    good: &Good,
    amount: u32,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger_data.site != EventKind::WorkerPlaced || trigger_data.space != Some(space) {
        return Ok(EffectResult::Resolved);
    }
    add_card_counter(
        ctx.card_accumulations,
        ctx.card_owner,
        card_id,
        *good,
        amount,
    );
    Ok(EffectResult::Resolved)
}

/// Gain a counter from this card each time a specific worker space is used.
/// The counter is moved from the card to the player's supply.
pub(super) fn handle_after_worker_gain_from_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    space: Space,
    good: &Good,
    amount: u32,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger_data.site != EventKind::WorkerPlaced || trigger_data.space != Some(space) {
        return Ok(EffectResult::Resolved);
    }
    let removed = remove_card_counter(
        ctx.card_accumulations,
        ctx.card_owner,
        card_id,
        *good,
        amount,
    );
    if removed > 0 {
        let p = &mut ctx.player;
        let next = p
            .supply
            .get(*good)
            .checked_add(removed)
            .ok_or("resource overflow")?;
        p.supply.set(*good, next);
        if *good == Good::Grain {
            settle_grain_receipt(
                p,
                ctx.card_accumulations,
                ctx.card_uses_game,
                ctx.round,
                removed,
                crate::trigger_phase::GainSource::CardEffect,
            )?;
        }
    }
    Ok(EffectResult::Resolved)
}

/// Restock a counter on this card to a target amount when a renovation occurs.
pub(super) fn handle_after_renovation_restock_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    good: &Good,
    refill_to: u32,
) -> Result<EffectResult, String> {
    let current = get_card_counter(ctx.card_accumulations, ctx.card_owner, card_id, *good);
    if current < refill_to {
        let to_add = refill_to - current;
        add_card_counter(
            ctx.card_accumulations,
            ctx.card_owner,
            card_id,
            *good,
            to_add,
        );
    }
    Ok(EffectResult::Resolved)
}

/// Trigger an effect when a specific counter on this card reaches zero.
/// The nested effect is executed once per game when the counter becomes empty.
pub(super) fn handle_card_empty_trigger(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    good: &Good,
    effect: &CardEffect,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger_data.site != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    let current = get_card_counter(ctx.card_accumulations, ctx.card_owner, card_id, *good);
    if current == 0 {
        // Execute the nested effect once. The one-shot latch lives in
        // `card_uses_game` under a composite key (the B134
        // `{card_id}:after_renovation_in_rounds` pattern), NOT as a synthetic
        // `{card_id}_empty_fired` resource entry in `card_accumulations`: the
        // state validator requires every accumulation key to be a played card
        // id, so a fired flag stored there made every state after the trigger
        // illegal ("accumulation on unplayed card") and mixed bookkeeping into
        // the resource map (F8, docs/vocab-design/card-storage-and-stacks.md
        // §4.5). Keyed by good and owner so per-card/per-seat latches stay
        // independent, exactly like the old per-(player, card, good) flag.
        let fired_key = format!("{card_id}:empty_trigger:{:?}:{}", good, ctx.card_owner);
        if ctx.card_uses_game.get(&fired_key).copied().unwrap_or(0) == 0 {
            ctx.card_uses_game.insert(fired_key, 1);
            match effect {
                CardEffect::OnPlayGain { good: g, amount } => {
                    let p = &mut ctx.player;
                    let next = p
                        .supply
                        .get(*g)
                        .checked_add(*amount)
                        .ok_or("resource overflow")?;
                    p.supply.set(*g, next);
                }
                CardEffect::GrowFamilyNoRoom => {
                    // "家族を増やす。住む場所がなくてもよい" — the family cap (5)
                    // still applies; only the room requirement is waived. At the
                    // cap the printed growth action is simply unusable, so the
                    // trigger resolves as a no-op instead of failing the whole
                    // carrier action: the family total never decreases, so the
                    // once-marked trigger is never re-offered.
                    let p = &mut ctx.player;
                    if p.family < 5 {
                        p.family += 1;
                        p.newborns += 1;
                    }
                }
                other => {
                    return Err(format!(
                        "card {card_id}: unsupported CardEmptyTrigger nested effect {other:?}"
                    ));
                }
            }
        }
    }
    Ok(EffectResult::Resolved)
}

/// Trigger an effect when a specific counter on this card reaches a threshold.
/// The nested effect is executed each time the threshold is reached.
pub(super) fn handle_card_threshold_trigger(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    good: &Good,
    threshold: u32,
    effect: &CardEffect,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger_data.site != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    let current = get_card_counter(ctx.card_accumulations, ctx.card_owner, card_id, *good);
    if current >= threshold {
        // Flushing threshold effects (D158 MoveAllCardCounterToSupply, C148
        // ExchangeCardCounterForBoarOnCard) clear the counter to 0 directly, so
        // they must NOT stamp a monotonic `fired_key` that would block the
        // second and subsequent 0 -> threshold cycles (V07 §3.2 F4 / §4.4).
        let is_flushing = matches!(
            effect,
            CardEffect::MoveAllCardCounterToSupply { .. }
                | CardEffect::ExchangeCardCounterForBoarOnCard { .. }
        );
        let fired_key = format!("{}_threshold_{}_fired", card_id, threshold);
        let times_to_fire = if is_flushing {
            1
        } else {
            let last_fired_count =
                get_card_counter(ctx.card_accumulations, ctx.card_owner, &fired_key, *good);
            (current / threshold).saturating_sub(last_fired_count)
        };

        for _ in 0..times_to_fire {
            match effect {
                CardEffect::OnPlayGain { good: g, amount } => {
                    let p = &mut ctx.player;
                    let next = p
                        .supply
                        .get(*g)
                        .checked_add(*amount)
                        .ok_or("resource overflow")?;
                    p.supply.set(*g, next);
                }
                CardEffect::MoveAllCardCounterToSupply { good: g } => {
                    // D158 マメな会計士: the whole counter moves to the supply.
                    let moved = remove_card_counter(
                        ctx.card_accumulations,
                        ctx.card_owner,
                        card_id,
                        *g,
                        u32::MAX,
                    );
                    if moved > 0 {
                        let p = &mut ctx.player;
                        let next = p
                            .supply
                            .get(*g)
                            .checked_add(moved)
                            .ok_or("resource overflow")?;
                        p.supply.set(*g, next);
                    }
                }
                CardEffect::ExchangeCardCounterForBoarOnCard { good: g } => {
                    // C148 泥だらけの入居者: the whole clay counter leaves the
                    // card and one boar takes its place on it.
                    remove_card_counter(
                        ctx.card_accumulations,
                        ctx.card_owner,
                        card_id,
                        *g,
                        u32::MAX,
                    );
                    set_card_counter(
                        ctx.card_accumulations,
                        ctx.card_owner,
                        &boar_slot_key(card_id),
                        *good,
                        1,
                    );
                }
                other => {
                    return Err(format!(
                        "card {card_id}: unsupported CardThresholdTrigger nested effect {other:?}"
                    ));
                }
            }
        }

        if !is_flushing {
            set_card_counter(
                ctx.card_accumulations,
                ctx.card_owner,
                &fired_key,
                *good,
                current / threshold,
            );
        }
    }
    Ok(EffectResult::Resolved)
}

/// Score points at end of game based on a counter on this card.
/// Runtime no-op: the end-game scoring path reads the ledger.
#[allow(clippy::too_many_arguments)]
pub(super) fn handle_end_game_score_from_card(
    _ctx: &mut DispatchContext<'_>,
    _player: usize,
    _card_id: &str,
    _good: &Good,
    _exclude_counts: &[u32],
    _points_per: u32,
) -> Result<EffectResult, String> {
    Ok(EffectResult::Resolved)
}

/// Before playing an occupation, gain all of a specific counter from this card.
pub(super) fn handle_on_play_occupation_gain_all_from_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    good: &Good,
) -> Result<EffectResult, String> {
    let amount = remove_card_counter(
        ctx.card_accumulations,
        ctx.card_owner,
        card_id,
        *good,
        u32::MAX,
    );
    if amount > 0 {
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

/// Gain a counter from this card at the start of each round (with conditions).
pub(super) fn handle_start_round_gain_from_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    good: &Good,
    amount: u32,
    condition: crate::cards::RoundStartCardCondition,
) -> Result<EffectResult, String> {
    let should_trigger = match condition {
        crate::cards::RoundStartCardCondition::None => true,
        crate::cards::RoundStartCardCondition::LastInTurnOrder => {
            // V07 §3.2 F9 / V02: support 2/3/4 players using the dispatch's
            // real seat count first, then `cards.hands`, then 2 for legacy
            // unit fixtures that leave both unset.
            let n = if ctx.player_count >= 2 {
                ctx.player_count
            } else if ctx.cards.hands.len() >= 2 {
                ctx.cards.hands.len()
            } else {
                2
            };
            ctx.card_owner == (ctx.actor + n - 1) % n
        }
    };

    if should_trigger {
        let removed = remove_card_counter(
            ctx.card_accumulations,
            ctx.card_owner,
            card_id,
            *good,
            amount,
        );
        if removed > 0 {
            let p = &mut ctx.player;
            let next = p
                .supply
                .get(*good)
                .checked_add(removed)
                .ok_or("resource overflow")?;
            p.supply.set(*good, next);
        }
    }
    Ok(EffectResult::Resolved)
}

/// Gain a counter from this card at each feeding phase. The printed E052 reads
/// 「このカードに置かれたものと同じ数の食料を得る」 — a gain of an EQUAL amount,
/// not a move, so the card's counter itself stays put.
pub(super) fn handle_feeding_phase_gain_from_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    good: &Good,
) -> Result<EffectResult, String> {
    let current = get_card_counter(ctx.card_accumulations, ctx.card_owner, card_id, *good);
    if current > 0 {
        let p = &mut ctx.player;
        let next = p
            .supply
            .get(*good)
            .checked_add(current)
            .ok_or("resource overflow")?;
        p.supply.set(*good, next);
    }
    Ok(EffectResult::Resolved)
}

/// Place a counter on this card at the start of each harvest (optional).
pub(super) fn handle_after_harvest_place_on_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    good: &Good,
    amount: u32,
    optional: bool,
) -> Result<EffectResult, String> {
    // E027 and E110 use explicit harvest plans, so the field dispatcher
    // must not automatically create an additional counter.
    if optional && matches!(card_id, "E027" | "E110") {
        return Ok(EffectResult::Resolved);
    }
    let _ = optional;
    add_card_counter(
        ctx.card_accumulations,
        ctx.card_owner,
        card_id,
        *good,
        amount,
    );
    Ok(EffectResult::Resolved)
}

/// D118 唐変木 (Bonehead): gain wood from this card on every card play.
pub(super) fn handle_after_card_play_gain_from_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    let removed = remove_card_counter(
        ctx.card_accumulations,
        ctx.card_owner,
        card_id,
        *good,
        amount,
    );
    if removed > 0 {
        let p = &mut ctx.player;
        let next = p
            .supply
            .get(*good)
            .checked_add(removed)
            .ok_or("resource overflow")?;
        p.supply.set(*good, next);
    }
    Ok(EffectResult::Resolved)
}

/// C115 種まき人 (Sower): place one reed on this card per major improvement.
pub(super) fn handle_after_major_improvement_place_on_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    good: &Good,
    amount: u32,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger_data.site != EventKind::ClayConstruction || trigger_data.improvement.is_none() {
        return Ok(EffectResult::Resolved);
    }
    add_card_counter(
        ctx.card_accumulations,
        ctx.card_owner,
        card_id,
        *good,
        amount,
    );
    Ok(EffectResult::Resolved)
}

/// D158 マメな会計士 (Bean Counter): place food on this card on every action
/// space use inside the printed round window.
pub(super) fn handle_after_any_worker_place_on_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    good: &Good,
    amount: u32,
    until_round: Option<u8>,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger_data.site != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    if until_round.is_some_and(|last| u32::from(ctx.round) > u32::from(last)) {
        return Ok(EffectResult::Resolved);
    }
    add_card_counter(
        ctx.card_accumulations,
        ctx.card_owner,
        card_id,
        *good,
        amount,
    );
    Ok(EffectResult::Resolved)
}

/// E027 貯金箱 (Piggy Bank): discard food from this card to build one major
/// improvement from the market for free (cheapest available entry).
pub(super) fn handle_major_improvement_free_from_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    food_amount: u32,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger_data.site != EventKind::ClayConstruction || trigger_data.improvement.is_none() {
        return Ok(EffectResult::Resolved);
    }
    let available = get_card_counter(ctx.card_accumulations, ctx.card_owner, card_id, Good::Food);
    if available < food_amount {
        return Ok(EffectResult::Resolved);
    }
    let Some(index) = ctx
        .improvement_market
        .iter()
        .enumerate()
        .min_by_key(|(_, imp)| (imp.cost().iter().map(|(_, n)| *n).sum::<u32>(), **imp as u8))
        .map(|(index, _)| index)
    else {
        return Err("Piggy Bank free build: the improvement market is empty".into());
    };
    let supply =
        crate::cards::payer_before_improvement_cost(&ctx.card_set.definitions, ctx.player)?
            .supply
            .clone();
    ctx.player.supply = supply;
    let item = ctx.improvement_market.remove(index);
    remove_card_counter(
        ctx.card_accumulations,
        ctx.card_owner,
        card_id,
        Good::Food,
        food_amount,
    );
    ctx.player.improvements.push(item);
    crate::engine::grant_after_improvement_printed_cost_gain(
        ctx.player,
        &ctx.card_set.definitions,
        &item.cost(),
    )?;
    crate::engine::schedule_after_major_improvement(
        ctx.player,
        &ctx.card_set.definitions,
        ctx.round,
    );
    crate::engine::grant_animals_after_major_improvement(ctx.player, &ctx.card_set.definitions)?;
    Ok(EffectResult::Resolved)
}

/// E052 小部屋 (Cubbyhole): place food on this card per room built.
/// Reads `trigger_data.sow_detail` (which carries `Detail::Build` when `space == FarmExpansion`).
pub(super) fn handle_after_room_build_place_on_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    good: &Good,
    amount: u32,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger_data.site != EventKind::WorkerPlaced
        || trigger_data.space != Some(Space::FarmExpansion)
    {
        return Ok(EffectResult::Resolved);
    }
    let rooms = room_count_in_detail(trigger_data.sow_detail.as_ref());
    apply_room_build_counter(
        ctx.card_accumulations,
        ctx.card_owner,
        card_id,
        *good,
        amount,
        rooms,
    )?;
    Ok(EffectResult::Resolved)
}

/// The shared E052 counter payment: ordinary Farm Expansion keeps its
/// historical dispatch order; a granted room can supply its real room count.
pub(crate) fn apply_room_build_counter(
    counters: &mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    owner: usize,
    card_id: &str,
    good: Good,
    amount: u32,
    rooms: u32,
) -> Result<(), String> {
    let total = rooms
        .checked_mul(amount)
        .ok_or("room-build card bonus overflow")?;
    add_card_counter(counters, owner, card_id, good, total);
    Ok(())
}

/// C075 薪 (Firewood): at each returning-home phase, place the printed wood
/// on the card from the general supply.
pub(super) fn handle_returning_home_place_on_card(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    add_card_counter(
        ctx.card_accumulations,
        ctx.card_owner,
        card_id,
        *good,
        amount,
    );
    Ok(EffectResult::Resolved)
}

/// C075 薪 (Firewood): before a cooking improvement is built, move up to `max`
/// wood from this card to the owner's supply.
pub(super) fn handle_before_cooking_improvement_move_from_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    max: u32,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    let bought_cooking = trigger_data.site == EventKind::ClayConstruction
        && trigger_data
            .improvement
            .is_some_and(is_fireplace_hearth_or_kiln);
    if !bought_cooking {
        return Ok(EffectResult::Resolved);
    }
    let moved = remove_card_counter(
        ctx.card_accumulations,
        ctx.card_owner,
        card_id,
        Good::Wood,
        max,
    );
    if moved > 0 {
        let p = &mut ctx.player;
        let next = p
            .supply
            .wood
            .checked_add(moved)
            .ok_or("resource overflow")?;
        p.supply.set(Good::Wood, next);
    }
    Ok(EffectResult::Resolved)
}

/// E031 室内装飾品 (Upholstery): place one reed on this card per improvement
/// and gain `points_per` bonus points per placed reed, capped at the owner's
/// current number of rooms.
pub(super) fn handle_after_any_improvement_place_on_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    good: &Good,
    amount: u32,
    points_per: u32,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    let improvement_event = (trigger_data.site == EventKind::ClayConstruction
        && trigger_data.improvement.is_some())
        || trigger_data.site == EventKind::CardPlayed;
    if !improvement_event {
        return Ok(EffectResult::Resolved);
    }
    let room_cap = u32::try_from(ctx.player.rooms()).unwrap_or(u32::MAX);
    let current = get_card_counter(ctx.card_accumulations, ctx.card_owner, card_id, *good);
    let place = amount.min(room_cap.saturating_sub(current));
    if place == 0 {
        return Ok(EffectResult::Resolved);
    }
    add_card_counter(
        ctx.card_accumulations,
        ctx.card_owner,
        card_id,
        *good,
        place,
    );
    let delta = i32::try_from(place.saturating_mul(points_per))
        .map_err(|_| "bonus points overflow".to_string())?;
    let p = &mut ctx.player;
    p.bonus_points = p
        .bonus_points
        .checked_add(delta)
        .ok_or("bonus points overflow")?;
    Ok(EffectResult::Resolved)
}

/// E110 歯医者 (Dentist): 1 food per wood standing on this card each feeding
/// phase; the wood itself stays on the card.
pub(super) fn handle_feeding_phase_gain_per_card_counter(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    from: &Good,
    to: &Good,
) -> Result<EffectResult, String> {
    // E110's income belongs to the real feeding phase, not the earlier
    // generic Harvest/field dispatcher (which can also be skipped by E058).
    if card_id == "E110" {
        return Ok(EffectResult::Resolved);
    }
    let per = get_card_counter(ctx.card_accumulations, ctx.card_owner, card_id, *from);
    if per > 0 {
        let p = &mut ctx.player;
        let next = p
            .supply
            .get(*to)
            .checked_add(per)
            .ok_or("resource overflow")?;
        p.supply.set(*to, next);
    }
    Ok(EffectResult::Resolved)
}

/// Place field tiles on this card when played.
pub(super) fn handle_on_play_place_field_tiles_on_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    amount: u32,
) -> Result<EffectResult, String> {
    add_card_counter(
        ctx.card_accumulations,
        ctx.card_owner,
        card_id,
        Good::Food,
        0,
    );
    let tile_good = Good::Food;
    set_card_counter(
        ctx.card_accumulations,
        ctx.card_owner,
        card_id,
        tile_good,
        amount,
    );
    Ok(EffectResult::Resolved)
}

/// Plow additional fields from field tiles on this card when using a space.
pub(super) fn handle_after_worker_plow_extra_from_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    space: Space,
    max: u32,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger_data.site != EventKind::WorkerPlaced || trigger_data.space != Some(space) {
        return Ok(EffectResult::Resolved);
    }
    let tiles_on_card =
        get_card_counter(ctx.card_accumulations, ctx.card_owner, card_id, Good::Food);
    if card_id == "B019" || card_id == "C019" || card_id == "D020" {
        let mut valid_sites = crate::sow_hooks::valid_plow_sites_for_player(ctx.player);
        if card_id == "D020" && max > 1 {
            let base = valid_sites.clone();
            for site in base {
                for neighbor in crate::model::neighbors(site) {
                    if matches!(ctx.player.farm[neighbor].tile, crate::model::Tile::Empty)
                        && !ctx.player.farm[neighbor].stable
                        && !valid_sites.contains(&neighbor)
                    {
                        valid_sites.push(neighbor);
                    }
                }
            }
            valid_sites.sort_unstable();
        }
        let cap = if card_id == "B019" { 1 } else { max };
        let amount = tiles_on_card.min(cap).min(valid_sites.len() as u32);
        if tiles_on_card == 0 || amount == 0 || valid_sites.is_empty() {
            return Ok(EffectResult::Resolved);
        }
        return Ok(EffectResult::Pending(Box::new(PendingDecision::new(
            0,
            ctx.card_owner,
            crate::pending::PendingKind::PlowFields {
                source_card: card_id.to_owned(),
                valid_sites,
                amount,
                trigger_space: space,
                once_per_game: false,
                cost: None,
            },
            String::new(),
            serde_json::json!({"card": card_id, "space": space, "amount": amount}),
        ))));
    }
    let to_plow = tiles_on_card.min(max);
    if to_plow > 0 {
        // Actually plow the fields on the farmyard (up to available tiles, permissive).
        let placed = crate::engine::auto_plow_up_to_fields(ctx.player, to_plow, true)?;
        // Consume only the real field placements. If the farm has fewer legal
        // sites than the allowance, unplaced tiles stay on the card.
        remove_card_counter(
            ctx.card_accumulations,
            ctx.card_owner,
            card_id,
            Good::Food,
            placed,
        );
    }
    Ok(EffectResult::Resolved)
}

/// Place fence materials on this card when played (from player's supply).
pub(super) fn handle_on_play_place_fences_on_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    amount: u32,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    if p.fences.len() as u32 >= amount {
        set_card_counter(
            ctx.card_accumulations,
            ctx.card_owner,
            card_id,
            Good::Wood,
            amount,
        );
    }
    Ok(EffectResult::Resolved)
}

/// When building fences, consume fence materials from this card for free.
pub(super) fn handle_build_fence_free_from_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    max: u32,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger_data.site != EventKind::WorkerPlaced || trigger_data.space != Some(Space::Fencing) {
        return Ok(EffectResult::Resolved);
    }
    let available = get_card_counter(ctx.card_accumulations, ctx.card_owner, card_id, Good::Wood);
    let to_use = available.min(max);
    if to_use > 0 {
        remove_card_counter(
            ctx.card_accumulations,
            ctx.card_owner,
            card_id,
            Good::Wood,
            to_use,
        );
    }
    Ok(EffectResult::Resolved)
}

/// Complex choice at round start: move food to card OR discard from card,
/// then gain a building resource type not currently held.
pub(super) fn handle_start_round_card_choice(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    food_move_amount: u32,
    food_discard_amount: u32,
) -> Result<EffectResult, String> {
    // E162 is resolved by the live round-opening offer after dispatch.
    // Never automatically consume food or select a resource here.
    if card_id == "E162" {
        return Ok(EffectResult::Resolved);
    }
    let mut acted = false;
    if ctx.player.supply.food >= food_move_amount {
        ctx.player.supply.food -= food_move_amount;
        add_card_counter(
            ctx.card_accumulations,
            ctx.card_owner,
            card_id,
            Good::Food,
            food_move_amount,
        );
        acted = true;
    } else if get_card_counter(ctx.card_accumulations, ctx.card_owner, card_id, Good::Food)
        >= food_discard_amount
    {
        remove_card_counter(
            ctx.card_accumulations,
            ctx.card_owner,
            card_id,
            Good::Food,
            food_discard_amount,
        );
        acted = true;
    }
    if !acted {
        return Ok(EffectResult::Resolved);
    }

    let resources = [Good::Wood, Good::Clay, Good::Reed, Good::Stone];
    let p = &mut ctx.player;
    for res in resources {
        if p.supply.get(res) == 0 {
            let next = p
                .supply
                .get(res)
                .checked_add(1)
                .ok_or("resource overflow")?;
            p.supply.set(res, next);
            break;
        }
    }

    Ok(EffectResult::Resolved)
}

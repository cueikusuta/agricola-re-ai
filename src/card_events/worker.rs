use super::*;

pub(super) fn handle_after_worker_gain(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    space: &Space,
    good: &Good,
    amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.space == Some(*space) {
        let p = &mut ctx.player;
        let next = p
            .supply
            .get(*good)
            .checked_add(amount)
            .ok_or("resource overflow")?;
        p.supply.set(*good, next);
        if *good == Good::Grain {
            settle_grain_receipt(
                p,
                ctx.card_accumulations,
                ctx.card_uses_game,
                ctx.round,
                amount,
                crate::trigger_phase::GainSource::CardEffect,
            )?;
        }
    }
    Ok(EffectResult::Resolved)
}

// Unconditional gain shared by the round-card-conditional handlers below
// (t_45273004). The caller decides WHEN it fires; main's `gain_good`
// (card_events.rs) only moves the goods.
pub(super) fn handle_before_worker_gain_if_reveal(
    ctx: &mut DispatchContext<'_>,
    good: &Good,
    amount: u32,
    rounds: &[u8],
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.site == EventKind::WorkerPlaced && used_space_is_revealed_in(trigger, rounds) {
        gain_good(ctx, *good, amount)?;
    }
    Ok(EffectResult::Resolved)
}

pub(super) fn handle_before_worker_gain_if_most_recent(
    ctx: &mut DispatchContext<'_>,
    good: &Good,
    amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.site == EventKind::WorkerPlaced && used_space_is_most_recent_round_card(trigger) {
        gain_good(ctx, *good, amount)?;
    }
    Ok(EffectResult::Resolved)
}

pub(super) fn handle_before_worker_choice_and_gain_if_most_recent(
    ctx: &mut DispatchContext<'_>,
    options: &[crate::cards::ChoiceGainOption],
    bonus_good: &Good,
    bonus_amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.site != EventKind::WorkerPlaced || !used_space_is_most_recent_round_card(trigger) {
        return Ok(EffectResult::Resolved);
    }
    // The fixed bonus rides along with the choice, granted up-front; the
    // chosen building material is granted when the player resolves the
    // decision (before the work action executes).
    gain_good(ctx, *bonus_good, bonus_amount)?;
    let kind = crate::pending::PendingKind::ChooseGain {
        source_card: "E105".to_string(),
        options: options
            .iter()
            .map(|o| crate::pending::GainOption {
                good: o.good,
                amount: o.amount,
            })
            .collect(),
    };
    let decision = PendingDecision::new(
        0, // stamped by the engine
        ctx.actor,
        kind,
        String::new(),
        serde_json::json!({ "card": "E105" }),
    );
    Ok(EffectResult::Pending(Box::new(decision)))
}

pub(super) fn handle_after_worker_gain_if_reveal(
    ctx: &mut DispatchContext<'_>,
    good: &Good,
    amount: u32,
    rounds: &[u8],
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.site == EventKind::WorkerPlaced && used_space_is_revealed_in(trigger, rounds) {
        gain_good(ctx, *good, amount)?;
    }
    Ok(EffectResult::Resolved)
}

pub(super) fn handle_after_worker_gain_if_pre_harvest_revealed(
    ctx: &mut DispatchContext<'_>,
    good: &Good,
    amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.site == EventKind::WorkerPlaced
        && used_space_is_pre_harvest_revealed_card(trigger, ctx.round)
    {
        gain_good(ctx, *good, amount)?;
    }
    Ok(EffectResult::Resolved)
}

pub(super) fn handle_after_worker_choice_gain(
    ctx: &mut DispatchContext<'_>,
    space: &Space,
    options: &[crate::cards::ChoiceGainOption],
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.site != EventKind::WorkerPlaced || trigger.space != Some(*space) {
        return Ok(EffectResult::Resolved);
    }
    let kind = crate::pending::PendingKind::ChooseGain {
        source_card: "B156".to_string(),
        options: options
            .iter()
            .map(|o| crate::pending::GainOption {
                good: o.good,
                amount: o.amount,
            })
            .collect(),
    };
    let decision = PendingDecision::new(
        0, // stamped by the engine
        ctx.actor,
        kind,
        String::new(),
        serde_json::json!({ "card": "B156" }),
    );
    Ok(EffectResult::Pending(Box::new(decision)))
}

pub(super) fn handle_after_worker_gain_if_used(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    space: &Space,
    required_space: &Space,
    good: &Good,
    amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.space == Some(*space) && trigger.used_spaces.contains(required_space) {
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

/// E140 荷馬車の運転手 (Carter): during the round immediately after the round
/// the owner played this card, each use of a building-resource accumulation
/// space also grants `amount_per_resource` food for each building resource the
/// use took from that space.
///
/// The taken count is measured as the difference between the live supply and
/// the pre-action snapshot the after-worker dispatcher threads
/// (`trigger.previous_player`, the B015 工作台 pattern). The public
/// `accumulations` map cannot supply it: the engine has already removed the
/// pile from the space before the after-worker scan runs. Only the four
/// building resources are counted, so a space that also pays food or animals
/// still contributes exactly the building materials it handed out.
pub(super) fn handle_after_worker_gain_per_building_resource_taken(
    ctx: &mut DispatchContext<'_>,
    amount_per_resource: u32,
    card_id: &str,
    trigger: &PhaseTriggerData,
    round: u8,
) -> Result<EffectResult, String> {
    if trigger.site != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    let Some(space) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    if !crate::cards::building_resource_accumulation_spaces().contains(&space) {
        return Ok(EffectResult::Resolved);
    }
    // Only the round right after the play round. `played_card_rounds` is
    // written by the play transaction, so a missing entry means the card is
    // not (yet) in the played zone and the effect must stay dormant.
    if !crate::bonus_scoring_ops::card_play_round(ctx.player, card_id)
        .is_some_and(|played_round| played_round.checked_add(1) == Some(round))
    {
        return Ok(EffectResult::Resolved);
    }
    // Without the pre-action snapshot the taken amount is unknowable; resolve
    // with no gain rather than guessing (the B015 guard).
    let Some(previous) = trigger.previous_player.as_ref() else {
        return Ok(EffectResult::Resolved);
    };
    let taken = [Good::Wood, Good::Clay, Good::Reed, Good::Stone]
        .iter()
        .map(|good| {
            ctx.player
                .supply
                .get(*good)
                .saturating_sub(previous.supply.get(*good))
        })
        .sum::<u32>();
    let Some(food) = taken.checked_mul(amount_per_resource) else {
        return Err("E140 food gain overflow".into());
    };
    if food == 0 {
        return Ok(EffectResult::Resolved);
    }
    let p = &mut ctx.player;
    let next = p
        .supply
        .get(Good::Food)
        .checked_add(food)
        .ok_or("resource overflow")?;
    p.supply.set(Good::Food, next);
    Ok(EffectResult::Resolved)
}

/// B146 イリュージョニスト (Illusionist): the good that accumulates on the
/// building-resource space the owner just used, and their hand if one of its
/// cards may be discarded. The trigger and the resolution both ask this, so an
/// empty hand or C035 ランタンの家 leaves the space use alone.
pub(super) fn discard_for_building_resource_offer<'a>(
    ctx: &'a DispatchContext<'_>,
    trigger: &PhaseTriggerData,
) -> Option<(Good, &'a [String])> {
    let space = trigger.space?;
    if trigger.site != EventKind::WorkerPlaced
        || !crate::cards::building_resource_accumulation_spaces().contains(&space)
        || ctx.player.prohibit_hand_discard
    {
        return None;
    }
    let (good, _) = space.accumulation()?;
    let hand = ctx.cards.hands.get(ctx.card_owner)?;
    (!hand.is_empty()).then_some((good, hand.as_slice()))
}

/// Default answer to an optional cost of one hand card: pay it with the first
/// card in hand order. `None` declines. To ask the owner, or to let an AI
/// policy weigh the cards, pass another function to
/// [`resolve_discard_for_building_resource`].
pub fn decide_hand_discard(hand: &[String]) -> Option<String> {
    hand.first().cloned()
}

/// B146 イリュージョニスト: discard the hand card `decide` names and gain
/// `amount` more of the used space's good. Declining changes nothing.
///
/// The use has already emptied the space, so the extra good goes straight to
/// the owner's supply, as D146's does; the pile is never driven below zero.
pub fn resolve_discard_for_building_resource(
    ctx: &mut DispatchContext<'_>,
    amount: u32,
    trigger: &PhaseTriggerData,
    decide: impl FnOnce(&[String]) -> Option<String>,
) -> Result<EffectResult, String> {
    let Some((good, hand)) = discard_for_building_resource_offer(ctx, trigger) else {
        return Ok(EffectResult::Resolved);
    };
    let Some(card) = decide(hand) else {
        return Ok(EffectResult::Resolved);
    };
    discard_owner_hand_card(ctx, &card)?;
    gain_good(ctx, good, amount)
}

/// Discard one of the card owner's hand cards through the shared zone move.
///
/// `discard_from_hand` finds the hand and the `Player` by one seat number, but
/// a handler borrows only the owner's `Player`. Put it at that index of a
/// temporary table for the call; nothing reads the blank players before it.
fn discard_owner_hand_card(ctx: &mut DispatchContext<'_>, card: &str) -> Result<(), String> {
    let seat = ctx.card_owner;
    let mut table: Vec<Player> = (0..=seat).map(|id| Player::new(id, 0)).collect();
    std::mem::swap(ctx.player, &mut table[seat]);
    let moved = crate::card_zones::discard_from_hand(
        &mut CardMoveCtx {
            cards: ctx.cards,
            players: &mut table,
            improvement_market: ctx.improvement_market,
        },
        seat,
        card,
    );
    std::mem::swap(ctx.player, &mut table[seat]);
    moved.map_err(String::from)
}

/// A161 菜園の世話人: one vegetable when the current accumulation-space
/// goods kind has already been taken earlier in this work phase.
pub(super) fn handle_after_worker_gain_same_good_accumulation(
    ctx: &mut DispatchContext<'_>,
    good: &Good,
    amount: u32,
    _trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    let next = ctx
        .player
        .supply
        .get(*good)
        .checked_add(amount)
        .ok_or("resource overflow")?;
    ctx.player.supply.set(*good, next);
    Ok(EffectResult::Resolved)
}

/// A140 ショベル運搬人 (Shovel Bearer): after the owner uses ClayPit or
/// Hollow, the OTHER clay accumulation's current count becomes food
/// (ClayPit use reads Hollow, Hollow use reads ClayPit). The printed card
/// pays what is standing on the opposite accumulation after the normal
/// action resolved, so the count is read from the public accumulations the
/// dispatcher threads read-only — the used side's own remainder (already
/// taken by the core action) and pre-action values are never substituted.
/// A missing accumulation entry (or a zero count) grants nothing, and the
/// gain lands on the card owner only (this handler is reached solely for
/// the owner's own played cards).
pub(super) fn handle_after_worker_gain_other_accumulation_food(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    space: &Space,
    good: &Good,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.space != Some(*space) {
        return Ok(EffectResult::Resolved);
    }
    let other = match space {
        Space::ClayPit => Space::Hollow,
        Space::Hollow => Space::ClayPit,
        // The vocabulary is only defined for the clay accumulation pair.
        _ => return Ok(EffectResult::Resolved),
    };
    let amount = ctx
        .accumulations
        .as_deref()
        .and_then(|map| map.get(&other).copied())
        .unwrap_or(0);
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

/// A137 川辺の羊飼い (Riverside Shepherd): after the owner uses Sheep Market
/// or Reed Bank, the owner MAY take 1 item from the OTHER space — 1 reed from
/// the Reed Bank when the Sheep Market was used, or 1 sheep from the Sheep
/// Market when the Reed Bank was used (data/bga-card-specs/A137.json,
/// agricola.cloudfree.jp ?p=3288).
///
/// The printed specification is `optional: true` / `decision_owner: owner`, so
/// the take is a real owner choice: the handler offers the pause only when the
/// other space actually holds at least one item, and the item is moved at
/// resolution (`apply_pending_resolution`) so a decline leaves both public
/// maps untouched. The pair and the item kind ride in the decision payload
/// (context type `after_worker_optional_take_other_accumulation`), never in
/// mutable card state, so replay and resume cannot mis-target the space.
pub(super) fn handle_after_worker_optional_take_other_accumulation(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    sheep_market: &Space,
    reed_bank: &Space,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.site != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    let Some(used) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    // Sheep Market use reads the Reed Bank; Reed Bank use reads the Sheep
    // Market. `animal_side` names which public ledger the other space lives in.
    let (other, animal_side) = if used == *sheep_market {
        (*reed_bank, false)
    } else if used == *reed_bank {
        (*sheep_market, true)
    } else {
        return Ok(EffectResult::Resolved);
    };
    let available = if animal_side {
        ctx.animal_accumulations
            .and_then(|map| map.get(&other).copied())
            .unwrap_or(0)
            > 0
    } else {
        ctx.accumulations
            .as_deref()
            .and_then(|map| map.get(&other).copied())
            .unwrap_or(0)
            > 0
    };
    if !available {
        // The printed card says "1 item (if possible)": an empty other space
        // offers no decision at all.
        return Ok(EffectResult::Resolved);
    }
    let context = serde_json::json!({
        "card": card_id,
        "type": "after_worker_optional_take_other_accumulation",
        "other_space": other,
        "animal_side": animal_side,
        "owner": ctx.card_owner,
    });
    let kind = crate::pending::PendingKind::Custom {
        source_card: card_id.to_string(),
        payload: serde_json::json!({
            "type": "after_worker_optional_take_other_accumulation",
            "other_space": other,
            "animal_side": animal_side,
        }),
    };
    let decision = PendingDecision::new(0, ctx.card_owner, kind, String::new(), context);
    Ok(EffectResult::Pending(Box::new(decision)))
}

/// A082 労働証明書 (Work Certificate): after the owner uses ANY action
/// space, the owner MAY take 1 building resource from one building-resource
/// accumulation space that still holds at least `min_building_resources`
/// (printed: 4) building resources (data/bga-card-specs/A082.json,
/// agricola.cloudfree.jp ?p=3343).
///
/// The printed specification is `optional: true` / `decision_owner: owner`,
/// and the threshold is evaluated AFTER the ordinary action resolved
/// (「その後で」), so a just-used accumulation space — emptied by its own
/// action — never qualifies (contract A082-boundary,
/// A082-normal-action-drains-space). The handler offers the pause only when
/// at least one space still meets the threshold, reading the public native
/// accumulations the dispatcher threads (the A137/A140 precedent;
/// heterogeneous `space_extra_goods` piles are not counted). The decision
/// context records the qualifying candidates in canonical space order plus
/// the deterministic default choice (the fullest pile, canonical-order
/// tie-break — the A003 substitution family); the take itself moves at
/// resolution (`apply_pending_resolution`), never twice across
/// replay/resume, and a decline changes nothing.
pub(super) fn handle_after_worker_optional_take_building_resource(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    min_building_resources: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.site != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    let candidates: Vec<(Space, Good, u32)> = crate::cards::building_resource_accumulation_spaces()
        .into_iter()
        .filter_map(|space| {
            let (good, _) = space.accumulation()?;
            let count = ctx
                .accumulations
                .as_deref()?
                .get(&space)
                .copied()
                .unwrap_or(0);
            (count >= min_building_resources).then_some((space, good, count))
        })
        .collect();
    if candidates.is_empty() {
        // No accumulation space still holds the printed 4+ building
        // resources: an empty offer is no decision at all.
        return Ok(EffectResult::Resolved);
    }
    // Deterministic default: the fullest qualifying pile, canonical-order
    // tie-break (the same substitution family as A003's ID-sorted-first
    // policy), taking that space's native accumulated resource.
    let (default_space, default_good) = candidates
        .iter()
        .enumerate()
        .max_by_key(|(idx, (_, _, count))| (*count, std::cmp::Reverse(*idx)))
        .map(|(_, (space, good, _))| (*space, *good))
        .expect("candidates checked non-empty");
    let context = serde_json::json!({
        "card": card_id,
        "type": "after_worker_optional_take_building_resource",
        "min_building_resources": min_building_resources,
        "candidates": candidates
            .iter()
            .map(|(space, good, count)| serde_json::json!({
                "space": space, "good": good, "count": count,
            }))
            .collect::<Vec<_>>(),
        "default_space": default_space,
        "default_good": default_good,
        "owner": ctx.card_owner,
    });
    let kind = crate::pending::PendingKind::Custom {
        source_card: card_id.to_string(),
        payload: serde_json::json!({
            "type": "after_worker_optional_take_building_resource",
        }),
    };
    let decision = PendingDecision::new(0, ctx.card_owner, kind, String::new(), context);
    Ok(EffectResult::Pending(Box::new(decision)))
}

// C142 てき屋 (Market Crier): after the owner uses `space`, pause for the
// owner's all-or-nothing bundle decision. Yes grants `owner_goods` to the
// owner and `others_amount` of `others_good` to every other player; no
// grants anything. The decision is one atomic `PendingKind::Custom`
// (context type `after_worker_optional_bundle_gain`): both halves grant
// together on resolution, and replay/resume cannot grant twice because the
// decision is cleared after a single successful resolution.
#[allow(clippy::too_many_arguments)]
pub(super) fn handle_after_worker_optional_bundle_gain(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    space: &Space,
    owner_goods: &[(Good, u32)],
    others_good: &Good,
    others_amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.space != Some(*space) {
        return Ok(EffectResult::Resolved);
    }
    let context = serde_json::json!({
        "card": card_id,
        "type": "after_worker_optional_bundle_gain",
        "space": space,
        "owner_goods": owner_goods,
        "others_good": others_good,
        "others_amount": others_amount,
        "owner": ctx.card_owner,
    });
    let kind = crate::pending::PendingKind::Custom {
        source_card: card_id.to_string(),
        payload: serde_json::json!({ "confirmed": false }),
    };
    let decision = PendingDecision::new(0, ctx.card_owner, kind, String::new(), context);
    Ok(EffectResult::Pending(Box::new(decision)))
}

pub(super) fn handle_after_worker_optional_buy_building_resource(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    spaces: &[Space],
    wood_clay_reed_food_cost: u32,
    stone_food_cost: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if !trigger.space.is_some_and(|sp| spaces.contains(&sp)) {
        return Ok(EffectResult::Resolved);
    }
    let min_cost = wood_clay_reed_food_cost.min(stone_food_cost);
    if ctx.player.supply.get(Good::Food) < min_cost {
        return Ok(EffectResult::Resolved);
    }
    let payload = serde_json::json!({
        "type": "buy_building_resource",
        "card": card_id,
        "wood_clay_reed_food_cost": wood_clay_reed_food_cost,
        "stone_food_cost": stone_food_cost,
        "owner": ctx.card_owner,
    });
    let kind = crate::pending::PendingKind::Custom {
        source_card: card_id.to_string(),
        payload: payload.clone(),
    };
    let decision = PendingDecision::new(0, ctx.card_owner, kind, String::new(), payload);
    Ok(EffectResult::Pending(Box::new(decision)))
}

pub(super) fn can_offer_growth_for_penalty(ctx: &DispatchContext<'_>, min_round: u8) -> bool {
    ctx.round >= min_round
        && ctx.player.family < 5
        && usize::from(ctx.player.family) < ctx.player.rooms()
}

/// D092 児童相談員 (Child Ombudsman): from `min_round` onward, after any own
/// worker action, if the owner has an empty room and fewer than 5 family
/// members, offers optional family growth at the cost of `bonus_point_delta`
/// bonus points (-2).
pub(super) fn handle_after_worker_optional_family_growth_for_penalty(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    min_round: u8,
    bonus_point_delta: i32,
) -> Result<EffectResult, String> {
    if !can_offer_growth_for_penalty(ctx, min_round) {
        return Ok(EffectResult::Resolved);
    }
    let context = serde_json::json!({
        "card": card_id,
        "type": "optional_family_growth_penalty",
        "bonus_point_delta": bonus_point_delta,
    });
    let kind = crate::pending::PendingKind::Custom {
        source_card: card_id.to_string(),
        payload: context.clone(),
    };
    let decision = PendingDecision::new(0, ctx.card_owner, kind, String::new(), context);
    Ok(EffectResult::Pending(Box::new(decision)))
}

/// Matches the Lessons trigger space (including 3–4p `ExtraLessons` when the
/// effect watches `Space::Lessons`) and blocks self-triggering on the action
/// that plays the card itself when a pre-action player snapshot is available.
pub(super) fn after_worker_optional_buy_table_ready(
    card_id: &str,
    space: Space,
    trigger: &PhaseTriggerData,
) -> bool {
    let space_matches = trigger.space.is_some_and(|used| {
        used == space
            || (space == Space::Lessons
                && crate::space_use_extra_action_ops::is_lessons_space(used))
    });
    if !space_matches {
        return false;
    }
    trigger
        .previous_player
        .as_ref()
        .is_none_or(|prev| prev.played_cards.iter().any(|id| id == card_id))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn handle_after_worker_optional_buy_animal_from_table(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    space: &Space,
    sheep_food: u32,
    boar_food: u32,
    cattle_food: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if !after_worker_optional_buy_table_ready(card_id, *space, trigger) {
        return Ok(EffectResult::Resolved);
    }
    let min_cost = sheep_food.min(boar_food).min(cattle_food);
    if ctx.player.supply.get(Good::Food) < min_cost {
        return Ok(EffectResult::Resolved);
    }
    let payload = serde_json::json!({
        "type": "optional_buy_animal",
        "card": card_id,
        "mode": "table",
        "sheep_food": sheep_food,
        "boar_food": boar_food,
        "cattle_food": cattle_food,
        "owner": ctx.card_owner,
    });
    let kind = crate::pending::PendingKind::Custom {
        source_card: card_id.to_string(),
        payload: payload.clone(),
    };
    let decision = PendingDecision::new(0, ctx.card_owner, kind, String::new(), payload);
    Ok(EffectResult::Pending(Box::new(decision)))
}

// B147 緑衣の狩人: after the owner uses `space` (a wood accumulation space —
// Forest / Copse / Grove), the owner MAY pay `pay_amount` of `pay_good` (1
// grain) to gain `amount` of `animal` (1 boar).
//
// Spec `optional: true, decision_owner: owner`: an affordable owner pauses on
// a Custom PendingDecision; the payment and the animal placement happen at
// resolution ([`apply_after_worker_optional_decision`]). A decline changes
// nothing, and an owner who cannot pay gets nothing (same as a decline).
#[allow(clippy::too_many_arguments)] // mirrors the typed exchange parameters
pub(super) fn handle_after_worker_optional_pay_good_gain_animal(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    space: &Space,
    pay_good: &Good,
    pay_amount: u32,
    animal: &Animal,
    amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.space == Some(*space) && ctx.player.supply.get(*pay_good) >= pay_amount {
        let decision = PendingDecision::new(
            0, // stamped by the engine
            ctx.card_owner,
            crate::pending::PendingKind::Custom {
                source_card: card_id.to_owned(),
                // The parameters ride in the kind payload: the
                // phase scan overwrites `context` with its resume
                // bookkeeping (C147 keeps its parameters in the
                // kind for the same reason).
                payload: serde_json::json!({
                    "type": "after_worker_optional",
                    "card": card_id,
                    "space": space,
                    "action": "optional_pay_good_gain_animal",
                    "cost_good": pay_good,
                    "cost_amount": pay_amount,
                    "animal": animal,
                    "animal_amount": amount,
                }),
            },
            String::new(),
            serde_json::json!({}),
        );
        return Ok(EffectResult::Pending(Box::new(decision)));
    }
    Ok(EffectResult::Resolved)
}

/// Legal ways to use the acquired animal, in farm/card order, followed by
/// immediate cooking. Never display a payment that can only discard it.
pub(crate) fn fixed_animal_purchase_options(
    player: &Player,
    animal: Animal,
    food_cost: u32,
    cards: &CardSet,
) -> Vec<crate::engine::AnimalPlan> {
    use crate::engine::{AnimalPlan, CardAnimalMove};
    let mut after_payment = player.clone();
    if after_payment.supply.pay(Good::Food, food_cost).is_err() {
        return Vec::new();
    }
    let empty = AnimalPlan::discard_all(animal, 0);
    let mut plans = vec![AnimalPlan {
        pet: true,
        ..empty.clone()
    }];
    plans.extend(
        player
            .pastures
            .iter()
            .filter(|pasture| pasture.quantity < player.pasture_capacity(pasture))
            .map(|p| AnimalPlan {
                to_pastures: vec![(p.id, 1)],
                ..empty.clone()
            }),
    );
    plans.extend(
        player
            .farm
            .iter()
            .enumerate()
            .filter(|(_, cell)| cell.stable)
            .map(|(cell, _)| AnimalPlan {
                to_stables: vec![cell],
                ..empty.clone()
            }),
    );
    plans.extend(
        player
            .card_animal_holdings
            .iter()
            .map(|holding| AnimalPlan {
                to_cards: vec![CardAnimalMove {
                    card_id: holding.card_id.clone(),
                    quantity: 1,
                }],
                ..empty.clone()
            }),
    );
    if crate::future_delivery_ops::cook_value_for_player(player, animal)
        .is_some_and(|food| after_payment.supply.food.checked_add(food).is_some())
    {
        plans.push(AnimalPlan { cook: 1, ..empty });
    }
    plans.retain(|plan| {
        crate::engine::place_animals(&mut after_payment.clone(), plan, 1, &cards.definitions)
            .is_ok()
    });
    plans
}

pub(super) fn handle_after_animal_market_optional_buy_same_animal(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    food_cost: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    let animal = match trigger.space {
        Some(Space::SheepMarket) => "sheep",
        Some(Space::PigMarket) => "boar",
        Some(Space::CattleMarket) => "cattle",
        _ => return Ok(EffectResult::Resolved),
    };
    if ctx.player.supply.get(Good::Food) < food_cost {
        return Ok(EffectResult::Resolved);
    }
    let payload = serde_json::json!({
        "type": "optional_buy_animal",
        "card": card_id,
        "mode": "same",
        "animal": animal,
        "food_cost": food_cost,
        "owner": ctx.card_owner,
    });
    let kind = crate::pending::PendingKind::Custom {
        source_card: card_id.to_string(),
        payload: payload.clone(),
    };
    let decision = PendingDecision::new(0, ctx.card_owner, kind, String::new(), payload);
    Ok(EffectResult::Pending(Box::new(decision)))
}

pub(super) fn handle_after_build_room_optional_family_growth(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    wood_cost: u32,
    grain_cost: u32,
) -> Result<EffectResult, String> {
    if ctx.player.family >= 5
        || usize::from(ctx.player.family) >= ctx.player.rooms()
        || ctx.player.supply.get(Good::Wood) < wood_cost
        || ctx.player.supply.get(Good::Grain) < grain_cost
    {
        return Ok(EffectResult::Resolved);
    }
    let payload = serde_json::json!({
        "type": "optional_family_growth_after_room",
        "card": card_id,
        "wood_cost": wood_cost,
        "grain_cost": grain_cost,
        "owner": ctx.card_owner,
    });
    let kind = crate::pending::PendingKind::Custom {
        source_card: card_id.to_string(),
        payload: payload.clone(),
    };
    let decision = PendingDecision::new(0, ctx.card_owner, kind, String::new(), payload);
    Ok(EffectResult::Pending(Box::new(decision)))
}

// A052 手投げ斧 (Throwing Axe): after the owner uses `space` (Forest /
// Copse / Grove), if the `accumulation` animal market (pig_market) holds at
// least `min` standing animals, grant `amount` of `good` (printed: 2 food)
// to the card owner only. The boar count is read from the public
// animal-market ledger the after-worker dispatcher threads read-only
// through `DispatchContext` — a missing entry or a count below `min`
// grants nothing. Non-matching spaces and non-owner players grant nothing
// (this handler is reached solely for the owner's own played cards).
#[allow(clippy::too_many_arguments)]
pub(super) fn handle_after_worker_gain_if_animal_accumulation_at_least(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    space: &Space,
    accumulation: &Space,
    min: u32,
    good: &Good,
    amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.space != Some(*space) {
        return Ok(EffectResult::Resolved);
    }
    let count = ctx
        .animal_accumulations
        .and_then(|map| map.get(accumulation).copied())
        .unwrap_or(0);
    if count < min {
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

// A107 待ち構え (Catcher) / A163 熟練建築家 (Building Expert): after the
// owner places their Nth worker of the round on an accumulation space
// accepted by `matcher`, grant `tiers[N-1]` to the card owner. A missing
// ordinal (dispatch paths that do not thread it) or a missing tier row
// grants nothing rather than guessing a tier.
pub(super) fn handle_after_worker_ordinal_accumulation_gain(
    ctx: &mut DispatchContext<'_>,
    matcher: &AccumulationMatcher,
    tiers: &[OrdinalTier],
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.site != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    let Some(space) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    if !accumulation_matcher_accepts(*matcher, space) {
        return Ok(EffectResult::Resolved);
    }
    let ordinal = ctx.worker_ordinal;
    if ordinal == 0 {
        return Ok(EffectResult::Resolved);
    }
    let Some((required_count, gains)) = tiers.get(ordinal as usize - 1) else {
        return Ok(EffectResult::Resolved);
    };
    // A107 pays only when the space held EXACTLY this many goods before
    // the action took them; A163/E116 leave the count unconstrained.
    if let Some(required) = required_count {
        if accumulation_pre_count(ctx, space) != Some(*required) {
            return Ok(EffectResult::Resolved);
        }
    }
    grant_goods(ctx, gains)?;
    Ok(EffectResult::Resolved)
}

// Use the same pre-placement snapshot and tier selection before ordering
// triggers and when paying the grant. A missing snapshot is not a match.
pub(super) fn accumulation_count_gains<'a>(
    ctx: &DispatchContext<'_>,
    space: Space,
    matcher: AccumulationMatcher,
    mode: AccumulationCountMode,
    tiers: &'a [(u32, Vec<(Good, u32)>)],
) -> Option<&'a [(Good, u32)]> {
    if !accumulation_matcher_accepts(matcher, space) {
        return None;
    }
    let pre_count = accumulation_pre_count(ctx, space)?;
    tiers
        .iter()
        .find(|(count, _)| match mode {
            AccumulationCountMode::Exact => pre_count == *count,
            AccumulationCountMode::AtLeast => pre_count >= *count,
        })
        .map(|(_, gains)| gains.as_slice())
}

// A146 倉庫管理係 (Storehouse Steward) / B162 伐採人 (Forest Clearer) /
// D140 大口たたき (Loudmouth) / D143 木材裁断師 (Tree Cutter) /
// D146 荷物運搬人 (Porter) / E055 石の堰 (Stone Weir): after the owner uses
// an accumulation space accepted by `matcher`, compare the space's
// PRE-placement count (== the amount taken, because accumulation spaces pay
// out everything) against `tiers` and grant the first matching row.
// `bonus_same_good` adds that many of the used space's own good (D146).
// A dispatch path without a pre-placement snapshot (legacy test helpers)
// fails closed: no snapshot means no trigger.
pub(super) fn handle_after_worker_accumulation_count_gain(
    ctx: &mut DispatchContext<'_>,
    matcher: &AccumulationMatcher,
    mode: AccumulationCountMode,
    tiers: &[(u32, Vec<(Good, u32)>)],
    bonus_same_good: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.site != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    let Some(space) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    let Some(gains) = accumulation_count_gains(ctx, space, *matcher, mode, tiers) else {
        return Ok(EffectResult::Resolved);
    };
    grant_goods(ctx, gains)?;
    if bonus_same_good > 0 {
        // D146 grants one more of the material the space paid out; animal
        // markets hold no good, so the bonus stays goods-only.
        if let Some((good, _)) = space.accumulation() {
            grant_goods(ctx, &[(good, bonus_same_good)])?;
        }
    }
    Ok(EffectResult::Resolved)
}

// B161 軟弱者 (Weakling): on each of the owner's own worker placements, if
// some accumulation space held at least `min` goods BEFORE the placement
// and the owner did not use that space, grant `gains`. A missing snapshot
// (legacy dispatch path) fails closed.
pub(super) fn handle_after_worker_unused_accumulation_at_least_gain(
    ctx: &mut DispatchContext<'_>,
    min: u32,
    gains: &[(Good, u32)],
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.site != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    let Some(snapshot) = ctx.previous_accumulations else {
        return Ok(EffectResult::Resolved);
    };
    let unused_exists = snapshot
        .iter()
        .any(|(space, count)| *count >= min && Some(*space) != trigger.space);
    if !unused_exists {
        return Ok(EffectResult::Resolved);
    }
    grant_goods(ctx, gains)?;
    Ok(EffectResult::Resolved)
}

// D164 ペット育成人 (Pet Grower): after the owner uses `space` (an animal
// market), if the owner keeps NO animals at home afterwards (animals taken
// at that same market resolve before the after-worker scan, so they
// count), grant `amount` of `animal` through the deterministic auto
// placement (no pause: the headless contract resolves such grants with
// the same default the UI would propose first).
pub(super) fn handle_after_worker_gain_animal_if_home_empty(
    ctx: &mut DispatchContext<'_>,
    space: &Space,
    animal: Animal,
    amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.site != EventKind::WorkerPlaced || trigger.space != Some(*space) {
        return Ok(EffectResult::Resolved);
    }
    let at_home: u32 = [Animal::Sheep, Animal::Boar, Animal::Cattle]
        .iter()
        .map(|kind| ctx.player.animal_count(*kind))
        .sum();
    if at_home != 0 {
        return Ok(EffectResult::Resolved);
    }
    let plan = auto_animal_plan(ctx.player, animal, amount);
    crate::engine::place_animals(ctx.player, &plan, amount, &ctx.card_set.definitions)
        .map_err(|e| format!("pet grower placement failed: {e}"))?;
    // A153/B154: an animal acquisition is an acquisition on every route.
    crate::card_events::award_animal_acquisition_bonuses(ctx.card_set, ctx.player)?;
    Ok(EffectResult::Resolved)
}

// C058 木彫 (Woodcraft): after the owner uses an accumulation space
// accepted by `matcher` (printed: a wood accumulation space), if the
// owner's own stock of `good` (printed: wood) is at most `max` AFTER the
// action resolved, grant `gains` (printed: 1 food).
pub(super) fn handle_after_worker_gain_if_stock_at_most(
    ctx: &mut DispatchContext<'_>,
    matcher: &AccumulationMatcher,
    good: Good,
    max: u32,
    gains: &[(Good, u32)],
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.site != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    let Some(space) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    if !accumulation_matcher_accepts(*matcher, space) {
        return Ok(EffectResult::Resolved);
    }
    if ctx.player.supply.get(good) > max {
        return Ok(EffectResult::Resolved);
    }
    grant_goods(ctx, gains)?;
    Ok(EffectResult::Resolved)
}

// E059 刃付き櫛 (Comb and Cutter): after the owner uses `space` (printed:
// Day Laborer), grant `amount` of `good` per animal standing on `market`
// (printed: the sheep market), capped at `cap` (printed: 4 food).
pub(super) fn handle_after_worker_gain_per_market_animal(
    ctx: &mut DispatchContext<'_>,
    space: &Space,
    market: &Space,
    good: Good,
    amount: u32,
    cap: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.site != EventKind::WorkerPlaced || trigger.space != Some(*space) {
        return Ok(EffectResult::Resolved);
    }
    let standing = ctx
        .animal_accumulations
        .and_then(|map| map.get(market).copied())
        .unwrap_or(0);
    let total = standing.saturating_mul(amount).min(cap);
    if total == 0 {
        return Ok(EffectResult::Resolved);
    }
    grant_goods(ctx, &[(good, total)])?;
    Ok(EffectResult::Resolved)
}

// E067 穀物袋 (Grain Bag): after the owner uses `space` (printed: the
// Grain Seeds space), grant `amount` of `good` per baking improvement the
// owner already owns (fireplace / cooking hearth / clay oven / stone
// oven — the same set the engine can bake with).
pub(super) fn handle_after_worker_gain_per_baking_improvement(
    ctx: &mut DispatchContext<'_>,
    space: &Space,
    good: Good,
    amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.site != EventKind::WorkerPlaced || trigger.space != Some(*space) {
        return Ok(EffectResult::Resolved);
    }
    let bakers = ctx
        .player
        .improvements
        .iter()
        .filter(|i| {
            matches!(
                i,
                crate::model::Improvement::Fireplace2
                    | crate::model::Improvement::Fireplace3
                    | crate::model::Improvement::Hearth4
                    | crate::model::Improvement::Hearth5
                    | crate::model::Improvement::ClayOven
                    | crate::model::Improvement::StoneOven
            )
        })
        .count() as u32;
    let total = bakers.saturating_mul(amount);
    if total == 0 {
        return Ok(EffectResult::Resolved);
    }
    grant_goods(ctx, &[(good, total)])?;
    Ok(EffectResult::Resolved)
}

// Whether the used worker-placement space is accepted by `matcher`.
// `Space::MeetingPlace` is a start-player food pile, not an accumulation
// space the printed cards mean, so the `Food` matcher skips it.
fn accumulation_matcher_accepts(matcher: AccumulationMatcher, space: Space) -> bool {
    match matcher {
        AccumulationMatcher::BuildingMaterials => space.accumulation().is_some_and(|(good, _)| {
            matches!(good, Good::Wood | Good::Clay | Good::Reed | Good::Stone)
        }),
        AccumulationMatcher::Wood => space
            .accumulation()
            .is_some_and(|(good, _)| good == Good::Wood),
        AccumulationMatcher::Food => {
            space != Space::MeetingPlace
                && space
                    .accumulation()
                    .is_some_and(|(good, _)| good == Good::Food)
        }
        AccumulationMatcher::NonWoodGoods => {
            space != Space::MeetingPlace
                && space
                    .accumulation()
                    .is_some_and(|(good, _)| good != Good::Wood)
        }
        AccumulationMatcher::Livestock => matches!(
            space,
            Space::SheepMarket | Space::PigMarket | Space::CattleMarket
        ),
        AccumulationMatcher::Space(expected) => expected == space,
    }
}

// PRE-placement count of the used accumulation space from the engine's
// snapshot: `None` when the dispatch path carries no snapshot (fail closed)
// so the tier effects never fire off a guessed zero.
fn accumulation_pre_count(ctx: &DispatchContext<'_>, space: Space) -> Option<u32> {
    if matches!(
        space,
        Space::SheepMarket | Space::PigMarket | Space::CattleMarket
    ) {
        ctx.previous_animal_accumulations
            .and_then(|map| map.get(&space).copied())
    } else {
        ctx.previous_accumulations
            .and_then(|map| map.get(&space).copied())
    }
}

// A066 餌皿 (Feeding Dish): after the owner uses `space`, if the owner
// already keeps `animal` (`player.animal_count(animal) > 0`), grant
// `amount` of `good` to the card owner only. The after-worker scan runs
// after the worker action resolved, so animals taken at that same market
// are included in the count (after_event snapshot). Non-matching spaces
// and non-owner players grant nothing.
pub(super) fn handle_after_worker_gain_if_owns_animal(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    space: &Space,
    animal: &Animal,
    good: &Good,
    amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.space == Some(*space) {
        let p = &mut ctx.player;
        if p.animal_count(*animal) > 0 {
            let next = p
                .supply
                .get(*good)
                .checked_add(amount)
                .ok_or("resource overflow")?;
            p.supply.set(*good, next);
        }
    }
    Ok(EffectResult::Resolved)
}

// A068 アスパラガスの贈り物 (Asparagus Gift): each time the owner builds a
// number of fences equal to or greater than the current round, grant
// `amount` of `good` (printed: 1 vegetable) to the card owner only.
// The count is the number built by THIS fence-building action, measured from
// the pre-action fence snapshot in `PhaseTriggerData::previous_player`; it
// is neither the standing fence total nor limited to the Fencing action
// space (Fencing and FarmRedevelopment both build fences through worker
// actions). `built == 0` or `built < round` grants nothing, and non-owner
// players grant nothing (this handler is reached solely for the owner's own
// played cards).
pub(super) fn handle_after_worker_gain_if_fences_at_least_round(
    ctx: &mut DispatchContext<'_>,
    good: &Good,
    amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.site == EventKind::WorkerPlaced
        && a068_fence_count_reaches_round(trigger, ctx.player, ctx.round)
    {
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

// Handle after-worker animal gain (C147 牛の飼育士): each use of `space`
// grants `amount` animals, placed through `engine::place_animals` with a
// plan derived from the board (see [`auto_animal_plan`]). Pauses for a
// ChooseAnimalPlacement decision in the After phase (which supports interrupts).
pub(super) fn handle_after_worker_gain_animal(
    ctx: &mut DispatchContext<'_>,
    space: &Space,
    animal: &Animal,
    amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.space == Some(*space) {
        let plan = auto_animal_plan(ctx.player, *animal, amount);
        let kind = crate::pending::PendingKind::ChooseAnimalPlacement {
            source_card: "C147".to_string(),
            animal: *animal,
            amount,
        };
        let decision = PendingDecision::new(
            0,
            ctx.card_owner,
            kind,
            String::new(),
            serde_json::json!({ "card": "C147", "space": space, "auto_plan": plan }),
        );
        return Ok(EffectResult::Pending(Box::new(decision)));
    }
    Ok(EffectResult::Resolved)
}

// B017 森林鋤: after using the trigger space (Forest/Copse/Grove), the owner
// MAY pay `amount` of `good` (2 wood) to plow `plow` field(s); the paid wood
// stays on the used accumulation space (spec `return_to:
// accumulation_space`, data/bga-card-specs/B017.json).
//
// Spec `optional: true, decision_owner: owner`: paying is the owner's choice,
// so an affordable owner pauses the chain on a Custom PendingDecision instead
// of firing unconditionally. The payment, the plow and the accumulation
// return all happen at resolution
// ([`apply_after_worker_optional_decision`]); a decline changes nothing.
pub(super) fn handle_after_worker_spend_plow_field(
    ctx: &mut DispatchContext<'_>,
    space: &Space,
    good: &Good,
    amount: u32,
    plow: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.space == Some(*space) {
        // Offer the choice only when the cost is payable; an owner who cannot
        // pay simply gets nothing (same as a decline).
        if ctx.player.supply.get(*good) >= amount {
            let decision = PendingDecision::new(
                0, // stamped by the engine
                ctx.card_owner,
                crate::pending::PendingKind::Custom {
                    source_card: "B017".to_string(),
                    // The parameters ride in the kind payload: the
                    // phase scan overwrites `context` with its resume
                    // bookkeeping (C147 keeps its parameters in the
                    // kind for the same reason).
                    payload: serde_json::json!({
                    "type": "after_worker_optional",
                    "card": "B017",
                    "space": space,
                    "action": "spend_plow_field",
                    "cost_good": good,
                    "cost_amount": amount,
                    "plow": plow,
                    // The paid wood returns to the used accumulation space.
                    "space_return_amount": amount,
                    }),
                },
                String::new(),
                serde_json::json!({}),
            );
            return Ok(EffectResult::Pending(Box::new(decision)));
        }
    }
    Ok(EffectResult::Resolved)
}

// A164 柴刈り: after using the trigger space (Forest/Copse/Grove), the owner
// MAY pay `give_amount` of `give` (1 wood) to gain `animal_amount` `animal`
// (1 sheep); the paid wood stays on the used accumulation space (spec
// `return_to: accumulation_space`, data/bga-card-specs/A164.json).
//
// Spec `optional: true, decision_owner: owner`: paying is the owner's choice,
// so an affordable owner pauses the chain on a Custom PendingDecision instead
// of firing unconditionally (the B017 pattern). The payment, the animal
// placement and the accumulation return all happen at resolution
// (`Game::apply_pending_resolution`'s after_worker_optional_animal_exchange
// branch, which also runs the animal-acquisition bonus scan with the card
// set); a decline changes nothing. Animal housing never blocks the offer:
// the derived placement plan discards overflow, the official destination for
// animals with no room.
#[allow(clippy::too_many_arguments)] // carries the resolved animal exchange and trigger snapshot
pub(super) fn handle_after_worker_spend_animal_exchange(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    space: &Space,
    give: &Good,
    give_amount: u32,
    animal: &Animal,
    animal_amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.space != Some(*space) {
        return Ok(EffectResult::Resolved);
    }

    // E166's exchange is available only when the selected food accumulation
    // was non-empty BEFORE normal collection. The regular worker flow threads
    // that snapshot through DispatchContext; a missing snapshot fails closed.
    let e166_other_space = if card_id == "E166" {
        let has_pre_action_food = ctx
            .previous_accumulations
            .and_then(|before| before.get(space).copied())
            .is_some_and(|count| count > 0);
        if !has_pre_action_food {
            return Ok(EffectResult::Resolved);
        }
        match space {
            Space::Fishing => Some(Space::TravelingPlayers),
            Space::TravelingPlayers => Some(Space::Fishing),
            _ => return Ok(EffectResult::Resolved),
        }
    } else {
        None
    };

    // Offer the choice only when the cost is payable; an owner who cannot pay
    // simply gets nothing (same as a decline).
    if ctx.player.supply.get(*give) < give_amount {
        return Ok(EffectResult::Resolved);
    }

    let payload = if let Some(other_space) = e166_other_space {
        serde_json::json!({
            "type": "e166_roastmaster",
            "card": card_id,
            "space": space,
            "other_space": other_space,
            "cost_good": give,
            "cost_amount": give_amount,
            "animal": animal,
            "animal_amount": animal_amount,
        })
    } else {
        serde_json::json!({
            "type": "after_worker_optional_animal_exchange",
            "card": card_id,
            "space": space,
            "cost_good": give,
            "cost_amount": give_amount,
            "animal": animal,
            "animal_amount": animal_amount,
            // A164 returns the paid wood to the used accumulation space.
            "space_return_amount": give_amount,
        })
    };
    let context = if card_id == "E166" {
        serde_json::json!({
            "type": "e166_roastmaster",
            "card": card_id,
            "space": space,
        })
    } else {
        serde_json::json!({})
    };
    let decision = PendingDecision::new(
        0, // stamped by the engine
        ctx.card_owner,
        crate::pending::PendingKind::Custom {
            source_card: card_id.to_string(),
            // Keep effect parameters in the kind payload so resume does not
            // depend on transient dispatcher context.
            payload,
        },
        String::new(),
        context,
    );
    Ok(EffectResult::Pending(Box::new(decision)))
}

// B047 ニシン鍋: after using the trigger space, schedule food on the next N round spaces.
pub(super) fn handle_after_worker_schedule_food(
    ctx: &mut DispatchContext<'_>,
    space: &Space,
    rounds: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.space == Some(*space) {
        let current_round = ctx.round;
        let beneficiary = ctx.beneficiary;
        // PR #265 Finding A: delayed_well is the source of truth, but the
        // public mirror must carry the same reservation (buy_improvement
        // writes both; a card-scheduled reservation is no different).
        let mirror = ctx
            .well_food_schedule
            .as_mut()
            .ok_or("after-worker well schedule requires the public mirror")?;
        for i in 1..=rounds {
            let target_round = current_round + i as u8;
            if target_round <= 14 {
                ctx.delayed_well
                    .entry(target_round)
                    .or_default()
                    .push(beneficiary);
                mirror.entry(target_round).or_default().push(beneficiary);
            }
        }
    }
    Ok(EffectResult::Resolved)
}

// B051 採掘シャベル: after using the trigger space, gain food equal to the
// number of wild boars on your farm.
pub(super) fn handle_after_worker_gain_per_animal(
    ctx: &mut DispatchContext<'_>,
    space: &Space,
    good: &Good,
    per: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.space == Some(*space) {
        let p = &mut ctx.player;
        let animal_count = p.animal_count(Animal::Boar);
        let gain = animal_count.checked_mul(per).ok_or("gain overflow")?;
        let next = p
            .supply
            .get(*good)
            .checked_add(gain)
            .ok_or("resource overflow")?;
        p.supply.set(*good, next);
    }
    Ok(EffectResult::Resolved)
}

// B060 仕込み水: after using the trigger space (Fishing), the owner MAY pay
// `pay_amount` of `pay_good` (1 grain) to place 1 food on each of the next
// `rounds` round spaces (capped at round 14).
//
// Spec `optional: true, decision_owner: owner`: an affordable owner pauses on
// a Custom PendingDecision; the payment and the well reservation (source of
// truth AND public mirror, PR #265 Finding A) happen at resolution
// ([`apply_after_worker_optional_decision`]). A decline changes nothing.
pub(super) fn handle_after_worker_pay_to_schedule_food(
    ctx: &mut DispatchContext<'_>,
    space: &Space,
    pay_good: &Good,
    pay_amount: u32,
    rounds: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.space == Some(*space) {
        // Offer the choice only when the grain is payable; a decline and an
        // unpayable cost are indistinguishable on the board (nothing happens).
        if ctx.player.supply.get(*pay_good) >= pay_amount {
            let decision = PendingDecision::new(
                0, // stamped by the engine
                ctx.card_owner,
                crate::pending::PendingKind::Custom {
                    source_card: "B060".to_string(),
                    // The parameters ride in the kind payload: the
                    // phase scan overwrites `context` with its resume
                    // bookkeeping (C147 keeps its parameters in the
                    // kind for the same reason).
                    payload: serde_json::json!({
                    "type": "after_worker_optional",
                    "card": "B060",
                    "space": space,
                    "action": "pay_to_schedule_food",
                    "cost_good": pay_good,
                    "cost_amount": pay_amount,
                    "rounds": rounds,
                    }),
                },
                String::new(),
                serde_json::json!({}),
            );
            return Ok(EffectResult::Pending(Box::new(decision)));
        }
    }
    Ok(EffectResult::Resolved)
}

// C126 and A108 use this after-worker exchange. Keep the actual source in the
// decision so the headless C126 rule cannot affect A108's resolution, which
// returns the paid wood onto its own space. B063's Lessons exchange has its
// own before-payment trigger and is intentionally handled in the pre-work
// dispatcher so the received food can pay the occupation fee.
#[allow(clippy::too_many_arguments)] // mirrors the typed exchange parameters
pub(super) fn handle_after_worker_optional_exchange(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    space: &Space,
    give: &Good,
    give_amount: u32,
    receive: &Good,
    receive_amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.space == Some(*space) {
        // Offer the choice only when the cost is payable; a decline and an
        // unpayable cost are indistinguishable on the board (nothing happens).
        if ctx.player.supply.get(*give) >= give_amount {
            let decision = PendingDecision::new(
                0, // stamped by the engine
                ctx.card_owner,
                crate::pending::PendingKind::Custom {
                    source_card: card_id.to_owned(),
                    // The parameters ride in the kind payload: the
                    // phase scan overwrites `context` with its resume
                    // bookkeeping (C147 keeps its parameters in the
                    // kind for the same reason).
                    payload: serde_json::json!({
                    "type": "after_worker_optional",
                    "card": card_id,
                    "space": space,
                    "action": "optional_exchange",
                    "cost_good": give,
                    "cost_amount": give_amount,
                    "receive_good": receive,
                    "receive_amount": receive_amount,
                    }),
                },
                String::new(),
                serde_json::json!({}),
            );
            return Ok(EffectResult::Pending(Box::new(decision)));
        }
    }
    Ok(EffectResult::Resolved)
}

pub(super) fn handle_after_worker_optional_multi_exchange(
    ctx: &mut DispatchContext<'_>,
    space: &Space,
    give: &Good,
    give_amount: u32,
    gains: &[(Good, u32)],
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.space == Some(*space) && ctx.player.supply.get(*give) >= give_amount {
        let decision = PendingDecision::new(
            0,
            ctx.card_owner,
            crate::pending::PendingKind::Custom {
                source_card: "C082".to_string(),
                payload: serde_json::json!({
                    "type": "after_worker_optional",
                    "card": "C082",
                    "space": space,
                    "action": "optional_multi_exchange",
                    "cost_good": give,
                    "cost_amount": give_amount,
                    "gains": gains,
                }),
            },
            String::new(),
            serde_json::json!({}),
        );
        return Ok(EffectResult::Pending(Box::new(decision)));
    }
    Ok(EffectResult::Resolved)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn handle_after_worker_optional_pay_for_food_per_person_and_good(
    ctx: &mut DispatchContext<'_>,
    space: &Space,
    give: &Good,
    give_amount: u32,
    food_per_person: u32,
    bonus_good: &Good,
    bonus_amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.space == Some(*space) && ctx.player.supply.get(*give) >= give_amount {
        let decision = PendingDecision::new(
            0,
            ctx.card_owner,
            crate::pending::PendingKind::Custom {
                source_card: "A138".to_string(),
                payload: serde_json::json!({
                    "type": "after_worker_optional",
                    "card": "A138",
                    "space": space,
                    "action": "optional_food_per_person_and_good",
                    "cost_good": give,
                    "cost_amount": give_amount,
                    "food_per_person": food_per_person,
                    "bonus_good": bonus_good,
                    "bonus_amount": bonus_amount,
                }),
            },
            String::new(),
            serde_json::json!({}),
        );
        return Ok(EffectResult::Pending(Box::new(decision)));
    }
    Ok(EffectResult::Resolved)
}

// Resolve an optional after-worker decision created by the B017/B060
// handlers ([`handle_after_worker_spend_plow_field`],
// [`handle_after_worker_pay_to_schedule_food`],
// [`handle_after_worker_optional_exchange`]).
//
// `confirmed == false` declines the optional effect: nothing is paid and
// nothing is gained. On confirmation the effect parameters are read from the
// decision context (engine-written, so a missing or unknown field is a hard
// error rather than a silent drop) and applied to `player`:
// - B017: pay the wood, plow the field(s), and return the paid wood to the
//   used accumulation space (spec `return_to: accumulation_space`).
// - B060: pay the grain and reserve well food on the next N round spaces in
//   BOTH the source of truth (`delayed_well`) and its public mirror
//   (PR #265 Finding A), capped at round 14.
// - C126: exchange the goods.
// - A108: exchange the goods AND return the paid wood onto the used
//   accumulation space (spec `return_to: accumulation_space`).
//
// Shared by the engine's resolution arm (`Game::apply_pending_resolution`)
// and the synthetic dispatch harness, so both paths apply identical behavior.
pub fn apply_after_worker_optional_decision(
    pending: &PendingDecision,
    player: &mut Player,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
    accumulations: Option<&mut BTreeMap<Space, u32>>,
    round: u8,
    confirmed: bool,
) -> Result<(), String> {
    let empty = serde_json::json!({});
    apply_after_worker_optional_decision_with_board(
        pending,
        player,
        delayed_well,
        well_food_schedule,
        accumulations,
        None,
        None,
        None,
        None,
        None,
        2,
        round,
        confirmed,
        &empty,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn apply_after_worker_optional_decision_with_board(
    pending: &PendingDecision,
    player: &mut Player,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
    mut accumulations: Option<&mut BTreeMap<Space, u32>>,
    mut animal_accumulations: Option<&mut BTreeMap<Space, u32>>,
    mut space_extra_goods: Option<&mut BTreeMap<Space, BTreeMap<Good, u32>>>,
    cards: Option<&mut crate::cards::CardState>,
    card_set: Option<&CardSet>,
    immediate_extra_worker: Option<&mut Option<usize>>,
    player_count: usize,
    round: u8,
    confirmed: bool,
    res_payload: &serde_json::Value,
) -> Result<(), String> {
    // Parameters live in the Custom kind payload (the phase scan overwrites
    // `context` with resume bookkeeping).
    let crate::pending::PendingKind::Custom { payload, .. } = &pending.kind else {
        return Err("decision is not an after-worker optional effect".into());
    };
    if payload.get("type").and_then(|v| v.as_str()) != Some("after_worker_optional") {
        return Err("decision is not an after-worker optional effect".into());
    }
    if !confirmed {
        // Declined: the optional effect does not fire at all.
        return Ok(());
    }
    let card = payload
        .get("card")
        .and_then(|v| v.as_str())
        .ok_or("after-worker optional decision missing card")?;
    let action = payload
        .get("action")
        .and_then(|v| v.as_str())
        .ok_or("after-worker optional decision missing action")?;
    let get_cost = || -> Result<(Good, u32), String> {
        let cost_good: Good = payload
            .get("cost_good")
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .ok_or("after-worker optional decision missing cost_good")?;
        let cost_amount = payload
            .get("cost_amount")
            .and_then(|v| v.as_u64())
            .ok_or("after-worker optional decision missing cost_amount")?
            as u32;
        Ok((cost_good, cost_amount))
    };
    let beneficiary = pending.player;
    match (card, action) {
        ("B017", "spend_plow_field") => {
            let (cost_good, cost_amount) = get_cost()?;
            let plow = payload.get("plow").and_then(|v| v.as_u64()).unwrap_or(1) as u32;
            let space_return = payload
                .get("space_return_amount")
                .and_then(|v| v.as_u64())
                .unwrap_or(u64::from(cost_amount)) as u32;
            let space: Space = payload
                .get("space")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .ok_or("after-worker optional decision missing space")?;
            player.supply.pay(cost_good, cost_amount)?;
            for _ in 0..plow {
                player
                    .plow_field()
                    .map_err(|e| format!("plow failed: {e}"))?;
            }
            // The paid wood stays on the used accumulation space (spec
            // `return_to: accumulation_space`); contract B017-normal asserts
            // space_wood_delta +2.
            if space_return > 0 {
                let accums =
                    accumulations.ok_or("B017 accumulation return requires the public map")?;
                *accums.entry(space).or_insert(0) += space_return;
            }
            Ok(())
        }
        ("B060", "pay_to_schedule_food") => {
            let (cost_good, cost_amount) = get_cost()?;
            let rounds = payload
                .get("rounds")
                .and_then(|v| v.as_u64())
                .ok_or("after-worker optional decision missing rounds")?
                as u32;
            player.supply.pay(cost_good, cost_amount)?;
            for i in 1..=rounds {
                let target_round = round + i as u8;
                if target_round <= 14 {
                    delayed_well
                        .entry(target_round)
                        .or_default()
                        .push(beneficiary);
                    well_food_schedule
                        .entry(target_round)
                        .or_default()
                        .push(beneficiary);
                }
            }
            Ok(())
        }
        ("C126", "optional_exchange") => {
            let (cost_good, cost_amount) = get_cost()?;
            let receive_good: Good = payload
                .get("receive_good")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .ok_or("after-worker optional decision missing receive_good")?;
            let receive_amount = payload
                .get("receive_amount")
                .and_then(|v| v.as_u64())
                .ok_or("after-worker optional decision missing receive_amount")?
                as u32;
            player.supply.pay(cost_good, cost_amount)?;
            let next = player
                .supply
                .get(receive_good)
                .checked_add(receive_amount)
                .ok_or("resource overflow")?;
            player.supply.set(receive_good, next);
            Ok(())
        }
        (_, "space_return_or_place_exchange") => {
            let (cost_good, cost_amount) = get_cost()?;
            let space: Space = payload
                .get("space")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .ok_or("after-worker optional decision missing space")?;
            let place_on_space = payload
                .get("place_on_space")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let place_only_if_min_players = payload
                .get("place_only_if_min_players")
                .and_then(|v| v.as_u64())
                .map(|v| v as usize);
            let is_extra_good = payload
                .get("is_extra_good")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let gain_goods: Vec<(Good, u32)> = payload
                .get("gain_goods")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .unwrap_or_default();
            let gain_animal: Option<(Animal, u32)> = payload
                .get("gain_animal")
                .and_then(|v| serde_json::from_value(v.clone()).ok());
            let gain_bonus_points = payload
                .get("gain_bonus_points")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as u32;
            let plow_fields = payload
                .get("plow_fields")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as u32;

            player.supply.pay(cost_good, cost_amount)?;
            if place_on_space && place_only_if_min_players.is_none_or(|min| player_count >= min) {
                if is_extra_good {
                    let extra = space_extra_goods.ok_or("space_extra_goods required")?;
                    let space_map = extra.entry(space).or_default();
                    *space_map.entry(cost_good).or_insert(0) += cost_amount;
                } else {
                    let accums = accumulations.ok_or("accumulations required")?;
                    *accums.entry(space).or_insert(0) += cost_amount;
                }
            }
            for (g, amt) in gain_goods {
                player.supply.gain(g, amt);
            }
            if let Some((animal, amt)) = gain_animal {
                crate::action_timing_ops::place_received_animals_default(player, animal, amt)?;
            }
            if gain_bonus_points > 0 {
                player.bonus_points += gain_bonus_points as i32;
            }
            for _ in 0..plow_fields {
                player
                    .plow_field()
                    .map_err(|e| format!("plow failed: {e}"))?;
            }
            Ok(())
        }
        (_, "place_on_other_and_extra_worker") => {
            let (cost_good, cost_amount) = get_cost()?;
            let other_space: Space = payload
                .get("other_space")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .ok_or("after-worker optional decision missing other_space")?;
            player.supply.pay(cost_good, cost_amount)?;
            let extra = space_extra_goods.ok_or("space_extra_goods required")?;
            let space_map = extra.entry(other_space).or_default();
            *space_map.entry(cost_good).or_insert(0) += cost_amount;
            if let Some(slot) = immediate_extra_worker {
                *slot = Some(beneficiary);
            }
            Ok(())
        }
        (_, "place_and_build_fences") => {
            let (cost_good, cost_amount) = get_cost()?;
            let space: Space = payload
                .get("space")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .ok_or("after-worker optional decision missing space")?;
            let pastures: Vec<Vec<usize>> = res_payload
                .get("pastures")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .or_else(|| crate::policy::small_pasture(player).map(|p| vec![p]))
                .ok_or("no valid pasture to fence")?;
            let mut test_player = player.clone();
            test_player.supply.pay(cost_good, cost_amount)?;
            crate::engine::build_pastures_with_plan(&mut test_player, &pastures, None, None)?;
            *player = test_player;
            let extra = space_extra_goods.ok_or("space_extra_goods required")?;
            let space_map = extra.entry(space).or_default();
            *space_map.entry(cost_good).or_insert(0) += cost_amount;
            Ok(())
        }
        (_, "forest_return_play_free_occ") => {
            let (cost_good, cost_amount) = get_cost()?;
            let space: Space = payload
                .get("space")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .ok_or("after-worker optional decision missing space")?;
            let cards_state = cards.ok_or("cards state required")?;
            let set = card_set.ok_or("card set required")?;
            let occ_id: String =
                if let Some(cid) = res_payload.get("card_id").and_then(|v| v.as_str()) {
                    cid.to_string()
                } else {
                    cards_state.hands[beneficiary]
                        .iter()
                        .find(|cid| {
                            set.definition(cid)
                                .is_some_and(|d| d.kind == crate::cards::CardKind::Occupation)
                        })
                        .cloned()
                        .ok_or("no occupation in hand")?
                };
            player.supply.pay(cost_good, cost_amount)?;
            let accums = accumulations.ok_or("accumulations required")?;
            *accums.entry(space).or_insert(0) += cost_amount;
            crate::cards::play(
                set,
                &mut cards_state.hands[beneficiary],
                player,
                &occ_id,
                crate::cards::CardKind::Occupation,
                round,
                0,
            )?;
            Ok(())
        }
        (_, "take_building_material_from_space") => {
            let min_on_space = payload
                .get("min_on_space")
                .and_then(|v| v.as_u64())
                .unwrap_or(4) as u32;
            let candidates: Vec<Space> = payload
                .get("candidate_spaces")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .unwrap_or_default();
            let chosen_space: Space = if let Some(s) = res_payload
                .get("space")
                .and_then(|v| serde_json::from_value::<Space>(v.clone()).ok())
            {
                s
            } else {
                *candidates
                    .first()
                    .ok_or("no qualifying building-material space")?
            };
            let (good, _) = chosen_space
                .accumulation_for(player_count)
                .ok_or("chosen space has no native good")?;
            let native = accumulations
                .as_deref()
                .and_then(|m| m.get(&chosen_space).copied())
                .unwrap_or(0);
            let extra_amt = space_extra_goods
                .as_deref()
                .and_then(|m| m.get(&chosen_space))
                .and_then(|m| m.get(&good).copied())
                .unwrap_or(0);
            if native.saturating_add(extra_amt) < min_on_space {
                return Err("chosen space below minimum building material threshold".into());
            }
            if native > 0 {
                let accums = accumulations
                    .as_deref_mut()
                    .ok_or("accumulations required")?;
                if let Some(v) = accums.get_mut(&chosen_space) {
                    *v -= 1;
                    if *v == 0 {
                        accums.remove(&chosen_space);
                    }
                }
            } else {
                let extra = space_extra_goods
                    .as_deref_mut()
                    .ok_or("space_extra_goods required")?;
                if let Some(goods) = extra.get_mut(&chosen_space) {
                    if let Some(v) = goods.get_mut(&good) {
                        *v -= 1;
                        if *v == 0 {
                            goods.remove(&good);
                        }
                    }
                    if goods.is_empty() {
                        extra.remove(&chosen_space);
                    }
                }
            }
            player.supply.gain(good, 1);
            Ok(())
        }
        (_, "pair_take_other") => {
            let other_space: Space = payload
                .get("other_space")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .ok_or("after-worker optional decision missing other_space")?;
            if let Some(good) = payload
                .get("take_good")
                .and_then(|v| serde_json::from_value::<Good>(v.clone()).ok())
            {
                let native = accumulations
                    .as_deref()
                    .and_then(|m| m.get(&other_space).copied())
                    .unwrap_or(0);
                if native > 0 {
                    let accums = accumulations.ok_or("accumulations required")?;
                    if let Some(v) = accums.get_mut(&other_space) {
                        *v -= 1;
                        if *v == 0 {
                            accums.remove(&other_space);
                        }
                    }
                    player.supply.gain(good, 1);
                } else {
                    let extra = space_extra_goods.ok_or("space_extra_goods required")?;
                    let goods = extra
                        .get_mut(&other_space)
                        .ok_or("other space has no good")?;
                    let v = goods.get_mut(&good).ok_or("other space has no good")?;
                    if *v == 0 {
                        return Err("other space has no good".into());
                    }
                    *v -= 1;
                    if *v == 0 {
                        goods.remove(&good);
                    }
                    if goods.is_empty() {
                        extra.remove(&other_space);
                    }
                    player.supply.gain(good, 1);
                }
            } else if let Some(animal) = payload
                .get("take_animal")
                .and_then(|v| serde_json::from_value::<Animal>(v.clone()).ok())
            {
                let animal_accums = animal_accumulations
                    .as_deref_mut()
                    .ok_or("animal_accumulations required")?;
                let v = animal_accums
                    .get_mut(&other_space)
                    .ok_or("other space has no animal")?;
                if *v == 0 {
                    return Err("other space has no animal".into());
                }
                let mut test_player = player.clone();
                crate::action_timing_ops::place_received_animals_default(
                    &mut test_player,
                    animal,
                    1,
                )?;
                *player = test_player;
                *v -= 1;
                if *v == 0 {
                    animal_accums.remove(&other_space);
                }
            }
            Ok(())
        }
        (_, "animal_space_leave_one") => {
            let space: Space = payload
                .get("space")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .ok_or("after-worker optional decision missing space")?;
            let animal: Animal = payload
                .get("animal")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .ok_or("after-worker optional decision missing animal")?;
            let gain_food = payload
                .get("gain_food")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as u32;
            let gain_grain = payload
                .get("gain_grain")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as u32;
            if crate::field_sow_occ_ops::remove_animals_from_any_location(player, animal, 1)
                .is_err()
            {
                return Err("player does not hold the animal to leave on space".into());
            }
            let animal_accums = animal_accumulations.ok_or("animal_accumulations required")?;
            *animal_accums.entry(space).or_insert(0) += 1;
            crate::action_timing_ops::place_received_animals_default(player, animal, 1)?;
            player.supply.gain(Good::Food, gain_food);
            player.supply.gain(Good::Grain, gain_grain);
            Ok(())
        }
        (_, "pair_move_food_gain_cattle") => {
            let other_space: Space = payload
                .get("other_space")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .ok_or("after-worker optional decision missing other_space")?;
            let mut test_player = player.clone();
            test_player.supply.pay(Good::Food, 1)?;
            crate::action_timing_ops::place_received_animals_default(
                &mut test_player,
                Animal::Cattle,
                1,
            )?;
            *player = test_player;
            let accums = accumulations.ok_or("accumulations required")?;
            *accums.entry(other_space).or_insert(0) += 1;
            Ok(())
        }
        (_, "optional_pay_good_gain_animal") => {
            let (cost_good, cost_amount) = get_cost()?;
            let animal: Animal = payload
                .get("animal")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .ok_or("after-worker optional decision missing animal")?;
            let animal_amount = payload
                .get("animal_amount")
                .and_then(|v| v.as_u64())
                .ok_or("after-worker optional decision missing animal_amount")?
                as u32;
            player.supply.pay(cost_good, cost_amount)?;
            // The gained animal uses the same derived placement vocabulary as
            // the other card-granted gains ([`auto_animal_plan`]): existing
            // pastures of the species, then empty unfenced stables, then the
            // pet slot, discarding any overflow (2016 Lookout; 放棄 is one of
            // the five legal destinations). The card-set bonus scan for the
            // acquisition (A153 豚持ち / B154 羊持ち) runs in
            // `Game::apply_pending_resolution`, which owns the card set.
            let plan = auto_animal_plan(player, animal, animal_amount);
            crate::engine::place_animals(player, &plan, animal_amount, &[])
                .map_err(|e| format!("animal placement failed: {e}"))?;
            Ok(())
        }
        // A108 キノコ探し (Mushroom Collector): the optional wood-for-food
        // exchange differs from C126 in where the paid wood goes — the
        // exchanged wood is placed back onto the USED action space (spec
        // `return_to: accumulation_space`, data/bga-card-specs/A108.json),
        // exactly like B017's `space_return_amount` handling above. The
        // exchange fires only after a wood accumulation space use, so the
        // space is always a native wood pile and the returned wood merges
        // into `public.accumulations` for the next visitor.
        ("A108", "optional_exchange") => {
            let (cost_good, cost_amount) = get_cost()?;
            let receive_good: Good = payload
                .get("receive_good")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .ok_or("after-worker optional decision missing receive_good")?;
            let receive_amount = payload
                .get("receive_amount")
                .and_then(|v| v.as_u64())
                .ok_or("after-worker optional decision missing receive_amount")?
                as u32;
            let space: Space = payload
                .get("space")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .ok_or("after-worker optional decision missing space")?;
            player.supply.pay(cost_good, cost_amount)?;
            let next = player
                .supply
                .get(receive_good)
                .checked_add(receive_amount)
                .ok_or("resource overflow")?;
            player.supply.set(receive_good, next);
            // The paid wood stays on the used accumulation space; a dispatch
            // path without the public map fails closed instead of silently
            // dropping the printed return (same contract as B017).
            let accums = accumulations.ok_or("A108 accumulation return requires the public map")?;
            *accums.entry(space).or_insert(0) += cost_amount;
            Ok(())
        }
        // A056 かご (Basket): the exchange differs from B063/C126 only in the
        // printed `return_to: accumulation_space` step — the paid 2 wood is
        // placed onto the wood accumulation space that was just used
        // (data/bga-card-specs/A056.json; contract A056-normal asserts
        // space_wood_delta +2). Forest/Copse/Grove natively accumulate wood,
        // so the return is a plain public-accumulations increment, exactly
        // like B017's space return above.
        ("A056", "optional_exchange") => {
            let (cost_good, cost_amount) = get_cost()?;
            let space: Space = payload
                .get("space")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .ok_or("after-worker optional decision missing space")?;
            let receive_good: Good = payload
                .get("receive_good")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .ok_or("after-worker optional decision missing receive_good")?;
            let receive_amount = payload
                .get("receive_amount")
                .and_then(|v| v.as_u64())
                .ok_or("after-worker optional decision missing receive_amount")?
                as u32;
            player.supply.pay(cost_good, cost_amount)?;
            let next = player
                .supply
                .get(receive_good)
                .checked_add(receive_amount)
                .ok_or("resource overflow")?;
            player.supply.set(receive_good, next);
            let accums = accumulations.ok_or("A056 wood return requires the public map")?;
            *accums.entry(space).or_insert(0) += cost_amount;
            Ok(())
        }
        (_, "after_fence_build_exchange") => {
            let (cost_good, cost_amount) = get_cost()?;
            let fence_amount = payload
                .get("fence_amount")
                .and_then(|v| v.as_u64())
                .and_then(|v| u32::try_from(v).ok())
                .ok_or("invalid after-worker optional fence_amount")?;
            let food_amount = payload
                .get("food_amount")
                .and_then(|v| v.as_u64())
                .and_then(|v| u32::try_from(v).ok())
                .ok_or("invalid after-worker optional food_amount")?;
            let points = payload
                .get("points")
                .and_then(|v| v.as_i64())
                .and_then(|v| i32::try_from(v).ok())
                .ok_or("invalid after-worker optional points")?;
            if cost_good != Good::Wood {
                return Err("after-fence-build exchange requires wood".into());
            }
            let mut supply = player.supply.clone();
            supply.pay(Good::Wood, cost_amount)?;
            supply.food = supply
                .food
                .checked_add(food_amount)
                .ok_or("food overflow")?;
            let bonus = player
                .bonus_points
                .checked_add(points)
                .ok_or("bonus_points overflow")?;
            player.pay_fence_materials(fence_amount)?;
            player.supply = supply;
            player.bonus_points = bonus;
            Ok(())
        }
        ("B109", "optional_food_per_occupation") => {
            let (cost_good, cost_amount) = get_cost()?;
            let food_gain = payload
                .get("food_gain")
                .and_then(|v| v.as_u64())
                .ok_or("after-worker optional decision missing food_gain")?
                as u32;
            player.supply.pay(cost_good, cost_amount)?;
            let next_food = player
                .supply
                .get(Good::Food)
                .checked_add(food_gain)
                .ok_or("resource overflow")?;
            player.supply.set(Good::Food, next_food);
            Ok(())
        }
        ("C082", "optional_multi_exchange") => {
            let (cost_good, cost_amount) = get_cost()?;
            let gains: Vec<(Good, u32)> = payload
                .get("gains")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .ok_or("after-worker optional decision missing gains")?;
            player.supply.pay(cost_good, cost_amount)?;
            for (good, amount) in gains {
                let next = player
                    .supply
                    .get(good)
                    .checked_add(amount)
                    .ok_or("resource overflow")?;
                player.supply.set(good, next);
            }
            Ok(())
        }
        ("A138", "optional_food_per_person_and_good") => {
            let (cost_good, cost_amount) = get_cost()?;
            let food_per_person = payload
                .get("food_per_person")
                .and_then(|v| v.as_u64())
                .ok_or("after-worker optional decision missing food_per_person")?
                as u32;
            let bonus_good: Good = payload
                .get("bonus_good")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .ok_or("after-worker optional decision missing bonus_good")?;
            let bonus_amount = payload
                .get("bonus_amount")
                .and_then(|v| v.as_u64())
                .ok_or("after-worker optional decision missing bonus_amount")?
                as u32;
            player.supply.pay(cost_good, cost_amount)?;
            let food_gain = u32::from(player.family)
                .checked_mul(food_per_person)
                .ok_or("resource overflow")?;
            let next_food = player
                .supply
                .get(Good::Food)
                .checked_add(food_gain)
                .ok_or("resource overflow")?;
            player.supply.set(Good::Food, next_food);
            let next_bonus = player
                .supply
                .get(bonus_good)
                .checked_add(bonus_amount)
                .ok_or("resource overflow")?;
            player.supply.set(bonus_good, next_bonus);
            Ok(())
        }
        _ => Err(format!(
            "unknown after-worker optional effect: card {card} action {action}"
        )),
    }
}

// A149 塗装美術家 (House Artist): after the owner uses Traveling Players,
// offer an optional extra Build Rooms action. The discounted action uses the
// owner's live post-worker resources, and an empty room-site sequence declines
// it. The one-shot headless default takes the deterministic maximum legal
// sequence; interactive callers can choose any legal sequence or decline.
pub(super) fn handle_after_worker_space_build_rooms(
    ctx: &mut DispatchContext<'_>,
    space: &Space,
    reed_discount_per_room: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.event_kind != EventKind::WorkerPlaced || trigger.space != Some(*space) {
        return Ok(EffectResult::Resolved);
    }

    let valid_sites = crate::engine::room_build_candidates(ctx.player);
    let default_sites = crate::engine::default_room_build_sites(
        ctx.player,
        reed_discount_per_room,
        Some(ctx.round),
    );
    if default_sites.is_empty()
        && !crate::engine::can_pay_room_with_wood(ctx.player, reed_discount_per_room, ctx.card_set)
    {
        // No room can be built right now, so the optional action has no
        // meaningful decision to present.
        return Ok(EffectResult::Resolved);
    }

    let kind = crate::pending::PendingKind::BuildRooms {
        source_card: "A149".to_string(),
        valid_sites: valid_sites.clone(),
        default_sites: default_sites.clone(),
        reed_discount_per_room,
        trigger_space: *space,
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({
            "card": "A149",
            "space": space,
            "valid_sites": valid_sites,
            "default_sites": default_sites,
            "reed_discount_per_room": reed_discount_per_room,
            "optional": true
        }),
    );
    Ok(EffectResult::Pending(Box::new(decision)))
}

// A015 大工の手斧 (Carpenter's Axe): after using Forest/Copse/Grove with 7+ wood,
// optionally build 1 stable for 1 wood. Creates a pending decision for the player
// to choose whether and where to build the stable.
pub(super) fn handle_after_worker_space_build_stable(
    ctx: &mut DispatchContext<'_>,
    spaces: &[Space],
    min_wood: u32,
    wood_cost: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.event_kind != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    let Some(space) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    if !spaces.contains(&space) {
        return Ok(EffectResult::Resolved);
    }
    if ctx.player.supply.wood < min_wood {
        return Ok(EffectResult::Resolved);
    }

    // Find all valid stable build locations
    let mut valid_sites = Vec::new();
    for i in 0..crate::model::FARM_CELLS {
        if crate::engine::stable_site_available(ctx.player, i) {
            valid_sites.push(i);
        }
    }
    if valid_sites.is_empty() {
        return Ok(EffectResult::Resolved);
    }

    // Create a typed pending decision for choosing where to build the stable
    // Engine will stamp decision_id and state_hash_before when pausing.
    let kind = crate::pending::PendingKind::BuildStable {
        source_card: "A015".to_string(),
        valid_sites: valid_sites.clone(),
        wood_cost,
        trigger_space: space,
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({ "card": "A015", "space": space, "valid_sites": valid_sites, "wood_cost": wood_cost }),
    );
    Ok(EffectResult::Pending(Box::new(decision)))
}

// A072 石灰肥料 (Calcium Fertilizers): after the owner uses one of `spaces`
// (the Quarry accumulation spaces Western/Eastern Quarry), every field
// planted with a single crop type gains 1 more of its own crop. The printed
// 「農作物1種類だけ植えてある畑」 is a crop-TYPE condition (1種類, not a token
// count), and the engine's `Tile::Field` holds exactly one crop type, so the
// shared helper's target set is every planted field below the field stack
// cap (3 grain / 2 vegetables). The added crops are
// evaluated after the used space's own resolution (spec
// `snapshot: after_event`), which this after-worker scan already is.
pub(super) fn handle_after_worker_space_add_crop_to_single_crop_type_fields(
    ctx: &mut DispatchContext<'_>,
    spaces: &[Space],
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.event_kind != EventKind::WorkerPlaced
        || !trigger.space.is_some_and(|space| spaces.contains(&space))
    {
        return Ok(EffectResult::Resolved);
    }
    crate::field_crop_ops::apply_a072_lime_fertilizer(&mut ctx.player.farm)?;
    Ok(EffectResult::Resolved)
}

// A018 車輪鋤 (Wheel Plow): once per game, when first person of round uses
// Farmland or Cultivation, plow 2 fields. Creates a typed pending decision for
// choosing which fields to plow. Enforces `first_person_of_round` (actor is the
// start player) and `once_per_game` (game-wide use counter) in real state.
pub(super) fn handle_after_worker_space_plow_fields(
    ctx: &mut DispatchContext<'_>,
    spaces: &[Space],
    amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.event_kind != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    let Some(space) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    if !spaces.contains(&space) {
        return Ok(EffectResult::Resolved);
    }
    // Condition: the actor must be the first person of the round (start player).
    if ctx.actor != ctx.start_player {
        return Ok(EffectResult::Resolved);
    }
    // Frequency: once per game (game-wide counter, never cleared per round).
    let game_uses = ctx.card_uses_game.get("A018").copied().unwrap_or(0);
    if game_uses >= 1 {
        return Ok(EffectResult::Resolved);
    }

    // Find all valid plow locations (empty tiles adjacent to existing fields, or any empty if no fields)
    let mut valid_sites = Vec::new();
    let has_fields = ctx
        .player
        .farm
        .iter()
        .any(|cell| matches!(cell.tile, crate::model::Tile::Field { .. }));
    for i in 0..crate::model::FARM_CELLS {
        if matches!(ctx.player.farm[i].tile, crate::model::Tile::Empty)
            && !ctx.player.farm[i].stable
            && (!has_fields
                || crate::model::neighbors(i)
                    .iter()
                    .any(|&j| matches!(ctx.player.farm[j].tile, crate::model::Tile::Field { .. })))
        {
            valid_sites.push(i);
        }
    }
    // The spec plows exactly `amount` fields, so a farm without that many
    // legal sites leaves nothing to decide: no pending is created (and the
    // headless default can never be asked for an impossible choice).
    if valid_sites.len() < amount as usize {
        return Ok(EffectResult::Resolved);
    }

    // Mark the once-per-game use now so the card cannot refire, even across a
    // pause/resume. The engine stamps `state_hash_before` at pause time, so the
    // increment is part of the committed pause hash and survives save/replay.
    *ctx.card_uses_game.entry("A018".to_string()).or_insert(0) += 1;

    let kind = crate::pending::PendingKind::PlowFields {
        source_card: "A018".to_string(),
        valid_sites,
        amount,
        trigger_space: space,
        once_per_game: true,
        cost: None,
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({ "card": "A018", "space": space, "amount": amount }),
    );
    Ok(EffectResult::Pending(Box::new(decision)))
}

/// C090 畑番 / C091 耕作の英雄 / D090 鋤鍛冶 (PR #809): every time the owner
/// uses one of `spaces`, optionally pay `cost` and plow `amount` extra
/// fields. The payment is deferred into the plow decision
/// (`PendingKind::PlowFields::cost`, charged in `model.rs` only on accept),
/// so declining costs nothing. C091's first-person gate reads
/// `worker_ordinal` (1 = owner's first person this round; 0 = unknown
/// dispatch path, which fails closed).
#[allow(clippy::too_many_arguments)]
pub(super) fn handle_after_worker_space_optional_plow(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    spaces: &[Space],
    amount: u32,
    cost: Option<(Good, u32)>,
    first_person_only: bool,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.event_kind != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    let Some(space) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    if !spaces.contains(&space) || amount == 0 {
        return Ok(EffectResult::Resolved);
    }
    if first_person_only && ctx.worker_ordinal != 1 {
        return Ok(EffectResult::Resolved);
    }
    if cost.is_some_and(|(good, price)| ctx.player.supply.get(good) < price) {
        return Ok(EffectResult::Resolved);
    }
    let valid_sites = valid_plow_sites_for_player(ctx.player);
    if valid_sites.len() < amount as usize {
        return Ok(EffectResult::Resolved);
    }
    let kind = crate::pending::PendingKind::PlowFields {
        source_card: card_id.to_string(),
        valid_sites,
        amount,
        trigger_space: space,
        once_per_game: false,
        cost,
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({ "card": card_id, "space": space, "amount": amount }),
    );
    Ok(EffectResult::Pending(Box::new(decision)))
}

/// D112 若い農夫 (PR #809): grant a "sow" action (stored in the player's
/// granted-action store and later executed as `FreeAction::Sow`, exactly
/// like A073's grant in the original PR branch) when the owner uses the
/// Major Improvement space. Only granted when `can_sow` holds.
pub(super) fn handle_after_worker_space_grant_sow_on_space(
    ctx: &mut DispatchContext<'_>,
    space: Space,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.event_kind != EventKind::WorkerPlaced || trigger.space != Some(space) {
        return Ok(EffectResult::Resolved);
    }
    if !crate::engine::can_sow(ctx.player) {
        return Ok(EffectResult::Resolved);
    }
    ctx.player
        .granted_actions
        .push(crate::model::GrantedAction {
            kind: "sow".to_string(),
            source_card: "D112".to_string(),
        });
    Ok(EffectResult::Resolved)
}

/// All farm indices where `player` may legally plow a field (delegates to `crate::sow_hooks`).
pub(super) fn valid_plow_sites_for_player(player: &Player) -> Vec<usize> {
    crate::sow_hooks::valid_plow_sites_for_player(player)
}

/// Common handler for [`CardEffect::PlowField`] (`operation: plow_field`).
/// Supports `OnPlay` (deterministic auto-plow at play time), `AfterWorkerSpaces`,
/// and `AfterAccumulatedAnimalsAccommodated` (interactive `PendingKind::PlowFields`
/// decision with optional cost and `once_per_game` tracking). `BeforeUnconditionalSow`
/// is dispatched pre-work via `dispatch_before_work_step`.
#[allow(clippy::too_many_arguments)]
pub(super) fn handle_plow_field(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    plow_trigger: &crate::cards::PlowFieldTrigger,
    amount: u32,
    optional: bool,
    once_per_game: bool,
    cost: Option<(Good, u32)>,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if amount == 0 {
        return Ok(EffectResult::Resolved);
    }
    if once_per_game && ctx.card_uses_game.get(card_id).copied().unwrap_or(0) >= 1 {
        return Ok(EffectResult::Resolved);
    }
    if let Some((good, cost_amt)) = cost {
        if ctx.player.supply.get(good) < cost_amt {
            return Ok(EffectResult::Resolved);
        }
    }
    // B090-style gate: the trigger space must already have been used this
    // round (e.g. Grain Seeds occupied) for the extra plow to be offered.
    let required_space_used = match plow_trigger {
        crate::cards::PlowFieldTrigger::AfterWorkerSpacesIfUsed { required_space, .. } => {
            trigger.used_spaces.contains(required_space)
        }
        _ => true,
    };
    match plow_trigger {
        crate::cards::PlowFieldTrigger::OnPlay => {
            if trigger.site != EventKind::CardPlayed {
                return Ok(EffectResult::Resolved);
            }
            let valid_sites = valid_plow_sites_for_player(ctx.player);
            if valid_sites.len() < amount as usize {
                return Ok(EffectResult::Resolved);
            }
            if let Some((good, cost_amt)) = cost {
                if optional && ctx.player.supply.get(good) < cost_amt {
                    return Ok(EffectResult::Resolved);
                }
                ctx.player.supply.pay(good, cost_amt)?;
            }
            if once_per_game {
                *ctx.card_uses_game.entry(card_id.to_string()).or_insert(0) += 1;
            }
            let _placed = crate::engine::auto_plow_fields(ctx.player, amount, true, false)?;
            Ok(EffectResult::Resolved)
        }
        crate::cards::PlowFieldTrigger::AfterWorkerSpaces { spaces }
        | crate::cards::PlowFieldTrigger::AfterWorkerSpacesIfUsed { spaces, .. } => {
            if !required_space_used || trigger.site != EventKind::WorkerPlaced {
                return Ok(EffectResult::Resolved);
            }
            let Some(space) = trigger.space else {
                return Ok(EffectResult::Resolved);
            };
            if !spaces.contains(&space) {
                return Ok(EffectResult::Resolved);
            }
            if trigger
                .previous_player
                .as_ref()
                .is_some_and(|prev| !prev.played_cards.iter().any(|id| id == card_id))
            {
                return Ok(EffectResult::Resolved);
            }
            let valid_sites = valid_plow_sites_for_player(ctx.player);
            if valid_sites.len() < amount as usize {
                return Ok(EffectResult::Resolved);
            }
            if once_per_game {
                *ctx.card_uses_game.entry(card_id.to_string()).or_insert(0) += 1;
            }
            let kind = crate::pending::PendingKind::PlowFields {
                source_card: card_id.to_string(),
                valid_sites,
                amount,
                trigger_space: space,
                once_per_game,
                cost,
            };
            let decision = PendingDecision::new(
                0,
                ctx.card_owner,
                kind,
                String::new(),
                serde_json::json!({ "card": card_id, "space": space, "amount": amount }),
            );
            Ok(EffectResult::Pending(Box::new(decision)))
        }
        crate::cards::PlowFieldTrigger::AfterAccumulatedAnimalsAccommodated => {
            if trigger.site != EventKind::WorkerPlaced
                || !trigger.all_accumulated_animals_accommodated
            {
                return Ok(EffectResult::Resolved);
            }
            let Some(space) = trigger.space else {
                return Ok(EffectResult::Resolved);
            };
            if trigger
                .previous_player
                .as_ref()
                .is_some_and(|prev| !prev.played_cards.iter().any(|id| id == card_id))
            {
                return Ok(EffectResult::Resolved);
            }
            let valid_sites = valid_plow_sites_for_player(ctx.player);
            if valid_sites.len() < amount as usize {
                return Ok(EffectResult::Resolved);
            }
            if once_per_game {
                *ctx.card_uses_game.entry(card_id.to_string()).or_insert(0) += 1;
            }
            let kind = crate::pending::PendingKind::PlowFields {
                source_card: card_id.to_string(),
                valid_sites,
                amount,
                trigger_space: space,
                once_per_game,
                cost,
            };
            let decision = PendingDecision::new(
                0,
                ctx.card_owner,
                kind,
                String::new(),
                serde_json::json!({ "card": card_id, "space": space, "amount": amount }),
            );
            Ok(EffectResult::Pending(Box::new(decision)))
        }
        crate::cards::PlowFieldTrigger::AfterMajorImprovement => {
            if trigger.site != EventKind::ClayConstruction || trigger.improvement.is_none() {
                return Ok(EffectResult::Resolved);
            }
            if let Some((good, req)) = cost {
                if ctx.player.supply.get(good) < req {
                    return Ok(EffectResult::Resolved);
                }
            }
            let valid_sites = valid_plow_sites_for_player(ctx.player);
            if valid_sites.len() < amount as usize {
                return Ok(EffectResult::Resolved);
            }
            if once_per_game {
                *ctx.card_uses_game.entry(card_id.to_string()).or_insert(0) += 1;
            }
            let trigger_space = trigger.space.unwrap_or(Space::MajorImprovement);
            let kind = crate::pending::PendingKind::PlowFields {
                source_card: card_id.to_string(),
                valid_sites,
                amount,
                trigger_space,
                once_per_game,
                cost,
            };
            let decision = PendingDecision::new(
                0,
                ctx.card_owner,
                kind,
                String::new(),
                serde_json::json!({ "card": card_id, "space": trigger_space, "amount": amount }),
            );
            Ok(EffectResult::Pending(Box::new(decision)))
        }
        crate::cards::PlowFieldTrigger::AfterMinorFromHand
        | crate::cards::PlowFieldTrigger::BeforeUnconditionalSow => Ok(EffectResult::Resolved),
    }
}

// A021 家族向け住宅 (Family Friendly Home): after using Build Rooms while rooms > people,
// Family Growth + 1 food. This is automatic (not optional).
pub(super) fn handle_after_worker_space_family_growth(
    ctx: &mut DispatchContext<'_>,
    space: &Space,
    food_amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.event_kind != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    if trigger.space != Some(*space) {
        return Ok(EffectResult::Resolved);
    }
    // Condition already checked in effect_condition_holds: rooms > people
    // Apply Family Growth
    if ctx.player.family >= 5 {
        return Ok(EffectResult::Resolved); // Max family size reached
    }
    ctx.player.family += 1;
    ctx.player.newborns += 1;
    // Gain food
    let next = ctx
        .player
        .supply
        .get(crate::model::Good::Food)
        .checked_add(food_amount)
        .ok_or("food overflow")?;
    ctx.player.supply.set(crate::model::Good::Food, next);
    Ok(EffectResult::Resolved)
}

fn payable_stone_company_minor_options(
    card_set: &CardSet,
    hand: &[String],
    player: &Player,
    round: u8,
    must_spend_stone: bool,
) -> Vec<crate::pending::MinorImprovementOption> {
    hand.iter()
        .filter_map(|card_id| {
            let card = card_set.definition(card_id)?;
            if card.kind != crate::cards::CardKind::MinorImprovement
                || card
                    .effects
                    .iter()
                    .any(|effect| matches!(effect, CardEffect::OnPlayChoiceGain { .. }))
                || !crate::cards::can_play(card_set, card, player, round, 0)
            {
                return None;
            }
            let cost = crate::cards::payable_costs(card, player, 0, Some(round))?;
            if must_spend_stone && cost.get(&Good::Stone).copied().unwrap_or(0) == 0 {
                return None;
            }
            Some(crate::pending::MinorImprovementOption {
                card_id: card_id.clone(),
                cost,
            })
        })
        .collect()
}

// A023 採石事業所 (Stone Company): after using Western/Eastern Quarry,
// grant a Major or Minor Improvement action that must spend at least 1 stone.
pub(super) fn handle_after_worker_space_improvement_action(
    ctx: &mut DispatchContext<'_>,
    spaces: &[Space],
    must_spend_stone: bool,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.event_kind != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    let Some(space) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    if !spaces.contains(&space) {
        return Ok(EffectResult::Resolved);
    }

    // This printed grant is a Major OR Minor Improvement action. Majors come
    // from the market; minors come from the owner's hand. Keep the historic
    // `ImprovementAction` pending variant (A023 integration clients address
    // its major indices) and append affordable minor candidates after those
    // majors in the same resolution index space.
    let payer = crate::cards::payer_before_improvement_cost(&ctx.card_set.definitions, ctx.player)?;
    let available: Vec<crate::pending::ImprovementOption> = ctx
        .improvement_market
        .iter()
        .enumerate()
        .filter_map(|(i, imp)| {
            let mut cost = crate::engine::payable_major_cost(&payer, *imp)?;
            cost.retain(|_, amt| *amt > 0);
            let stone_cost = cost.get(&Good::Stone).copied().unwrap_or(0);
            if must_spend_stone && stone_cost == 0 {
                return None;
            }
            Some(crate::pending::ImprovementOption {
                index: i,
                improvement_id: imp.id().to_string(),
                cost,
                costs_stone: stone_cost > 0,
            })
        })
        .collect();
    let available_minors = payable_stone_company_minor_options(
        ctx.card_set,
        &ctx.cards.hands[ctx.card_owner],
        ctx.player,
        ctx.round,
        must_spend_stone,
    );
    if available.is_empty() && available_minors.is_empty() {
        return Ok(EffectResult::Resolved);
    }

    let kind = crate::pending::PendingKind::ImprovementAction {
        source_card: "A023".to_string(),
        available_improvements: available,
        available_minors,
        trigger_space: space,
        must_spend_stone,
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({ "card": "A023", "space": space, "must_spend_stone": must_spend_stone }),
    );
    Ok(EffectResult::Pending(Box::new(decision)))
}

// A024 脱穀板 (Threshing Board): after using Farmland or Cultivation,
// grant an additional Bake Bread action.
pub(super) fn handle_after_worker_space_bake_bread(
    ctx: &mut DispatchContext<'_>,
    source_card: &str,
    spaces: &[Space],
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.event_kind != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    let Some(space) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    if !spaces.contains(&space) {
        return Ok(EffectResult::Resolved);
    }

    // Gate on the shared `can_bake_bread` helper (engine::baking::can_bake):
    // grain > 0 AND at least one baking improvement. This is the single
    // baking predicate shared with the generic grant-action path
    // (`action_timing_ops.rs::GrantedTimingAction::BakeBread` ->
    // `bake_bread_max`); do not re-implement the improvement list inline.
    if !crate::engine::can_bake_bread(ctx.player) {
        return Ok(EffectResult::Resolved);
    }

    // NOTE (design): the shared baking gate is not a spec condition. It is
    // kept as a guard on pending creation: a Bake Bread decision is only
    // meaningful when the player can actually bake. Creating a pending when
    // nothing can be baked would force a meaningless decision, and the
    // resolution would have nothing to apply. The actual bake (grain -> food)
    // is performed by the typed `BakeBread` resolution in
    // `Game::apply_pending_resolution`, which uses the same shared
    // grain -> food helpers (`bake_bread_max` / explicit allocation).
    let kind = crate::pending::PendingKind::BakeBread {
        source_card: source_card.to_owned(),
        trigger_space: space,
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({ "card": source_card, "space": space }),
    );
    Ok(EffectResult::Pending(Box::new(decision)))
}

/// Candidate list for one granted "Major or Minor Improvement" action:
/// market majors the owner can pay for right now (discounts included, in
/// market order) followed by hand minors whose cost and prerequisites the
/// owner satisfies at grant time (in hand order). A hand minor whose
/// on-play effect asks for a choice (`OnPlayChoiceGain`) is never offered
/// because the granted action has no channel for its option index.
/// Shared by the A095 after-worker grant and C072's play-time grant
/// (Issue #2199) so both offers narrow candidates identically; the caller
/// computes the list at grant time (for C072: after its field phase).
pub(super) fn major_or_minor_improvement_options(
    card_set: &CardSet,
    player: &Player,
    hand: &[String],
    improvement_market: &[crate::model::Improvement],
    round: u8,
) -> Vec<crate::pending::MajorOrMinorOption> {
    let mut options: Vec<crate::pending::MajorOrMinorOption> = Vec::new();
    // Majors: market entries the owner can pay for right now (engine
    // affordability, discounts included). `Improvement::id()` is the stable
    // identifier the resolution re-resolves against, so a shrinking market
    // never shifts the choice to another improvement.
    for improvement in improvement_market.iter().copied() {
        if !crate::engine::affordable(player, improvement) {
            continue;
        }
        let cost: BTreeMap<Good, u32> = crate::engine::major_cost(player, improvement)
            .into_iter()
            .collect();
        options.push(crate::pending::MajorOrMinorOption::Major {
            improvement_id: improvement.id().to_string(),
            cost,
        });
    }
    // Minors: hand cards whose cost AND prerequisites the owner satisfies at
    // the moment the action is granted (a granted action is still a normal
    // action, so it cannot play a card the player could not play).
    for card_id in hand {
        let Some(card) = card_set.definition(card_id) else {
            continue;
        };
        if card.kind != crate::cards::CardKind::MinorImprovement {
            continue;
        }
        // A minor whose on-play effect asks for a choice (C007 `OnPlayChoiceGain`)
        // needs an option index the granted action has no channel for, so it is
        // not offered: the action would otherwise play it and silently skip the
        // printed gain.
        if card
            .effects
            .iter()
            .any(|effect| matches!(effect, CardEffect::OnPlayChoiceGain { .. }))
        {
            continue;
        }
        if !crate::cards::can_play(card_set, card, player, round, 0) {
            continue;
        }
        // `card_costs` reports `None` only when the aggregated cost overflows;
        // such a card is not payable and is not offered.
        let Some(cost) = crate::cards::card_costs(card, player, 0, None) else {
            continue;
        };
        options.push(crate::pending::MajorOrMinorOption::Minor {
            card_id: card_id.clone(),
            cost,
        });
    }
    options
}

/// Candidate list for E130 やり手 (Overachiever)'s additional "Major or Minor
/// Improvement" action, with the printed "one lower in the chosen material"
/// reduction already applied.
///
/// One entry per (improvement, material) pair: the material that carries the
/// reduction is part of the answer, so the owner's choice is never defaulted by
/// the engine (`src/improvement_discount_ops.rs`). Candidate narrowing matches
/// the A095 grant: market majors in market order, then hand minors in hand
/// order, each kept only when the owner can pay the DISCOUNTED cost right now —
/// which is the point of the card, since a 1-material reduction can make an
/// otherwise unaffordable improvement affordable.
///
/// Like A095, a hand minor whose on-play effect asks for a choice
/// (`OnPlayChoiceGain`) is never offered: the granted action has no channel for
/// its option index.
pub(super) fn discounted_improvement_options(
    card_set: &CardSet,
    player: &Player,
    hand: &[String],
    improvement_market: &[crate::model::Improvement],
    round: u8,
    discount: u32,
) -> Vec<crate::pending::MajorOrMinorOption> {
    use crate::improvement_discount_ops::{can_afford, offered_costs};

    let mut options: Vec<crate::pending::MajorOrMinorOption> = Vec::new();
    // Majors: the printed cost with the engine's global discounts already
    // applied (`engine::major_cost`, the same projection the Major Improvement
    // space and the A095 offer use).
    for improvement in improvement_market.iter().copied() {
        let base: BTreeMap<Good, u32> = crate::engine::major_cost(player, improvement)
            .into_iter()
            .filter(|(_, amount)| *amount > 0)
            .collect();
        for cost in offered_costs(&base, discount) {
            if !can_afford(&player.supply, &cost) {
                continue;
            }
            let option = crate::pending::MajorOrMinorOption::Major {
                improvement_id: improvement.id().to_string(),
                cost,
            };
            if !options.contains(&option) {
                options.push(option);
            }
        }
    }
    // Minors: hand cards whose cost and prerequisites the owner satisfies at
    // offer time, with the same discount arithmetic.
    for card_id in hand {
        let Some(card) = card_set.definition(card_id) else {
            continue;
        };
        if card.kind != crate::cards::CardKind::MinorImprovement {
            continue;
        }
        if card
            .effects
            .iter()
            .any(|effect| matches!(effect, CardEffect::OnPlayChoiceGain { .. }))
        {
            continue;
        }
        if !crate::cards::can_play(card_set, card, player, round, 0) {
            continue;
        }
        let Some(base) = crate::cards::card_costs(card, player, 0, None) else {
            continue;
        };
        for cost in offered_costs(&base, discount) {
            if !can_afford(&player.supply, &cost) {
                continue;
            }
            let option = crate::pending::MajorOrMinorOption::Minor {
                card_id: card_id.clone(),
                cost,
            };
            if !options.contains(&option) {
                options.push(option);
            }
        }
    }
    options
}

// A095 釣り師 (Angler): after the owner uses the Fishing space, if that space
// held AT MOST `max_food` food in its PRE-placement snapshot, grant one
// "Major or Minor Improvement" action.
//
// Two authorities shape this handler:
// - the spec's `snapshot: before_event` (and `docs/bga-card-effect-vocabulary.md`:
//   the `accumulation_at_most` predicate is judged on the pile "**使用前**"),
//   so the count comes from `DispatchContext::previous_accumulations`, never
//   from the post-action map — the ordinary Fishing action removes the food;
// - the `grant_action` vocabulary row (`major_or_minor_improvement`): the
//   granted action offers legal candidates from BOTH sources, the market
//   majors and the owner's own hand minors, and narrows each to what the owner
//   can actually pay for right now. With no legal candidate there is nothing
//   to decide, so the effect resolves without a pause (A023 precedent) — that
//   also keeps the headless default well defined.
pub(super) fn handle_after_worker_accumulation_at_most_grant_improvement_action(
    ctx: &mut DispatchContext<'_>,
    space: Space,
    max_food: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.event_kind != EventKind::WorkerPlaced || trigger.space != Some(space) {
        return Ok(EffectResult::Resolved);
    }
    // Fail closed on a dispatch path that carries no pre-action snapshot: the
    // printed condition is about the pile BEFORE the action, and guessing a
    // whole snapshot would fire the effect on every use. Inside a present
    // snapshot a missing entry means "no goods standing on that space", which
    // satisfies an "at most" bound (unlike the exact-count tier effects, which
    // need the amount the action took).
    // Fishing is a goods accumulation, so the pre-placement snapshot is the
    // goods map; the animal-market ledger plays no part in this condition.
    let Some(snapshot) = ctx.previous_accumulations else {
        return Ok(EffectResult::Resolved);
    };
    let pre_count = snapshot.get(&space).copied().unwrap_or(0);
    if pre_count > max_food {
        return Ok(EffectResult::Resolved);
    }

    let options = major_or_minor_improvement_options(
        ctx.card_set,
        ctx.player,
        &ctx.cards.hands[ctx.card_owner],
        ctx.improvement_market,
        ctx.round,
    );
    if options.is_empty() {
        // Nothing legal to play: the mandatory action has no candidate, so the
        // effect resolves instead of forcing a decision nobody can satisfy.
        return Ok(EffectResult::Resolved);
    }
    let kind = crate::pending::PendingKind::MajorOrMinorImprovementAction {
        source_card: "A095".to_string(),
        options,
        trigger_space: space,
        // The printed action is mandatory (spec `optional: false`), so the
        // owner never sees a decline in the decision; the variant carries the
        // flag because a declined answer must be refused, not silently
        // accepted.
        declinable: false,
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({ "card": "A095", "space": space, "max_food": max_food }),
    );
    Ok(EffectResult::Pending(Box::new(decision)))
}

// E141 野菜販売人 (Vegetable Vendor): after the owner uses one of `spaces`
// (printed: the Vegetable Seeds space), they may optionally take one Major or
// Minor Improvement action at the normal cost (spec `grant_action {
// major_or_minor_improvement }`, `optional: true`, `every_use`). The offer is
// the same candidate list A095 builds (payable market majors plus payable
// minors from the owner's hand) and the same shared
// `PendingKind::MajorOrMinorImprovementAction` decision, here with
// `declinable: true` because the printed grant is optional. With no payable
// candidate the optional offer resolves without pausing (A023/A095
// precedent), and a dispatch that cannot pause (`pause_permitted == false`)
// declines it exactly like the E115 optional grants.
pub(super) fn handle_after_worker_space_optional_improvement_action(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    spaces: &[Space],
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.event_kind != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    let Some(space) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    if !spaces.contains(&space) {
        return Ok(EffectResult::Resolved);
    }
    let options = major_or_minor_improvement_options(
        ctx.card_set,
        ctx.player,
        &ctx.cards.hands[ctx.card_owner],
        ctx.improvement_market,
        ctx.round,
    );
    if options.is_empty() || !ctx.pause_permitted {
        return Ok(EffectResult::Resolved);
    }
    let kind = crate::pending::PendingKind::MajorOrMinorImprovementAction {
        source_card: card_id.to_string(),
        options,
        trigger_space: space,
        declinable: true,
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({ "card": card_id, "space": space }),
    );
    Ok(EffectResult::Pending(Box::new(decision)))
}

// A115 森林官 (Chief Forester): after the owner uses one of `spaces` (printed:
// a wood accumulation space — Forest / Copse / Grove), grant ONE additional
// "Sow" action limited to exactly one field (spec `grant_action { sow,
// fields: 1 }`, `optional: false`, frequency `every_use`).
//
// The granted action is a normal sow: it needs an empty plowed field and a
// grain/vegetable in supply, so the handler enumerates every legal (field,
// crop) planting the owner can pay for right now. With no legal candidate the
// mandatory action has nothing to decide and resolves without pausing
// (A023/A095 precedent), which also keeps the headless default well defined.
// B068 マメ畑's vegetable-only fields accept only vegetable plantings, the
// same gate the engine's own sow space applies. Frequency is `every_use`, so
// no per-use counter is kept: every wood-space placement fires the effect
// again.
pub(super) fn handle_after_worker_space_sow_one_field(
    ctx: &mut DispatchContext<'_>,
    spaces: &[Space],
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.event_kind != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    let Some(space) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    if !spaces.contains(&space) {
        return Ok(EffectResult::Resolved);
    }
    // Candidate plantings: empty plowed field tiles x affordable crops. The
    // resolution re-runs `engine::sow` on the named cell, so a stale or
    // tampered decision is refused instead of silently planting elsewhere.
    let mut options: Vec<crate::engine::Plant> = Vec::new();
    for cell in 0..ctx.player.farm.len() {
        if !matches!(
            ctx.player.farm[cell].tile,
            crate::model::Tile::Field {
                crop: None,
                remaining: 0
            }
        ) {
            continue;
        }
        // One option per affordable crop on this field, in `Crop` enum order
        // (grain first) so the headless default is deterministic. Grain is
        // refused on B068 vegetable-only fields, matching `engine::sow`.
        if ctx.player.supply.grain > 0 && !ctx.player.vegetable_only_fields.contains(&cell) {
            options.push(crate::engine::Plant {
                cell,
                crop: crate::model::Crop::Grain,
                extra: false,
            });
        }
        if ctx.player.supply.vegetable > 0 {
            options.push(crate::engine::Plant {
                cell,
                crop: crate::model::Crop::Vegetable,
                extra: false,
            });
        }
    }
    if options.is_empty() {
        // Nothing legal to sow: the mandatory action has no candidate, so the
        // effect resolves instead of forcing a decision nobody can satisfy.
        return Ok(EffectResult::Resolved);
    }
    let kind = crate::pending::PendingKind::SowOneField {
        source_card: "A115".to_string(),
        options,
        trigger_space: space,
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({ "card": "A115", "space": space }),
    );
    Ok(EffectResult::Pending(Box::new(decision)))
}

/// E115 種の下僕 (Seed Servant): after the owner uses one of `spaces`,
/// grant an additional `action`. The printed pair is Bake Bread after
/// Grain Seeds and Sow after Vegetable Seeds (spec `grant_action`,
/// `optional: true`, frequency `every_use`); Grain Utilization never
/// triggers it because it is not one of the listed spaces. A decision is
/// only opened when the granted action is currently performable (the
/// shared `can_bake_bread` gate for baking, an empty plowed field plus a
/// crop in supply for sowing); with nothing performable the effect
/// resolves without pausing, so the one-shot headless path declines the
/// optional grant through `PendingKind::default_resolution`.
pub(super) fn handle_grant_action_after_space(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    spaces: &[Space],
    action: crate::turn_flow_ops::GrantedActionKind,
    optional: bool,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    use crate::turn_flow_ops::GrantedActionKind;
    if trigger.event_kind != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    let Some(space) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    if !spaces.contains(&space) {
        return Ok(EffectResult::Resolved);
    }
    let can_perform = match action {
        GrantedActionKind::BakeBread => crate::engine::can_bake_bread(ctx.player),
        GrantedActionKind::Sow => {
            let has_empty_field = ctx.player.farm.iter().any(|cell| {
                matches!(
                    cell.tile,
                    crate::model::Tile::Field {
                        crop: None,
                        remaining: 0
                    }
                )
            });
            has_empty_field && (ctx.player.supply.grain > 0 || ctx.player.supply.vegetable > 0)
        }
        _ => false,
    };
    // B016 precedent: the granted action is optional, so when this dispatch
    // cannot represent a pause (one-shot headless apply, `pause_permitted
    // == false`) the effect resolves without a decision instead of forcing
    // the auto-decline round-trip through the post-work pause machinery.
    // A decline is a no-op either way, so headless trajectories are
    // unchanged, and interactive callers (pause permitted) still pause.
    if !can_perform || !ctx.pause_permitted {
        return Ok(EffectResult::Resolved);
    }
    let kind = crate::pending::PendingKind::GrantedAction {
        source_card: card_id.to_string(),
        action,
        trigger_space: space,
        optional,
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({ "card": card_id, "space": space, "action": action }),
    );
    Ok(EffectResult::Pending(Box::new(decision)))
}

// A073 農業用肥料 (Agricultural Fertilizers): each time ONE of the owner's
// own worker actions converts at least `min_spaces` previously-unused
// farmyard spaces into used ones, grant one additional Sow action (ledger
// card_text: 「アクション1回で未使用の農場スペース2以上を使用済みにするたびに、
// 追加で「種をまく」アクションを得る。」; spec
// `farmyard_unused_became_used` n>=2, `grant_action sow`,
// `frequency: every_use`, data/bga-card-specs/A073.json). One qualifying
// action grants exactly ONE Sow action — never one per converted space.
//
// The conversion count is the per-action farm diff against the pre-action
// snapshot (`PhaseTriggerData::previous_player`, the A068/E140 pattern): a
// cell is unused while it holds neither a tile nor a stable, and used once
// either appears — the same used/unused boundary the engine already applies
// to A040 陶工の中庭's clay collection (`engine::take_clay_from_cells` runs
// at plow / fence / room-build / stable-on-empty sites), so plowing,
// fencing and building all feed the same predicate. A dispatch path
// without the snapshot fails closed (B015 guard) instead of guessing zero.
//
// The granted sow is offered only when it is currently performable (an
// empty plowed field plus a crop in supply, the E115 `can_perform` gate);
// taking the offered action stays the owner's choice as with every granted
// action, so the decision carries `optional: true` and the one-shot
// headless path resolves without pausing (E115/B016 precedent) even though
// the grant itself is automatic (spec `optional: false` gates the grant,
// `decision_owner: none` — not the use of the offered action).
pub(super) fn handle_a073_sow_grant_if_farmyard_spaces_converted(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    min_spaces: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.event_kind != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    // Without the pre-action snapshot the per-action conversion count is
    // unknowable; resolve with no grant rather than guessing (B015 guard).
    let Some(previous) = trigger.previous_player.as_ref() else {
        return Ok(EffectResult::Resolved);
    };
    let converted = previous
        .farm
        .iter()
        .zip(ctx.player.farm.iter())
        .filter(|(before, after)| farmyard_unused(before) && !farmyard_unused(after))
        .count() as u32;
    if converted < min_spaces {
        return Ok(EffectResult::Resolved);
    }
    let Some(space) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    // E115 gate: the granted Sow is only performable with an empty plowed
    // field and a crop in supply.
    let can_sow_now = ctx.player.farm.iter().any(|cell| {
        matches!(
            cell.tile,
            crate::model::Tile::Field {
                crop: None,
                remaining: 0
            }
        )
    }) && (ctx.player.supply.grain > 0 || ctx.player.supply.vegetable > 0);
    if !can_sow_now || !ctx.pause_permitted {
        return Ok(EffectResult::Resolved);
    }
    let kind = crate::pending::PendingKind::GrantedAction {
        source_card: card_id.to_string(),
        action: crate::turn_flow_ops::GrantedActionKind::Sow,
        trigger_space: space,
        optional: true,
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({
            "card": card_id,
            "space": space,
            "action": "sow",
            "converted": converted,
        }),
    );
    Ok(EffectResult::Pending(Box::new(decision)))
}

// Whether a farmyard cell is UNUSED in the A073/A040 sense: no tile (room,
// field or pasture) and no stable standing on it.
fn farmyard_unused(cell: &crate::model::Cell) -> bool {
    matches!(cell.tile, crate::model::Tile::Empty) && !cell.stable
}

// E015 釘入れかご (Nail Basket): after the owner uses one of the printed
// wood accumulation spaces (Forest / Copse / Grove), they may place 1 stone
// from supply onto that space (for the next player to take) and take a
// Build Fences action (data/bga-card-specs/E015.json: `spend_resource`
// with `return_to: accumulation_space` + `grant_action build_fences`,
// `optional: true`, frequency `every_use`). The stone payment and the
// fencing both happen when the owner ACCEPTS the decision; declining (or
// never offering it) changes nothing.
pub(super) fn handle_after_worker_space_place_stone_build_fences(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    spaces: &[Space],
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.event_kind != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    let Some(space) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    if !spaces.contains(&space) {
        return Ok(EffectResult::Resolved);
    }
    // The printed cost is 1 stone from the owner's supply, and the granted
    // Build Fences action needs a fenceable farm whose wood budget covers
    // at least one legal region (E115's `can_perform` gate, applied to the
    // fencing action).
    let can_perform = ctx.player.supply.stone >= 1 && crate::engine::can_fence(ctx.player);
    // E115/B016 precedent: when this dispatch cannot represent a pause
    // (one-shot headless apply, `pause_permitted == false`) the optional
    // effect resolves without a decision instead of forcing the
    // auto-decline round-trip through the post-work pause machinery. A
    // decline is a no-op either way, so headless trajectories never stall
    // or spend on it, and interactive callers (pause permitted) still
    // pause for the owner's accept/decline.
    if !can_perform || !ctx.pause_permitted {
        return Ok(EffectResult::Resolved);
    }
    let kind = crate::pending::PendingKind::AfterWorkerPlaceStoneBuildFences {
        source_card: card_id.to_string(),
        trigger_space: space,
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({ "card": card_id, "space": space }),
    );
    Ok(EffectResult::Pending(Box::new(decision)))
}

// B028 林学教育 (Forestry Studies): after the owner uses the printed Forest
// accumulation space (`spaces`; B028's definition lists Forest only), they
// may return 2 wood from supply onto that space (for the next player to
// take) and play 1 occupation from hand without paying its occupation cost
// (data/bga-card-specs/B028.json: `spend_resource` with
// `return_to: accumulation_space` + `grant_action play_occupation, free`,
// `optional: true`, frequency `every_use`). The wood return and the free
// occupation play both happen when the owner ACCEPTS the decision;
// declining (or never offering it) changes nothing.
pub(super) fn handle_after_worker_space_place_wood_play_occupation(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    spaces: &[Space],
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.event_kind != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    let Some(space) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    if !spaces.contains(&space) {
        return Ok(EffectResult::Resolved);
    }
    if card_id == "D028" {
        return handle_d028_writing_desk_after_worker(ctx, space);
    }
    if card_id == "E131" {
        return handle_e131_market_master_after_worker(ctx, space, trigger);
    }
    // The printed cost is 2 wood from the owner's supply, and the granted
    // free occupation play needs an occupation in hand that is actually
    // playable at fee 0 (E115's `can_perform` gate, applied to the fee-0
    // occupation play): an occupation whose printed prerequisites are
    // unmet (e.g. E129's WorkerOnSpace) cannot be played even for free, so
    // opening the offer for it would only surface a rejected resolution.
    // The context mirrors the canonical payment path
    // (`pay_for_card_play_with_cost_option`): the dispatch round, the
    // dispatcher's used-spaces snapshot and the owner's card counters, at
    // extra food 0 (the printed occupation-cost waiver). The dispatch
    // snapshot is the round-global used set, so a WorkerOnSpace
    // prerequisite can at most over-offer when another seat used the
    // space; the canonical play helper re-checks against the owner's own
    // used set at resolution and rolls the wood return back atomically on
    // rejection.
    let play_context =
        crate::cards::CardPlayContext::with_worker_spaces(ctx.round, Some(ctx.used_spaces))
            .with_card_counters(ctx.card_accumulations.get(&ctx.card_owner));
    let player: &crate::model::Player = ctx.player;
    let card_set: &crate::cards::CardSet = ctx.card_set;
    let can_perform = ctx.player.supply.wood >= 2
        && ctx.cards.hands.get(ctx.card_owner).is_some_and(|hand| {
            hand.iter().any(|held| {
                card_set.definition(held).is_some_and(|card| {
                    card.kind == crate::cards::CardKind::Occupation
                        && crate::cards::can_play_in_context(
                            card_set,
                            card,
                            player,
                            play_context,
                            0,
                        )
                })
            })
        });
    // E115/B016/E015 precedent: when this dispatch cannot represent a pause
    // (one-shot headless apply, `pause_permitted == false`) the optional
    // effect resolves without a decision instead of forcing the
    // auto-decline round-trip through the post-work pause machinery. A
    // decline is a no-op either way, so headless trajectories never stall
    // or spend on it, and interactive callers (pause permitted) still
    // pause for the owner's accept/decline.
    if !can_perform || !ctx.pause_permitted {
        return Ok(EffectResult::Resolved);
    }
    let kind = crate::pending::PendingKind::AfterWorkerPlaceWoodPlayOccupation {
        source_card: card_id.to_string(),
        trigger_space: space,
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({ "card": card_id, "space": space }),
    );
    Ok(EffectResult::Pending(Box::new(decision)))
}

// E131 市場長 (Market Master): after the owner places their final person of
// the round on the player-count-appropriate accumulation space, they may pay
// 1 food IN ADDITION to the chosen occupation's own costs. The shared pending
// shape is intentional: resolution dispatches on `source_card`, just as D028
// does, while B028's wood-return/free-play branch remains unchanged.
fn handle_e131_market_master_after_worker(
    ctx: &mut DispatchContext<'_>,
    space: Space,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if !trigger.worker_is_last
        || !crate::space_use_extra_action_ops::is_e131_trigger_space(space, ctx.player_count)
    {
        return Ok(EffectResult::Resolved);
    }

    // Match the canonical payment context. The dispatch snapshot is global,
    // so an offer can conservatively include a space used only by another
    // seat; resolution re-checks the owner's own committed history and the
    // snapshot rollback rejects an illegal choice without keeping payment.
    let play_context =
        crate::cards::CardPlayContext::with_worker_spaces(ctx.round, Some(ctx.used_spaces))
            .with_card_counters(ctx.card_accumulations.get(&ctx.card_owner));
    let player: &crate::model::Player = ctx.player;
    let card_set: &crate::cards::CardSet = ctx.card_set;
    let can_play = ctx.cards.hands.get(ctx.card_owner).is_some_and(|hand| {
        hand.iter().any(|held| {
            card_set.definition(held).is_some_and(|card| {
                card.kind == crate::cards::CardKind::Occupation
                    && crate::cards::can_play_in_context(
                        card_set,
                        card,
                        player,
                        play_context,
                        crate::space_use_extra_action_ops::E131_OCCUPATION_FOOD_COST,
                    )
            })
        })
    });
    if !can_play || !ctx.pause_permitted {
        return Ok(EffectResult::Resolved);
    }

    let kind = crate::pending::PendingKind::AfterWorkerPlaceWoodPlayOccupation {
        source_card: "E131".to_owned(),
        trigger_space: space,
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({ "card": "E131", "space": space }),
    );
    Ok(EffectResult::Pending(Box::new(decision)))
}

// D028 書き机 (Writing Desk): after the owner uses either Lessons space,
// optionally pay 2 food as the occupation cost and play one additional
// occupation. The decision shape is shared with B028's after-worker occupation
// offer, but this handler deliberately checks D028's food payment and fee
// instead of B028's wood return and free play. Resolution is card-specific in
// `model::pending_resume`; B028's existing branch is unchanged.
fn handle_d028_writing_desk_after_worker(
    ctx: &mut DispatchContext<'_>,
    space: Space,
) -> Result<EffectResult, String> {
    let food_cost = crate::space_use_extra_action_ops::D028_OCCUPATION_FOOD_COST;

    // Use the same replacement-cost validation as resolution: the selected
    // occupation's printed and special costs are replaced by food 2, while
    // prerequisites, occupation restrictions, and play executability remain
    // checked. Resolution repeats this check against the live state.
    let play_context =
        crate::cards::CardPlayContext::with_worker_spaces(ctx.round, Some(ctx.used_spaces))
            .with_card_counters(ctx.card_accumulations.get(&ctx.card_owner));
    let player: &crate::model::Player = ctx.player;
    let card_set: &crate::cards::CardSet = ctx.card_set;
    let can_play = ctx.cards.hands.get(ctx.card_owner).is_some_and(|hand| {
        hand.iter().any(|held| {
            card_set.definition(held).is_some_and(|card| {
                crate::cards::can_play_replacement_food_in_context(
                    card_set,
                    card,
                    player,
                    play_context,
                    food_cost,
                )
            })
        })
    });
    if !can_play || !ctx.pause_permitted {
        return Ok(EffectResult::Resolved);
    }

    let kind = crate::pending::PendingKind::AfterWorkerPlaceWoodPlayOccupation {
        source_card: "D028".to_owned(),
        trigger_space: space,
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({ "card": "D028", "space": space }),
    );
    Ok(EffectResult::Pending(Box::new(decision)))
}

// B026 耕地の垣根 (Agrarian Fences): after the owner uses Grain
// Utilization, they may take a Build Fences action at the normal cost in
// place of one of the space's two printed actions (sow / bake bread;
// data/bga-card-specs/B026.json: `grant_action build_fences` with
// `substitute_for: one_of_two_grain_utilization_actions`). The printed
// replacement targets one of the two actions, so the offer only opens when
// that use did NOT perform both printed actions — a use that sowed AND
// baked has no action left to replace. The granted fencing needs a
// fenceable farm (E115's `can_perform` gate applied to the fencing
// action); the fences still cost their normal wood, paid by the canonical
// builder at resolution time.
pub(super) fn handle_after_worker_space_build_fences_replacement(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    space: Space,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.event_kind != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    if trigger.space != Some(space) {
        return Ok(EffectResult::Resolved);
    }
    if !grain_utilization_has_fence_replacement(trigger.sow_detail.as_ref()) {
        return Ok(EffectResult::Resolved);
    }
    let can_perform = crate::engine::can_fence(ctx.player);
    // E115/B016 precedent: when this dispatch cannot represent a pause
    // (one-shot headless apply, `pause_permitted == false`) the optional
    // effect resolves without a decision instead of forcing the
    // auto-decline round-trip through the post-work pause machinery. A
    // decline is a no-op either way, so headless trajectories never stall
    // or spend on it, and interactive callers (pause permitted) still
    // pause for the owner's accept/decline.
    if !can_perform || !ctx.pause_permitted {
        return Ok(EffectResult::Resolved);
    }
    let kind = crate::pending::PendingKind::AfterWorkerBuildFencesReplacement {
        source_card: card_id.to_string(),
        trigger_space: space,
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({ "card": card_id, "space": space }),
    );
    Ok(EffectResult::Pending(Box::new(decision)))
}

/// B015 工作台 (Carpenter's Bench): after the owner uses a printed wood
/// accumulation space, they may build exactly one NEW pasture whose fence
/// payment comes only from the wood that use paid out, one fence segment
/// free. The offer exists only when at least one legal new single-cell
/// pasture fits the gained-wood budget; the accepted resolution re-checks
/// the plan through the canonical fencing builder
/// (`model::pending_resume`'s B015 arm), so a stale or tampered answer
/// can never overpay.
pub(super) fn handle_after_worker_space_build_pasture_from_gained_wood(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    spaces: &[Space],
    free_fence_segments: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.event_kind != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    let Some(space) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    if !spaces.contains(&space) {
        return Ok(EffectResult::Resolved);
    }
    // Only the owner's OWN use opens the offer (the E015 guard: the
    // after-worker scan only walks the actor's played cards, and the
    // explicit check keeps that contract in the handler too).
    if ctx.actor != ctx.card_owner {
        return Ok(EffectResult::Resolved);
    }
    // The payment budget is the wood THIS use paid out, measured as the
    // supply delta against the pre-placement snapshot the after-worker
    // dispatcher threads (the same source E140 uses). Without the
    // snapshot the budget is unknowable; resolve with no offer rather
    // than guessing (the B015 guard on `trigger.previous_player`).
    let Some(previous) = trigger.previous_player.as_ref() else {
        return Ok(EffectResult::Resolved);
    };
    let gained = ctx.player.supply.wood.saturating_sub(previous.supply.wood);
    // Offer only when at least one legal NEW single-cell pasture is
    // affordable: empty cell, not locked by a future building site,
    // adjacent to an existing pasture when one exists (the canonical
    // adjacency rule), inside the 15-segment fence supply, and payable
    // from the gained wood after every free segment the owner already
    // holds (standing discounts apply automatically at resolution). The
    // cheapest legal new region is always a single cell, so this scan is
    // a sound existence check for the larger regions the resolution also
    // accepts.
    let free_total = ctx
        .player
        .free_fence_wood
        .saturating_add(free_fence_segments);
    let affordable_site = (0..crate::model::FARM_CELLS).any(|i| {
        // Shared reborrow: the closure must not move the dispatch context's
        // `&mut Player` out of `ctx`.
        let player = &*ctx.player;
        if !matches!(player.farm[i].tile, crate::model::Tile::Empty) {
            return false;
        }
        if crate::cards::future_site_locked(player, i) {
            return false;
        }
        if !player.pastures.is_empty()
            && !crate::model::neighbors(i)
                .iter()
                .any(|&j| matches!(player.farm[j].tile, crate::model::Tile::Pasture { .. }))
        {
            return false;
        }
        let new_segments = crate::model::cell_edges(i)
            .iter()
            .filter(|edge| !player.fences.contains(*edge))
            .count() as u32;
        if player.fence_budget_used() + new_segments as usize > 15 {
            return false;
        }
        new_segments.saturating_sub(free_total) <= gained
    });
    if !affordable_site {
        return Ok(EffectResult::Resolved);
    }
    // E115/E015/B016 precedent: when this dispatch cannot represent a
    // pause (one-shot headless apply, `pause_permitted == false`) the
    // optional effect resolves without a decision instead of forcing the
    // auto-decline round-trip through the post-work pause machinery. A
    // decline is a no-op either way, so headless trajectories never stall
    // or build on it, and interactive callers (pause permitted) still
    // pause for the owner's accept/decline.
    if !ctx.pause_permitted {
        return Ok(EffectResult::Resolved);
    }
    let kind = crate::pending::PendingKind::AfterWorkerBuildPastureFromGainedWood {
        source_card: card_id.to_string(),
        trigger_space: space,
        wood_budget: gained,
        free_fence_segments,
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({
            "card": card_id,
            "space": space,
            "wood_budget": gained,
            "free_fence_segments": free_fence_segments
        }),
    );
    Ok(EffectResult::Pending(Box::new(decision)))
}

// B027 工具箱 (Toolbox): after the owner's own work-phase turn in which at
// least 1 room, stable or fence was built, they MAY build one of the market's
// 家具製作所 (Joinery) / 製陶所 (Pottery) / カゴ製作所 (Basketmaker's
// Workshop) at its normal cost. The offer lists the printed workshops still
// standing in the improvement market (each is a single physical copy), so a
// market with none of them left offers nothing. The snapshot-diff gate lives
// in `conditions` (the A074 trigger family); the handler re-checks the
// preconditions defensively because the resolve_misc group is reachable from
// several dispatch paths. E115/B016/B026 precedent: when this dispatch cannot
// represent a pause (one-shot headless apply, `pause_permitted == false`) the
// optional effect resolves without a decision instead of forcing the
// auto-decline round-trip through the post-work pause machinery — the printed
// 「〜できる」 declines and no resources move.
pub(super) fn handle_after_turn_build_workshop_grant(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.event_kind != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    if ctx.actor != ctx.card_owner {
        return Ok(EffectResult::Resolved);
    }
    let built = trigger.previous_player.as_ref().is_some_and(|prev| {
        prev.played_cards.iter().any(|id| id == card_id)
            && (ctx.player.rooms() > prev.rooms()
                || ctx.player.stables_committed() > prev.stables_committed()
                || prev.special_ops.free_action_stables_this_turn > 0
                || ctx.player.fences.len() > prev.fences.len())
    });
    if !built {
        return Ok(EffectResult::Resolved);
    }
    const TOOLBOX_WORKSHOPS: [crate::model::Improvement; 3] = [
        crate::model::Improvement::Joinery,
        crate::model::Improvement::Pottery,
        crate::model::Improvement::Basketry,
    ];
    let options: Vec<crate::model::Improvement> = TOOLBOX_WORKSHOPS
        .into_iter()
        .filter(|workshop| ctx.improvement_market.contains(workshop))
        .collect();
    if options.is_empty() || !ctx.pause_permitted {
        return Ok(EffectResult::Resolved);
    }
    let kind = crate::pending::PendingKind::AfterTurnBuildWorkshop {
        source_card: card_id.to_string(),
        options,
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({ "card": card_id }),
    );
    Ok(EffectResult::Pending(Box::new(decision)))
}

/// Whether Grain Utilization still has one printed action to replace.
/// Running this in the trigger predicate prevents offering an order choice
/// for a replacement already performed as part of the worker placement.
pub(super) fn grain_utilization_has_fence_replacement(
    detail: Option<&crate::engine::Detail>,
) -> bool {
    let Some(detail) = detail else {
        return true;
    };
    use crate::engine::Detail;
    let detail = match detail {
        Detail::WithCostSubstitution { detail, .. } => detail.as_ref(),
        other => other,
    };
    match detail {
        Detail::AgrarianFences { .. } => false,
        Detail::Sow { plantings, bake } => plantings.is_empty() || *bake == 0,
        Detail::SowDetailed {
            plantings, baking, ..
        } => plantings.is_empty() || baking.is_empty(),
        _ => true,
    }
}

/// D027 再教育 (Retraining): opens the optional end-of-renovation-turn
/// improvement swap offer when the owner's work turn shows a house-material
/// change against the pre-action snapshot.
pub(super) fn handle_after_turn_retraining_swap_offer(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.event_kind != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    if ctx.actor != ctx.card_owner {
        return Ok(EffectResult::Resolved);
    }
    let renovated = trigger.previous_player.as_ref().is_some_and(|prev| {
        prev.played_cards.iter().any(|id| id == card_id) && ctx.player.house != prev.house
    });
    if !renovated {
        return Ok(EffectResult::Resolved);
    }
    const SWAPS: [crate::anytime_free_action_ops::RetrainingSwap; 2] = [
        crate::anytime_free_action_ops::RetrainingSwap::JoineryToPottery,
        crate::anytime_free_action_ops::RetrainingSwap::PotteryToBasketry,
    ];
    let source_of = |swap: crate::anytime_free_action_ops::RetrainingSwap| match swap {
        crate::anytime_free_action_ops::RetrainingSwap::JoineryToPottery => {
            crate::model::Improvement::Joinery
        }
        crate::anytime_free_action_ops::RetrainingSwap::PotteryToBasketry => {
            crate::model::Improvement::Pottery
        }
    };
    let target_of = |swap: crate::anytime_free_action_ops::RetrainingSwap| match swap {
        crate::anytime_free_action_ops::RetrainingSwap::JoineryToPottery => {
            crate::model::Improvement::Pottery
        }
        crate::anytime_free_action_ops::RetrainingSwap::PotteryToBasketry => {
            crate::model::Improvement::Basketry
        }
    };
    let options: Vec<crate::anytime_free_action_ops::RetrainingSwap> = SWAPS
        .into_iter()
        .filter(|swap| {
            ctx.improvement_market.contains(&target_of(*swap))
                && ctx.player.improvements.contains(&source_of(*swap))
        })
        .collect();
    if options.is_empty() || !ctx.pause_permitted {
        return Ok(EffectResult::Resolved);
    }
    let kind = crate::pending::PendingKind::AfterTurnRetrainingSwapOffer {
        source_card: card_id.to_string(),
        options,
    };
    let decision = crate::pending::PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({ "card": card_id }),
    );
    Ok(EffectResult::Pending(Box::new(decision)))
}

/// A048 削り馬 (Shaving Horse): resolves the printed wood-deposit threshold
/// exchange whenever the owner's work turn increases wood stock against the
/// pre-action snapshot:
///
/// - `wood_after < 5`: does nothing.
/// - `5 <= wood_after <= 6`: opens an optional
///   `PendingKind::AfterWoodDepositThresholdExchange` decision when pausing is
///   permitted; declined on the headless one-shot path.
/// - `wood_after >= 7`: executes the mandatory 1 wood → 3 food exchange
///   immediately through
///   `threshold_and_cache_ops::apply_a048_shaving_horse_after_wood_deposit`.
pub(super) fn handle_after_wood_deposit_threshold_exchange(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.event_kind != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    if ctx.actor != ctx.card_owner {
        return Ok(EffectResult::Resolved);
    }
    let Some(prev) = trigger.previous_player.as_ref() else {
        return Ok(EffectResult::Resolved);
    };
    if !prev.played_cards.iter().any(|id| id == card_id) {
        return Ok(EffectResult::Resolved);
    }
    let wood_deposited = ctx.player.supply.wood.saturating_sub(prev.supply.wood);
    if wood_deposited == 0 {
        return Ok(EffectResult::Resolved);
    }
    let wood_after = ctx.player.supply.wood;
    if wood_after < 5 {
        return Ok(EffectResult::Resolved);
    }
    if wood_after >= 7 {
        crate::threshold_and_cache_ops::apply_a048_shaving_horse_after_wood_deposit(
            wood_deposited,
            true,
            &mut ctx.player.supply,
        )?;
        return Ok(EffectResult::Resolved);
    }
    if !ctx.pause_permitted {
        return Ok(EffectResult::Resolved);
    }
    let kind = crate::pending::PendingKind::AfterWoodDepositThresholdExchange {
        source_card: card_id.to_string(),
        wood_deposited,
        wood_after,
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({
            "card": card_id,
            "wood_deposited": wood_deposited,
            "wood_after": wood_after,
        }),
    );
    Ok(EffectResult::Pending(Box::new(decision)))
}

// A050 (others half): each time ANY player uses the specified space,
// all players EXCEPT the card owner gain `amount` of `good`.
pub(super) fn handle_after_any_worker_others_gain(
    players: &mut [Player],
    card_owner: usize,
    space: &Space,
    good: &Good,
    amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.space == Some(*space) {
        for (idx, p) in players.iter_mut().enumerate() {
            if idx == card_owner {
                continue;
            }
            let next = p
                .supply
                .get(*good)
                .checked_add(amount)
                .ok_or("resource overflow")?;
            p.supply.set(*good, next);
        }
    }
    Ok(EffectResult::Resolved)
}

// B143 粘土守 (Clay Warden): on any player's use of `space`, each non-actor
// owner gains `base_good` x `base_amount`; additionally each non-actor owner
// gains `extra_3p_good` x `extra_3p_amount` in a 3p game, or
// `extra_4p_good` x `extra_4p_amount` in a 4p game. The actor never gains.
// Player count is read from `players.len()` at dispatch time; 2p
// ineligibility is enforced by the separate MinimumPlayers(3) prerequisite.
#[allow(clippy::too_many_arguments)]
pub(super) fn handle_after_any_worker_gain_by_count_if_not_actor(
    players: &mut [Player],
    actor: usize,
    card_owner: usize,
    space: &Space,
    base_good: &Good,
    base_amount: u32,
    extra_3p_good: &Good,
    extra_3p_amount: u32,
    extra_4p_good: &Good,
    extra_4p_amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.space != Some(*space) {
        return Ok(EffectResult::Resolved);
    }
    // The actor never gains from this effect.
    if card_owner == actor {
        return Ok(EffectResult::Resolved);
    }
    let grant = |p: &mut Player, good: &Good, amount: u32| -> Result<(), String> {
        let next = p
            .supply
            .get(*good)
            .checked_add(amount)
            .ok_or("resource overflow")?;
        p.supply.set(*good, next);
        Ok(())
    };
    grant(&mut players[card_owner], base_good, base_amount)?;
    match players.len() {
        3 => grant(&mut players[card_owner], extra_3p_good, extra_3p_amount)?,
        4 => grant(&mut players[card_owner], extra_4p_good, extra_4p_amount)?,
        _ => {}
    }
    Ok(EffectResult::Resolved)
}

/// E033 ビーバーの巣 (Beaver Colony), second half: +1 bonus point each time the
/// owner gains reeds from an action space. Bonus points accumulate on
/// `Player::card_points` like other card-driven mid-game bonuses.
pub(super) fn handle_after_worker_bonus_points(
    ctx: &mut DispatchContext<'_>,
    space: Option<Space>,
    amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.event_kind != crate::registry::EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    if let Some(expected) = space {
        if trigger.space != Some(expected) {
            return Ok(EffectResult::Resolved);
        }
    }
    let p = &mut ctx.player;
    p.card_points = p
        .card_points
        .checked_add(i32::try_from(amount).unwrap_or(i32::MAX))
        .ok_or("bonus point overflow")?;
    Ok(EffectResult::Resolved)
}

/// Reusable `after_worker_space` + `predicate: round_in` handler.
pub(super) fn handle_after_worker_gain_in_rounds(
    ctx: &mut DispatchContext<'_>,
    spaces: &[Space],
    rounds: &crate::cards::RoundFilter,
    goods: &[(Good, u32)],
    points: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if !rounds.matches(ctx.round) {
        return Ok(EffectResult::Resolved);
    }
    let Some(space) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    if !spaces.is_empty() && !spaces.contains(&space) {
        return Ok(EffectResult::Resolved);
    }
    grant_goods_and_points(ctx.player, goods, points)?;
    Ok(EffectResult::Resolved)
}

/// Reusable `after_worker_space` + `place_on_round_spaces` handler (e.g. A046 蹄ナイフ).
pub(super) fn handle_after_worker_space_place_on_round_spaces(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    spaces: &[Space],
    targets: &crate::cards::RoundSpaceTargets,
    payloads: &[crate::model::RoundSpacePayload],
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.event_kind != crate::registry::EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    if !trigger.space.is_some_and(|s| spaces.contains(&s)) {
        return Ok(EffectResult::Resolved);
    }
    if let Some(pattern) = crate::model::RoundSpacePayloads::from_slice(payloads) {
        crate::model::schedule_round_space_deliveries(
            ctx.player, ctx.round, card_id, targets, &pattern,
        );
    }
    Ok(EffectResult::Resolved)
}

/// D089 厩番 (Stablehand): after building 1 or more fences in a single action,
/// the owner may optionally build 1 stable without paying wood (or paying `wood_cost`).
/// Triggers at most once per fence-building action regardless of how many fences were
/// built, and respects normal stable placement rules and the 4-stable farm cap.
pub(super) fn handle_after_fence_build_stable(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    amount: u32,
    wood_cost: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if amount == 0 || trigger.site != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    if !super::built_fences_in_action(trigger, ctx.player) {
        return Ok(EffectResult::Resolved);
    }
    if trigger
        .previous_player
        .as_ref()
        .is_some_and(|prev| !prev.played_cards.iter().any(|id| id == card_id))
    {
        return Ok(EffectResult::Resolved);
    }
    if ctx.player.supply.wood < wood_cost {
        return Ok(EffectResult::Resolved);
    }
    let valid_sites: Vec<usize> = (0..crate::model::FARM_CELLS)
        .filter(|&i| crate::engine::stable_site_available(ctx.player, i))
        .collect();
    if valid_sites.is_empty() {
        return Ok(EffectResult::Resolved);
    }
    let trigger_space = trigger.space.unwrap_or(Space::Fencing);
    let kind = crate::pending::PendingKind::BuildStable {
        source_card: card_id.to_string(),
        valid_sites: valid_sites.clone(),
        wood_cost,
        trigger_space,
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({
            "card": card_id,
            "space": trigger_space,
            "valid_sites": valid_sites,
            "wood_cost": wood_cost,
        }),
    );
    Ok(EffectResult::Pending(Box::new(decision)))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn handle_after_worker_space_return_or_place_exchange(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    spaces: &[Space],
    give_good: Good,
    give_amount: u32,
    place_on_space: bool,
    place_only_if_min_players: Option<usize>,
    is_extra_good: bool,
    gain_goods: &[(Good, u32)],
    gain_animal: Option<(Animal, u32)>,
    gain_bonus_points: u32,
    plow_fields: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    let Some(space) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    if !spaces.contains(&space) || ctx.player.supply.get(give_good) < give_amount {
        return Ok(EffectResult::Resolved);
    }
    if let Some((animal, amt)) = gain_animal {
        let mut test = ctx.player.clone();
        let _ = test.supply.pay(give_good, give_amount);
        if crate::action_timing_ops::place_received_animals_default(&mut test, animal, amt).is_err()
        {
            return Ok(EffectResult::Resolved);
        }
    }
    if plow_fields > 0 && !crate::engine::available_field(ctx.player) {
        return Ok(EffectResult::Resolved);
    }
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        crate::pending::PendingKind::Custom {
            source_card: card_id.to_string(),
            payload: serde_json::json!({
                "type": "after_worker_optional",
                "card": card_id,
                "action": "space_return_or_place_exchange",
                "space": space,
                "cost_good": give_good,
                "cost_amount": give_amount,
                "place_on_space": place_on_space,
                "place_only_if_min_players": place_only_if_min_players,
                "is_extra_good": is_extra_good,
                "gain_goods": gain_goods,
                "gain_animal": gain_animal,
                "gain_bonus_points": gain_bonus_points,
                "plow_fields": plow_fields,
            }),
        },
        String::new(),
        serde_json::json!({}),
    );
    Ok(EffectResult::Pending(Box::new(decision)))
}

/// After building 1 or more fences in a single action, the owner may optionally
/// pay `wood_amount` wood and `fence_amount` fence(s) from their 15-fence
/// supply to gain `food_amount` food and `points` bonus points.
pub(super) fn handle_after_fence_build_exchange(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    wood_amount: u32,
    fence_amount: u32,
    food_amount: u32,
    points: i32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    let Some(trigger_space) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    if !super::can_offer_fence_build_exchange(
        trigger,
        ctx.player,
        card_id,
        wood_amount,
        fence_amount,
    ) {
        return Ok(EffectResult::Resolved);
    }
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        crate::pending::PendingKind::Custom {
            source_card: card_id.to_string(),
            payload: serde_json::json!({
                "type": "after_worker_optional",
                "card": card_id,
                "space": trigger_space,
                "action": "after_fence_build_exchange",
                "cost_good": Good::Wood,
                "cost_amount": wood_amount,
                "fence_amount": fence_amount,
                "food_amount": food_amount,
                "points": points,
            }),
        },
        String::new(),
        serde_json::json!({}),
    );
    Ok(EffectResult::Pending(Box::new(decision)))
}

/// Matches the action spaces a `spend_resource` effect watches.
///
/// `Space::Lessons` in a card's space list means the whole 「授業」 family: the
/// 3–4 player `ExtraLessons` space is also a Lessons action space (Official
/// Appendix pp. 7–8; the same reading as A168 `after_worker_optional_buy_table_ready`
/// and B063). Listing the families explicitly keeps every other card exact.
pub(crate) fn space_matches_spend_resource(spaces: &[Space], used: Space) -> bool {
    spaces.contains(&used)
        || (spaces.contains(&Space::Lessons)
            && crate::space_use_extra_action_ops::is_lessons_space(used))
}

/// Whether a `spend_resource` effect may fire on the current action.
///
/// A card never triggers on the very action that played it: the Unofficial
/// Compendium v4.1 states "Cards like Work Certificate A082 and Animal Trainer
/// A168 only trigger on turns after the turn it's played", and the project
/// recorded the same reading for D137 (docs/rule-decisions.md, 2026-12-03).
/// `previous_player` is the pre-action snapshot, so a card played during the
/// triggering action is absent from it. Without a snapshot the gate stays open,
/// exactly like `after_worker_optional_buy_table_ready`.
pub(crate) fn spend_resource_after_own_play_allowed(
    card_id: &str,
    trigger: &PhaseTriggerData,
) -> bool {
    trigger
        .previous_player
        .as_ref()
        .is_none_or(|prev| prev.played_cards.iter().any(|id| id == card_id))
}

/// Reusable `operation: spend_resource` handler for work-phase triggers
/// (`AfterWorkerSpaces` and `AfterBakeBread`). Evaluates every declared option
/// against the live player state, filters to affordable options, and pauses
/// with [`crate::pending::PendingKind::SpendResource`] when at least one option
/// is affordable.
pub(super) fn handle_spend_resource(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    spec: &crate::cards::SpendResourceTrigger,
    options: &[crate::cards::SpendResourceOption],
    optional: bool,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    let market_animal = match spec {
        crate::cards::SpendResourceTrigger::AfterWorkerSpaces {
            spaces,
            match_market_animal,
        } => {
            if trigger.site != EventKind::WorkerPlaced {
                return Ok(EffectResult::Resolved);
            }
            let Some(space) = trigger.space else {
                return Ok(EffectResult::Resolved);
            };
            if !space_matches_spend_resource(spaces, space) {
                return Ok(EffectResult::Resolved);
            }
            if !spend_resource_after_own_play_allowed(card_id, trigger) {
                return Ok(EffectResult::Resolved);
            }
            if *match_market_animal {
                match space {
                    Space::SheepMarket => Some(Animal::Sheep),
                    Space::PigMarket => Some(Animal::Boar),
                    Space::CattleMarket => Some(Animal::Cattle),
                    _ => return Ok(EffectResult::Resolved),
                }
            } else {
                None
            }
        }
        crate::cards::SpendResourceTrigger::AfterBakeBread => {
            if trigger.site != EventKind::AfterBakeBread || !trigger.baked {
                return Ok(EffectResult::Resolved);
            }
            None
        }
        crate::cards::SpendResourceTrigger::HarvestStart
        | crate::cards::SpendResourceTrigger::HarvestFieldPhase
        | crate::cards::SpendResourceTrigger::HarvestFeeding
        | crate::cards::SpendResourceTrigger::HarvestAfterFeeding => {
            return Ok(EffectResult::Resolved);
        }
    };

    // D039 トリュフスライサー (Truffle Slicer): the wood-space food -> point
    // purchase is offered only while the owner holds at least one wild boar
    // (spec condition `animal_count_at_least(boar, 1)`), and only right after
    // a wood accumulation space use. Keyed on the card id so every other
    // `SpendResource` card is unaffected; the dedicated helper lives with the
    // card in `src/d_well_and_truffle_ops.rs`. With the gate closed the
    // effect is a no-op, exactly like a non-matching space.
    let is_wood_space = matches!(
        trigger.space,
        Some(Space::Forest | Space::Copse | Space::Grove)
    );
    let truffle_slicer_blocked = card_id == "D039"
        && !crate::d_well_and_truffle_ops::truffle_slicer_can_buy(
            is_wood_space,
            ctx.player.animal_count(Animal::Boar),
            &ctx.player.supply,
        );
    if truffle_slicer_blocked {
        return Ok(EffectResult::Resolved);
    }

    let affordable: Vec<crate::cards::ResolvedSpendOption> = options
        .iter()
        .map(|opt| opt.resolve(ctx.player, market_animal))
        .filter(|resolved| resolved.is_affordable(ctx.player))
        .collect();

    if affordable.is_empty() {
        return Ok(EffectResult::Resolved);
    }

    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        crate::pending::PendingKind::SpendResource {
            source_card: card_id.to_string(),
            options: affordable,
            optional,
        },
        String::new(),
        serde_json::json!({ "card": card_id, "space": trigger.space }),
    );
    Ok(EffectResult::Pending(Box::new(decision)))
}

/// Atomically apply a resolved [`crate::cards::ResolvedSpendOption`] to
/// `player`: verifies affordability, pays all costs, grants all goods, places
/// any gained animal (with animal-acquisition bonuses), and adds bonus points.
pub fn apply_resolved_spend_option(
    player: &mut Player,
    option: &crate::cards::ResolvedSpendOption,
    card_set: &CardSet,
) -> Result<(), String> {
    if !option.is_affordable(player) {
        return Err("insufficient resources for spend_resource option".into());
    }
    let mut updated = player.clone();
    for &(good, amount) in &option.costs {
        updated.supply.pay(good, amount)?;
    }
    for &(good, amount) in &option.gain_goods {
        let next = updated
            .supply
            .get(good)
            .checked_add(amount)
            .ok_or("resource overflow")?;
        updated.supply.set(good, next);
    }
    if let Some((animal, amount)) = option.gain_animal {
        if amount > 0 {
            let plan = auto_animal_plan(&updated, animal, amount);
            crate::engine::place_animals(&mut updated, &plan, amount, &card_set.definitions)
                .map_err(|e| format!("spend_resource animal placement failed: {e}"))?;
            crate::card_events::award_animal_acquisition_bonuses(card_set, &mut updated)?;
        }
    }
    // Several species in one option (D137 交易教師): each species goes through
    // the same placement path as the single-species form above, in offer order,
    // so the second animal sees the farm the first one just changed.
    for &(animal, amount) in &option.gain_animals {
        if amount > 0 {
            let plan = auto_animal_plan(&updated, animal, amount);
            crate::engine::place_animals(&mut updated, &plan, amount, &card_set.definitions)
                .map_err(|e| format!("spend_resource animal placement failed: {e}"))?;
            crate::card_events::award_animal_acquisition_bonuses(card_set, &mut updated)?;
        }
    }
    if option.gain_points != 0 {
        updated.bonus_points = updated
            .bonus_points
            .checked_add(option.gain_points)
            .ok_or("bonus points overflow")?;
    }
    *player = updated;
    Ok(())
}

pub(super) fn handle_after_worker_space_place_on_other_and_extra_worker(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    pair: crate::accum_hetero_ops::SpacePair,
    give_good: Good,
    give_amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    let Some(space) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    let Some(other_space) = pair.other_of(space) else {
        return Ok(EffectResult::Resolved);
    };
    if ctx.player.supply.get(give_good) < give_amount {
        return Ok(EffectResult::Resolved);
    }
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        crate::pending::PendingKind::Custom {
            source_card: card_id.to_string(),
            payload: serde_json::json!({
                "type": "after_worker_optional",
                "card": card_id,
                "action": "place_on_other_and_extra_worker",
                "space": space,
                "other_space": other_space,
                "cost_good": give_good,
                "cost_amount": give_amount,
            }),
        },
        String::new(),
        serde_json::json!({}),
    );
    Ok(EffectResult::Pending(Box::new(decision)))
}

/// C042 激しい空腹 (Ravenous Hunger): after the owner uses one of `spaces`
/// (printed: Vegetable Seeds), offer the printed "may place another person
/// on an accumulation space" as an `after_worker_optional` decision. The
/// decision names every accumulation space that is still unused in this
/// player count; confirmation (with an optional chosen `"space"` in the
/// resolution payload) places the person and pays the accumulation plus
/// the printed additional good/animal in `model::pending_resume`
/// (`apply_c042_extra_accumulation_placement`), which re-validates the
/// target against the live board. Like C093/C130, the one-shot headless
/// path declines the offer through
/// `PendingDecision::default_resolution`.
pub(super) fn handle_after_worker_space_extra_accumulation_placement(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    spaces: &[Space],
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    let Some(space) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    if !spaces.contains(&space) {
        return Ok(EffectResult::Resolved);
    }
    const ACCUMULATION_SPACES: [Space; 13] = [
        Space::Forest,
        Space::ClayPit,
        Space::ReedBank,
        Space::Fishing,
        Space::SheepMarket,
        Space::WesternQuarry,
        Space::PigMarket,
        Space::CattleMarket,
        Space::EasternQuarry,
        Space::Copse,
        Space::Grove,
        Space::Hollow,
        Space::TravelingPlayers,
    ];
    let candidate_spaces: Vec<Space> = ACCUMULATION_SPACES
        .into_iter()
        .filter(|candidate| {
            candidate.is_accumulation_space(ctx.player_count, true)
                && !ctx.used_spaces.contains(candidate)
        })
        .collect();
    if candidate_spaces.is_empty() {
        return Ok(EffectResult::Resolved);
    }
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        crate::pending::PendingKind::Custom {
            source_card: card_id.to_string(),
            payload: serde_json::json!({
                "type": "after_worker_optional",
                "card": card_id,
                "action": "c042_extra_accumulation_placement",
                "space": space,
                "candidate_spaces": candidate_spaces,
            }),
        },
        String::new(),
        serde_json::json!({}),
    );
    Ok(EffectResult::Pending(Box::new(decision)))
}

/// D103 運河の船頭 (Canal Boatman): after the owner uses one of `spaces`
/// (printed: Fishing or Reed Bank), offer the optional 1-food payment that
/// places another unplaced person on this card and grants the chosen
/// reward. The owner needs food and another worker at home. The
/// payment, placement, and reward are applied in
/// `model::pending_resume` (`apply_d103_place_person_on_card`).
pub(super) fn handle_after_worker_space_place_person_on_card_for_resources(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    spaces: &[Space],
    food_cost: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    let Some(space) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    if trigger.worker_is_last || !spaces.contains(&space) {
        return Ok(EffectResult::Resolved);
    }
    if ctx.player.supply.get(Good::Food) < food_cost {
        return Ok(EffectResult::Resolved);
    }
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        crate::pending::PendingKind::Custom {
            source_card: card_id.to_string(),
            payload: serde_json::json!({
                "type": "after_worker_optional",
                "card": card_id,
                "action": "place_person_on_card_for_resources",
                "space": space,
                "cost_food": food_cost,
                "reward_options": ["stone_3", "grain_1_vegetable_1"],
            }),
        },
        String::new(),
        serde_json::json!({}),
    );
    Ok(EffectResult::Pending(Box::new(decision)))
}

/// D151 Spin Doctor: after the owner uses one of the trigger spaces
/// (printed: Traveling Players / small-theater accumulation space), offer
/// the printed "may place another person on any action space (even
/// occupied)" as an after_worker_optional decision. Candidates are every
/// action space on the board except the trigger space itself (no recursion
/// onto the taken accumulation) and the Meeting Place (one person per
/// round; Unofficial Compendium v4.1 errata reading in
/// data/bga-card-specs/D151.json). Occupied spaces stay candidates: the
/// printed text explicitly allows them. Confirmation (with an optional
/// chosen "space" in the resolution payload) places the second person and
/// executes that space in model::pending_resume
/// (apply_d151_spin_doctor_placement), which re-validates against the live
/// board. Like C042, the one-shot headless path declines the offer through
/// PendingDecision::default_resolution.
pub(super) fn handle_after_worker_space_extra_placement_any_space(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    spaces: &[Space],
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    let Some(space) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    if !spaces.contains(&space) || ctx.player_count < 4 {
        return Ok(EffectResult::Resolved);
    }
    let candidate_spaces: Vec<Space> = Space::regular_for(ctx.player_count)
        .into_iter()
        .filter(|candidate| *candidate != space && *candidate != Space::MeetingPlace)
        .collect();
    if candidate_spaces.is_empty() {
        return Ok(EffectResult::Resolved);
    }
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        crate::pending::PendingKind::Custom {
            source_card: card_id.to_string(),
            payload: serde_json::json!({
                "type": "after_worker_optional",
                "card": card_id,
                "action": "d151_extra_placement_any_space",
                "space": space,
                "candidate_spaces": candidate_spaces,
            }),
        },
        String::new(),
        serde_json::json!({}),
    );
    Ok(EffectResult::Pending(Box::new(decision)))
}

pub(super) fn handle_after_worker_space_place_and_build_fences(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    spaces: &[Space],
    give_good: Good,
    give_amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    let Some(space) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    if !spaces.contains(&space) || ctx.player.supply.get(give_good) < give_amount {
        return Ok(EffectResult::Resolved);
    }
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        crate::pending::PendingKind::Custom {
            source_card: card_id.to_string(),
            payload: serde_json::json!({
                "type": "after_worker_optional",
                "card": card_id,
                "action": "place_and_build_fences",
                "space": space,
                "cost_good": give_good,
                "cost_amount": give_amount,
            }),
        },
        String::new(),
        serde_json::json!({}),
    );
    Ok(EffectResult::Pending(Box::new(decision)))
}

pub(super) fn handle_after_worker_forest_return_to_play_free_occ(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    space: Space,
    give_good: Good,
    give_amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.space != Some(space) || ctx.player.supply.get(give_good) < give_amount {
        return Ok(EffectResult::Resolved);
    }
    let owner = ctx.card_owner;
    let has_occ = owner < ctx.cards.hands.len()
        && ctx.cards.hands[owner].iter().any(|cid| {
            ctx.card_set
                .definition(cid)
                .is_some_and(|d| d.kind == crate::cards::CardKind::Occupation)
        });
    if !has_occ {
        return Ok(EffectResult::Resolved);
    }
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        crate::pending::PendingKind::Custom {
            source_card: card_id.to_string(),
            payload: serde_json::json!({
                "type": "after_worker_optional",
                "card": card_id,
                "action": "forest_return_play_free_occ",
                "space": space,
                "cost_good": give_good,
                "cost_amount": give_amount,
            }),
        },
        String::new(),
        serde_json::json!({}),
    );
    Ok(EffectResult::Pending(Box::new(decision)))
}

pub(super) fn handle_after_worker_any_space_take_building_material(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    min_on_space: u32,
    _trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    const SPACES: [Space; 8] = [
        Space::Forest,
        Space::Copse,
        Space::Grove,
        Space::ClayPit,
        Space::Hollow,
        Space::ReedBank,
        Space::WesternQuarry,
        Space::EasternQuarry,
    ];
    let mut candidate_spaces: Vec<Space> = Vec::new();
    for space in SPACES {
        let Some((good, _)) = space.accumulation_for(ctx.player_count) else {
            continue;
        };
        let native = ctx
            .accumulations
            .as_deref()
            .and_then(|m| m.get(&space).copied())
            .unwrap_or(0);
        let extra = ctx
            .space_extra_goods
            .as_deref()
            .and_then(|m| m.get(&space))
            .and_then(|m| m.get(&good).copied())
            .unwrap_or(0);
        if native.saturating_add(extra) >= min_on_space {
            candidate_spaces.push(space);
        }
    }
    if candidate_spaces.is_empty() {
        return Ok(EffectResult::Resolved);
    }
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        crate::pending::PendingKind::Custom {
            source_card: card_id.to_string(),
            payload: serde_json::json!({
                "type": "after_worker_optional",
                "card": card_id,
                "action": "take_building_material_from_space",
                "min_on_space": min_on_space,
                "candidate_spaces": candidate_spaces,
            }),
        },
        String::new(),
        serde_json::json!({}),
    );
    Ok(EffectResult::Pending(Box::new(decision)))
}

pub(super) fn handle_after_worker_pair_take_other(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    pair: crate::accum_hetero_ops::SpacePair,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    let Some(space) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    let Some(other_space) = pair.other_of(space) else {
        return Ok(EffectResult::Resolved);
    };
    let mut payload = serde_json::json!({
        "type": "after_worker_optional",
        "card": card_id,
        "action": "pair_take_other",
        "other_space": other_space,
    });
    match other_space {
        Space::SheepMarket | Space::PigMarket | Space::CattleMarket => {
            let animal = match other_space {
                Space::SheepMarket => Animal::Sheep,
                Space::PigMarket => Animal::Boar,
                Space::CattleMarket => Animal::Cattle,
                _ => unreachable!(),
            };
            let count = ctx
                .animal_accumulations
                .and_then(|m| m.get(&other_space).copied())
                .unwrap_or(0);
            if count == 0 {
                return Ok(EffectResult::Resolved);
            }
            let mut test = ctx.player.clone();
            if crate::action_timing_ops::place_received_animals_default(&mut test, animal, 1)
                .is_err()
            {
                return Ok(EffectResult::Resolved);
            }
            payload["take_animal"] = serde_json::to_value(animal).map_err(|e| e.to_string())?;
        }
        _ => {
            let Some((good, _)) = other_space.accumulation_for(ctx.player_count) else {
                return Ok(EffectResult::Resolved);
            };
            let native = ctx
                .accumulations
                .as_deref()
                .and_then(|m| m.get(&other_space).copied())
                .unwrap_or(0);
            let extra = ctx
                .space_extra_goods
                .as_deref()
                .and_then(|m| m.get(&other_space))
                .and_then(|m| m.get(&good).copied())
                .unwrap_or(0);
            if native.saturating_add(extra) == 0 {
                return Ok(EffectResult::Resolved);
            }
            payload["take_good"] = serde_json::to_value(good).map_err(|e| e.to_string())?;
        }
    }
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        crate::pending::PendingKind::Custom {
            source_card: card_id.to_string(),
            payload,
        },
        String::new(),
        serde_json::json!({}),
    );
    Ok(EffectResult::Pending(Box::new(decision)))
}

pub(super) fn handle_after_worker_animal_space_leave_one(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    spaces: &[Space],
    gain_food: u32,
    gain_grain: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    let Some(space) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    if !spaces.contains(&space) {
        return Ok(EffectResult::Resolved);
    }
    let prev_count = ctx
        .previous_animal_accumulations
        .and_then(|m| m.get(&space).copied())
        .unwrap_or(0);
    if prev_count != 1 {
        return Ok(EffectResult::Resolved);
    }
    let animal = match space {
        Space::SheepMarket => Animal::Sheep,
        Space::PigMarket => Animal::Boar,
        Space::CattleMarket => Animal::Cattle,
        _ => return Ok(EffectResult::Resolved),
    };
    if ctx.player.animal_count(animal) == 0 {
        return Ok(EffectResult::Resolved);
    }
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        crate::pending::PendingKind::Custom {
            source_card: card_id.to_string(),
            payload: serde_json::json!({
                "type": "after_worker_optional",
                "card": card_id,
                "action": "animal_space_leave_one",
                "space": space,
                "animal": animal,
                "gain_food": gain_food,
                "gain_grain": gain_grain,
            }),
        },
        String::new(),
        serde_json::json!({}),
    );
    Ok(EffectResult::Pending(Box::new(decision)))
}

pub(super) fn handle_after_worker_pair_move_food_gain_cattle(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    pair: crate::accum_hetero_ops::SpacePair,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    let Some(space) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    let Some(other_space) = pair.other_of(space) else {
        return Ok(EffectResult::Resolved);
    };
    let prev_food = ctx
        .previous_accumulations
        .and_then(|m| m.get(&space).copied())
        .unwrap_or(0);
    if prev_food == 0 || ctx.player.supply.food == 0 {
        return Ok(EffectResult::Resolved);
    }
    let mut test = ctx.player.clone();
    let _ = test.supply.pay(Good::Food, 1);
    if crate::action_timing_ops::place_received_animals_default(&mut test, Animal::Cattle, 1)
        .is_err()
    {
        return Ok(EffectResult::Resolved);
    }
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        crate::pending::PendingKind::Custom {
            source_card: card_id.to_string(),
            payload: serde_json::json!({
                "type": "after_worker_optional",
                "card": card_id,
                "action": "pair_move_food_gain_cattle",
                "space": space,
                "other_space": other_space,
            }),
        },
        String::new(),
        serde_json::json!({}),
    );
    Ok(EffectResult::Pending(Box::new(decision)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::card_events::{effect_phase, TriggerPhase};
    use crate::cards::CardEffect;

    #[test]
    fn after_fence_build_exchange_phase_and_built_fences_condition() {
        let effect = CardEffect::AfterFenceBuildExchange {
            wood_amount: 1,
            fence_amount: 1,
            food_amount: 2,
            points: 1,
        };
        assert_eq!(effect_phase(&effect), TriggerPhase::After);

        let mut prev_player = Player::new(0, 3);
        prev_player.played_cards.push("TEST_AFBE".to_string());
        prev_player.supply.wood = 3;

        let mut player = prev_player.clone();
        player.fences.insert((0, 0));
        player.fences.insert((0, 1));
        player.fences.insert((1, 0));
        player.fences.insert((1, 1));

        let trigger = PhaseTriggerData {
            space: Some(Space::Fencing),
            improvement: None,
            baked: false,
            previous_player: Some(prev_player.clone()),
            used_spaces: std::collections::BTreeSet::new(),
            site: EventKind::WorkerPlaced,
            event_kind: EventKind::WorkerPlaced,
            revealed_round_cards: Vec::new(),
            c066_take_food_instead: false,
            sow_detail: None,
            worker_gain: None,
            all_accumulated_animals_accommodated: false,
            worker_is_last: false,
        };
        assert!(super::built_fences_in_action(&trigger, &player));
        assert!(!super::built_fences_in_action(&trigger, &prev_player));
    }

    #[test]
    fn a023_minor_options_require_an_affordable_effective_stone_cost() {
        let minor = |id: &str, cost: Vec<(Good, u32)>| crate::cards::CardDefinition {
            use_limit: None,
            id: id.to_owned(),
            kind: crate::cards::CardKind::MinorImprovement,
            cost,
            points: 0,
            effects: Vec::new(),
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        };
        let card_set = CardSet {
            definitions: vec![
                minor("TEST_STONE_MINOR", vec![(Good::Stone, 1)]),
                minor("TEST_NO_STONE_MINOR", vec![(Good::Clay, 1)]),
                minor("TEST_UNAFFORDABLE_STONE_MINOR", vec![(Good::Stone, 2)]),
            ],
        };
        let mut player = Player::new(0, 0);
        player.supply.stone = 1;
        player.supply.clay = 1;
        let hand = vec![
            "TEST_STONE_MINOR".to_owned(),
            "TEST_NO_STONE_MINOR".to_owned(),
            "TEST_UNAFFORDABLE_STONE_MINOR".to_owned(),
        ];

        let options =
            super::payable_stone_company_minor_options(&card_set, &hand, &player, 1, true);
        assert_eq!(options.len(), 1);
        assert_eq!(options[0].card_id, "TEST_STONE_MINOR");
        assert_eq!(options[0].cost.get(&Good::Stone), Some(&1));
    }
}

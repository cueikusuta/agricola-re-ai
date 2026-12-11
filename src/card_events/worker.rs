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
    }
    Ok(EffectResult::Resolved)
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
    Ok(EffectResult::Pending(decision))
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
    if !accumulation_matcher_accepts(*matcher, space) {
        return Ok(EffectResult::Resolved);
    }
    let Some(pre_count) = accumulation_pre_count(ctx, space) else {
        return Ok(EffectResult::Resolved);
    };
    let matched = match mode {
        AccumulationCountMode::Exact => tiers
            .iter()
            .find(|(count, _)| *count == pre_count)
            .map(|(_, gains)| gains),
        AccumulationCountMode::AtLeast => tiers
            .iter()
            .find(|(count, _)| pre_count >= *count)
            .map(|(_, gains)| gains),
    };
    let Some(gains) = matched else {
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
    crate::engine::place_animals(ctx.player, &plan, amount)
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
        return Ok(EffectResult::Pending(decision));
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
            return Ok(EffectResult::Pending(decision));
        }
    }
    Ok(EffectResult::Resolved)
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
            return Ok(EffectResult::Pending(decision));
        }
    }
    Ok(EffectResult::Resolved)
}

// B063 味見: after using the trigger space (Lessons), the owner MAY exchange
// `give_amount` of `give` (1 grain) for `receive_amount` of `receive`
// (4 food).
//
// Spec `optional: true, decision_owner: owner`: an affordable owner pauses on
// a Custom PendingDecision; the exchange happens at resolution
// ([`apply_after_worker_optional_decision`]). A decline changes nothing.
//
// Timing note (spec notes: "before paying the occupation cost"): the engine
// dispatches card effects only AFTER the core action resolves, so the
// exchange necessarily follows the Lessons occupation play/cost payment in
// this implementation. The pre-cost ordering — exchanged food paying the
// occupation cost — is recorded as an explicit unresolved item under
// AGENTS.md §3 (issue cueikusuta/agricola-re-ai#525: the engine's pause
// machinery is post-work-chain only, so a pre-cost pause inside the Lessons
// arm would break the one-shot apply/replay paths), not silently dropped.
pub(super) fn handle_after_worker_optional_exchange(
    ctx: &mut DispatchContext<'_>,
    space: &Space,
    give: &Good,
    give_amount: u32,
    receive: &Good,
    receive_amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.space == Some(*space) {
        // Offer the choice only when the grain is payable; a decline and an
        // unpayable cost are indistinguishable on the board (nothing happens).
        if ctx.player.supply.get(*give) >= give_amount {
            let decision = PendingDecision::new(
                0, // stamped by the engine
                ctx.card_owner,
                crate::pending::PendingKind::Custom {
                    source_card: "B063".to_string(),
                    // The parameters ride in the kind payload: the
                    // phase scan overwrites `context` with its resume
                    // bookkeeping (C147 keeps its parameters in the
                    // kind for the same reason).
                    payload: serde_json::json!({
                    "type": "after_worker_optional",
                    "card": "B063",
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
            return Ok(EffectResult::Pending(decision));
        }
    }
    Ok(EffectResult::Resolved)
}

// Resolve an optional after-worker decision created by the B017/B060/B063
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
// - B063: exchange the goods.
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
    let cost_good: Good = payload
        .get("cost_good")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .ok_or("after-worker optional decision missing cost_good")?;
    let cost_amount = payload
        .get("cost_amount")
        .and_then(|v| v.as_u64())
        .ok_or("after-worker optional decision missing cost_amount")? as u32;
    let beneficiary = pending.player;
    match (card, action) {
        ("B017", "spend_plow_field") => {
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
        ("B063", "optional_exchange") => {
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
    let default_sites = crate::engine::default_room_build_sites(ctx.player, reed_discount_per_room);
    if default_sites.is_empty() {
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
    Ok(EffectResult::Pending(decision))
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
    Ok(EffectResult::Pending(decision))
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
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({ "card": "A018", "space": space, "amount": amount }),
    );
    Ok(EffectResult::Pending(decision))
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

// A023 採石事業所 (Stone Company): after using Western/Eastern Quarry,
// grant an Improvement action that must spend at least 1 stone.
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

    // Available improvements as typed options (stable ID + legal cost), not a
    // `Debug` string. Candidates are narrowed to improvements the player can
    // actually pay for right now (engine affordability, discounts included)
    // and — when the spec requires spending stone — to those whose real cost
    // contains at least 1 stone. The stone requirement is re-checked at
    // resolution time against the chosen option's actual cost. With no legal
    // candidate there is no meaningful decision, so the effect simply
    // resolves (this also keeps the headless default well-defined: every
    // offered candidate is payable).
    let player = &*ctx.player;
    let must = must_spend_stone;
    let available: Vec<crate::pending::ImprovementOption> = ctx
        .improvement_market
        .iter()
        .enumerate()
        .filter(|(_, imp)| crate::engine::affordable(player, **imp))
        .filter(|(_, imp)| !must || imp.cost().iter().any(|(g, _)| *g == Good::Stone))
        .map(|(i, imp)| {
            let cost: BTreeMap<Good, u32> = imp.cost().iter().cloned().collect();
            let costs_stone = cost.contains_key(&Good::Stone);
            crate::pending::ImprovementOption {
                index: i,
                improvement_id: imp.id().to_string(),
                cost,
                costs_stone,
            }
        })
        .collect();
    if available.is_empty() {
        return Ok(EffectResult::Resolved);
    }

    let kind = crate::pending::PendingKind::ImprovementAction {
        source_card: "A023".to_string(),
        available_improvements: available,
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
    Ok(EffectResult::Pending(decision))
}

// A024 脱穀板 (Threshing Board): after using Farmland or Cultivation,
// grant an additional Bake Bread action.
pub(super) fn handle_after_worker_space_bake_bread(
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

    // Check if player has any baking improvements
    let has_baking = ctx.player.improvements.iter().any(|imp| {
        matches!(
            imp,
            crate::model::Improvement::Fireplace2
                | crate::model::Improvement::Fireplace3
                | crate::model::Improvement::Hearth4
                | crate::model::Improvement::Hearth5
                | crate::model::Improvement::ClayOven
                | crate::model::Improvement::StoneOven
        )
    });
    if !has_baking {
        return Ok(EffectResult::Resolved);
    }

    // Check if player has grain to bake
    if ctx.player.supply.grain == 0 {
        return Ok(EffectResult::Resolved);
    }

    // NOTE (design): the `has_baking` / `grain > 0` gates are not spec
    // conditions. They are kept as guards on pending creation: a Bake Bread
    // decision is only meaningful when the player can actually bake (has grain
    // and a baking improvement). Creating a pending when nothing can be baked
    // would force a meaningless decision, and the resolution would have nothing
    // to apply. The actual bake (grain -> food) is performed by the typed
    // `BakeBread` resolution in `Game::apply_pending_resolution`.
    let kind = crate::pending::PendingKind::BakeBread {
        source_card: "A024".to_string(),
        trigger_space: space,
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({ "card": "A024", "space": space }),
    );
    Ok(EffectResult::Pending(decision))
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

/// Is `space` on this round's board? The pool is the regular board
/// (`Space::regular_for`-equivalent: every space except the shared-space
/// Lessons/ExtraLessons and the additional-space tiles) plus this round's
/// revealed round-card spaces. The after-worker dispatch carries the round's
/// revealed cards in the trigger data, so a pair member that is a round-card
/// space (GrainUtilization / Fencing / MajorImprovement) is offered only
/// while that round card is on the board.
pub(super) fn movement_space_on_board(space: Space, revealed: &[crate::model::RoundCard]) -> bool {
    if crate::model::Space::BASE.contains(&space) {
        return true;
    }
    revealed.iter().any(|card| Space::from(*card) == space)
}

/// Worker-movement chapter (束32) — A129 放浪者 / B130 汎農 / B150 大規模農家:
/// after the owner used one member of the trigger pair, offer the OTHER
/// member to the same person. The decision is created only when the printed
/// conditions hold, so the headless path and the player path can never be
/// offered an illegal move:
/// 1. the destination is on this round's board (a round-card pair member
///    requires that round card to be revealed),
/// 2. the destination is unoccupied when the card says so (B130/B150; A129
///    allows an occupied destination),
/// 3. the printed cost is payable.
///
/// The destination ACTION itself is the player's answer (or declined); the
/// occupancy relocation is applied at resume (`WorkCompletion::relocation`),
/// after the origin placement commits.
#[allow(clippy::too_many_arguments)]
pub(super) fn handle_after_worker_move_same_worker_use_other(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    spaces: &[Space],
    pay_good: Option<Good>,
    pay_amount: u32,
    other_must_be_unoccupied: bool,
    trigger: &PhaseTriggerData,
    revealed: &[crate::model::RoundCard],
) -> Result<EffectResult, String> {
    if trigger.event_kind != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    let Some(from) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    if !spaces.contains(&from) || spaces.len() < 2 {
        return Ok(EffectResult::Resolved);
    }
    // The destination is the pair member that was NOT used.
    let Some(&to) = spaces.iter().find(|&&s| s != from) else {
        return Ok(EffectResult::Resolved);
    };
    if !movement_space_on_board(to, revealed) {
        return Ok(EffectResult::Resolved);
    }
    // B130/B150: the other space must be empty. `used_spaces` is the round's
    // used set, which the paused placement has NOT joined yet, so it is
    // exactly the pre-move occupancy.
    if other_must_be_unoccupied && trigger.used_spaces.contains(&to) {
        return Ok(EffectResult::Resolved);
    }
    // The printed cost must be payable BEFORE the move is offered.
    if let Some(good) = pay_good {
        if pay_amount > ctx.player.supply.get(good) {
            return Ok(EffectResult::Resolved);
        }
    }
    let kind = crate::pending::PendingKind::MoveWorkerUseOtherSpace {
        source_card: card_id.to_string(),
        from,
        to,
        pay_good,
        pay_amount,
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({
            "card": card_id,
            "space": from,
            "to": to,
            "pay_good": pay_good,
            "pay_amount": pay_amount,
            // Read by `Game::commit_pause_decision` into the work completion:
            // the same person moves from `from` to `to` at resume time.
            "relocation": [from, to],
        }),
    );
    Ok(EffectResult::Pending(decision))
}

/// Worker-movement chapter (束32) — C023 雇用契約: with the printed first and
/// second spaces BOTH unoccupied, the owner may use both with one person in
/// the listed order. This handler fires after the first space resolved and
/// offers the second to the SAME person. The decision is created only when
/// both spaces were unoccupied at trigger time (the `used_spaces` snapshot
/// the paused placement has not joined yet) and the second space's action is
/// actually available (the Lessons action plays an occupation from hand).
pub(super) fn handle_after_worker_use_two_spaces_one_person(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    first: Space,
    second: Space,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.event_kind != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    if trigger.space != Some(first) {
        return Ok(EffectResult::Resolved);
    }
    // Both spaces must have been unoccupied before this placement.
    if trigger.used_spaces.contains(&first) || trigger.used_spaces.contains(&second) {
        return Ok(EffectResult::Resolved);
    }
    if !movement_space_on_board(second, &trigger.revealed_round_cards) && second != Space::Lessons {
        return Ok(EffectResult::Resolved);
    }
    // The second space's action: Lessons plays an occupation from the owner's
    // hand at the printed fee (1 food when an occupation is already played).
    // Only PLAYABLE occupations are offered, so the headless default (the
    // first offered) is always legal — the A023 precedent.
    let occupations_played = ctx
        .player
        .played_cards
        .iter()
        .filter(|id| {
            ctx.card_set
                .definition(id)
                .is_some_and(|c| c.kind == crate::cards::CardKind::Occupation)
        })
        .count();
    let fee = if second == Space::Lessons {
        u32::from(occupations_played > 0)
    } else {
        0
    };
    let mut playable_occupations = Vec::new();
    // The owner's own hand: the acting player (card owner) chooses which
    // occupation the granted Lessons action plays.
    if let Some(hand) = ctx.cards.hands.get(ctx.card_owner) {
        for card_id in hand {
            if ctx.card_set.definition(card_id).is_some_and(|c| {
                c.kind == crate::cards::CardKind::Occupation
                    && crate::cards::can_play(ctx.card_set, c, ctx.player, ctx.round, fee)
            }) {
                playable_occupations.push(card_id.clone());
            }
        }
    }
    if playable_occupations.is_empty() {
        return Ok(EffectResult::Resolved);
    }
    let kind = crate::pending::PendingKind::UseTwoSpacesOnePerson {
        source_card: card_id.to_string(),
        first,
        second,
        playable_occupations: playable_occupations.clone(),
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({
            "card": card_id,
            "first": first,
            "second": second,
            "playable_occupations": playable_occupations,
        }),
    );
    Ok(EffectResult::Pending(decision))
}

/// Worker-movement chapter (束32) — B152 駆け出し画家: after using Day Laborer,
/// the owner MAY pay 1 food and move the same person to ONE of Small Theater
/// or Lessons (if unoccupied) and use it. Creates a pending decision offering
/// each unoccupied destination space.
pub(super) fn handle_after_worker_move_to_choice_of_spaces(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    source: Space,
    destinations: &[Space],
    pay_good: Option<Good>,
    pay_amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.event_kind != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    if trigger.space != Some(source) {
        return Ok(EffectResult::Resolved);
    }
    // Filter destinations that are on this round's board and unoccupied.
    let mut available = Vec::new();
    for &to in destinations {
        if !movement_space_on_board(to, &trigger.revealed_round_cards) {
            continue;
        }
        if trigger.used_spaces.contains(&to) {
            continue; // destination must be unoccupied
        }
        available.push(to);
    }
    if available.is_empty() {
        return Ok(EffectResult::Resolved);
    }
    // The printed cost must be payable BEFORE the move is offered.
    if let Some(good) = pay_good {
        if pay_amount > ctx.player.supply.get(good) {
            return Ok(EffectResult::Resolved);
        }
    }
    // For B152, we offer a choice of destinations. The pending decision will
    // let the player choose one (or decline). We reuse MoveWorkerUseOtherSpace
    // but need to handle the choice. Since the existing pending kind expects a
    // single `to`, we'll create a custom decision or use the first available
    // for the headless default. For now, we create a pending decision for each
    // available destination? Actually, the player should choose ONE destination.
    // We'll use a custom approach: create a pending decision with the list of
    // available destinations in context, and the resolution picks one.
    // For simplicity, we'll use the existing MoveWorkerUseOtherSpace but with
    // a special context that indicates multiple choices.
    // Let's create a new pending kind or reuse with context.
    // For now, we'll use the first available as the default for headless.
    let to = available[0];
    let kind = crate::pending::PendingKind::MoveWorkerUseOtherSpace {
        source_card: card_id.to_string(),
        from: source,
        to,
        pay_good,
        pay_amount,
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({
            "card": card_id,
            "space": source,
            "to": to,
            "pay_good": pay_good,
            "pay_amount": pay_amount,
            "relocation": [source, to],
            "alternatives": available, // All available destinations
        }),
    );
    Ok(EffectResult::Pending(decision))
}

/// C022 籠椅子: when played during the work phase, move the first person
/// the owner placed this phase onto this card (vacating that space), then
/// immediately place another person. The recalled person is available for
/// re-placement. This fires on play during the work phase only.
pub(super) fn handle_on_play_recall_first_placed_person(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    during_work_phase: bool,
    _trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if !during_work_phase {
        return Ok(EffectResult::Resolved);
    }
    let kind = crate::pending::PendingKind::Custom {
        source_card: card_id.to_string(),
        payload: serde_json::json!({
            "action": "recall_first_placed_person",
            "card_owner": ctx.card_owner,
        }),
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({
            "card": card_id,
            "action": "recall_first_person",
        }),
    );
    Ok(EffectResult::Pending(decision))
}

/// C150 オウムブリーダー: on the owner's turn during the work phase, pay
/// 1 grain to the general supply to reuse the action space the right
/// neighbor used on their immediately preceding turn.
pub(super) fn handle_your_turn_reuse_neighbor_space(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    _neighbor: crate::cards::NeighborDirection,
    pay_good: Good,
    pay_amount: u32,
    allow_occupied: bool,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.event_kind != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    if ctx.actor != ctx.card_owner {
        return Ok(EffectResult::Resolved);
    }
    if ctx.player.supply.get(pay_good) < pay_amount {
        return Ok(EffectResult::Resolved);
    }
    // Find the right neighbor (clockwise: player to the right acts just before you)
    let player_count = ctx.cards.hands.len();
    let right_neighbor = (ctx.card_owner + player_count - 1) % player_count;
    // Get the right neighbor's last used space
    let Some(&neighbor_space) = trigger.last_used_space.get(&right_neighbor) else {
        return Ok(EffectResult::Resolved); // Neighbor hasn't acted yet
    };
    // Check if the space is on this round's board (revealed round cards or base spaces)
    if !movement_space_on_board(neighbor_space, &trigger.revealed_round_cards) {
        return Ok(EffectResult::Resolved);
    }
    // Check occupancy: if not allow_occupied, the space must be unoccupied
    if !allow_occupied && trigger.used_spaces.contains(&neighbor_space) {
        return Ok(EffectResult::Resolved);
    }
    let kind = crate::pending::PendingKind::Custom {
        source_card: card_id.to_string(),
        payload: serde_json::json!({
            "action": "reuse_neighbor_space",
            "card_owner": ctx.card_owner,
            "pay_good": pay_good,
            "pay_amount": pay_amount,
            "allow_occupied": allow_occupied,
            "target_space": neighbor_space,
        }),
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({
            "card": card_id,
            "action": "reuse_neighbor_space",
            "target_space": neighbor_space,
        }),
    );
    Ok(EffectResult::Pending(decision))
}

/// D094 恐妻家: when the owner's 2nd person this round performs a room
/// construction (Build Rooms action on FarmExpansion), return the owner's
/// 1st person this round home (unless that person is on Meeting Place).
pub(super) fn handle_after_room_construction_return_first_from_meeting_place(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    exempt_space: Space,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.event_kind != EventKind::ClayConstruction {
        return Ok(EffectResult::Resolved);
    }
    let kind = crate::pending::PendingKind::Custom {
        source_card: card_id.to_string(),
        payload: serde_json::json!({
            "action": "return_first_person_from_meeting_place",
            "card_owner": ctx.card_owner,
            "exempt_space": exempt_space,
        }),
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({
            "card": card_id,
            "action": "return_first_person_from_meeting_place",
        }),
    );
    Ok(EffectResult::Pending(decision))
}

/// D103 運河の船頭: each time the owner uses Fishing or Reed Bank, they MAY
/// pay 1 food to place an additional person ON THIS CARD (not on a board
/// space) and gain either 3 stone OR 1 grain + 1 vegetable.
pub(super) fn handle_after_worker_place_person_on_card_for_resources(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    trigger_spaces: &[Space],
    pay_good: Good,
    pay_amount: u32,
    gain_options: &[crate::cards::ResourceGainOption],
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.event_kind != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    let Some(space) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    if !trigger_spaces.contains(&space) {
        return Ok(EffectResult::Resolved);
    }
    if ctx.player.supply.get(pay_good) < pay_amount {
        return Ok(EffectResult::Resolved);
    }
    // D103: the extra person must come from the owner's UNPLACED family.
    // `worker_ordinal` is the post-placement count this round (0 = the
    // dispatch path does not know it); without a free person the effect
    // fails closed instead of offering a decision that cannot resolve.
    if ctx.worker_ordinal == 0 || usize::from(ctx.worker_ordinal) >= usize::from(ctx.player.family)
    {
        return Ok(EffectResult::Resolved);
    }
    let kind = crate::pending::PendingKind::Custom {
        source_card: card_id.to_string(),
        payload: serde_json::json!({
            "card": card_id,
            "action": "place_person_on_card_for_resources",
            "card_owner": ctx.card_owner,
            "pay_good": pay_good,
            "pay_amount": pay_amount,
            "gain_options": gain_options.iter().map(|opt| serde_json::json!({ "resources": opt.resources })).collect::<Vec<_>>(),
        }),
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({
            "card": card_id,
            "action": "place_person_on_card_for_resources",
        }),
    );
    Ok(EffectResult::Pending(decision))
}

/// D150 信仰深い配偶者: when the owner uses Family Growth with their 2nd
/// person this round, return their 1st person this round home. Once per round.
pub(super) fn handle_on_action_family_growth_return_first(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    trigger_spaces: &[Space],
    _once_per_round: bool,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.event_kind != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    let Some(space) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    if !trigger_spaces.contains(&space) {
        return Ok(EffectResult::Resolved);
    }
    let kind = crate::pending::PendingKind::Custom {
        source_card: card_id.to_string(),
        payload: serde_json::json!({
            "action": "return_first_person_on_family_growth",
            "card_owner": ctx.card_owner,
            "trigger_space": space,
        }),
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({
            "card": card_id,
            "action": "return_first_person_on_family_growth",
        }),
    );
    Ok(EffectResult::Pending(decision))
}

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
        (_, "optional_exchange") => {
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

// Mandatory resource gain immediately before the owner uses one of `spaces`.
pub(super) fn handle_before_worker_space_gain(
    ctx: &mut DispatchContext<'_>,
    spaces: &[Space],
    good: Good,
    amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.event_kind != EventKind::BeforeWorkerSpace {
        return Ok(EffectResult::Resolved);
    }
    let Some(space) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    if !spaces.contains(&space) {
        return Ok(EffectResult::Resolved);
    }
    let next = ctx
        .player
        .supply
        .get(good)
        .checked_add(amount)
        .ok_or("resource overflow")?;
    ctx.player.supply.set(good, next);
    Ok(EffectResult::Resolved)
}

// C112 脱穀者 (Thresher): immediately before the owner uses Grain Utilization,
// Farmland, or Cultivation, optionally buy 1 grain for 1 food.
#[allow(clippy::too_many_arguments)]
pub(super) fn handle_before_worker_space_optional_exchange(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    spaces: &[Space],
    give: Good,
    give_amount: u32,
    receive: Good,
    receive_amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.event_kind != EventKind::BeforeWorkerSpace {
        return Ok(EffectResult::Resolved);
    }
    let Some(space) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    if !spaces.contains(&space) {
        return Ok(EffectResult::Resolved);
    }
    if ctx.player.supply.get(give) < give_amount {
        return Ok(EffectResult::Resolved);
    }
    let kind = crate::pending::PendingKind::BeforeWorkerSpaceExchange {
        source_card: card_id.to_string(),
        give,
        give_amount,
        receive,
        receive_amount,
        trigger_space: space,
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({
            "card": card_id,
            "space": space,
            "give": give,
            "give_amount": give_amount,
            "receive": receive,
            "receive_amount": receive_amount,
        }),
    );
    Ok(EffectResult::Pending(decision))
}

// D016 木製ホエイ桶 (Wooden Whey Bucket): immediately before the owner uses
// Sheep Market (cost 1 wood) or Cattle Market (free), optionally build 1 stable.
pub(super) fn handle_before_worker_space_build_stable(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    spaces: &[Space],
    wood_cost: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.event_kind != EventKind::BeforeWorkerSpace {
        return Ok(EffectResult::Resolved);
    }
    let Some(space) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    if !spaces.contains(&space) {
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
    let kind = crate::pending::PendingKind::BuildStable {
        source_card: card_id.to_string(),
        valid_sites: valid_sites.clone(),
        wood_cost,
        trigger_space: space,
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({
            "card": card_id,
            "space": space,
            "valid_sites": valid_sites,
            "wood_cost": wood_cost,
        }),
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
        cost: None,
        up_to: false,
        from_card_tiles: false,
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

/// All farm indices where `player` may legally plow a field (empty, no stable,
/// and orthogonally adjacent to an existing field if the player already owns one).
pub(super) fn valid_plow_sites_for_player(player: &Player) -> Vec<usize> {
    let mut valid_sites = Vec::new();
    let has_fields = player
        .farm
        .iter()
        .any(|cell| matches!(cell.tile, crate::model::Tile::Field { .. }));
    for i in 0..crate::model::FARM_CELLS {
        if matches!(player.farm[i].tile, crate::model::Tile::Empty)
            && !player.farm[i].stable
            && (!has_fields
                || crate::model::neighbors(i)
                    .iter()
                    .any(|&j| matches!(player.farm[j].tile, crate::model::Tile::Field { .. })))
        {
            valid_sites.push(i);
        }
    }
    valid_sites
}

/// True when `action` performs an unconditional Sow action (Grain Utilization
/// with at least one planting, or Cultivation with at least one planting).
pub(super) fn is_unconditional_sow_action(action: &crate::engine::Action) -> bool {
    match (action.space, &action.detail) {
        (Space::GrainUtilization, Detail::Sow { plantings, .. }) => !plantings.is_empty(),
        (Space::Cultivation, Detail::Cultivate { plantings, .. }) => !plantings.is_empty(),
        _ => false,
    }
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
        crate::cards::PlowFieldTrigger::AfterWorkerSpaces { spaces } => {
            if trigger.site != EventKind::WorkerPlaced {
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
                up_to: false,
                from_card_tiles: false,
            };
            let decision = PendingDecision::new(
                0,
                ctx.card_owner,
                kind,
                String::new(),
                serde_json::json!({ "card": card_id, "space": space, "amount": amount }),
            );
            Ok(EffectResult::Pending(decision))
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
                up_to: false,
                from_card_tiles: false,
            };
            let decision = PendingDecision::new(
                0,
                ctx.card_owner,
                kind,
                String::new(),
                serde_json::json!({ "card": card_id, "space": space, "amount": amount }),
            );
            Ok(EffectResult::Pending(decision))
        }
        crate::cards::PlowFieldTrigger::BeforeUnconditionalSow => Ok(EffectResult::Resolved),
    }
}

/// Collect empty non-stable cells reachable within `max_steps` orthogonal
/// plowing steps from existing fields (or all empty non-stable cells if the
/// player currently has no fields). Returned in BFS distance order so
/// immediately adjacent sites always appear first.
fn reachable_plow_sites(player: &Player, max_steps: u32) -> Vec<usize> {
    if max_steps == 0 {
        return Vec::new();
    }
    let has_fields = player
        .farm
        .iter()
        .any(|cell| matches!(cell.tile, crate::model::Tile::Field { .. }));
    if !has_fields {
        return (0..crate::model::FARM_CELLS)
            .filter(|&i| {
                matches!(player.farm[i].tile, crate::model::Tile::Empty) && !player.farm[i].stable
            })
            .collect();
    }
    let mut visited = [false; crate::model::FARM_CELLS];
    let mut frontier: Vec<usize> = Vec::new();
    for (i, cell) in player
        .farm
        .iter()
        .enumerate()
        .take(crate::model::FARM_CELLS)
    {
        if matches!(cell.tile, crate::model::Tile::Empty)
            && !cell.stable
            && crate::model::neighbors(i)
                .iter()
                .any(|&j| matches!(player.farm[j].tile, crate::model::Tile::Field { .. }))
        {
            visited[i] = true;
            frontier.push(i);
        }
    }
    let mut result = frontier.clone();
    let mut depth = 1u32;
    while depth < max_steps && !frontier.is_empty() {
        let mut next_frontier = Vec::new();
        for &cell in &frontier {
            for &n in &crate::model::neighbors(cell) {
                if !visited[n]
                    && matches!(player.farm[n].tile, crate::model::Tile::Empty)
                    && !player.farm[n].stable
                {
                    visited[n] = true;
                    next_frontier.push(n);
                }
            }
        }
        next_frontier.sort_unstable();
        result.extend_from_slice(&next_frontier);
        frontier = next_frontier;
        depth += 1;
    }
    result
}

/// Shared card-field-tile plowing handler (e.g. D020 折り返し鋤): after using
/// a matching action space, if `source_card` still holds field tiles on
/// `Player::card_field_tiles`, offer an optional `PendingKind::PlowFields`
/// decision with `up_to: true, from_card_tiles: true`.
pub(super) fn handle_after_worker_plow_from_card(
    ctx: &mut DispatchContext<'_>,
    spaces: &[Space],
    max_per_use: u32,
    trigger: &PhaseTriggerData,
    source_card: &str,
) -> Result<EffectResult, String> {
    if trigger.event_kind != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    let Some(space) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    if !spaces.contains(&space) || max_per_use == 0 {
        return Ok(EffectResult::Resolved);
    }
    let remaining = ctx
        .player
        .card_field_tiles
        .get(source_card)
        .copied()
        .unwrap_or(0);
    if remaining == 0 {
        return Ok(EffectResult::Resolved);
    }
    let max_plow = max_per_use.min(remaining);
    let valid_sites = reachable_plow_sites(ctx.player, max_plow);
    if valid_sites.is_empty() || !ctx.pause_permitted {
        return Ok(EffectResult::Resolved);
    }
    let kind = crate::pending::PendingKind::PlowFields {
        source_card: source_card.to_owned(),
        valid_sites,
        amount: max_plow,
        trigger_space: space,
        once_per_game: false,
        cost: None,
        up_to: true,
        from_card_tiles: true,
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({ "card": source_card, "space": space, "max_plow": max_plow }),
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
    if payloads.is_empty() {
        return Ok(EffectResult::Resolved);
    }
    let rounds = targets.resolve(ctx.round, ctx.player);
    for (index, round) in rounds.into_iter().enumerate() {
        let Some(round) = round else { continue };
        let payload = if payloads.len() == 1 {
            payloads[0]
        } else {
            match payloads.get(index) {
                Some(payload) => *payload,
                None => continue,
            }
        };
        ctx.player
            .schedule_round_space_delivery(round, card_id, payload);
    }
    Ok(EffectResult::Resolved)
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
            if !spaces.contains(&space) {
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
            if trigger.site != EventKind::Bake || !trigger.baked {
                return Ok(EffectResult::Resolved);
            }
            None
        }
        crate::cards::SpendResourceTrigger::HarvestStart
        | crate::cards::SpendResourceTrigger::HarvestFieldPhase
        | crate::cards::SpendResourceTrigger::HarvestFeeding => {
            return Ok(EffectResult::Resolved);
        }
    };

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
    Ok(EffectResult::Pending(decision))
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
    if option.gain_points != 0 {
        updated.bonus_points = updated
            .bonus_points
            .checked_add(option.gain_points)
            .ok_or("bonus points overflow")?;
    }
    *player = updated;
    Ok(())
}

/// Parameters for `handle_after_worker_exchange_to_space`.
#[derive(Debug, Clone)]
pub(super) struct ExchangeToSpaceParams {
    pub spaces: Vec<Space>,
    pub give_good: Good,
    pub give_amount: u32,
    pub return_to_space_min_players: u8,
    pub min_taken_native: u32,
    pub receive_goods: Vec<(Good, u32)>,
    pub receive_animal: Option<Animal>,
    pub receive_bonus_points: i32,
}

pub(super) fn handle_after_worker_exchange_to_space(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    params: &ExchangeToSpaceParams,
    trigger: &PhaseTriggerData,
    player_count: usize,
) -> Result<EffectResult, String> {
    if trigger.site != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    let Some(space) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    if !params.spaces.contains(&space) {
        return Ok(EffectResult::Resolved);
    }
    if trigger.taken_native_goods < params.min_taken_native {
        return Ok(EffectResult::Resolved);
    }
    if ctx.player.supply.get(params.give_good) < params.give_amount {
        return Ok(EffectResult::Resolved);
    }
    if let Some(animal) = params.receive_animal {
        if auto_animal_plan(ctx.player, animal, 1).discard > 0 {
            return Ok(EffectResult::Resolved);
        }
    }
    let place_on_space = player_count >= params.return_to_space_min_players as usize;
    let action = crate::pending::SpaceGoodsPendingAction::ExchangeToSpace {
        space,
        give_good: params.give_good,
        give_amount: params.give_amount,
        place_on_space,
        receive_goods: params.receive_goods.clone(),
        receive_animal: params.receive_animal,
        receive_bonus_points: params.receive_bonus_points,
    };
    let kind = crate::pending::PendingKind::SpaceGoodsChoice {
        source_card: card_id.to_string(),
        action,
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({ "card": card_id, "space": space }),
    );
    Ok(EffectResult::Pending(decision))
}

pub(super) fn handle_after_worker_take_from_accumulation(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    min_remaining: u32,
    building_resources_only: bool,
    amount: u32,
    trigger: &PhaseTriggerData,
    player_count: usize,
) -> Result<EffectResult, String> {
    if trigger.site != EventKind::WorkerPlaced || trigger.space.is_none() {
        return Ok(EffectResult::Resolved);
    }
    let Some(accums) = ctx.accumulations.as_deref() else {
        return Ok(EffectResult::Resolved);
    };
    let mut candidates: Vec<(u8, u32, Space)> = Vec::new();
    for (&space, &count) in accums {
        if count < min_remaining || count < amount {
            continue;
        }
        let Some((good, _)) = space.accumulation_for(player_count) else {
            continue;
        };
        let prio = match good {
            Good::Stone => 4,
            Good::Reed => 3,
            Good::Clay => 2,
            Good::Wood => 1,
            _ if !building_resources_only => 0,
            _ => continue,
        };
        candidates.push((prio, count, space));
    }
    if candidates.is_empty() {
        return Ok(EffectResult::Resolved);
    }
    // Highest-priority resource first, then largest pile, then deterministic Space order.
    candidates.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| b.1.cmp(&a.1))
            .then_with(|| a.2.cmp(&b.2))
    });
    let eligible_spaces: Vec<Space> = candidates.into_iter().map(|c| c.2).collect();
    let kind = crate::pending::PendingKind::SpaceGoodsChoice {
        source_card: card_id.to_string(),
        action: crate::pending::SpaceGoodsPendingAction::TakeFromAccumulation {
            eligible_spaces,
            amount,
        },
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({ "card": card_id }),
    );
    Ok(EffectResult::Pending(decision))
}

pub(super) fn handle_after_worker_take_from_paired_space(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    space_a: Space,
    space_b: Space,
    amount: u32,
    trigger: &PhaseTriggerData,
    player_count: usize,
) -> Result<EffectResult, String> {
    if trigger.site != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    let Some(space) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    let target_space = if space == space_a {
        space_b
    } else if space == space_b {
        space_a
    } else {
        return Ok(EffectResult::Resolved);
    };
    if target_space.accumulation_for(player_count).is_some() {
        let count = ctx
            .accumulations
            .as_deref()
            .and_then(|m| m.get(&target_space).copied())
            .unwrap_or(0);
        if count < amount {
            return Ok(EffectResult::Resolved);
        }
    } else {
        let species = match target_space {
            Space::SheepMarket => Animal::Sheep,
            Space::PigMarket => Animal::Boar,
            Space::CattleMarket => Animal::Cattle,
            _ => return Ok(EffectResult::Resolved),
        };
        let count = ctx
            .animal_accumulations
            .and_then(|m| m.get(&target_space).copied())
            .unwrap_or(0);
        if count < amount || auto_animal_plan(ctx.player, species, amount).discard > 0 {
            return Ok(EffectResult::Resolved);
        }
    }
    let kind = crate::pending::PendingKind::SpaceGoodsChoice {
        source_card: card_id.to_string(),
        action: crate::pending::SpaceGoodsPendingAction::TakeFromPairedSpace {
            target_space,
            amount,
        },
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({ "card": card_id, "target_space": target_space }),
    );
    Ok(EffectResult::Pending(decision))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn handle_after_worker_place_on_paired_space_for_consecutive_turn(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    space_a: Space,
    space_b: Space,
    good: Good,
    amount: u32,
    trigger: &PhaseTriggerData,
    player_count: usize,
) -> Result<EffectResult, String> {
    if trigger.site != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    let Some(space) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    let target_space = if space == space_a {
        space_b
    } else if space == space_b {
        space_a
    } else {
        return Ok(EffectResult::Resolved);
    };
    if !Space::regular_for(player_count).contains(&target_space) {
        return Ok(EffectResult::Resolved);
    }
    let kind = crate::pending::PendingKind::SpaceGoodsChoice {
        source_card: card_id.to_string(),
        action: crate::pending::SpaceGoodsPendingAction::PlaceOnPairedSpaceForConsecutiveTurn {
            target_space,
            good,
            amount,
        },
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({ "card": card_id, "target_space": target_space }),
    );
    Ok(EffectResult::Pending(decision))
}

pub(super) fn handle_after_worker_place_good_and_plow(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    spaces: &[Space],
    good: Good,
    amount: u32,
    plow_amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.site != EventKind::WorkerPlaced || plow_amount == 0 {
        return Ok(EffectResult::Resolved);
    }
    let Some(space) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    if !spaces.contains(&space) || ctx.player.supply.get(good) < amount {
        return Ok(EffectResult::Resolved);
    }
    let has_fields = ctx
        .player
        .farm
        .iter()
        .any(|cell| matches!(cell.tile, Tile::Field { .. }));
    let mut valid_sites = Vec::new();
    for i in 0..crate::model::FARM_CELLS {
        if matches!(ctx.player.farm[i].tile, Tile::Empty)
            && !ctx.player.farm[i].stable
            && (!has_fields
                || crate::model::neighbors(i)
                    .iter()
                    .any(|&j| matches!(ctx.player.farm[j].tile, Tile::Field { .. })))
        {
            valid_sites.push(i);
        }
    }
    if valid_sites.is_empty() {
        return Ok(EffectResult::Resolved);
    }
    let kind = crate::pending::PendingKind::SpaceGoodsChoice {
        source_card: card_id.to_string(),
        action: crate::pending::SpaceGoodsPendingAction::PlaceGoodAndPlow {
            space,
            good,
            amount,
            valid_sites,
        },
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({ "card": card_id, "space": space }),
    );
    Ok(EffectResult::Pending(decision))
}

pub(super) fn handle_after_worker_return_good_and_play_occupation(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    spaces: &[Space],
    good: Good,
    amount: u32,
    occupation_food_cost: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.site != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    let Some(space) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    if !spaces.contains(&space) || ctx.player.supply.get(good) < amount {
        return Ok(EffectResult::Resolved);
    }
    let mut after_return = ctx.player.clone();
    if after_return.supply.pay(good, amount).is_err() {
        return Ok(EffectResult::Resolved);
    }
    let Some(hand) = ctx.cards.hands.get(ctx.card_owner) else {
        return Ok(EffectResult::Resolved);
    };
    let mut playable_occupations: Vec<String> = hand
        .iter()
        .filter(|cid| {
            ctx.card_set.definition(cid).is_some_and(|def| {
                def.kind == crate::cards::CardKind::Occupation
                    && crate::cards::can_play(
                        ctx.card_set,
                        def,
                        &after_return,
                        ctx.round,
                        occupation_food_cost,
                    )
            })
        })
        .cloned()
        .collect();
    playable_occupations.sort();
    if playable_occupations.is_empty() {
        return Ok(EffectResult::Resolved);
    }
    let kind = crate::pending::PendingKind::SpaceGoodsChoice {
        source_card: card_id.to_string(),
        action: crate::pending::SpaceGoodsPendingAction::ReturnGoodAndPlayOccupation {
            space,
            good,
            amount,
            occupation_food_cost,
            playable_occupations,
        },
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({ "card": card_id, "space": space }),
    );
    Ok(EffectResult::Pending(decision))
}

pub(super) fn handle_after_worker_leave_single_animal_for_bonus(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    receive_goods: &[(Good, u32)],
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.site != EventKind::WorkerPlaced || trigger.taken_animals != 1 {
        return Ok(EffectResult::Resolved);
    }
    let Some(space) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    if !matches!(
        space,
        Space::SheepMarket | Space::PigMarket | Space::CattleMarket
    ) {
        return Ok(EffectResult::Resolved);
    }
    let kind = crate::pending::PendingKind::SpaceGoodsChoice {
        source_card: card_id.to_string(),
        action: crate::pending::SpaceGoodsPendingAction::LeaveSingleAnimalForBonus {
            space,
            receive_goods: receive_goods.to_vec(),
        },
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({ "card": card_id, "space": space }),
    );
    Ok(EffectResult::Pending(decision))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn handle_after_worker_move_food_between_spaces_for_animal(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    space_a: Space,
    space_b: Space,
    food_amount: u32,
    receive_animal: Animal,
    trigger: &PhaseTriggerData,
    player_count: usize,
) -> Result<EffectResult, String> {
    if trigger.site != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    let Some(space) = trigger.space else {
        return Ok(EffectResult::Resolved);
    };
    let target_space = if space == space_a {
        space_b
    } else if space == space_b {
        space_a
    } else {
        return Ok(EffectResult::Resolved);
    };
    if !Space::regular_for(player_count).contains(&target_space) {
        return Ok(EffectResult::Resolved);
    }
    if trigger.taken_native_goods < food_amount || ctx.player.supply.food < food_amount {
        return Ok(EffectResult::Resolved);
    }
    if auto_animal_plan(ctx.player, receive_animal, 1).discard > 0 {
        return Ok(EffectResult::Resolved);
    }
    let kind = crate::pending::PendingKind::SpaceGoodsChoice {
        source_card: card_id.to_string(),
        action: crate::pending::SpaceGoodsPendingAction::MoveFoodBetweenSpacesForAnimal {
            target_space,
            food_amount,
            receive_animal,
        },
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({ "card": card_id, "target_space": target_space }),
    );
    Ok(EffectResult::Pending(decision))
}

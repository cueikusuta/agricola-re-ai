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
    Ok(EffectResult::Pending(decision))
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
    Ok(EffectResult::Pending(decision))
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
        ("B063", "optional_exchange") => {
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
        cost: None,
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

    // Available improvements as typed options (stable ID + effective payable
    // cost), not a `Debug` string. Candidates are narrowed to improvements the
    // player can actually pay for right now (engine affordability, discounts and
    // substitutions included) and — when the spec requires spending stone — to
    // those whose effective cost still spends at least 1 stone. With no legal
    // candidate there is no meaningful decision, so the effect simply resolves
    // (this also keeps the headless default well-defined: every offered
    // candidate is payable).
    let payer = crate::cards::payer_before_improvement_cost(&ctx.card_set.definitions, ctx.player)?;
    let must = must_spend_stone;
    let available: Vec<crate::pending::ImprovementOption> = ctx
        .improvement_market
        .iter()
        .enumerate()
        .filter_map(|(i, imp)| {
            let mut cost = crate::engine::payable_major_cost(&payer, *imp)?;
            cost.retain(|_, amt| *amt > 0);
            let stone_cost = cost.get(&Good::Stone).copied().unwrap_or(0);
            if must && stone_cost == 0 {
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
    Ok(EffectResult::Pending(decision))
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
    Ok(EffectResult::Pending(decision))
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
    Ok(EffectResult::Pending(decision))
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
    Ok(EffectResult::Pending(decision))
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
    Ok(EffectResult::Pending(decision))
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
    Ok(EffectResult::Pending(decision))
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
    Ok(EffectResult::Pending(decision))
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
    Ok(EffectResult::Pending(decision))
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
    Ok(EffectResult::Pending(decision))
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
    Ok(EffectResult::Pending(decision))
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
        };
        assert!(super::built_fences_in_action(&trigger, &player));
        assert!(!super::built_fences_in_action(&trigger, &prev_player));
    }
}

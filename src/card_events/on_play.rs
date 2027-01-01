use super::*;

pub(super) fn handle_on_play_gain(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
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
    Ok(EffectResult::Resolved)
}

// D097 無心する学生 (Begging Student): on play the owner immediately takes
// `amount` begging marker(s) (printed: 1). The marker is not a `Good`, so it
// bypasses the supply and the grain/family settlement receipt sink — the
// counter is the whole effect (`score.rs` scores -3 points per marker).
pub(super) fn handle_on_play_gain_begging(
    ctx: &mut DispatchContext<'_>,
    amount: u32,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    p.begging = p.begging.saturating_add(amount);
    Ok(EffectResult::Resolved)
}

// A027 窯置き場 (Oven Site): the granted immediate major-improvement build.
// The FIRST option that stands in the improvement market and whose card-fixed
// cost the supply can pay is bought (deterministic policy, same family as the
// B003/A073 headless choices); anything else — market empty of the options,
// unpayable cost — resolves as a no-op so the play itself always succeeds.
// The fixed cost replaces the market price (1 clay + 1 stone for either oven,
// ledger card_text: 「このときの建設コストはどちらを建設してもレンガ1と石材1だけ」).
pub(super) fn handle_on_play_build_major_improvement(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    options: &[crate::model::Improvement],
    cost: &[(Good, u32)],
    played_on_space: Option<crate::model::Space>,
) -> Result<EffectResult, String> {
    let payable: Vec<_> = options
        .iter()
        .copied()
        .filter(|item| {
            ctx.improvement_market.contains(item)
                && cost
                    .iter()
                    .all(|(good, amount)| ctx.player.supply.get(*good) >= *amount)
        })
        .collect();
    // A027 窯置き場: the printed 「建設できる」 is optional, so an interactive
    // dispatch pauses with the payable oven choices (or a decline). Pin the
    // offered market entries and fixed cost in the payload so a stale answer
    // can never build a different improvement.
    if card_id == "A027" && ctx.pause_permitted && played_on_space.is_some() && !payable.is_empty()
    {
        let mut cost_map = serde_json::Map::new();
        for (good, amount) in cost {
            let name = serde_json::to_value(good)
                .ok()
                .and_then(|value| value.as_str().map(str::to_string))
                .ok_or("unknown cost good")?;
            cost_map.insert(name, serde_json::json!(amount));
        }
        let offered: Vec<serde_json::Value> = payable
            .iter()
            .map(|item| {
                let improvement_id = serde_json::to_value(item)
                    .map_err(|error| format!("invalid improvement id: {error}"))?;
                Ok(serde_json::json!({
                    "improvement_id": improvement_id,
                    "cost": cost_map.clone(),
                }))
            })
            .collect::<Result<Vec<_>, String>>()?;
        let context = serde_json::json!({
            "type": "a027_oven_build",
            "card": "A027",
            "options": offered,
        });
        let kind = crate::pending::PendingKind::Custom {
            source_card: "A027".to_string(),
            payload: context.clone(),
        };
        let decision = PendingDecision::new(0, ctx.actor, kind, String::new(), context);
        return Ok(EffectResult::Pending(Box::new(decision)));
    }
    let chosen = payable.first().copied();
    if let Some(item) = chosen {
        for &(good, amount) in cost {
            ctx.player.supply.pay(good, amount)?;
        }
        let pos = ctx
            .improvement_market
            .iter()
            .position(|&x| x == item)
            .expect("market presence checked above");
        ctx.improvement_market.remove(pos);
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
    }
    Ok(EffectResult::Resolved)
}

// C006 石取り作業 (Stone Clearing): on play, place `amount` stones on each
// of the owner's EMPTY fields. The stones are collected at the next field
// phase (`cards::harvest_field_stones`); until then those fields count as
// cultivated. Mirrors the legacy `cards::apply_on_play_effects` arm so the
// production path and the legacy API agree.
pub(super) fn handle_on_play_add_stone_to_empty_fields(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    amount: u32,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    for cell in &mut p.farm {
        if matches!(cell.tile, crate::model::Tile::Field { crop: None, .. }) {
            cell.field_stones = cell.field_stones.saturating_add(amount);
        }
    }
    Ok(EffectResult::Resolved)
}

pub(super) fn handle_on_play_gain_per_stored(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    stored: &Good,
    divisor: u32,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    let bonus = (p.supply.get(*stored) / divisor)
        .checked_mul(amount)
        .ok_or("on-play bonus overflow")?;
    let next = p
        .supply
        .get(*good)
        .checked_add(bonus)
        .ok_or("resource overflow")?;
    p.supply.set(*good, next);
    Ok(EffectResult::Resolved)
}

pub(super) fn handle_on_play_gain_if_house(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    house: &House,
    rooms: u8,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    if p.house == *house && p.rooms() == usize::from(rooms) {
        let next = p
            .supply
            .get(*good)
            .checked_add(amount)
            .ok_or("resource overflow")?;
        p.supply.set(*good, next);
    }
    Ok(EffectResult::Resolved)
}

// B073 贈り物かご (Gift Basket): one table row of the on-play room-count
// gain. The generic scan (effect_condition_holds) only routes the row whose
// `rooms` matches the owner exactly, so this handler applies the gain
// unconditionally for the routed row and the other rows never reach it.
pub(super) fn handle_on_play_gain_if_room_count(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    rooms: u8,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    debug_assert_eq!(
        p.rooms(),
        usize::from(rooms),
        "handler must only run for the row matching the room count"
    );
    let next = p
        .supply
        .get(*good)
        .checked_add(amount)
        .ok_or("resource overflow")?;
    p.supply.set(*good, next);
    Ok(EffectResult::Resolved)
}

// C161 芋掘り (Potato Digger): on play, grant the single highest matching
// `(min_empty_fields, amount)` tier of `good` based on the owner's empty
// (unplanted, stone-free) field tiles.
pub(super) fn handle_on_play_gain_by_empty_fields(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    good: &Good,
    tiers: &[(u8, u32)],
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    let amount = crate::cards::resolve_threshold_tier(crate::cards::empty_field_count(p), tiers);
    if amount > 0 {
        let next = p
            .supply
            .get(*good)
            .checked_add(amount)
            .ok_or("resource overflow")?;
        p.supply.set(*good, next);
    }
    Ok(EffectResult::Resolved)
}

// Completed harvests before `round`: the number of `HARVEST_ROUNDS`
// ([4, 7, 9, 11, 13, 14]) harvests whose round is strictly below `round`.
fn completed_harvests(round: u8) -> u32 {
    crate::model::HARVEST_ROUNDS
        .iter()
        .filter(|&&r| r < round)
        .count() as u32
}

// On-play resource exchange handler.
// - If `give_is_cost` is true, the `give` resources were already paid as the card's play cost
//   and are not deducted again.
// - If `give_is_cost` is false, the `give` resources are deducted now (A036).
// - `cap` limits the exchange amount for optional variable exchanges (A036:
//   completed harvests).
//
// UNITS, NOT ELEMENTS: the `give` bundle lists one entry per unit of each
// resource ONE exchange costs, so duplicate entries of the same resource
// multiply the per-unit price (D009 pays `[Sheep, Sheep]` = 2 sheep per
// exchange unit; A036 pays `[Food]` = 1 food per unit). The exchange amount is
// the largest number of units for which every DISTINCT give resource can
// still be paid from the same pool at once; paying per element would demand
// 2x the sheep per unit and fail every play (Round 1 review P1-1). Each
// receive entry grants `exchange_amount` of that resource.
pub(super) fn handle_on_play_exchange(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    give: &[crate::cards::ExchangeResource],
    receive: &[crate::cards::ExchangeResource],
    give_is_cost: bool,
    optional: bool,
    cap: Option<u32>,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    let round = ctx.round;

    // A036's dynamic cap: "exchange any number of food for points, capped at
    // the number of completed harvests" (spec `count: completed_harvest`).
    // Derived from the dispatch round + HARVEST_ROUNDS — no new Player field
    // and no new CardEffect variant (Round 1 review P1-2 / 補足).
    let effective_cap = match cap {
        Some(value) => Some(value),
        None if optional => Some(completed_harvests(round)),
        None => None,
    };

    let mut exchange_amount: u32 = 0;
    if give_is_cost {
        // The cost was already paid, so the exchange is a single fixed unit.
        exchange_amount = 1;
    } else {
        // Non-cost give: units limited by every distinct give resource.
        let mut settled: Vec<crate::cards::ExchangeResource> = Vec::new();
        for give_res in give {
            if settled.contains(give_res) {
                continue;
            }
            settled.push(*give_res);
            let per_unit = give.iter().filter(|other| *other == give_res).count() as u32;
            let available = match give_res {
                crate::cards::ExchangeResource::Good(g) => p.supply.get(*g),
                crate::cards::ExchangeResource::Animal(a) => p.animal_count(*a),
                crate::cards::ExchangeResource::Points => u32::MAX, // never held
            };
            let possible = available / per_unit.max(1);
            if exchange_amount == 0 || possible < exchange_amount {
                exchange_amount = possible;
            }
        }
    }
    if let Some(cap) = effective_cap {
        exchange_amount = exchange_amount.min(cap);
    }

    // Optional exchange the player cannot fund resolves to nothing.
    if optional && exchange_amount == 0 {
        return Ok(EffectResult::Resolved);
    }

    // Deduct give resources (unless they were already paid as the cost).
    // Each DISTINCT resource is paid once (the duplicate [Sheep, Sheep]
    // entries are one 2-sheep price, not two separate payments).
    if !give_is_cost && exchange_amount > 0 {
        let mut settled: Vec<crate::cards::ExchangeResource> = Vec::new();
        for give_res in give {
            if settled.contains(give_res) {
                continue;
            }
            settled.push(*give_res);
            let per_unit = give.iter().filter(|other| *other == give_res).count() as u32;
            let total_give = per_unit
                .checked_mul(exchange_amount)
                .ok_or("exchange overflow")?;
            match give_res {
                crate::cards::ExchangeResource::Good(g) => {
                    p.supply.pay(*g, total_give)?;
                }
                crate::cards::ExchangeResource::Animal(a) => {
                    // Deduct animals from pastures
                    p.remove_animals(*a, total_give)?;
                }
                crate::cards::ExchangeResource::Points => {
                    // Points are not deducted from player
                }
            }
        }
    }

    // Grant receive resources
    for receive_res in receive {
        let total_receive = exchange_amount;
        match receive_res {
            crate::cards::ExchangeResource::Good(g) => {
                let next = p
                    .supply
                    .get(*g)
                    .checked_add(total_receive)
                    .ok_or("resource overflow")?;
                p.supply.set(*g, next);
            }
            crate::cards::ExchangeResource::Animal(a) => {
                // Place through the canonical animal-placement vocabulary
                // (auto_animal_plan + engine::place_animals, the same route as
                // OnPlayGainAnimal / the animal market): a received animal must
                // never manufacture a pasture with no farm cells (capacity 0),
                // which would violate the pasture invariant (Round 1 review P2).
                let plan = crate::card_events::auto_animal_plan(p, *a, total_receive);
                crate::engine::place_animals(p, &plan, total_receive, &ctx.card_set.definitions)
                    .map_err(|e| format!("on-play exchange animal placement failed: {e}"))?;
            }
            crate::cards::ExchangeResource::Points => {
                let next = p
                    .bonus_points
                    .checked_add(total_receive as i32)
                    .ok_or("bonus points overflow")?;
                p.bonus_points = next;
            }
        }
    }
    if receive.contains(&crate::cards::ExchangeResource::Good(Good::Grain)) {
        settle_grain_receipt(
            p,
            ctx.card_accumulations,
            ctx.card_uses_game,
            round,
            exchange_amount,
            crate::trigger_phase::GainSource::CardEffect,
        )?;
    }
    Ok(EffectResult::Resolved)
}

// A135 家畜官 (Animal Reeve): one table row of the on-play remaining-rounds
// gain. The generic scan (effect_condition_holds) only routes the row whose
// `remaining_rounds` matches the owner exactly (15 - round), so this handler
// applies the gain unconditionally for the routed row and the other rows
// never reach it.
pub(super) fn handle_on_play_gain_if_remaining_rounds(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    remaining_rounds: u8,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    // The condition scan already verified that 15 - round == remaining_rounds.
    // We can assert this in debug builds for safety.
    debug_assert_eq!(
        15u8.saturating_sub(ctx.round),
        remaining_rounds,
        "handler must only run for the row matching the remaining rounds"
    );
    let next = p
        .supply
        .get(*good)
        .checked_add(amount)
        .ok_or("resource overflow")?;
    p.supply.set(*good, next);
    Ok(EffectResult::Resolved)
}

// A136 監督官 (Drudgery Reeve): on play, gain `good` for the highest
// `(min_remaining, amount)` row whose threshold is at or below the
// unstarted-rounds count (`14 - round`; printed 3/6/9 -> 2/3/4 wood).
// Printed tiers are cumulative "at least" tiers, so one play grants at
// most one amount and below every threshold nothing is granted; the
// condition scan reports the effect triggerable for every CardPlayed
// event and this handler performs the tier lookup itself.
pub(super) fn handle_on_play_gain_by_remaining_rounds(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    good: &Good,
    rows: &[(u8, u32)],
) -> Result<EffectResult, String> {
    let remaining = crate::bureaucrat_scoring_ops::unstarted_rounds_remaining(ctx.round);
    let amount = crate::cards::resolve_threshold_tier(usize::from(remaining), rows);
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

// A033 新しい土地 (Big Country): on play, immediately gain `amount` of `good`
// and `bonus_points` bonus points for each complete round not yet started
// (`14 - round`, so 0 in round 14, 5 in round 9, 13 in round 1).
pub(super) fn handle_on_play_gain_per_remaining_round(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    good: &Good,
    amount: u32,
    bonus_points: u32,
) -> Result<EffectResult, String> {
    let remaining = u32::from(14u8.saturating_sub(ctx.round));
    let p = &mut ctx.player;
    if amount > 0 && remaining > 0 {
        let gain = remaining
            .checked_mul(amount)
            .ok_or("remaining-rounds resource bonus overflow")?;
        let next = p
            .supply
            .get(*good)
            .checked_add(gain)
            .ok_or("resource overflow")?;
        p.supply.set(*good, next);
    }
    if bonus_points > 0 && remaining > 0 {
        let pts = i32::try_from(
            remaining
                .checked_mul(bonus_points)
                .ok_or("remaining-rounds points bonus overflow")?,
        )
        .map_err(|_| "remaining-rounds points bonus overflow".to_owned())?;
        p.bonus_points = p
            .bonus_points
            .checked_add(pts)
            .ok_or("bonus points overflow")?;
    }
    Ok(EffectResult::Resolved)
}

// B071 収穫小屋 (Harvest House): on play, when the number of completed
// harvests equals the number of occupations the owner has played, gain
// `amount` of `good`. The completed-harvest count is derived from
// `HARVEST_ROUNDS` strictly before the current round (rounds 4 and 7, so
// at round 5 completed=1, at round 8 completed=2, at round 12 completed=2
// since 14 is not strictly before 12). The occupation count excludes this
// minor improvement itself.
pub(super) fn handle_on_play_gain_if_harvests_equal_occupations(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    good: &Good,
    amount: u32,
    round: u8,
) -> Result<EffectResult, String> {
    let completed = crate::cards::completed_harvest_count(round);
    let occupations = crate::cards::occupation_count(ctx.card_set, ctx.player) as u32;
    if completed == occupations {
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

pub(super) fn handle_on_play_gain_per_improvement_played(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    let count = crate::cards::improvement_count_in_front(ctx.card_set, ctx.player);
    let bonus = count
        .checked_mul(amount)
        .ok_or("on-play card bonus overflow")?;
    let p = &mut ctx.player;
    let next = p
        .supply
        .get(*good)
        .checked_add(bonus)
        .ok_or("resource overflow")?;
    p.supply.set(*good, next);
    Ok(EffectResult::Resolved)
}

pub(super) fn handle_on_play_gain_per_count(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    count_kind: &crate::cards::CountKind,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    let count = match count_kind {
        crate::cards::CountKind::Occupations => {
            crate::cards::occupation_count(ctx.card_set, ctx.player) as u32
        }
        crate::cards::CountKind::ClayRooms => crate::cards::clay_room_count(ctx.player) as u32,
        crate::cards::CountKind::Improvements => {
            crate::cards::improvement_count_in_front(ctx.card_set, ctx.player)
        }
        crate::cards::CountKind::MajorImprovements => {
            crate::multi_role_card_ops::major_improvement_count(
                &ctx.card_set.definitions,
                ctx.player,
            )
        }
        crate::cards::CountKind::FamilyMembers => ctx.player.family as u32,
        crate::cards::CountKind::MajorImprovementsBottomRow => {
            crate::cards::major_improvements_bottom_row(ctx.player) as u32
        }
        crate::cards::CountKind::SownFields => crate::cards::sown_field_count(ctx.player) as u32,
        crate::cards::CountKind::GrowingCropFields(crop) => {
            crate::cards::growing_crop_field_count(ctx.player, *crop)
        }
    };
    let bonus = count
        .checked_mul(amount)
        .ok_or("on-play card bonus overflow")?;
    let p = &mut ctx.player;
    let next = p
        .supply
        .get(*good)
        .checked_add(bonus)
        .ok_or("resource overflow")?;
    p.supply.set(*good, next);
    Ok(EffectResult::Resolved)
}

// Handle on-play animal gain (C083 若牛): the gain is an explicit AnimalPlan
// applied through `engine::place_animals` — the same path the animal market
// uses — never a Supply good (animals are not `Good`s). The play executor
// cannot represent a play-time pause (Issue #268 R2-P0-2), so the placement
// plan is derived from the board: free capacity first, overflow discarded.
pub(super) fn handle_on_play_gain_animal(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    animal: &Animal,
    amount: u32,
) -> Result<EffectResult, String> {
    // The granting card's own holding space first (A011, B148), then the
    // derived plan for the remainder.
    let mut remaining = amount;
    while remaining > 0
        && crate::card_animal_hold::place(ctx.player, card_id, *animal, &ctx.card_set.definitions)
            .is_ok()
    {
        remaining -= 1;
    }
    if remaining > 0 {
        let plan = if card_id == "E165" {
            crate::engine::animal_plan_with_cooked_overflow(ctx.player, *animal, remaining)
        } else {
            auto_animal_plan(ctx.player, *animal, remaining)
        };
        crate::engine::place_animals(ctx.player, &plan, remaining, &ctx.card_set.definitions)
            .map_err(|e| format!("on-play animal placement failed: {e}"))?;
    }
    // A153/B154: an on-play animal acquisition is an acquisition too — the
    // spec trigger evaluates after every `place_animals` completion.
    crate::card_events::award_animal_acquisition_bonuses(ctx.card_set, ctx.player)?;
    Ok(EffectResult::Resolved)
}

// Handle on-play plow field (A002 移動耕作 / B068 マメ畑 / C017 新しい畑):
// plow `fields` field(s) deterministically via [`crate::engine::auto_plow_fields`].
// Instantaneous play-time effect — never pauses.
pub(super) fn handle_on_play_plow_field(
    ctx: &mut DispatchContext<'_>,
    fields: u32,
    adjacent: bool,
    vegetable_only: bool,
) -> Result<EffectResult, String> {
    let _placed = crate::engine::auto_plow_fields(ctx.player, fields, adjacent, vegetable_only)?;
    // Budget is consumed by the caller; the placement itself is recorded by
    // the board mutation. Returning Resolved keeps the play chain atomic.
    Ok(EffectResult::Resolved)
}

// A001 雨除け (Shelter) / C002 厩 (Stable) / E001 簡易納屋 (Pole Barns):
// on play, build up to `amount` stables, paying `wood_cost` wood per stable
// (0 for these cards: the stable itself is free while the card cost is
// still paid). Each stable must stand on a legal site within `scope` (A001:
// the cell of a fenced one-cell pasture only). The printed effect leaves
// placement to the player; the play executor cannot represent a play-time
// pause (Issue #268 R2-P0-2), so sites are picked deterministically: first
// legal cell in farm order, stopping when no legal site remains (E001's
// printed "up to 3" therefore degrades to the number of legal sites). No
// legal site: the effect does nothing (the play itself still succeeds).
// Card-triggered `operation: renovate` on play. Mandatory (`optional: false`)
// renovations execute immediately here; optional (`optional: true`)
// renovations defer to `ChainStep::AfterCardPlay` in the post-work chain so
// the owner gets an interactive `PendingKind::Renovate` choice (and confirming
// triggers `AfterClayConstruction` / `AfterRenovation*` hooks).
pub(super) fn handle_on_play_renovate(
    ctx: &mut DispatchContext<'_>,
    cost: crate::cards::RenovateCost,
    optional: bool,
    target_house: Option<House>,
) -> Result<EffectResult, String> {
    if !optional {
        crate::engine::renovate_with_cost(ctx.player, cost, target_house)?;
    }
    Ok(EffectResult::Resolved)
}

// E094 預言者 (Prophet): the granted Build Fences action at the normal
// cost (printed: 「その後、『柵の建設』アクションを行うことができる」). The
// deterministic first-cell policy and the trial-clone commit live in
// `cards::grant_on_play_build_fences` (shared with the play projection);
// no legal or affordable site resolves as a no-op so the play itself
// always succeeds.
pub(super) fn handle_on_play_build_fences(
    ctx: &mut DispatchContext<'_>,
) -> Result<EffectResult, String> {
    crate::cards::grant_on_play_build_fences(ctx.player);
    Ok(EffectResult::Resolved)
}

pub(super) fn handle_on_play_build_stable(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    amount: u32,
    wood_cost: u32,
    scope: crate::cards::StablePlacementScope,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    for _ in 0..amount {
        // Free on-play builds (A001/C002/E001) land here deterministically;
        // the optional paid build (C089: 1 wood) is the owner's own choice and
        // is offered by the post-work `AfterCardPlay` scan instead
        // (`on_play_real_actions::paid_on_play_stable_offer`). Anything that
        // still reaches this handler without the wood resolves as a no-op and
        // the play itself still succeeds.
        if p.supply.get(crate::model::Good::Wood) < wood_cost {
            break;
        }
        let Some(cell) = crate::engine::free_stable_site_candidates(p, scope)
            .into_iter()
            .next()
        else {
            break;
        };
        crate::engine::build_free_stable(p, cell, wood_cost)
            .map_err(|e| format!("on-play stable build failed: {e}"))?;
    }
    Ok(EffectResult::Resolved)
}

// B002 小牧場 (Mini Pasture): on play, fence `spaces` empty farmyard cell(s)
// into a pasture at no wood cost. The printed effect leaves the placement to
// the player; the play executor cannot represent a play-time pause (Issue
// #268 R2-P0-2), so the cell is picked deterministically: first legal cell in
// farm order among empty, unstabled cells touching an existing pasture —
// or any empty, unstabled cell when the player owns no pasture yet. No legal
// cell: the effect does nothing (the play itself still succeeds).
pub(super) fn handle_on_play_build_pasture(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    spaces: u8,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    for _ in 0..spaces {
        let Some(cell) = crate::engine::free_single_cell_pasture_candidates(p)
            .into_iter()
            .next()
        else {
            break;
        };
        crate::engine::build_free_single_cell_pasture(p, cell)?;
    }
    Ok(EffectResult::Resolved)
}

/// C135/D135/D136/E136 shared unstarted-rounds table: on play, grant the highest
/// resource tier and its configured fence effect. `unstarted_rounds = 14 -
/// current_round` (the current round has already started, so it is not
/// unstarted). The HIGHEST tier whose `min_unstarted_rounds` is at or below
/// the unstarted count fires (non-cumulative; below all thresholds nothing is
/// granted). E136's `build_fences_action` then runs one standard-cost Build
/// Fences action; legacy `fence_spaces` entries use the B002 free-pasture path.
pub(super) fn handle_on_play_unstarted_rounds_wood_and_fence(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    good: &Good,
    thresholds: &[(u8, u32)],
    fence_spaces: u8,
    build_fences_action: bool,
) -> Result<EffectResult, String> {
    let unstarted_rounds = crate::bureaucrat_scoring_ops::unstarted_rounds_remaining(ctx.round);
    let amount = thresholds
        .iter()
        .filter(|(min_rounds, _)| unstarted_rounds >= *min_rounds)
        .max_by_key(|(min_rounds, _)| *min_rounds)
        .map(|(_, amount)| *amount)
        .unwrap_or(0);
    if amount > 0 {
        let p = &mut ctx.player;
        let next = p
            .supply
            .get(*good)
            .checked_add(amount)
            .ok_or("resource overflow")?;
        p.supply.set(*good, next);
        if build_fences_action {
            crate::cards::grant_on_play_build_fences(p);
        } else {
            for _ in 0..fence_spaces {
                let Some(cell) = crate::engine::free_single_cell_pasture_candidates(p)
                    .into_iter()
                    .next()
                else {
                    break;
                };
                crate::engine::build_free_single_cell_pasture(p, cell)?;
            }
        }
    }
    Ok(EffectResult::Resolved)
}

// B003 密造酒 (Moonshine): on play, take one occupation from the owner's hand
// and either play it immediately by paying `food_cost` food, or pass it to the
// left neighbour. Spec leaves the draw random (decision_owner=random); for
// deterministic replay the draw takes the ID-sorted-first occupation (same
// policy as the A-deck's A003, documented in the PR). The 2-food payment
// replaces the drawn occupation's own play cost in this implementation; the
// official wording ambiguity is recorded in the PR body.
//
// Hand-dependent: this handler needs `ctx.cards.hands`, so the hand-less
// `cards::play` projection path intentionally never fires it.
pub(super) fn handle_on_play_draw_play_or_pass_occupation(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    food_cost: u32,
    num_players: usize,
) -> Result<EffectResult, String> {
    handle_moonshine(ctx, food_cost, num_players, MoonshineDecision::Auto)
}

// Auto plays the drawn occupation only when the owner can pay the fee and then
// whatever the occupation itself demands (C127 愛人); otherwise it is passed.
fn moonshine_play_affordable(
    card: &crate::cards::CardDefinition,
    payer: &Player,
    food_cost: u32,
    round: u8,
) -> bool {
    let Some(food) = payer.supply.food.checked_sub(food_cost) else {
        return false;
    };
    crate::on_play_immediate_batch_ops::mandatory_on_play_executable(
        card,
        payer.family,
        food,
        round,
    )
}

// Moonshine resolution shared by the dispatcher path (Auto) and the spec
// test contract (explicit Pay/Pass).
pub fn handle_moonshine(
    ctx: &mut DispatchContext<'_>,
    food_cost: u32,
    num_players: usize,
    decision: MoonshineDecision,
) -> Result<EffectResult, String> {
    let actor = ctx.actor;
    // 1. Deterministic draw: ID-sorted-first occupation still in hand.
    let mut occupations: Vec<String> = ctx.cards.hands[actor]
        .iter()
        .filter(|id| {
            ctx.card_set
                .definition(id)
                .is_some_and(|c| c.kind == crate::cards::CardKind::Occupation)
        })
        .cloned()
        .collect();
    if occupations.is_empty() {
        return Ok(EffectResult::Resolved);
    }
    occupations.sort();
    let chosen = occupations.remove(0);
    resolve_moonshine_occupation(ctx, &chosen, food_cost, num_players, decision)
}

/// B003 Web choice: resolve the Moonshine decision for the occupation the
/// pending decision revealed. The card must still be an occupation in the
/// owner's hand.
pub fn handle_moonshine_chosen(
    ctx: &mut DispatchContext<'_>,
    chosen: &str,
    food_cost: u32,
    num_players: usize,
    decision: MoonshineDecision,
) -> Result<EffectResult, String> {
    let actor = ctx.actor;
    let held = ctx.cards.hands[actor].iter().any(|id| {
        id == chosen
            && ctx
                .card_set
                .definition(id)
                .is_some_and(|c| c.kind == crate::cards::CardKind::Occupation)
    });
    if !held {
        return Err("the drawn Moonshine occupation is no longer in hand".into());
    }
    resolve_moonshine_occupation(ctx, chosen, food_cost, num_players, decision)
}

fn resolve_moonshine_occupation(
    ctx: &mut DispatchContext<'_>,
    chosen: &str,
    food_cost: u32,
    num_players: usize,
    decision: MoonshineDecision,
) -> Result<EffectResult, String> {
    let actor = ctx.actor;
    // 2. Price only the chosen occupation. Passing it is not a play.
    let payment = if matches!(decision, MoonshineDecision::Pass) {
        None
    } else {
        let card = ctx
            .card_set
            .definition(chosen)
            .ok_or("unknown occupation")?;
        match crate::cards::payer_before_card_cost(
            &ctx.card_set.definitions,
            card,
            ctx.player,
            ctx.card_accumulations.get(&actor),
        ) {
            Err(crate::cards::BeforeCardCostError::OccupationForbidden)
                if matches!(decision, MoonshineDecision::Auto) =>
            {
                None
            }
            Err(error) => return Err(error.into()),
            Ok(payer)
                if matches!(decision, MoonshineDecision::Auto)
                    && !moonshine_play_affordable(card, &payer, food_cost, ctx.round) =>
            {
                None
            }
            Ok(payer) => {
                let mut supply = payer.supply.clone();
                supply.pay(Good::Food, food_cost)?;
                Some(supply)
            }
        }
    };
    if let Some(supply) = payment {
        // Zone move: hand -> played (2016 Lookout p.6), then apply the played
        // card's own Before-phase effects and points.
        crate::card_zones::hand_to_played(&mut ctx.cards.hands[actor], ctx.player, chosen)
            .map_err(|e| e.to_string())?;
        ctx.player.supply = supply;
        let accumulations = &mut *ctx.card_accumulations;
        let uses = &mut *ctx.card_uses_game;
        let round = ctx.round;
        crate::cards::apply_on_play_with_receipts(
            ctx.card_set,
            ctx.player,
            chosen,
            Some(round),
            |recipient, good, amount| {
                if good == Good::Grain {
                    settle_grain_receipt(
                        recipient,
                        accumulations,
                        uses,
                        round,
                        amount,
                        crate::trigger_phase::GainSource::CardEffect,
                    )?;
                }
                Ok(())
            },
        )?;
        let prior_grain = ctx.player.supply.grain;
        crate::cards::apply_player_count_play_gains(ctx.card_set, ctx.player, chosen, num_players)?;
        let grain = ctx.player.supply.grain.saturating_sub(prior_grain);
        settle_grain_receipt(
            ctx.player,
            accumulations,
            uses,
            round,
            grain,
            crate::trigger_phase::GainSource::CardEffect,
        )?;
        if let Some(card) = ctx.card_set.definition(chosen) {
            crate::cards::update_card_points_on_play(ctx.player, card.points)?;
        }
    } else {
        // Pass the drawn occupation to the left neighbour's hand.
        // In a 1-player game, there is no left neighbour; the card stays in hand.
        // The recipient seat comes from the canonical
        // `post_play_destination::left_neighbor_seat` (the same helper the
        // post-play destination uses); a seat with no neighbour in a
        // 2+-player game is an invariant violation, so it fails closed
        // instead of wrapping onto an unrelated seat.
        match crate::post_play_destination::left_neighbor_seat(actor, num_players) {
            Some(left) => {
                // Canonical zone move: hand -> left neighbour's hand (Issue #266).
                // Fail-closed: a card that vanished from the hand errors instead of
                // being silently dropped.
                crate::card_zones::hand_to_hand(&mut ctx.cards.hands, actor, left, chosen)
                    .map_err(|e| e.to_string())?;
            }
            None if num_players < 2 => {}
            None => {
                return Err(format!(
                    "B003 pass-left: actor seat {actor} has no left neighbour in {num_players} seats"
                ));
            }
        }
    }
    Ok(EffectResult::Resolved)
}

pub(super) fn handle_on_play_gain_each_with_at_least(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    goods: &[Good],
    threshold: u32,
    amount: u32,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    for good in goods {
        if p.supply.get(*good) >= threshold {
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

// A006 納屋 (Storage Barn): on play, gain 1 of the good paired with each
// paired major improvement the owner already owns (spec
// `gain_matching_improvement` pairs: Well→stone, Joinery→wood, Pottery→clay,
// Basketmaker's Workshop→reed). Each owned pair grants exactly 1; unowned
// pairs and improvements outside the pair list grant nothing. The
// owned-pair judgement needs `Player::improvements`, which the generic
// condition scan does not carry (E111/A140 pattern), so it happens here.
// Mandatory printed effect (spec `optional: false`), no player decision.
pub(super) fn handle_on_play_gain_per_matching_improvement(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    pairs: &[(crate::model::Improvement, Good)],
) -> Result<EffectResult, String> {
    crate::cards::gain_per_matching_improvement(ctx.player, pairs, "resource overflow")?;
    Ok(EffectResult::Resolved)
}

// B005 経験の蓄積 (Store of Experience): on play, gain 1 of the good paired
// with the first band whose threshold covers the number of occupations still
// in the owner's hand. Bands are ascending `(max_count, good)` pairs; a count
// above every threshold grants nothing. Hand-dependent: needs
// `ctx.cards.hands`, so the hand-less projection path never fires it.
pub(super) fn handle_on_play_gain_by_hand_occupation_count(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    bands: &[(u32, Good)],
) -> Result<EffectResult, String> {
    let actor = ctx.actor;
    let count = ctx.cards.hands[actor]
        .iter()
        .filter(|id| {
            ctx.card_set
                .definition(id)
                .is_some_and(|c| c.kind == crate::cards::CardKind::Occupation)
        })
        .count() as u32;
    let Some((_, good)) = bands.iter().find(|(max, _)| count <= *max) else {
        return Ok(EffectResult::Resolved);
    };
    let good = *good;
    let p = &mut ctx.player;
    let next = p
        .supply
        .get(good)
        .checked_add(1)
        .ok_or("on-play hand-count gain overflow")?;
    p.supply.set(good, next);
    Ok(EffectResult::Resolved)
}

// C143 石買い付け人 (Stone Buyer): on play, exchange `give_amount` of `give`
// for `receive_amount` of `receive`. No payment resource: no exchange, and
// the play itself still succeeds. (B008 露店 used to be modelled this way;
// since #2055 it pays its printed grain cost and gains 1 vegetable instead.)
pub(super) fn handle_on_play_exchange_gain(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    give: &Good,
    give_amount: u32,
    receive: &Good,
    receive_amount: u32,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    if p.supply.get(*give) >= give_amount {
        p.supply.pay(*give, give_amount)?;
        let next = p
            .supply
            .get(*receive)
            .checked_add(receive_amount)
            .ok_or("on-play exchange overflow")?;
        p.supply.set(*receive, next);
        if *receive == Good::Grain {
            settle_grain_receipt(
                p,
                ctx.card_accumulations,
                ctx.card_uses_game,
                ctx.round,
                receive_amount,
                crate::trigger_phase::GainSource::CardEffect,
            )?;
        }
    }
    Ok(EffectResult::Resolved)
}

// B009 むち (Beating Rod): on play, gain `gain_amount` of `gain_good`, or pay
// `pay_amount` of `pay_good` to gain one `animal`. The printed effect is the
// owner's choice; the play executor cannot represent a play-time pause, so
// the engine deterministically exchanges whenever the payment resource is
// available (exchange yields the strictly larger reward) and gains otherwise.
// The animal is placed through the derived AnimalPlan (same vocabulary as
// C083's OnPlayGainAnimal).
#[allow(clippy::too_many_arguments)]
pub(super) fn handle_on_play_gain_or_exchange_animal(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    gain_good: &Good,
    gain_amount: u32,
    pay_good: &Good,
    pay_amount: u32,
    animal: &Animal,
) -> Result<EffectResult, String> {
    let exchange = ctx.player.supply.get(*pay_good) >= pay_amount;
    apply_gain_or_exchange_animal(
        ctx.player,
        *gain_good,
        gain_amount,
        *pay_good,
        pay_amount,
        *animal,
        &ctx.card_set.definitions,
        exchange,
    )?;
    Ok(EffectResult::Resolved)
}

/// B009 むち Web choice: apply the owner's explicit gain-or-exchange answer.
/// Exchange is refused when the payment stock is short.
#[allow(clippy::too_many_arguments)]
pub(crate) fn apply_gain_or_exchange_animal(
    player: &mut Player,
    gain_good: Good,
    gain_amount: u32,
    pay_good: Good,
    pay_amount: u32,
    animal: Animal,
    definitions: &[crate::cards::CardDefinition],
    exchange: bool,
) -> Result<(), String> {
    if exchange {
        if player.supply.get(pay_good) < pay_amount {
            return Err("not enough to exchange for the animal".into());
        }
        player.supply.pay(pay_good, pay_amount)?;
        let plan = auto_animal_plan(player, animal, 1);
        crate::engine::place_animals(player, &plan, 1, definitions)
            .map_err(|e| format!("on-play animal placement failed: {e}"))?;
    } else {
        let next = player
            .supply
            .get(gain_good)
            .checked_add(gain_amount)
            .ok_or("on-play gain overflow")?;
        player.supply.set(gain_good, next);
    }
    Ok(())
}

/// Reusable `on_play` + `predicate: round_in` handler.
pub(super) fn handle_on_play_gain_in_rounds(
    ctx: &mut DispatchContext<'_>,
    rounds: &crate::cards::RoundFilter,
    goods: &[(Good, u32)],
    points: u32,
) -> Result<EffectResult, String> {
    if !rounds.matches(ctx.round) {
        return Ok(EffectResult::Resolved);
    }
    grant_goods_and_points(ctx.player, goods, points)?;
    Ok(EffectResult::Resolved)
}

/// A019 手押し鋤 / A044 池の小屋 / A047 格子垣 / B020 鎖状農具 / D043 ウサギ小屋
/// (spec `place_on_round_spaces`): write the card's payload(s) into the
/// owner's round-space schedule.
///
/// The target rounds are OFFSETS from the round in which the card is played
/// (offset 1 = the next round), which is what the source texts describe for
/// A019 ("現在のラウンドに5を足し"), B020 ("7、8、9を足す"), A044/A047 ("これ以降
/// の3ラウンド" / "この先のラウンド") and D043 ("この先4ラウンド"). A047's
/// count is the number of fences the owner has already built at play time, so
/// it is resolved here once instead of per round.
///
/// The schedule is the owner's public state
/// ([`crate::model::Player::round_space_deliveries`]) and never carries a
/// round past 14 (the game ends there) or a zero-amount payload: nothing is
/// stored for a round that never starts or grants nothing. Multiple cards
/// may target the same round; each entry names its own card, so collection
/// ([`handle_start_round_collect_own_round_space`]) stays per card.
pub(super) fn handle_on_play_place_on_round_spaces(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    targets: &crate::cards::RoundSpaceTargets,
    payloads: &[crate::model::RoundSpacePayload],
    action: Option<&crate::model::RoundSpaceAction>,
    from_supply: bool,
) -> Result<EffectResult, String> {
    if payloads.is_empty() {
        return Ok(EffectResult::Resolved);
    }
    if action.is_none() && from_supply {
        return Err("stock-funded round-space placement requires an action".into());
    }
    if matches!(
        targets,
        crate::cards::RoundSpaceTargets::ChooseOffsets { .. }
            | crate::cards::RoundSpaceTargets::ChooseConsecutive { .. }
            | crate::cards::RoundSpaceTargets::ChooseFutureOdd { .. }
    ) {
        return Err("round-space placement requires an explicit play-time selection".into());
    }
    let mut player = ctx.player.clone();
    let rounds = {
        // B018 草地鍬: the play transaction (printed cost payment +
        // hand->played zone move) is applied before this Before-phase
        // handler runs, so a stock-counting target counts the play-time
        // stock — the committed stock plus the printed cost's building
        // materials (「あなたのストックにある建設資材の数を、現在のラウンドに
        // 足す」). The adjusted stock feeds ONLY the target resolution and
        // is never committed (`*ctx.player = player` below keeps the
        // post-payment supply). Cards without a printed building-material
        // cost are unaffected.
        let mut at_play = player.clone();
        if matches!(
            targets,
            crate::cards::RoundSpaceTargets::ConstructionMaterialsInStock
        ) {
            if let Some(card) = ctx.card_set.definition(card_id) {
                for &(good, amount) in &card.cost {
                    if crate::predicate_expr::BUILDING_RESOURCES.contains(&good) {
                        // `Supply::gain` panics on u32 overflow; the snapshot
                        // only feeds the u64 target math in `resolve`, so a
                        // saturated stock (u32::MAX fixture / hostile state)
                        // must not abort the play — it just stays past round
                        // 14 and schedules nothing.
                        let next = at_play.supply.get(good).saturating_add(amount);
                        at_play.supply.set(good, next);
                    }
                }
            }
        }
        targets.resolve(ctx.round, &at_play)
    };
    for (index, round) in rounds.into_iter().enumerate() {
        let Some(round) = round else { continue };
        let payload = if payloads.len() == 1 {
            payloads[0]
        } else {
            match payloads.get(index) {
                Some(payload) => *payload,
                // A payload list shorter than the target list: the card
                // definition is malformed, so place nothing rather than
                // guessing a payload for a round it never named.
                None => continue,
            }
        };
        if let Some(action) = action {
            if from_supply {
                player.reserve_round_space_action(
                    ctx.round,
                    round,
                    card_id,
                    payload,
                    action.clone(),
                )?;
            } else {
                player.schedule_round_space_grant_action(
                    ctx.round,
                    round,
                    card_id,
                    payload,
                    action.clone(),
                )?;
            }
        } else {
            player.schedule_round_space_delivery(round, card_id, payload);
        }
    }
    *ctx.player = player;
    Ok(EffectResult::Resolved)
}

pub(super) fn handle_on_play_register_board_space_occ_payment(
    ctx: &mut DispatchContext<'_>,
    rule: &crate::field_sow_occ_ops::BoardSpaceOccupationPaymentRule,
) -> Result<EffectResult, String> {
    crate::field_sow_occ_ops::register_board_space_occupation_payment(ctx.player, rule.clone());
    Ok(EffectResult::Resolved)
}

pub(super) fn handle_on_play_add_animal_to_space_and_gain_per_space_animal(
    ctx: &mut DispatchContext<'_>,
    space: Space,
    animal: Animal,
    add_amount: u32,
    gain_grain: u32,
    gain_food_per_animal: u32,
) -> Result<EffectResult, String> {
    let mut total_on_space = add_amount;
    if let Some(animal_accums) = ctx.animal_accumulations_mut.as_deref_mut() {
        let expected = match space {
            Space::SheepMarket => Some(Animal::Sheep),
            Space::PigMarket => Some(Animal::Boar),
            Space::CattleMarket => Some(Animal::Cattle),
            _ => None,
        };
        if expected == Some(animal) {
            let entry = animal_accums.entry(space).or_insert(0);
            *entry = entry.saturating_add(add_amount);
            total_on_space = *entry;
        }
    }
    let grain = total_on_space.saturating_mul(gain_grain);
    if grain > 0 {
        ctx.player.supply.gain(Good::Grain, grain);
    }
    let food = total_on_space.saturating_mul(gain_food_per_animal);
    if food > 0 {
        ctx.player.supply.gain(Good::Food, food);
    }
    Ok(EffectResult::Resolved)
}

use super::*;
use crate::future_delivery_ops::{
    execute_optional_payment_schedule, OptionalPaymentScheduleRule, RoundStartPlanChoice,
};
use crate::model::RoundSpacePayload;

pub(super) fn handle_start_round_gain(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    good: &Good,
    amount: u32,
    house: &Option<House>,
    rooms: &Option<u8>,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    let house_ok = house.is_none_or(|h| p.house == h);
    let rooms_ok = rooms.is_none_or(|r| p.rooms() == usize::from(r));
    if house_ok && rooms_ok {
        let next = p
            .supply
            .get(*good)
            .checked_add(amount)
            .ok_or("resource overflow")?;
        p.supply.set(*good, next);
    }
    Ok(EffectResult::Resolved)
}

// C111 小動物飼育員: at the round-start trigger, grant the gain when the
// owner's food stock is at least the current round number (e.g. 8+ food in
// round 8). The condition itself was already checked by
// `effect_condition_holds`; re-checking here keeps the handler correct for
// every call site (execute_chosen_triggers included).
//
// Timing: the official card text judges "before the start of each round"
// (data/bga-card-specs/C111.json), so the production path must hand this
// handler the PRE-distribution food stock. `Game::start_round` therefore
// consumes the delayed well AFTER this dispatch, and the boundary
// 直前7飯＋井戸1飯 (7 food + a well food for round 8 → no grant) is pinned by
// tests/c111_well_food_timing.rs.
pub(super) fn handle_start_round_gain_if_food_at_least_round(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    good: &Good,
    amount: u32,
    round: u8,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    if p.supply.food >= u32::from(round) {
        let next = p
            .supply
            .get(*good)
            .checked_add(amount)
            .ok_or("resource overflow")?;
        p.supply.set(*good, next);
    }
    Ok(EffectResult::Resolved)
}

// B114 子なし (Childless): at round start, if the owner has exactly `family`
// family members and at least `rooms_at_least` rooms, gain `amount` of
// `good`. Spec conditions: `family_exactly` (2) + `rooms_at_least` (3).
// The spec's second step (choose 1 grain or 1 vegetable) is recorded as
// needs_resolution in the PR and is deliberately not implemented here.
pub(super) fn handle_start_round_gain_if_family_and_rooms(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    family: u32,
    rooms_at_least: u8,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    if u32::from(p.family) == family && p.rooms() >= usize::from(rooms_at_least) {
        let next = p
            .supply
            .get(*good)
            .checked_add(amount)
            .ok_or("resource overflow")?;
        p.supply.set(*good, next);
    }
    Ok(EffectResult::Resolved)
}

// A157 ボヘミアン (Bohemian): at round start, if the Lessons space has at
// least `min` occupants, gain `amount` of `good`. The occupants are read
// from the used-space set the dispatcher carries (`public.used`).
//
// Engine-timing note (needs_resolution, see PR body): `Game::start_round`
// clears `public.used` before dispatching round-start triggers, so the
// production path always hands this handler an empty set and the card stays
// dormant there. The handler itself is correct whenever a dispatch carries
// the occupants (covered by the positive test).
pub(super) fn handle_start_round_gain_if_lessons_occupants(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    min: u32,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    let occupants = u32::from(ctx.used_spaces.contains(&Space::Lessons));
    if occupants >= min {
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

// A049 営巣地 (Nest Site): at round start, if the `space` accumulation holds
// at least `min` AND grew this round, gain `amount` of `good`. "Grew this
// round" means the per-round refill landed on a non-empty accumulation: the
// dispatcher runs right after the refill, so `current > per_round_amount`
// identifies exactly that case (current = pre-refill + per-round amount).
//
// The per-round amount comes from `Space::accumulation` (the base refill);
// `Space::accumulation_for` differs from it only for Hollow at 4 players,
// which no card configures for this effect, and the handler has no
// player-count context.
pub(super) fn handle_start_round_gain_if_accumulation_grew(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    space: Space,
    min: u32,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    let current = ctx
        .accumulations
        .as_deref()
        .and_then(|map| map.get(&space).copied())
        .unwrap_or(0);
    let per_round = space.accumulation().map(|(_, n)| n).unwrap_or(0);
    if current >= min && current > per_round {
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

// D054 マスの池 (Trout Pool): at round start, if the `space` accumulation
// holds at least `min` (no "grew this round" requirement — unlike A049
// 営巣地 above), gain `amount` of `good`. The accumulation map is read
// read-only through `DispatchContext`; dispatches without the map grant
// nothing, and the map is never mutated. Food comes from the general
// supply, never depleting the space's standing food.
pub(super) fn handle_start_round_gain_if_accumulation_at_least(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    space: Space,
    min: u32,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    let current = ctx
        .accumulations
        .as_deref()
        .and_then(|map| map.get(&space).copied())
        .unwrap_or(0);
    if current >= min {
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

// C157 資源分析者 (Resource Analyzer): before each round starts, if the owner
// holds strictly more than EVERY other seat in at least `min_kinds` of the
// four building-resource kinds (wood, clay, reed, stone), gain `amount` of
// `good` from the general supply. The comparison reads the round-start
// `all_players` snapshot and each seat's public supply; a tie in a kind means
// the owner is not "more than every other player" for that kind, so the kind
// does not count. Nothing is deducted from the other seats.
pub(super) fn handle_start_round_gain_if_more_building_resources_than_all(
    ctx: &mut DispatchContext<'_>,
    owner: usize,
    all_players: &[Player],
    min_kinds: u32,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    const BUILDING_RESOURCES: [Good; 4] = [Good::Wood, Good::Clay, Good::Reed, Good::Stone];
    let Some(owner_player) = all_players.get(owner) else {
        return Ok(EffectResult::Resolved);
    };
    let kinds = BUILDING_RESOURCES
        .iter()
        .filter(|&&resource| {
            let mine = owner_player.supply.get(resource);
            all_players
                .iter()
                .enumerate()
                .all(|(seat, other)| seat == owner || mine > other.supply.get(resource))
        })
        .count() as u32;
    if kinds >= min_kinds {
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

// C159 漁師の友人 (Fisherman's Friend): at round start, if the goods standing
// on the `higher` accumulation space exceed those on `lower`, gain the
// positive difference in `good` from the general supply. The printed text
// names food on the 小劇場 (Traveling Players) space versus food on 漁
// (Fishing); both counts come from the public `accumulations` map threaded
// read-only through `DispatchContext`. Dispatches without the map grant
// nothing, and the standing goods on either space are never consumed.
pub(super) fn handle_start_round_gain_accumulation_difference(
    ctx: &mut DispatchContext<'_>,
    higher: Space,
    lower: Space,
    good: &Good,
) -> Result<EffectResult, String> {
    let (higher_count, lower_count) = match ctx.accumulations.as_deref() {
        Some(map) => (
            map.get(&higher).copied().unwrap_or(0),
            map.get(&lower).copied().unwrap_or(0),
        ),
        None => (0, 0),
    };
    let amount = higher_count.saturating_sub(lower_count);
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

/// D079 Carrot Museum: at the end of a listed round (`EventKind::RoundEnd`),
/// gain one stone per vegetable field still growing vegetables and one wood
/// per vegetable in the owner's personal supply. The field count uses the
/// shared declared-field helper, so a farm field with several vegetables
/// counts once and a declared card field counts only up to its declared
/// field count; vegetables on fields and in supply are counted separately.
/// The round set itself is judged by the condition scan
/// (`effect_condition_holds`); this handler only grants.
pub(super) fn handle_round_end_gain_from_vegetables(
    ctx: &mut DispatchContext<'_>,
) -> Result<EffectResult, String> {
    let stone = crate::cards::declared_crop_fields_growing(ctx.player, Crop::Vegetable);
    let wood = ctx.player.supply.get(Good::Vegetable);
    let p = &mut ctx.player;
    let next_stone = p
        .supply
        .get(Good::Stone)
        .checked_add(stone)
        .ok_or("resource overflow")?;
    let next_wood = p
        .supply
        .get(Good::Wood)
        .checked_add(wood)
        .ok_or("resource overflow")?;
    p.supply.set(Good::Stone, next_stone);
    p.supply.set(Good::Wood, next_wood);
    Ok(EffectResult::Resolved)
}

/// B139 森林科学者 (Forest Scientist): at each round's Return Home phase
/// (`EventKind::RoundEnd`, harvest rounds included) with no wood standing on
/// the board's wood accumulation spaces (Forest / Copse / Grove), grant the
/// printed tier: `food_rounds_1_4` food in rounds 1-4, `food_round_5_plus`
/// food from round 5 on. The board-wood condition is judged by the condition
/// scan from the accumulations map threaded read-only through
/// `Game::dispatch_round_end` (the V03
/// `board_accumulation_total(Good(Wood)) == 0` reading); this handler only
/// grants, so a map-less dispatch never reaches it. Food comes from the
/// general supply.
pub(super) fn handle_round_end_gain_if_board_wood_empty(
    ctx: &mut DispatchContext<'_>,
    food_rounds_1_4: u32,
    food_round_5_plus: u32,
) -> Result<EffectResult, String> {
    let amount = if ctx.round <= 4 {
        food_rounds_1_4
    } else {
        food_round_5_plus
    };
    let p = &mut ctx.player;
    let next = p
        .supply
        .get(Good::Food)
        .checked_add(amount)
        .ok_or("resource overflow")?;
    p.supply.set(Good::Food, next);
    Ok(EffectResult::Resolved)
}

/// B070 新規購入 (New Purchase): before each round that ends with a harvest
/// starts, the owner may buy crops with food, at most 1 unit per kind
/// (printed: 2 food -> 1 grain, 4 food -> 1 vegetable). The spec marks the
/// step non-optional; the engine applies each offer whose food cost the
/// owner can pay (an offer that is skipped spends nothing), which keeps the
/// "up to 1 per kind" bound by construction.
pub(super) fn handle_start_round_buy_crops_if_harvest_round(
    ctx: &mut DispatchContext<'_>,
    offers: &[crate::cards::StartRoundPurchaseOffer],
) -> Result<EffectResult, String> {
    // "収穫のある各ラウンド" - only harvest rounds (4/7/9/11/13/14) trigger.
    if !crate::model::HARVEST_ROUNDS.contains(&ctx.round) {
        return Ok(EffectResult::Resolved);
    }
    for offer in offers {
        if ctx.player.supply.food < offer.cost_food {
            continue;
        }
        // Atomic per offer: pay on a copy, commit only when the payment holds.
        let mut paid = ctx.player.supply.clone();
        paid.pay(Good::Food, offer.cost_food)?;
        ctx.player.supply = paid;
        gain_good(ctx, offer.gain_good, offer.gain_amount)?;
    }
    Ok(EffectResult::Resolved)
}

/// B110 路面舗装工 (Pavior): each preparation-phase end with 1+ stone in
/// stock gains 1 food (printed card: in round 14, 1 vegetable instead). The
/// engine's round-start dispatch runs right after the accumulation refill,
/// which is the end of the preparation phase, so this is the site.
pub(super) fn handle_start_round_gain_if_stone_stock(
    ctx: &mut DispatchContext<'_>,
    good: &Good,
    amount: u32,
    round14_good: &Good,
    round14_amount: u32,
    round: u8,
) -> Result<EffectResult, String> {
    if ctx.player.supply.stone < 1 {
        return Ok(EffectResult::Resolved);
    }
    let (gain, gain_amount) = if round == 14 {
        (*round14_good, round14_amount)
    } else {
        (*good, amount)
    };
    gain_good(ctx, gain, gain_amount)
}

/// Wood has already been credited. Queue only the action, so a hand minor
/// can spend that wood and resolving the offer cannot credit it twice.
pub(super) fn queue_task_artisan_minor(
    ctx: &mut DispatchContext<'_>,
) -> Option<crate::model::RoundSpaceDelivery> {
    use crate::model::{RoundSpaceAction, RoundSpaceDelivery, RoundSpaceGrantedAction};

    // A hand play moves cards between zones. Do not open that transaction
    // if the played source is also present in an unplayed zone (the move
    // could never satisfy CardState::validate_location_invariant).
    if ctx
        .cards
        .undealt
        .iter()
        .chain(ctx.cards.hands.iter().flatten())
        .chain(ctx.cards.discarded.values().flatten())
        .any(|id| id == "A096")
    {
        return None;
    }
    let playable = ctx.cards.hands[ctx.card_owner].iter().any(|id| {
        ctx.card_set.definition(id).is_some_and(|card| {
            card.kind == crate::cards::CardKind::MinorImprovement
                && crate::cards::can_play(ctx.card_set, card, ctx.player, ctx.round, 0)
        })
    });
    if !playable {
        return None;
    }
    let entry = RoundSpaceDelivery {
        card_id: "A096".into(),
        payload: RoundSpacePayload::Marker,
        action: Some(RoundSpaceAction::ChooseAction {
            options: vec![RoundSpaceGrantedAction::MinorImprovement],
        }),
    };
    ctx.player
        .round_space_deliveries
        .entry(ctx.round)
        .or_default()
        .push(entry.clone());
    Some(entry)
}

/// A096 受注生産職人 (Task Artisan): each preparation phase in which a NEW
/// stone accumulation space (Western/Eastern Quarry round card) appears
/// grants 1 wood and a Minor Improvement action. `revealed_round_cards`
/// is the round deck in reveal order, so its LAST entry is the card this
/// round revealed - the space that has just appeared.
pub(super) fn handle_start_round_gain_if_stone_space_revealed(
    ctx: &mut DispatchContext<'_>,
    good: &Good,
    amount: u32,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    let revealed_now = trigger_data
        .revealed_round_cards
        .last()
        .is_some_and(|card| {
            matches!(
                card,
                crate::model::RoundCard::WesternQuarry | crate::model::RoundCard::EasternQuarry
            )
        });
    if !revealed_now {
        return Ok(EffectResult::Resolved);
    }
    gain_good(ctx, *good, amount)?;
    // The round opening collects all seats' due actions in start-player order.
    queue_task_artisan_minor(ctx);
    Ok(EffectResult::Resolved)
}

/// C021 石の心臓 (Heart of Stone): each preparation phase in which a NEW stone
/// accumulation space (Western/Eastern Quarry round card) appears grows the
/// owner's family by one member immediately without placing a person, while a
/// room is free (`rooms + extra_housing > family`, family below the
/// 5-member cap). `revealed_round_cards.last()` is the round card just
/// revealed - the same reveal reading `handle_start_round_gain_if_stone_space_revealed`
/// uses for A096. The round-start dispatch has no player-decision channel and
/// the printed effect is mandatory (`optional: false`), so the growth lands
/// deterministically whenever the room condition holds (B089 family).
pub(super) fn handle_start_round_family_growth_if_stone_space_revealed(
    ctx: &mut DispatchContext<'_>,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    let revealed_now = trigger_data
        .revealed_round_cards
        .last()
        .is_some_and(|card| {
            matches!(
                card,
                crate::model::RoundCard::WesternQuarry | crate::model::RoundCard::EasternQuarry
            )
        });
    if !revealed_now {
        return Ok(EffectResult::Resolved);
    }
    let capacity = ctx.player.rooms() + usize::from(ctx.player.extra_housing);
    if ctx.player.family < 5 && usize::from(ctx.player.family) < capacity {
        ctx.player.family += 1;
        ctx.player.newborns += 1;
    }
    Ok(EffectResult::Resolved)
}

/// B116 岸辺の林業者 (Shoreforester): each time the empty Reed Bank
/// accumulation space receives its reeds in the preparation phase, gain 1
/// wood. The engine refills every accumulation space exactly once per round
/// immediately before the round-start dispatch, and the Reed Bank refill is
/// always 1 reed at every player count, so a standing count of exactly 1 is
/// precisely "the space was empty and received its reed this round" (the
/// same grew-this-round reading A049 営巣地 uses).
/// E168 Apprentice Animal Trainer: at the start of each round, gain 1
/// animal per unoccupied room of the owner's house -- sheep for wood
/// rooms, boar for clay rooms, cattle for stone rooms. Unoccupied
/// rooms are rooms minus family (floored at 0); the house material is
/// the single Player::house value, so every empty room yields the
/// animal of that material. Animals are placed with the standard
/// gained-animal auto plan (pasture, stable, pet, then discard), the
/// same route round-space animal deliveries take
/// (collect_round_deliveries), and acquisition bonuses are
/// re-evaluated afterwards since a gain completes here.
pub(super) fn handle_start_round_gain_animal_per_unoccupied_room_by_house(
    ctx: &mut DispatchContext<'_>,
    wood_animal: Animal,
    clay_animal: Animal,
    stone_animal: Animal,
) -> Result<EffectResult, String> {
    let player = &mut *ctx.player;
    let unoccupied = player.rooms().saturating_sub(usize::from(player.family)) as u32;
    if unoccupied == 0 {
        return Ok(EffectResult::Resolved);
    }
    let house = player.house;
    let animal = match house {
        House::Wood => wood_animal,
        House::Clay => clay_animal,
        House::Stone => stone_animal,
    };
    let plan = auto_animal_plan(player, animal, unoccupied);
    let definitions = &ctx.card_set.definitions;
    crate::engine::place_animals(player, &plan, unoccupied, definitions)?;
    let card_set = ctx.card_set;
    award_animal_acquisition_bonuses(card_set, player)?;
    Ok(EffectResult::Resolved)
}

pub(super) fn handle_start_round_gain_if_reed_bed_received_reed(
    ctx: &mut DispatchContext<'_>,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    let standing = ctx
        .accumulations
        .as_deref()
        .and_then(|map| map.get(&Space::ReedBank).copied())
        .unwrap_or(0);
    if standing != 1 {
        return Ok(EffectResult::Resolved);
    }
    gain_good(ctx, *good, amount)
}

// E088 柵作りの達人 (Master Fencer): once the owner lives in a stone
// house, at the start of each round the owner may pay 2 wood to build 3
// fences or 3 wood to build 4 fences. The round-start dispatch has no
// player-decision channel (`pause_permitted: false`; PR #385 finding
// (c)), so the tier choice is pre-recorded in `Player::round_start_plans`
// as `RoundStartPlanChoice::Select("2:3" | "3:4")` (C064 precedent) and
// consumed below; without a recorded plan (or with `Skip`) the card
// stays dormant: no payment, no fences, no pending. Placement uses the
// engine's ordinary single-cell fencing path deterministically on a
// trial clone, and the wood payment is committed only when the printed
// number of new fence segments can actually be built — an unaffordable
// or unbuildable choice spends nothing (atomic, never guessed).
pub(super) fn handle_start_round_build_fences_if_stone_house(
    ctx: &mut DispatchContext<'_>,
    options: &[(u32, u32)],
) -> Result<EffectResult, String> {
    let current_round = ctx.round;
    // The plan is consumed either way so a stale choice never repeats.
    let plan = ctx.player.take_round_start_plan("E088", current_round);
    let Some(RoundStartPlanChoice::Select(key)) = plan else {
        return Ok(EffectResult::Resolved);
    };
    if ctx.player.house != House::Stone {
        return Ok(EffectResult::Resolved);
    }
    let Some(&(wood_cost, fences_target)) = options
        .iter()
        .find(|&&(cost, fences)| key == format!("{cost}:{fences}"))
    else {
        return Ok(EffectResult::Resolved);
    };
    if ctx.player.supply.wood < wood_cost {
        return Ok(EffectResult::Resolved);
    }
    // Build one new single-cell pasture deterministically on a trial
    // clone through the ordinary free single-cell fencing path (the
    // B002/E149 builder, which enforces Empty-cell, adjacency, stable
    // and 15-segment legality). The printed E088 price (2 wood for 3
    // fences / 3 wood for 4) discounts the ordinary 1-wood-per-segment
    // charge, so the printed wood is paid here, atomically, only once
    // exactly the printed number of new segments is actually built.
    // One new cell adds 4 new segments on an empty farmyard, or 3 when
    // it is fenced as a separate pasture adjacent to an existing one
    // (the shared edge is already built) - hence the \"2:3\" tier needs
    // an existing pasture to extend from; on an empty farmyard only
    // the \"3:4\" tier is reachable, and an unreachable choice spends
    // nothing.
    let mut trial = ctx.player.clone();
    let before = trial.fences.len();
    let Some(cell) = crate::engine::free_single_cell_pasture_candidates(&trial)
        .into_iter()
        .find(|&cell| {
            let shared = crate::model::neighbors(cell)
                .iter()
                .filter(|&&j| matches!(trial.farm[j].tile, crate::model::Tile::Pasture { .. }))
                .count();
            let new_segments = 4u32.saturating_sub(shared as u32);
            new_segments == fences_target
        })
    else {
        return Ok(EffectResult::Resolved);
    };
    if crate::engine::build_free_single_cell_pasture(&mut trial, cell).is_err() {
        return Ok(EffectResult::Resolved);
    }
    if trial.fences.len() - before != usize::try_from(fences_target).unwrap_or(usize::MAX) {
        return Ok(EffectResult::Resolved);
    }
    trial.supply.pay(Good::Wood, wood_cost)?;
    *ctx.player = trial;
    Ok(EffectResult::Resolved)
}

/// B089 馬手 (Groom): once the owner lives in a stone house, at the start of
/// each round they may build exactly 1 stable for `wood_cost` wood. The
/// round-start dispatch has no player-decision channel (`Game::start_round`
/// discards the dispatch Transition and refuses to carry a decision), so -
/// like B009 むち / A001 雨除け - the engine applies the printed build
/// deterministically when the owner can pay and a legal site exists, and
/// does nothing otherwise.
pub(super) fn handle_start_round_build_stable_if_stone_house(
    ctx: &mut DispatchContext<'_>,
    wood_cost: u32,
) -> Result<EffectResult, String> {
    if ctx.player.house != House::Stone || ctx.player.supply.wood < wood_cost {
        return Ok(EffectResult::Resolved);
    }
    let sites = crate::engine::free_stable_site_candidates(
        ctx.player,
        crate::cards::StablePlacementScope::AnySite,
    );
    if let Some(&cell) = sites.first() {
        crate::engine::build_free_stable(ctx.player, cell, wood_cost)?;
    }
    Ok(EffectResult::Resolved)
}

/// C103 青果商 (Green Grocer): at the start of each round the owner may carry
/// out exactly ONE of the printed exchanges (cattle/vegetable 1:1, 2 sheep
/// against 1 vegetable and 2 food against 1 grain, all in both directions).
/// An option is only available while the owner holds the goods it gives. The
/// round-start dispatch has no player-decision channel, so the engine
/// resolves the first affordable option in printed order (a fixed engine
/// policy, same family as B009 むち); "no option affordable" represents
/// declining. The chosen option is applied atomically: it can never pay half.
pub(super) fn handle_start_round_choose_exchange(
    ctx: &mut DispatchContext<'_>,
    options: &[crate::cards::StartRoundExchangeOption],
) -> Result<EffectResult, String> {
    for option in options {
        // The animal half of the printed card cannot be resolved here: this
        // dispatch carries no animal placement plan, so an option that gives
        // or receives animals is skipped (a recorded limitation, not a
        // guessed placement). Only the goods-side options are resolved.
        if !option.give_animals.is_empty() || !option.receive_animals.is_empty() {
            continue;
        }
        let affordable = option
            .give
            .iter()
            .all(|(good, amount)| ctx.player.supply.get(*good) >= *amount);
        if !affordable {
            continue;
        }
        let mut paid = ctx.player.supply.clone();
        for (good, amount) in &option.give {
            paid.pay(*good, *amount)?;
        }
        ctx.player.supply = paid;
        for (good, amount) in &option.receive {
            gain_good(ctx, *good, *amount)?;
        }
        return Ok(EffectResult::Resolved);
    }
    Ok(EffectResult::Resolved)
}

/// E126 収税官 (Tax Collector): once the owner lives in a stone house, at
/// the start of each round they choose exactly one of the printed options
/// (2 wood, 2 clay, 1 reed, 1 stone) and gain it. The stone-house gate is
/// judged here, at the moment the new round opens, so renovating to stone
/// during a round pays from the next round start onward. The round-start
/// dispatch has no player-decision channel (`pause_permitted: false`), so
/// — like C103's `handle_start_round_choose_exchange` and the
/// `OnPlayGainChoice` deterministic default — the engine grants the first
/// printed option (2 wood); the remaining printed options are carried in
/// the definition and covered by
/// `stone_house_and_alt_ops::apply_e126_tax_collector_round_start`.
pub(super) fn handle_start_round_choose_gain_if_stone_house(
    ctx: &mut DispatchContext<'_>,
    options: &[(Good, u32)],
) -> Result<EffectResult, String> {
    if ctx.player.house != House::Stone {
        return Ok(EffectResult::Resolved);
    }
    let Some((good, amount)) = options.first() else {
        return Ok(EffectResult::Resolved);
    };
    gain_good(ctx, *good, *amount)
}

/// E102 獲得者 (Acquirer): at the start of each round the owner may pay food
/// equal to their family size to buy 1 good of their choice from the general
/// supply. PR #490's E102 fix is honored: an unaffordable payment spends
/// nothing (the purchase is conditional). The printed animal options
/// (sheep / wild boar / cattle) need an animal placement plan the
/// round-start channel cannot carry, so the engine's `Good` option list
/// holds the material/crop goods only - a recorded limitation. The
/// round-start dispatch has no player-decision channel, so the engine buys
/// the first printed option that is affordable (a fixed engine policy).
pub(super) fn handle_start_round_buy_good_for_family_food(
    ctx: &mut DispatchContext<'_>,
    options: &[Good],
) -> Result<EffectResult, String> {
    let cost = u32::from(ctx.player.family);
    let Some(good) = options.first().copied() else {
        return Ok(EffectResult::Resolved);
    };
    if ctx.player.supply.food < cost {
        return Ok(EffectResult::Resolved);
    }
    let mut purchased = ctx.player.supply.clone();
    purchased.pay(Good::Food, cost)?;
    let Some(new_amount) = purchased.get(good).checked_add(1) else {
        return Ok(EffectResult::Resolved);
    };
    purchased.set(good, new_amount);
    ctx.player.supply = purchased;
    if good == Good::Grain {
        settle_grain_receipt(
            ctx.player,
            ctx.card_accumulations,
            ctx.card_uses_game,
            ctx.round,
            1,
            crate::trigger_phase::GainSource::CardEffect,
        )?;
    }
    Ok(EffectResult::Resolved)
}

/// A076 わら粘土 (Cob): at the start of each WORK phase (the work phase opens
/// once the preparation phase is over and before the first worker of the
/// round is placed - a distinct point from the round-start dispatch), while
/// the owner holds at least `require_amount` of `require_good` (printed: 1
/// clay), they may exchange `give_amount` of `give` (1 grain) for the printed
/// `receive` goods (2 clay + 1 food). Optional; the work-phase-start
/// dispatch has no player-decision channel either, so the engine exchanges
/// deterministically when the exchange is possible (fixed engine policy,
/// B009 むち family) and applies it atomically.
pub(super) fn handle_work_phase_start_optional_exchange(
    ctx: &mut DispatchContext<'_>,
    give: Good,
    give_amount: u32,
    receive: &[(Good, u32)],
    require_good: Good,
    require_amount: u32,
) -> Result<EffectResult, String> {
    if ctx.player.supply.get(require_good) < require_amount
        || ctx.player.supply.get(give) < give_amount
    {
        return Ok(EffectResult::Resolved);
    }
    let mut paid = ctx.player.supply.clone();
    paid.pay(give, give_amount)?;
    ctx.player.supply = paid;
    for (good, amount) in receive {
        gain_good(ctx, *good, *amount)?;
    }
    Ok(EffectResult::Resolved)
}

/// Reusable `trigger: work_phase_start` resource gain (e.g. C123 フリーメイソン):
/// at the start of each work phase (after preparation/accumulation refill, before
/// the first worker placement), grant `amount` of `good` when the optional
/// `house` type and exact `rooms` count conditions hold.
pub(super) fn handle_work_phase_start_gain(
    ctx: &mut DispatchContext<'_>,
    good: Good,
    amount: u32,
    house: &Option<House>,
    rooms: &Option<u8>,
) -> Result<EffectResult, String> {
    let house_ok = house.is_none_or(|h| ctx.player.house == h);
    let rooms_ok = rooms.is_none_or(|r| ctx.player.rooms() == usize::from(r));
    if house_ok && rooms_ok {
        gain_good(ctx, good, amount)?;
    }
    Ok(EffectResult::Resolved)
}

/// Reusable `trigger: work_phase_start` bonus-point gain gated by supply
/// thresholds (e.g. E100 博物館の館長): at the start of each work phase, if the
/// owner's supply holds at least `min` of every `(good, min)` in
/// `required_goods`, add `points` to `Player::bonus_points` (leaving printed
/// `card_points` untouched).
pub(super) fn handle_work_phase_start_gain_points_if_resources(
    ctx: &mut DispatchContext<'_>,
    required_goods: &[(Good, u32)],
    points: u32,
) -> Result<EffectResult, String> {
    if required_goods
        .iter()
        .all(|(good, min)| ctx.player.supply.get(*good) >= *min)
    {
        let add = i32::try_from(points).map_err(|_| "bonus point overflow".to_owned())?;
        ctx.player.bonus_points = ctx
            .player
            .bonus_points
            .checked_add(add)
            .ok_or("bonus point overflow")?;
    }
    Ok(EffectResult::Resolved)
}

// C067 ミネラルフィーダー (Mineral Feeder): at round start, if the round
// does not end with a harvest and the owner pastures at least `min` of
// `animal`, gain `amount` of `good`. Spec conditions:
// `round_has_no_harvest` and `animal_count_at_least` with location
// "pasture", so only pasture-held animals count (stable/pet animals are
// excluded on purpose).
pub(super) fn handle_start_round_gain_if_no_harvest_and_animals(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    animal: Animal,
    min: u32,
    good: &Good,
    amount: u32,
    round: u8,
) -> Result<EffectResult, String> {
    if crate::model::HARVEST_ROUNDS.contains(&round) {
        return Ok(EffectResult::Resolved);
    }
    let in_pastures: u32 = ctx
        .player
        .pastures
        .iter()
        .filter(|pasture| pasture.animal == Some(animal))
        .map(|pasture| pasture.quantity)
        .sum();
    if in_pastures >= min {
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

/// Reusable `round_start` + `predicate: round_in` handler.
pub(super) fn handle_start_round_gain_in_rounds(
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

// B117 情報屋 (Informant): the end-of-work-phase gain. The condition scan
// already enforced `EventKind::WorkPhaseEnd` plus the strict
// `good > than` supply inequality; this handler applies the fixed gain.
// Re-checked here for defense in depth (chosen-order executor parity).
pub(super) fn handle_after_work_phase_gain_if_resource_greater_than(
    ctx: &mut DispatchContext<'_>,
    good: &Good,
    than: &Good,
    gain: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    if ctx.player.supply.get(*good) <= ctx.player.supply.get(*than) {
        return Ok(EffectResult::Resolved);
    }
    let p = &mut ctx.player;
    let next = p
        .supply
        .get(*gain)
        .checked_add(amount)
        .ok_or("resource overflow")?;
    // Printed "after each work phase", so A053 must not count it. Gains "at
    // the end of" the phase share this event and do count.
    p.supply.set_uncounted(*gain, next);
    Ok(EffectResult::Resolved)
}

// E158 Stone Custodian: at the end of each work phase, gain `amount` of
// `good` per listed accumulation space currently holding at least 1 unit
// (counted per space, not per unit). The condition scan already gated the
// site to `EventKind::WorkPhaseEnd` with the live accumulation snapshot;
// re-counted here for defense in depth (chosen-order executor parity).
pub(super) fn handle_end_of_work_phase_gain_per_accumulation_space_with_good(
    ctx: &mut DispatchContext<'_>,
    spaces: &[Space],
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    let Some(board) = ctx.accumulations.as_deref() else {
        return Ok(EffectResult::Resolved);
    };
    let count = spaces
        .iter()
        .filter(|space| board.get(*space).copied().unwrap_or(0) > 0)
        .count() as u32;
    let gain = amount.checked_mul(count).ok_or("resource overflow")?;
    if gain == 0 {
        return Ok(EffectResult::Resolved);
    }
    let p = &mut ctx.player;
    let next = p
        .supply
        .get(*good)
        .checked_add(gain)
        .ok_or("resource overflow")?;
    p.supply.set(*good, next);
    Ok(EffectResult::Resolved)
}

// B140 農場労働者 (Farmyard Worker): the end-of-work-phase gain. The condition
// scan already gated the site to `EventKind::WorkPhaseEnd` and required at
// least one farmyard good placed by a worker action this phase; re-checked
// here for defense in depth.
pub(super) fn handle_end_of_work_phase_gain_if_farmyard_good_placed(
    ctx: &mut DispatchContext<'_>,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    if p.work_phase_farmyard_goods_placed == 0 {
        return Ok(EffectResult::Resolved);
    }
    let next = p
        .supply
        .get(*good)
        .checked_add(amount)
        .ok_or("resource overflow")?;
    p.supply.set(*good, next);
    Ok(EffectResult::Resolved)
}

// B160 飲み屋の亭主 (Pub Owner): the end-of-work-phase gain. The condition
// scan already gated the site to `EventKind::WorkPhaseEnd` and required
// every listed space inside the round's used set (the handler threads the
// same `used_spaces` snapshot through `PhaseTriggerData`); re-checked here
// for defense in depth (chosen-order executor parity).
pub(super) fn handle_end_of_work_phase_gain_if_spaces_occupied(
    ctx: &mut DispatchContext<'_>,
    spaces: &[Space],
    good: &Good,
    amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if !spaces
        .iter()
        .all(|space| trigger.used_spaces.contains(space))
    {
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

// E143 炭鉱夫 (Hewer): from round 3 onward, if every clay accumulation
// space is unoccupied at the work-phase end, gain the printed goods.
// The condition scan already gated the site to WorkPhaseEnd, the round
// floor and the all-unoccupied check; re-checked here for defense in
// depth (chosen-order executor parity), mirroring the B160 handler.
pub(super) fn handle_end_of_work_phase_gain_if_spaces_unoccupied(
    ctx: &mut DispatchContext<'_>,
    spaces: &[Space],
    min_round: u8,
    gains: &[(Good, u32)],
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if ctx.round < min_round {
        return Ok(EffectResult::Resolved);
    }
    if spaces
        .iter()
        .any(|space| trigger.used_spaces.contains(space))
    {
        return Ok(EffectResult::Resolved);
    }
    for (good, amount) in gains {
        let next = ctx
            .player
            .supply
            .get(*good)
            .checked_add(*amount)
            .ok_or("resource overflow")?;
        ctx.player.supply.set(*good, next);
    }
    Ok(EffectResult::Resolved)
}

// A090 鋤職人 (Plow Driver): at each round start, if the owner lives in a
// stone house, may pay 1 food to plow exactly 1 field. Optional.
// ENGINE LIMITATION: dormant — needs a field-location decision channel.
pub(super) fn handle_start_round_plow_field_if_house(
    _ctx: &mut DispatchContext<'_>,
    _player: usize,
    _house: &House,
    _food_cost: u32,
    _fields: u32,
    _trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    // Dormant by design: the effect is optional and needs a field-location
    // decision the round-start dispatcher cannot represent (see the
    // `effect_condition_holds` note). The scan never reaches this handler
    // today; reaching it is a bug, so stay a resolved no-op rather than
    // creating an unresolvable pending decision (PR #385 finding (c)).
    Ok(EffectResult::Resolved)
}

// A151 吟遊楽人 (Minstrel): at each round start in rounds 1-4, if the round
// action space for that round is unused (no worker placed), copy its effect.
// ENGINE LIMITATION: dormant — copying a space action has no engine
// vocabulary (executing a space action without placing a worker).
pub(super) fn handle_start_round_copy_unused_round_space(
    _ctx: &mut DispatchContext<'_>,
    _player: usize,
    _max_round: u8,
    _round_now: u8,
    _trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    // Dormant by design: copying an arbitrary round space's effect means
    // executing that space's action without a worker, which the engine has no
    // vocabulary for. Documented limitation; the scan never reaches this
    // handler (see the `effect_condition_holds` note), and reaching it stays
    // a resolved no-op rather than an unresolvable pending decision.
    Ok(EffectResult::Resolved)
}

// B097 学者 (Scholar): at each round start, if the owner has a stone house,
// may either pay 1 food to play an occupation from hand, or pay the normal
// cost to play a minor improvement from hand. Optional; two distinct choices.
// ENGINE LIMITATION: dormant — needs a hand-card choice channel.
pub(super) fn handle_start_round_play_card_if_stone_house(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    occupation_food_cost: u32,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    use crate::cards::CardKind;
    use crate::model::{RoundSpaceAction, RoundSpaceDelivery, RoundSpaceGrantedAction};
    if trigger_data.site != crate::registry::EventKind::RoundStart
        || ctx.player.house != House::Stone
    {
        return Ok(EffectResult::Resolved);
    }
    let owner = ctx.card_owner;
    let hand = ctx.cards.hands.get(owner).map(Vec::as_slice).unwrap_or(&[]);
    let occupation_playable = ctx.player.supply.get(Good::Food) >= occupation_food_cost
        && hand.iter().any(|id| {
            ctx.card_set.definition(id).is_some_and(|card| {
                card.kind == CardKind::Occupation
                    && crate::cards::can_play(ctx.card_set, card, ctx.player, ctx.round, 0)
            })
        });
    let minor_playable = hand.iter().any(|id| {
        ctx.card_set.definition(id).is_some_and(|card| {
            card.kind == CardKind::MinorImprovement
                && crate::cards::can_play(ctx.card_set, card, ctx.player, ctx.round, 0)
        })
    });
    if !occupation_playable && !minor_playable {
        return Ok(EffectResult::Resolved);
    }
    let mut options = Vec::new();
    if occupation_playable {
        options.push(RoundSpaceGrantedAction::FreeOccupation);
    }
    if minor_playable {
        options.push(RoundSpaceGrantedAction::MinorImprovement);
    }
    ctx.player
        .round_space_deliveries
        .entry(ctx.round)
        .or_default()
        .push(RoundSpaceDelivery {
            card_id: "B097".to_owned(),
            payload: RoundSpacePayload::Marker,
            action: Some(RoundSpaceAction::ChooseAction { options }),
        });
    Ok(EffectResult::Resolved)
}

// B106 清廉潔白な人 (Moral Crusader): immediately before each round begins,
// if any round action space holds goods the owner would receive, gain 1
// food. Unconditional gain when the condition met; the condition site is
// checked by effect_condition_holds, the goods check happens here.
//
// Interpretation note (recorded for human confirmation, AGENTS.md rule 3):
// the BGA wiki text (checked 2026-11-14, spec `data/bga-card-specs/B106.json`)
// reads, in this engine's terms, "goods on round action spaces". The engine's
// single `accumulations` map also covers the base action spaces (Forest,
// ClayPit, ...), which are NOT round spaces, so this handler restricts the
// check to the revealed round cards' spaces. A stricter reading ("upcoming"
// = not-yet-started round spaces) is currently unsatisfiable in the engine
// because no effect can place goods on future round spaces yet.
pub(super) fn handle_start_round_gain_if_goods_on_round_spaces(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    good: &Good,
    amount: u32,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    // Round-card spaces only: the base action spaces share the
    // `accumulations` map but are not round spaces, so they must not satisfy
    // the condition. Only the round-start dispatcher threads `accumulations`
    // in (`None` elsewhere), so the Option gates the check naturally.
    let has_round_space_goods = trigger_data.revealed_round_cards.iter().any(|card| {
        ctx.accumulations
            .as_deref()
            .is_some_and(|map| map.get(&Space::from(*card)).is_some_and(|&n| n > 0))
    });
    if has_round_space_goods {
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

// B135 栄養士 (Nutrition Expert): at each round start, may exchange 1 animal
// of any owned type, 1 grain, and 1 vegetable for 5 food and 2 points.
// Optional.
// ENGINE LIMITATION: dormant — needs a given-animal choice channel.
#[allow(clippy::too_many_arguments)] // the exchange vocabulary is fixed: 3 give slots + 2 receive slots
pub(super) fn handle_start_round_exchange_for_food_and_points(
    _ctx: &mut DispatchContext<'_>,
    _player: usize,
    _give_animal: bool,
    _give_grain: u32,
    _give_vegetable: u32,
    _receive_food: u32,
    _receive_points: i32,
    _trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    // Dormant by design: the exchange is optional and the given-animal choice
    // is a player decision the round-start dispatcher cannot represent (see
    // the `effect_condition_holds` note). Resolved no-op, never an
    // unresolvable pending decision (PR #385 finding (c)).
    Ok(EffectResult::Resolved)
}

// C064 穀物蒸留酒製造所 (Corn Schnapps Distillery): at each round start,
// may pay 1 grain to place 1 food on each of the next 4 round action
// spaces. The food would be added to those spaces' accumulations and be
// available when those rounds are reached. Optional.
// The spend-vs-keep decision cannot be paused for here: `GameState::
// start_round` discards the dispatch Transition, so a pending created in
// the round-start dispatch would brick the next round boundary (PR #385
// finding (c)). Instead the owner's choice is pre-recorded in
// `Player::round_start_plans` (the round-start plan channel, see
// `future_delivery_ops.rs`) and consumed below; without a recorded plan
// the card stays dormant: no payment, no pending, no state change.
pub(super) fn handle_start_round_place_food_on_next_round_spaces(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    grain_cost: u32,
    food_per_space: u32,
    num_spaces: u8,
    _trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    let current_round = ctx.round;

    // Dormant unless the owner pre-recorded a pay decision for this round.
    // The plan is consumed either way so a stale Pay never repeats later.
    let Some(RoundStartPlanChoice::Pay) = ctx.player.take_round_start_plan("C064", current_round)
    else {
        return Ok(EffectResult::Resolved);
    };

    // Build the payment rule: pay grain_cost, schedule food on next num_spaces rounds.
    let rule = OptionalPaymentScheduleRule {
        card_id: "C064".to_owned(),
        cost_good: Good::Grain,
        cost_amount: grain_cost,
        max_uses_per_round: 1,
        offsets: (1..=num_spaces).collect(),
        payload: RoundSpacePayload::Good {
            good: Good::Food,
            amount: food_per_space,
        },
        action: None,
        require_at_least_one_valid_round: true,
    };

    // Atomically pay and schedule. Insufficient grain or a round past the
    // four-space horizon rejects the whole operation, leaving the owner
    // unchanged — never a partial payment.
    let _ = execute_optional_payment_schedule(ctx.player, &rule, current_round);
    Ok(EffectResult::Resolved)
}

/// Round-start half of `OnPlayPlaceOnRoundSpaces` (B018 草地鍬's field tile;
/// A044/A047/D043: 各ラウンドの
/// はじめにその食料を得る): take everything THIS card placed on the round that
/// just opened.
///
/// Goods go to the owner's supply, animals use the deterministic automatic
/// placement plan, and a field tile is plowed with the engine's deterministic
/// policy (`Player::plow_field` places the first legal cell) so a full farm
/// leaves the printed "may" unsatisfied without failing the round.
/// Deliveries belonging to other cards are put back untouched. Action-bearing
/// reservations (the free plow choice of A019 手押し鋤 / B020 鎖状農具, D091's
/// paid plow, the granted-action grants) are never collected here: they ride
/// the `PendingKind::RoundSpace` owner-choice queue instead.
pub(super) fn handle_start_round_collect_own_round_space(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
) -> Result<EffectResult, String> {
    collect_round_deliveries(
        ctx.player,
        ctx.round,
        Some(card_id),
        ctx.card_set,
        ctx.card_accumulations,
        ctx.card_uses_game,
    )?;
    Ok(EffectResult::Resolved)
}

pub(crate) fn collect_round_deliveries(
    player: &mut crate::model::Player,
    round: u8,
    card_id: Option<&str>,
    card_set: &crate::cards::CardSet,
    card_accumulations: &mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    card_uses_game: &mut BTreeMap<String, u32>,
) -> Result<(), String> {
    let entries = player
        .round_space_deliveries
        .remove(&round)
        .unwrap_or_default();
    let mut others: Vec<crate::model::RoundSpaceDelivery> = Vec::new();
    for delivery in entries {
        if card_id.is_some_and(|id| delivery.card_id != id) || delivery.action.is_some() {
            others.push(delivery);
            continue;
        }
        match delivery.payload {
            crate::model::RoundSpacePayload::Good { good, amount } => {
                let next = player
                    .supply
                    .get(good)
                    .checked_add(amount)
                    .ok_or("resource overflow")?;
                player.supply.set(good, next);
                if good == Good::Grain {
                    settle_grain_receipt(
                        player,
                        card_accumulations,
                        card_uses_game,
                        round,
                        amount,
                        crate::trigger_phase::GainSource::Other,
                    )?;
                }
            }
            crate::model::RoundSpacePayload::Animal { animal, amount } => {
                let plan = auto_animal_plan(player, animal, amount);
                crate::engine::place_animals(player, &plan, amount, &card_set.definitions)?;
            }
            // 置ける / 耕せる: plow when a legal cell exists, otherwise the
            // marker is consumed and nothing is placed (never an error).
            crate::model::RoundSpacePayload::FieldTile => {
                // Result is deliberately ignored: the printed cards are
                // permissive (置ける / 耕せる) and a full farm must not fail
                // the round-start dispatch. Only action-less deliveries
                // (B018 草地鍬, and B020 鎖状農具 in games saved before Issue
                // #2610) reach this arm; the free plow of A019 手押し鋤 /
                // B020 is an owner choice. They share the up-to helper with
                // A020 (PR #813) so placement follows the same legal-cell
                // and adjacency rules as the other plow placements.
                let _ = crate::engine::auto_plow_up_to_fields(player, 1, true);
            }
            // These require a round-start decision/continuation. Never let
            // the legacy automatic collector consume them prematurely.
            crate::model::RoundSpacePayload::Stable
            | crate::model::RoundSpacePayload::Room
            | crate::model::RoundSpacePayload::Marker => others.push(delivery),
        }
    }
    if !others.is_empty() {
        player
            .round_space_deliveries
            .entry(round)
            .or_default()
            .extend(others);
    }
    Ok(())
}

/// B049 天秤 (Scales): grant `amount` of `good` when the owner's
/// improvements in front (base improvements + played minor-improvement
/// cards) and occupations are equal in number. The state is read AFTER
/// the newly placed card's zone move, so both counts include it — the
/// printed timing is "become equal" after each placement
/// (snapshot=after_event). Called from dispatch_play's two dedicated
/// after-play scans only.
pub(super) fn handle_after_placement_gain_if_improvements_equal_occupations(
    ctx: &mut DispatchContext<'_>,
    id: &str,
    event_kind: EventKind,
    good: Good,
    amount: u32,
) -> Result<(), String> {
    let equal = usize::try_from(crate::cards::improvement_count_in_front(
        ctx.card_set,
        ctx.player,
    ))
    .is_ok_and(|improvements| {
        improvements == crate::cards::occupation_count(ctx.card_set, ctx.player)
    });
    if !equal {
        return Ok(());
    }
    consume_budget(ctx.event_budget)?;
    let limit = ctx.card_use_limits.get(id).copied().unwrap_or(u32::MAX);
    check_card_use(ctx.card_uses, id, event_kind, limit)?;
    let next = ctx
        .player
        .supply
        .get(good)
        .checked_add(amount)
        .ok_or("resource overflow")?;
    ctx.player.supply.set(good, next);
    Ok(())
}

pub(super) fn handle_work_phase_start_take_building_material_from_rich_space(
    ctx: &mut DispatchContext<'_>,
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
    let threshold_for = |g: Good| -> Option<u32> {
        match g {
            Good::Wood => Some(6),
            Good::Clay => Some(5),
            Good::Reed => Some(4),
            Good::Stone => Some(4),
            _ => None,
        }
    };
    let mut best: Option<(Space, Good, u32)> = None;
    for space in SPACES {
        let Some((good, _)) = space.accumulation_for(ctx.player_count) else {
            continue;
        };
        let Some(threshold) = threshold_for(good) else {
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
        let total = native.saturating_add(extra);
        if total >= threshold && best.is_none_or(|(_, _, b)| total > b) {
            best = Some((space, good, total));
        }
    }
    if let Some((space, good, _)) = best {
        let native = ctx
            .accumulations
            .as_deref()
            .and_then(|m| m.get(&space).copied())
            .unwrap_or(0);
        if native > 0 {
            if let Some(accums) = ctx.accumulations.as_deref_mut() {
                if let Some(v) = accums.get_mut(&space) {
                    *v -= 1;
                    if *v == 0 {
                        accums.remove(&space);
                    }
                }
            }
            ctx.player.supply.gain(good, 1);
        } else if let Some(extra_map) = ctx.space_extra_goods.as_deref_mut() {
            if let Some(goods) = extra_map.get_mut(&space) {
                if let Some(v) = goods.get_mut(&good) {
                    if *v > 0 {
                        *v -= 1;
                        if *v == 0 {
                            goods.remove(&good);
                        }
                        ctx.player.supply.gain(good, 1);
                    }
                }
                if goods.is_empty() {
                    extra_map.remove(&space);
                }
            }
        }
    }
    Ok(EffectResult::Resolved)
}

pub(super) fn handle_start_round_place_food_and_play_minor(
    ctx: &mut DispatchContext<'_>,
    space: Space,
    food_amount: u32,
) -> Result<EffectResult, String> {
    use crate::model::{RoundSpaceAction, RoundSpaceDelivery, RoundSpaceGrantedAction};

    // Only a table with the printed accumulation space can receive the food.
    if !Space::regular_for(ctx.player_count).contains(&space)
        || ctx.player.supply.food < food_amount
        || !ctx.cards.hands[ctx.card_owner].iter().any(|id| {
            ctx.card_set.definition(id).is_some_and(|card| {
                card.kind == crate::cards::CardKind::MinorImprovement
                    && crate::cards::can_play(
                        ctx.card_set,
                        card,
                        ctx.player,
                        ctx.round,
                        food_amount,
                    )
            })
        })
    {
        return Ok(EffectResult::Resolved);
    }
    // Reserve only the choice. The owner may decline or spend resources
    // on another due reservation before resolving this one.
    ctx.player
        .round_space_deliveries
        .entry(ctx.round)
        .or_default()
        .push(RoundSpaceDelivery {
            card_id: "E152".into(),
            payload: RoundSpacePayload::Marker,
            action: Some(RoundSpaceAction::ChooseAction {
                options: vec![RoundSpaceGrantedAction::MinorImprovement],
            }),
        });
    Ok(EffectResult::Resolved)
}

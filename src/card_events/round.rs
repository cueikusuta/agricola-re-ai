use super::*;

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

/// A096 受注生産職人 (Task Artisan): each preparation phase in which a NEW
/// stone accumulation space (Western/Eastern Quarry round card) appears
/// grants 1 wood (plus one Minor Improvement action on the printed card;
/// this engine has no action-grant slot at a round-start dispatch, which is
/// recorded as a limitation instead of being guessed). `revealed_round_cards`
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
    gain_good(ctx, *good, amount)
}

/// B116 岸辺の林業者 (Shoreforester): each time the empty Reed Bank
/// accumulation space receives its reeds in the preparation phase, gain 1
/// wood. The engine refills every accumulation space exactly once per round
/// immediately before the round-start dispatch, and the Reed Bank refill is
/// always 1 reed at every player count, so a standing count of exactly 1 is
/// precisely "the space was empty and received its reed this round" (the
/// same grew-this-round reading A049 営巣地 uses).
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
    if ctx.player.supply.food < cost {
        return Ok(EffectResult::Resolved);
    }
    let mut paid = ctx.player.supply.clone();
    paid.pay(Good::Food, cost)?;
    ctx.player.supply = paid;
    if let Some(good) = options.first().copied() {
        gain_good(ctx, good, 1)?;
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
    p.supply.set(*gain, next);
    Ok(EffectResult::Resolved)
}

// C084 ライ麦飼料 (Perennial Rye) family (A084/C084/D167): at the end of a
// round WITHOUT a harvest, the owner may pay `grain` grain to breed exactly
// one eligible species (1 offspring). This is NOT a breeding phase: nothing
// here goes through the harvest breeding plan machinery and no
// breeding-phase trigger can fire from it. The condition scan already gated
// the site to `EventKind::RoundEnd` + a non-harvest round; this handler
// re-checks both for the chosen-order executor parity, then applies the
// shared `breeding::special_breed_one` helper (eligibility = same-species
// >= 2 plus room for one more; species picked in sheep -> boar -> cattle
// order; grain from the supply, plus field grain only when the card allows
// it). A failed payment or no eligible species is a silent no-op — the
// round-end dispatcher cannot represent a player decision, so the card's
// printed "may" is resolved greedily (breed when able), exactly like every
// other round-boundary effect in the engine.
pub(super) fn handle_special_breed(
    ctx: &mut DispatchContext<'_>,
    grain: u32,
    allow_field_grain: bool,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.site != EventKind::RoundEnd || crate::model::HARVEST_ROUNDS.contains(&ctx.round) {
        return Ok(EffectResult::Resolved);
    }
    crate::breeding::special_breed_one(ctx.player, grain, allow_field_grain);
    Ok(EffectResult::Resolved)
}

// A054 信用貸し (Credit): at the end of each round WITHOUT a harvest,
// pay `amount` food or take one begging marker when the stock cannot
// cover it (spec `otherwise: begging_marker`; the payment is forced, so
// no decision is needed and the round-end dispatcher resolves it, the
// same greedy rule every round-boundary effect uses). The condition
// scan already gated the site to `EventKind::RoundEnd` + a non-harvest
// round; re-checked here for chosen-order executor parity.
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

// A033 新しい土地 (Big Country) / B033 暖炉 (Mantlepiece): on play, gain
// `points_per_round` bonus points per complete round that has not started yet
// (`cards::remaining_rounds(round) = 14 - round`; current round excluded).
// Points accumulate in `Player::bonus_points` (B132 precedent) and count at
// final scoring; printed card points stay in `card_points`.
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

// A020 畝立て鋤 (Double-Turn Plow): plow UP TO `fields` fields,
// stopping when no legal cell remains (「畑2つまで耕せる」). The
// exact-placement sibling (`auto_plow_fields`) fails instead when the
// farm runs out of legal cells; this card's printed "up to" keeps the
// play alive.
pub(super) fn handle_on_play_plow_up_to_fields(
    ctx: &mut DispatchContext<'_>,
    fields: u32,
    adjacent: bool,
) -> Result<EffectResult, String> {
    crate::engine::auto_plow_up_to_fields(ctx.player, fields, adjacent)?;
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

// A152 夜学生 (Night-School Student): at each round start, if the Lessons
// space was used by fewer players than any other action space this round,
// may pay 1 food to play an occupation from hand.
// ENGINE LIMITATION: dormant — needs all players' used-space analysis plus
// a hand-card choice channel.
pub(super) fn handle_start_round_play_occupation_if_lessons_underused(
    _ctx: &mut DispatchContext<'_>,
    _player: usize,
    _food_cost: u32,
    _trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    // Dormant by design: the condition ("Lessons used by fewer players than
    // any other space") needs every player's used-space set, and the effect
    // needs a hand-card choice the round-start dispatcher cannot represent
    // (see the `effect_condition_holds` note). Resolved no-op, never an
    // unresolvable pending decision (PR #385 finding (c)).
    Ok(EffectResult::Resolved)
}

// B097 学者 (Scholar): at each round start, if the owner has a stone house,
// may either pay 1 food to play an occupation from hand, or pay the normal
// cost to play a minor improvement from hand. Optional; two distinct choices.
// ENGINE LIMITATION: dormant — needs a hand-card choice channel.
pub(super) fn handle_start_round_play_card_if_stone_house(
    _ctx: &mut DispatchContext<'_>,
    _player: usize,
    _occupation_food_cost: u32,
    _trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    // Dormant by design: either choice plays a hand card (occupation for 1
    // food, or a minor for its normal cost), a card-selection decision the
    // round-start dispatcher cannot represent (see the
    // `effect_condition_holds` note). Resolved no-op, never an unresolvable
    // pending decision (PR #385 finding (c)).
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
// ENGINE LIMITATION: dormant — needs a spend-vs-keep decision channel.
pub(super) fn handle_start_round_place_food_on_next_round_spaces(
    _ctx: &mut DispatchContext<'_>,
    _player: usize,
    _grain_cost: u32,
    _food_per_space: u32,
    _num_spaces: u8,
    _trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    // Dormant by design: the effect is optional and needs the spend-vs-keep
    // grain decision the round-start dispatcher cannot represent (see the
    // `effect_condition_holds` note). Resolved no-op, never an unresolvable
    // pending decision (PR #385 finding (c)).
    Ok(EffectResult::Resolved)
}

/// Round-start half of `OnPlayPlaceOnRoundSpaces` (A019/B020 spec steps
/// `take_field_from_round_space` / `plow_field`; A044/A047/D043: 各ラウンドの
/// はじめにその食料を得る): take everything THIS card placed on the round that
/// just opened.
///
/// Goods go to the owner's supply, animals use the deterministic automatic
/// placement plan, and a field tile is plowed with the engine's deterministic
/// policy (`Player::plow_field` places the first legal cell) so a full farm
/// leaves the printed "may" unsatisfied without failing the round.
/// Deliveries belonging to other cards are put back untouched.
pub(super) fn handle_start_round_collect_own_round_space(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
) -> Result<EffectResult, String> {
    let round = ctx.round;
    let entries = ctx
        .player
        .round_space_deliveries
        .remove(&round)
        .unwrap_or_default();
    let mut others: Vec<crate::model::RoundSpaceDelivery> = Vec::new();
    for delivery in entries {
        if delivery.card_id != card_id || delivery.action.is_some() {
            others.push(delivery);
            continue;
        }
        match delivery.payload {
            crate::model::RoundSpacePayload::Good { good, amount } => {
                let next = ctx
                    .player
                    .supply
                    .get(good)
                    .checked_add(amount)
                    .ok_or("resource overflow")?;
                ctx.player.supply.set(good, next);
            }
            crate::model::RoundSpacePayload::Animal { animal, amount } => {
                let plan = auto_animal_plan(ctx.player, animal, amount);
                crate::engine::place_animals(ctx.player, &plan, amount, &ctx.card_set.definitions)?;
            }
            // 置ける / 耕せる: plow when a legal cell exists, otherwise the
            // marker is consumed and nothing is placed (never an error).
            crate::model::RoundSpacePayload::FieldTile => {
                // Result is deliberately ignored: the printed cards are
                // permissive (置ける / 耕せる) and a full farm must not fail
                // the round-start dispatch.
                let _ = ctx.player.plow_field();
            }
            // These require a round-start decision/continuation. Never let
            // the legacy automatic collector consume them prematurely.
            crate::model::RoundSpacePayload::Stable
            | crate::model::RoundSpacePayload::Room
            | crate::model::RoundSpacePayload::Marker => others.push(delivery),
        }
    }
    if !others.is_empty() {
        ctx.player
            .round_space_deliveries
            .entry(round)
            .or_default()
            .extend(others);
    }
    Ok(EffectResult::Resolved)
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

// --- Public Dispatcher Entry Points ---
// Dispatch all phases for a card play action.
//
// Returns `Ok(Transition::Completed)` when the play's Replace/Before phases
// fully resolved. A play-time interrupt (a choice in a card's Before phase)
// canNOT be represented here — the cost/zone move prerequisites are already
// mid-flight on the caller's working clone — so it is aborted with a precise
// `Err` rather than silently dropping a `Transition::Paused` (Issue #268
// R2-P0-2). Test-only probes pause via `dispatch_after_worker` instead; the
// resume contract covers the post-work chain.
// Only the newly played card's Replace/Before effects are resolved (prerequisites gate the play,
// on-play gains/passives apply once). Already-played cards' effects are NOT re-fired.
//
// `is_improvement_action` indicates whether this play originates from a "Major or Minor
// Improvement" action (2016 Lookout p.8: "Each time you take a 'Major or Minor Improvement'
// action to play an improvement from your hand, you also get 3 food."). Only when true does
// the Phase 4b scan for `AfterImprovementPlayedGain` (A109 小商人) run. This excludes
// FamilyGrowthWithRoom/ModestFamilyGrowth + GrowWithMinor (family growth action) and
// Lessons/ExtraLessons + PlayOccupation (occupation action).
///
/// Dispatch the field-gain event for `player`.
///
/// Fires once per field-gaining event after all field tiles in that event
/// have been placed. `DispatchContext::fields_gained_this_event` is set to
/// `fields_gained` so listening effects can grant per-tile rewards/costs
/// (e.g. `custom(["count", "fields_gained_this_event"])`).
///
/// - The `FieldGained` site always fires (any field gain: plow or card-placed
///   field/card field).
/// - When `is_plow` is true, the `FieldPlowed` site fires too, so
///   plow-only triggers (`after_field_plowed`, E164) can distinguish plowing
///   from non-plowing field gains (`after_field_gained`, D104).
///
/// Returns `Transition::Paused` if a listening effect requests a player
/// decision (the generic PendingDecision channel); the engine resumes via
/// `resolve_pending_and_resume`.
pub fn dispatch_field_gained(
    ctx: &mut DispatchContext<'_>,
    player: usize,
    fields_gained: u32,
    is_plow: bool,
    all_players: &[Player],
) -> Result<Transition, String> {
    ctx.fields_gained_this_event = fields_gained;
    let trigger_data = PhaseTriggerData {
        space: None,
        improvement: None,
        baked: false,
        previous_player: None,
        used_spaces: std::collections::BTreeSet::new(),
        site: EventKind::FieldGained,
        event_kind: EventKind::FieldGained,
        revealed_round_cards: Vec::new(),
        c066_take_food_instead: false,
        sow_detail: None,
        all_accumulated_animals_accommodated: false,
    };
    // All field gains (plow or card-placed) fire `after_field_gained`.
    let mut result = resolve_phase(
        ctx,
        player,
        TriggerPhase::After,
        &trigger_data,
        all_players,
        false, // field-gain dispatch is not part of the post-work chain
    )?;
    if is_plow {
        // Plowing also fires `after_field_plowed` for plow-only triggers.
        let plowed_trigger = PhaseTriggerData {
            site: EventKind::FieldPlowed,
            event_kind: EventKind::FieldPlowed,
            ..trigger_data
        };
        result = resolve_phase(
            ctx,
            player,
            TriggerPhase::After,
            &plowed_trigger,
            all_players,
            false,
        )?;
    }
    Ok(result)
}

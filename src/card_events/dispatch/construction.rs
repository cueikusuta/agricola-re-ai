//! Room, stable, renovation, and clay construction event dispatchers.
//! Extracted mechanically from `src/card_events/dispatch.rs` (Issue #3409) with no behavior changes.

use super::*;

/// Resolve shared construction rewards once per successful action. E049
/// pays its owners once on a wooden build; B111 pays only the actor per room.
pub(crate) fn dispatch_room_build_rewards(
    card_set: &CardSet,
    actor: usize,
    previous: &Player,
    players: &mut [Player],
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
) -> Result<(), String> {
    let owner = &mut players[actor];
    for id in &previous.played_cards {
        let Some(card) = card_set.definition(id) else {
            continue;
        };
        for effect in &card.effects {
            let CardEffect::AfterRoomBuildPerRoomFoodPoints {
                house,
                food,
                points,
            } = *effect
            else {
                continue;
            };
            let rooms = rooms_built_of_material(previous, owner, house);
            if rooms == 0 {
                continue;
            }
            let gain_food = rooms.checked_mul(food).ok_or("room food overflow")?;
            let gain_points = rooms
                .checked_mul(points)
                .and_then(|value| i32::try_from(value).ok())
                .ok_or("room points overflow")?;
            let food_after = owner
                .supply
                .food
                .checked_add(gain_food)
                .ok_or("food overflow")?;
            let points_after = owner
                .bonus_points
                .checked_add(gain_points)
                .ok_or("points overflow")?;
            consume_budget(event_budget)?;
            check_card_use(
                card_uses,
                id,
                EventKind::ClayConstruction,
                card_use_limits.get(id).copied().unwrap_or(u32::MAX),
            )?;
            owner.supply.food = food_after;
            owner.bonus_points = points_after;
        }
    }
    if rooms_built_of_material(previous, &players[actor], House::Wood) == 0 {
        return Ok(());
    }
    for seat in crate::room_renovation_events::dispatch_order_from_actor(players.len(), actor) {
        let owner = &mut players[seat];
        // A card acquired by the same action does not observe an earlier build.
        let played = if seat == actor {
            &previous.played_cards
        } else {
            &owner.played_cards
        };
        for id in played {
            let Some(card) = card_set.definition(id) else {
                continue;
            };
            for effect in &card.effects {
                if let CardEffect::AfterAnyWoodRoomBuildGain { good, amount } = *effect {
                    let next = owner
                        .supply
                        .get(good)
                        .checked_add(amount)
                        .ok_or("resource overflow")?;
                    consume_budget(event_budget)?;
                    check_card_use(
                        card_uses,
                        id,
                        EventKind::ClayConstruction,
                        card_use_limits.get(id).copied().unwrap_or(u32::MAX),
                    )?;
                    owner.supply.set(good, next);
                }
            }
        }
    }
    Ok(())
}

/// Settle the actor's automatic stable-build rewards for a build made without
/// a worker placement (C094). The post-work scan compares against its own
/// pre-placement snapshot, which already holds these stables, so a later
/// placement in the same turn cannot pay them again.
///
/// A043/A074, C056, D166 and D168/E114 settle here. A167 (a room in the same
/// turn) and B027 (after the turn) stay with the post-work scan, which counts
/// these stables through `free_action_stables_this_turn`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn dispatch_stable_build_rewards(
    card_set: &CardSet,
    actor: usize,
    previous: &Player,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    card_accumulations: &mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &BTreeSet<Space>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
) -> Result<(), String> {
    if players[actor].occupied_stables() <= previous.occupied_stables() {
        return Ok(());
    }
    let all_players = players.to_vec();
    let mut ctx = DispatchContext {
        card_set,
        player: &mut players[actor],
        card_accumulations,
        cards,
        card_stacks: None,
        improvement_market,
        delayed_well,
        round,
        start_player: actor,
        used_spaces,
        accumulations: None,
        well_food_schedule: None,
        animal_accumulations: None,
        animal_accumulations_mut: None,
        space_extra_goods: None,
        player_count: all_players.len(),
        event_budget,
        card_uses,
        card_uses_game,
        card_use_limits,
        pending,
        actor,
        card_owner: actor,
        beneficiary: actor,
        pause_permitted: false,
        previous_accumulations: None,
        previous_animal_accumulations: None,
        worker_ordinal: 0,
    };
    // The stable effects key on `WorkerPlaced` plus the pre-build snapshot;
    // `space` stays empty because no action space was used.
    let trigger = PhaseTriggerData {
        space: None,
        improvement: None,
        baked: false,
        previous_player: Some(previous.clone()),
        used_spaces: used_spaces.clone(),
        site: EventKind::WorkerPlaced,
        event_kind: EventKind::WorkerPlaced,
        revealed_round_cards: Vec::new(),
        c066_take_food_instead: false,
        sow_detail: None,
        worker_gain: None,
        all_accumulated_animals_accommodated: false,
        worker_is_last: false,
        d074_wood_paid: 0,
        d074_qualifying: false,
    };
    for card_id in &previous.played_cards {
        let Some(card) = card_set.definition(card_id) else {
            continue;
        };
        for effect in &card.effects {
            let settles_on_build = matches!(
                effect,
                CardEffect::AfterStableBuiltGainFood { .. }
                    | CardEffect::AfterStableBuildPlaceFoodOnRoundSpaces { .. }
                    | CardEffect::AfterStableBuildPlaceGoodOnRoundSpaces { .. }
                    | CardEffect::AfterTurnMultipleStablesGainAnimal { .. }
                    | CardEffect::AfterStableOrdinalGain { .. }
            );
            if !settles_on_build
                || !effect_condition_holds(effect, &trigger, &ctx, card_id, all_players.len())
            {
                continue;
            }
            consume_budget(ctx.event_budget)?;
            let limit = card_use_limits.get(card_id).copied().unwrap_or(u32::MAX);
            check_card_use(ctx.card_uses, card_id, trigger.event_kind, limit)?;
            let result = resolve_effect(
                &mut ctx,
                actor,
                card_id,
                effect,
                &trigger,
                all_players.len(),
                &all_players,
                ResolutionRoute::PhaseScan,
            )?;
            if result != EffectResult::Resolved {
                return Err(format!("stable reward of {card_id} needs a choice"));
            }
        }
    }
    Ok(())
}

/// Grant one mandatory other-seat reward with the shared budget and
/// per-round use-limit accounting of the clay-construction scan. The
/// overflow check runs first so an unpayable grant fails before any budget
/// or use count is spent (the pre-Issue-#2165 evaluation order).
fn award_other_player_gain(
    owner_supply: &mut crate::model::Supply,
    id: &str,
    good: Good,
    total: u32,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
) -> Result<(), String> {
    let supply = owner_supply
        .get(good)
        .checked_add(total)
        .ok_or("resource overflow")?;
    consume_budget(event_budget)?;
    check_card_use(
        card_uses,
        id,
        EventKind::ClayConstruction,
        card_use_limits.get(id).copied().unwrap_or(u32::MAX),
    )?;
    owner_supply.set(good, supply);
    Ok(())
}

/// Dispatch generic post-room-construction reaction rules (Issue #2694).
///
/// Builds the room-construction event from the pre/post actor snapshot,
/// collects every registered `RoomRenovationTriggerRule` across all players,
/// and applies each non-optional follow-up in clockwise dispatch order.
/// Optional follow-ups are left for a future decision-window pass; they are
/// never silently auto-applied.
pub(crate) fn dispatch_room_construction_reactions(
    actor: usize,
    previous: &Player,
    players: &mut [Player],
    round: u8,
) -> Result<(), String> {
    let Some(event) = crate::room_renovation_events::RoomConstructionEvent::from_players(
        previous,
        &players[actor],
        round,
    ) else {
        return Ok(());
    };
    let entries =
        crate::room_renovation_events::collect_room_construction_triggers(players, &event);
    for entry in entries {
        if entry.optional {
            continue;
        }
        let times = u32::try_from(entry.trigger_count.max(1))
            .map_err(|_| "room-construction trigger count overflow".to_string())?;
        let owner = &mut players[entry.owner_id];
        crate::room_renovation_events::apply_follow_up(owner, &entry.follow_up, times)?;
    }
    Ok(())
}

/// Award the other seats' mandatory gains before the actor's pending
/// renovation benefits.
///
/// Two triggers ride this one clay-construction site:
///
/// - Renovation rewards fire once per action when the actor actually
///   changed house material. [`CardEffect::AfterOtherPlayerRenovationGain`]
///   fires for any material change;
///   [`CardEffect::AfterOtherPlayerRenovationToHouseGain`] only when the
///   post-action house is the watched `house`, so a direct wood -> stone
///   renovation counts and a clay renovation never fires a stone watcher.
/// - Room-build rewards
///   ([`CardEffect::AfterOtherPlayerRoomBuildGain`]) fire once per room of
///   the watched material built in this action (Issue #2165, plan A: the
///   Revised edition wording "builds a stone room" is one room per firing,
///   the same unit the owner-side `AfterRoomBuildGain` uses). The
///   `rooms_built_of_material` gate requires the pre-action snapshot and
///   the post-action player to both live in that house, so rooms are never
///   attributed across a same-action material change.
///
/// Also evaluates the V01 renovation reaction vocabulary
/// (`crate::renovation_reaction_ops`, Issue #2586): reactions declared with
/// `V01TriggerKind::AfterRenovation` + actor scope + renovation target
/// (representative card C149 資材再生業者), after the unconditional
/// `AfterOtherPlayerRenovationGain` grants.
///
/// The actor's own seat fires only for all-seat effects held before the
/// renovation; existing other-seat effects never fire for the actor.
/// Effects resolve in printed card
/// order per owner. This scan is reached both from
/// `dispatch_after_clay_construction` and from the paused post-work chain
/// resume (`ChainStep::AfterClayConstruction`), so a ChooseTriggerOrder
/// pause cannot lose or repeat the award.
pub(crate) fn dispatch_other_player_renovation(
    card_set: &CardSet,
    actor: usize,
    previous: &Player,
    players: &mut [Player],
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
) -> Result<(), String> {
    let house_changed = previous.house != players[actor].house;
    // Copied out before the mutable seat loop: the post-action house and
    // the per-material room deltas decide every award below.
    let actor_house = players[actor].house;
    let rooms_built = |house: House| rooms_built_of_material(previous, &players[actor], house);
    let rooms_by_house = [
        (House::Wood, rooms_built(House::Wood)),
        (House::Clay, rooms_built(House::Clay)),
        (House::Stone, rooms_built(House::Stone)),
    ];
    if !house_changed && rooms_by_house.iter().all(|(_, rooms)| *rooms == 0) {
        return Ok(());
    }
    for (seat, owner) in players.iter_mut().enumerate() {
        let other_seat = seat != actor;
        for id in &owner.played_cards {
            let Some(card) = card_set.definition(id) else {
                continue;
            };
            for effect in &card.effects {
                match *effect {
                    CardEffect::AfterAnyPlayerRenovationToHouseGainPerRoom {
                        house,
                        good,
                        amount,
                    } if house_changed
                        && actor_house == house
                        && (other_seat || previous.played_cards.contains(id)) =>
                    {
                        let rooms = u32::try_from(previous.rooms())
                            .map_err(|_| "renovated room count overflow")?;
                        if rooms == 0 {
                            continue;
                        }
                        let total = amount
                            .checked_mul(rooms)
                            .ok_or("renovation reward overflow")?;
                        award_other_player_gain(
                            &mut owner.supply,
                            id,
                            good,
                            total,
                            event_budget,
                            card_uses,
                            card_use_limits,
                        )?;
                    }
                    CardEffect::AfterOtherPlayerRenovationGain { good, amount }
                        if other_seat && house_changed =>
                    {
                        award_other_player_gain(
                            &mut owner.supply,
                            id,
                            good,
                            amount,
                            event_budget,
                            card_uses,
                            card_use_limits,
                        )?;
                    }
                    CardEffect::AfterOtherPlayerRenovationToHouseGain {
                        house,
                        good,
                        amount,
                    } if other_seat && house_changed && actor_house == house => {
                        award_other_player_gain(
                            &mut owner.supply,
                            id,
                            good,
                            amount,
                            event_budget,
                            card_uses,
                            card_use_limits,
                        )?;
                    }
                    // E154 辺境伯 (Margrave): every completed renovation, the
                    // owner's own included, once the owner lives in a stone
                    // house after it. The owner's own renovation counts only
                    // when the card was already in play before it.
                    CardEffect::AfterAnyPlayerRenovationGainWhileStoneHouse { good, amount }
                        if house_changed
                            && owner.house == House::Stone
                            && (other_seat || previous.played_cards.contains(id)) =>
                    {
                        award_other_player_gain(
                            &mut owner.supply,
                            id,
                            good,
                            amount,
                            event_budget,
                            card_uses,
                            card_use_limits,
                        )?;
                    }
                    CardEffect::AfterOtherPlayerRoomBuildGain {
                        house,
                        good,
                        amount,
                    } if other_seat => {
                        let rooms = rooms_by_house
                            .iter()
                            .find(|(watched, _)| *watched == house)
                            .map_or(0, |(_, rooms)| *rooms);
                        if rooms == 0 {
                            continue;
                        }
                        let total = amount.checked_mul(rooms).ok_or("room reward overflow")?;
                        award_other_player_gain(
                            &mut owner.supply,
                            id,
                            good,
                            total,
                            event_budget,
                            card_uses,
                            card_use_limits,
                        )?;
                    }
                    _ => {}
                }
            }
        }
    }
    // V01 renovation reactions (Issue #2586): the house material already
    // changed, so the completed renovation event carries from/to. These
    // reactions only touch the owning seat's own supply/farm; the card stays
    // out of dealt pools via `has_unwired_gameplay_effect` until promoted.
    crate::renovation_reaction_ops::dispatch_v01_renovation_reactions(
        card_set,
        actor,
        previous.house,
        players[actor].house,
        players,
    );
    Ok(())
}

/// Owner choices already answered for one renovation, plus the free-
/// renovation resume mode. The answered-owner lists are stored in each
/// pending decision's context *before* the current offer is answered. On
/// resume, `from_decision` adds the current owner, allowing C146 and C153 to
/// continue independently without offering the same choice twice.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct RenovationOwnerChoiceSuppression {
    pub claim_pair_owners: Vec<usize>,
    pub pattern_maker_owners: Vec<usize>,
    pub cabbage_buyer_owners: Vec<usize>,
    pub owner_choice_only: bool,
}

impl RenovationOwnerChoiceSuppression {
    fn push_owner(owners: &mut Vec<usize>, owner: usize) {
        if !owners.contains(&owner) {
            owners.push(owner);
        }
    }

    fn owners(context: &serde_json::Value, key: &str) -> Vec<usize> {
        context
            .get(key)
            .and_then(serde_json::Value::as_array)
            .map(|values| {
                values
                    .iter()
                    .filter_map(|value| value.as_u64().and_then(|seat| usize::try_from(seat).ok()))
                    .collect()
            })
            .unwrap_or_default()
    }

    fn from_context(context: &serde_json::Value) -> Self {
        Self {
            claim_pair_owners: Self::owners(context, "c146_answered_owners"),
            pattern_maker_owners: Self::owners(context, "c153_answered_owners"),
            cabbage_buyer_owners: Self::owners(context, "d161_answered_owners"),
            owner_choice_only: context["free_renovation_owner_choice_only"] == true,
        }
    }

    pub fn from_decision(decision: &PendingDecision) -> Self {
        let mut suppression = Self::from_context(&decision.context);
        match &decision.kind {
            PendingKind::ClaimPlacedResourcePair { source_card, .. } if source_card == "C146" => {
                Self::push_owner(&mut suppression.claim_pair_owners, decision.player);
            }
            _ if decision.c153_pattern_maker_offer().is_some() => {
                Self::push_owner(&mut suppression.pattern_maker_owners, decision.player);
            }
            _ if decision.d161_cabbage_buyer_offer().is_some() => {
                Self::push_owner(&mut suppression.cabbage_buyer_owners, decision.player);
            }
            _ => {}
        }
        suppression
    }

    /// Stamp the state before the decision currently being created. The
    /// current owner is added only when that decision is resolved.
    pub fn stamp_context(&self, context: &mut serde_json::Value) {
        context["c146_answered_owners"] = serde_json::json!(self.claim_pair_owners);
        context["c153_answered_owners"] = serde_json::json!(self.pattern_maker_owners);
        context["d161_answered_owners"] = serde_json::json!(self.cabbage_buyer_owners);
    }
}

/// C146 工房の助手 (Workshop Assistant): when the acting player actually
/// renovated (house material changed against the pre-action snapshot),
/// offer each other seat holding the card with at least one pair still
/// placed on it the printed optional retrieval of one pair into their
/// own supply. Owners are scanned clockwise from the acting seat (the
/// A159 joiner-offer convention); the deck holds a single C146, so the
/// first eligible owner wins. The retrieval is an owner decision, not a
/// counted card use (mirroring the printed retrieval's free timing), so
/// only the event budget is spent when the offer opens.
///
/// The decision stamps the A159 past-the-end resume position
/// (`card_index` = the actor's played-card count, Interrupt phase): by
/// the time this scan runs, the actor's own After/Interrupt scans have
/// already completed, so the post-work resume must not re-run them. When
/// this dispatch cannot pause, the claim is silently declined (the
/// `AfterRenovationOptionalExchange` headless precedent).
#[allow(clippy::too_many_arguments)]
pub(crate) fn dispatch_other_player_renovation_claim_pair(
    card_set: &CardSet,
    actor: usize,
    previous: &Player,
    players: &mut [Player],
    card_storage: &mut BTreeMap<usize, BTreeMap<String, crate::card_storage::CardStorageState>>,
    event_budget: &mut u32,
    pause_permitted: bool,
    suppressed: &RenovationOwnerChoiceSuppression,
) -> Result<Transition, String> {
    if !pause_permitted || previous.house == players[actor].house {
        return Ok(Transition::Completed);
    }
    for offset in 1..players.len() {
        let owner = (actor + offset) % players.len();
        if suppressed.claim_pair_owners.contains(&owner) {
            continue;
        }
        let played_cards = players[owner].played_cards.clone();
        for card_id in &played_cards {
            let Some(card) = card_set.definition(card_id) else {
                continue;
            };
            let has_claim_effect = card.effects.iter().any(|effect| {
                matches!(
                    effect,
                    CardEffect::AfterOtherPlayerRenovationClaimPlacedPair
                )
            });
            if !has_claim_effect {
                continue;
            }
            let Some(storage) = card_storage
                .get(&owner)
                .and_then(|cards| cards.get(card_id))
            else {
                continue;
            };
            if storage.pairs.is_empty() {
                continue;
            }
            let available_pairs = storage.pairs.clone();
            consume_budget(event_budget)?;
            let mut context = serde_json::json!({
                "card": card_id,
                // The actor's own After/Interrupt phases already ran,
                // so the resume position sits past every actor card
                // (the E148/A159 sentinel).
                "card_index": players[actor].played_cards.len(),
                "effect_index": 0,
                "phase": "Interrupt",
            });
            suppressed.stamp_context(&mut context);
            let decision = PendingDecision::new(
                0,
                owner,
                crate::pending::PendingKind::ClaimPlacedResourcePair {
                    source_card: card_id.clone(),
                    available_pairs,
                },
                String::new(),
                context,
            );
            return Ok(Transition::Paused(Box::new(decision)));
        }
    }
    Ok(Transition::Completed)
}

/// C153 原型製作者: after another player's completed renovation, offer the
/// owner the printed optional 2-wood exchange. This is a real owner decision,
/// not an automatic V01 reaction. The payload freezes the actor and from/to
/// house materials for validation when the answer is resolved.
pub(crate) fn dispatch_other_player_renovation_pattern_maker(
    card_set: &CardSet,
    actor: usize,
    previous: &Player,
    players: &mut [Player],
    event_budget: &mut u32,
    pause_permitted: bool,
    suppressed: &RenovationOwnerChoiceSuppression,
) -> Result<Transition, String> {
    // Match C146 and the other optional renovation decisions: a decision-aware
    // caller receives the owner's offer, while a one-shot/headless dispatch
    // does not strand a human pause. If an offer was already opened in an
    // interactive/free-renovation continuation, its headless default is a real
    // logged decline (`PendingKind::default_resolution`).
    if !pause_permitted || previous.house == players[actor].house {
        return Ok(Transition::Completed);
    }
    for offset in 1..players.len() {
        let owner = (actor + offset) % players.len();
        if suppressed.pattern_maker_owners.contains(&owner)
            || players[owner].supply.get(Good::Wood) < 2
        {
            continue;
        }
        let played_cards = players[owner].played_cards.clone();
        for card_id in &played_cards {
            let Some(card) = card_set.definition(card_id) else {
                continue;
            };
            let has_exchange_effect = card.effects.iter().any(|effect| {
                matches!(
                    effect,
                    CardEffect::OtherPlayerInterruptCard {
                        kind:
                            crate::other_player_interrupt_t3_ops::OtherPlayerInterruptCardKind::C153PatternMaker,
                    }
                )
            });
            if !has_exchange_effect {
                continue;
            }
            consume_budget(event_budget)?;
            let mut context = serde_json::json!({
                "card": card_id,
                "actor_seat": actor,
                "from_house": previous.house,
                "to_house": players[actor].house,
                "card_index": players[actor].played_cards.len(),
                "effect_index": 0,
                "phase": "Interrupt",
            });
            suppressed.stamp_context(&mut context);
            let decision = PendingDecision::new(
                0,
                owner,
                crate::pending::PendingKind::Custom {
                    source_card: card_id.clone(),
                    payload: serde_json::json!({
                        "type": "c153_pattern_maker_exchange",
                        "actor_seat": actor,
                        "from_house": previous.house,
                        "to_house": players[actor].house,
                    }),
                },
                String::new(),
                context,
            );
            return Ok(Transition::Paused(Box::new(decision)));
        }
    }
    Ok(Transition::Completed)
}

/// Offer the independent C146, C153 and D161 owner choices in a stable order.
/// C146 retains priority, followed by C153 and then D161; after any answer
/// resumes, the answered owner is suppressed without hiding sibling choices.
#[allow(clippy::too_many_arguments)]
pub(crate) fn dispatch_other_player_renovation_owner_choice(
    card_set: &CardSet,
    actor: usize,
    previous: &Player,
    cards: &crate::cards::CardState,
    players: &mut [Player],
    card_storage: &mut BTreeMap<usize, BTreeMap<String, crate::card_storage::CardStorageState>>,
    event_budget: &mut u32,
    pause_permitted: bool,
    suppressed: &RenovationOwnerChoiceSuppression,
    renovation_action: Option<&crate::engine::Action>,
) -> Result<Transition, String> {
    let claim = dispatch_other_player_renovation_claim_pair(
        card_set,
        actor,
        previous,
        players,
        card_storage,
        event_budget,
        pause_permitted,
        suppressed,
    )?;
    if let Transition::Paused(child) = claim {
        return Ok(Transition::Paused(child));
    }
    let pattern_maker = dispatch_other_player_renovation_pattern_maker(
        card_set,
        actor,
        previous,
        players,
        event_budget,
        pause_permitted,
        suppressed,
    )?;
    if let Transition::Paused(child) = pattern_maker {
        return Ok(Transition::Paused(child));
    }
    dispatch_other_player_renovation_cabbage_buyer(
        card_set,
        actor,
        previous,
        cards,
        players,
        event_budget,
        pause_permitted,
        suppressed,
        renovation_action,
    )
}

/// D161 キャベツ買い (Cabbage Buyer): after any completed renovation (the
/// owner's own included), the owner may buy 1 vegetable for 3 / 2 / 1 food
/// according to the improvement built by the renovation action itself (none /
/// minor / major). This is an optional owner decision (`decision_owner:
/// owner`), so it opens a Custom pending decision carrying the frozen action
/// receipt and price. It is offered only when the owner can pay the price and
/// the receipt maps unambiguously to one tier, at most once per renovation.
#[allow(clippy::too_many_arguments)]
pub(crate) fn dispatch_other_player_renovation_cabbage_buyer(
    card_set: &CardSet,
    actor: usize,
    previous: &Player,
    cards: &crate::cards::CardState,
    players: &mut [Player],
    event_budget: &mut u32,
    pause_permitted: bool,
    suppressed: &RenovationOwnerChoiceSuppression,
    renovation_action: Option<&crate::engine::Action>,
) -> Result<Transition, String> {
    use crate::other_player_interrupt_t3_ops::{
        d161_price, d161_renovation_receipt, OtherPlayerInterruptCardKind,
    };
    if !pause_permitted || previous.house == players[actor].house {
        return Ok(Transition::Completed);
    }
    let Some(receipt) = d161_renovation_receipt(
        renovation_action,
        card_set,
        actor,
        previous,
        &players[actor],
        cards,
        players.len(),
    )?
    else {
        return Ok(Transition::Completed);
    };
    let size = receipt.size();
    let price = d161_price(size);
    let size_value = serde_json::to_value(size)
        .map_err(|_| "D161 improvement size is not serializable".to_string())?;
    let receipt_value = serde_json::to_value(&receipt)
        .map_err(|_| "D161 improvement receipt is not serializable".to_string())?;
    for offset in 0..players.len() {
        let owner = (actor + offset) % players.len();
        if suppressed.cabbage_buyer_owners.contains(&owner)
            || players[owner].supply.get(Good::Food) < price
        {
            continue;
        }
        let played_cards = players[owner].played_cards.clone();
        for card_id in &played_cards {
            let Some(card) = card_set.definition(card_id) else {
                continue;
            };
            let has_cabbage_buyer = card.effects.iter().any(|effect| {
                matches!(
                    effect,
                    CardEffect::OtherPlayerInterruptCard {
                        kind: OtherPlayerInterruptCardKind::D161CabbageBuyer,
                    }
                )
            });
            if !has_cabbage_buyer {
                continue;
            }
            consume_budget(event_budget)?;
            let mut context = serde_json::json!({
                "card": card_id,
                "actor_seat": actor,
                "from_house": previous.house,
                "to_house": players[actor].house,
                "improvement_size": size_value,
                "improvement_receipt": receipt_value,
                "price": price,
                // The actor's own After/Interrupt phases already ran, so the
                // resume position sits past every actor card (the A159 sentinel).
                "card_index": players[actor].played_cards.len(),
                "effect_index": 0,
                "phase": "Interrupt",
            });
            suppressed.stamp_context(&mut context);
            let decision = PendingDecision::new(
                0,
                owner,
                crate::pending::PendingKind::Custom {
                    source_card: card_id.clone(),
                    payload: serde_json::json!({
                        "type": "d161_cabbage_buyer",
                        "actor_seat": actor,
                        "from_house": previous.house,
                        "to_house": players[actor].house,
                        "improvement_size": size_value,
                        "improvement_receipt": receipt_value,
                        "price": price,
                    }),
                },
                String::new(),
                context,
            );
            return Ok(Transition::Paused(Box::new(decision)));
        }
    }
    Ok(Transition::Completed)
}

/// Award other seats' per-room gains for rooms the actor built through a
/// pending granted Build Rooms action (the A149 extra Build Rooms path),
/// which never reaches `dispatch_after_clay_construction`. Mirrors the
/// room-build half of [`dispatch_other_player_renovation`]: one firing per
/// room of the watched material, gated by `rooms_built_of_material`
/// against the pre-action snapshot retained by the pending resume. The
/// actor's own seat never fires.
pub(crate) fn dispatch_other_player_room_build_gains(
    card_set: &CardSet,
    actor: usize,
    previous: &Player,
    players: &mut [Player],
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
) -> Result<(), String> {
    // Copied out before the mutable seat loop (see above).
    let rooms_by_house = [
        (
            House::Wood,
            rooms_built_of_material(previous, &players[actor], House::Wood),
        ),
        (
            House::Clay,
            rooms_built_of_material(previous, &players[actor], House::Clay),
        ),
        (
            House::Stone,
            rooms_built_of_material(previous, &players[actor], House::Stone),
        ),
    ];
    for (seat, owner) in players.iter_mut().enumerate() {
        if seat == actor {
            continue;
        }
        for id in &owner.played_cards {
            let Some(card) = card_set.definition(id) else {
                continue;
            };
            for effect in &card.effects {
                if let CardEffect::AfterOtherPlayerRoomBuildGain {
                    house,
                    good,
                    amount,
                } = *effect
                {
                    let rooms = rooms_by_house
                        .iter()
                        .find(|(watched, _)| *watched == house)
                        .map_or(0, |(_, rooms)| *rooms);
                    if rooms == 0 {
                        continue;
                    }
                    let total = amount.checked_mul(rooms).ok_or("room reward overflow")?;
                    award_other_player_gain(
                        &mut owner.supply,
                        id,
                        good,
                        total,
                        event_budget,
                        card_uses,
                        card_use_limits,
                    )?;
                }
            }
        }
    }
    Ok(())
}

// Dispatch AfterClayConstruction phase when a major improvement is purchased.
// If `allow_choose_trigger_order_pause` is true, enables ChooseTriggerOrder pause
// for post-work chain integration (Issue #270).
#[allow(clippy::too_many_arguments)] // threads the same storages as the legacy cards.rs fns
pub fn dispatch_after_clay_construction(
    card_set: &CardSet,
    player: usize,
    previous: &Player,
    improvement: Option<crate::model::Improvement>,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    allow_choose_trigger_order_pause: bool,
) -> Result<Transition, String> {
    let mut card_accumulations = BTreeMap::new();
    dispatch_after_clay_construction_with_accumulations(
        card_set,
        player,
        previous,
        improvement,
        cards,
        players,
        &mut card_accumulations,
        improvement_market,
        delayed_well,
        round,
        used_spaces,
        event_budget,
        card_uses,
        card_uses_game,
        card_use_limits,
        pending,
        allow_choose_trigger_order_pause,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_after_clay_construction_with_accumulations(
    card_set: &CardSet,
    player: usize,
    previous: &Player,
    improvement: Option<crate::model::Improvement>,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    card_accumulations: &mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    allow_choose_trigger_order_pause: bool,
) -> Result<Transition, String> {
    // Legacy entry without live card storage: the C146 pair claim reads
    // an empty storage here and therefore never offers (production
    // callers use the `_and_storage` entry below).
    let mut card_storage = BTreeMap::new();
    dispatch_after_clay_construction_with_accumulations_and_storage(
        card_set,
        player,
        previous,
        improvement,
        cards,
        players,
        card_accumulations,
        &mut card_storage,
        improvement_market,
        delayed_well,
        round,
        used_spaces,
        event_budget,
        card_uses,
        card_uses_game,
        card_use_limits,
        pending,
        allow_choose_trigger_order_pause,
    )
}

/// [`dispatch_after_clay_construction_with_accumulations`] plus the live
/// `PublicState::card_storage`, threaded so the C146 pair claim can read
/// the pairs standing on the card.
#[allow(clippy::too_many_arguments)]
pub fn dispatch_after_clay_construction_with_accumulations_and_storage(
    card_set: &CardSet,
    player: usize,
    previous: &Player,
    improvement: Option<crate::model::Improvement>,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    card_accumulations: &mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    card_storage: &mut BTreeMap<usize, BTreeMap<String, crate::card_storage::CardStorageState>>,
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    allow_choose_trigger_order_pause: bool,
) -> Result<Transition, String> {
    dispatch_clay_construction_phases(
        card_set,
        player,
        previous,
        improvement,
        cards,
        players,
        card_accumulations,
        card_storage,
        improvement_market,
        delayed_well,
        round,
        used_spaces,
        event_budget,
        card_uses,
        card_uses_game,
        card_use_limits,
        pending,
        allow_choose_trigger_order_pause,
        None,
        RenovationOwnerChoiceSuppression::default(),
        None,
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn dispatch_clay_construction_phases(
    card_set: &CardSet,
    player: usize,
    previous: &Player,
    improvement: Option<crate::model::Improvement>,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    card_accumulations: &mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    card_storage: &mut BTreeMap<usize, BTreeMap<String, crate::card_storage::CardStorageState>>,
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    allow_choose_trigger_order_pause: bool,
    free_phase: Option<TriggerPhase>,
    owner_choice_suppressed: RenovationOwnerChoiceSuppression,
    renovation_action: Option<&crate::engine::Action>,
) -> Result<Transition, String> {
    if free_phase != Some(TriggerPhase::Interrupt) {
        dispatch_other_player_renovation(
            card_set,
            player,
            previous,
            players,
            event_budget,
            card_uses,
            card_use_limits,
        )?;
    }
    // Snapshot the player's improvement count before the phase scans so
    // handler-driven free builds during the scan (E027 貯金箱's cheapest-
    // market build) can be reported to E144 exactly once afterwards.
    let improvements_before = players[player].improvements.len();
    // Clone players for all_players parameter to avoid borrow checker issues
    let all_players = players.to_vec();
    let _player_count = players.len();
    let mut ctx = DispatchContext {
        card_set,
        player: &mut players[player],
        card_accumulations,
        cards,
        card_stacks: None,
        improvement_market,
        delayed_well,
        round,
        start_player: player,
        used_spaces,
        accumulations: None,
        well_food_schedule: None,
        animal_accumulations: None,
        event_budget,
        card_uses,
        card_uses_game,
        card_use_limits,
        pending,
        actor: player,
        card_owner: player,
        beneficiary: player,
        pause_permitted: allow_choose_trigger_order_pause,
        previous_accumulations: None,
        previous_animal_accumulations: None,
        worker_ordinal: 0,
        animal_accumulations_mut: None,
        space_extra_goods: None,
        player_count: _player_count,
    };

    let trigger = PhaseTriggerData {
        space: None,
        improvement,
        baked: false,
        previous_player: Some(previous.clone()),
        used_spaces: used_spaces.clone(),
        site: EventKind::ClayConstruction,
        event_kind: EventKind::ClayConstruction,
        revealed_round_cards: Vec::new(),
        c066_take_food_instead: false,
        sow_detail: None,
        worker_gain: None,
        all_accumulated_animals_accommodated: false,
        worker_is_last: false,
        d074_wood_paid: 0,
        d074_qualifying: false,
    };

    // After phase first: a ChooseTriggerOrder pause (Issue #270) must reach
    // the engine — propagate instead of discarding. Interrupts pause the
    // chain after the passive phase has resolved (2016 Lookout p.8: the
    // active player resolves their effects in the order they choose; a
    // choice-requiring effect stops the chain).
    let after = if free_phase == Some(TriggerPhase::Interrupt) {
        Transition::Completed
    } else {
        resolve_phase(
            &mut ctx,
            player,
            TriggerPhase::After,
            &trigger,
            &all_players,
            allow_choose_trigger_order_pause,
        )?
    };
    let paused = match after {
        Transition::Paused(mut child) => {
            if free_phase.is_some() {
                child.context["free_renovation_next_phase"] = serde_json::json!(true);
            }
            Some(child)
        }
        _ => match resolve_phase(
            &mut ctx,
            player,
            TriggerPhase::Interrupt,
            &trigger,
            &all_players,
            allow_choose_trigger_order_pause,
        )? {
            Transition::Paused(child) => Some(child),
            _ => None,
        },
    };
    // `ctx` is dead here, so the `players` borrow has ended: report any
    // handler-driven major build (E027's free build) to E144 before
    // returning, exactly once per new improvement. The engine snapshots
    // `state_hash_before` only when it commits the pause, so these grants
    // are part of the hash either way.
    trigger_wares_salesman_for_new_improvements(players, card_set, player, improvements_before);
    // Same in-scan free builds are "build" events for E156 粘土坑所有者
    // (every occurrence; the actor's own copy never fires for the actor).
    crate::card_events::trigger_claypit_owner_for_new_improvements(
        player,
        players,
        improvements_before,
    )?;
    if let Some(p) = paused {
        return Ok(Transition::Paused(p));
    }
    // C146, C153 and D161 owner choices run after the acting player's own
    // clay-construction scans. The past-the-end context prevents a repeated
    // offer on resume; suppression is per answered owner choice so independent
    // choices can all be answered for the same renovation.
    let owner_choice = dispatch_other_player_renovation_owner_choice(
        card_set,
        player,
        previous,
        cards,
        players,
        card_storage,
        event_budget,
        allow_choose_trigger_order_pause,
        &owner_choice_suppressed,
        renovation_action,
    )?;
    if let Transition::Paused(mut child) = owner_choice {
        // An Interrupt-pass choice must not schedule a second Interrupt
        // pass on resolution (its scans already ran); an After-pass
        // choice schedules the Interrupt pass as usual.
        if free_phase.is_some() && free_phase != Some(TriggerPhase::Interrupt) {
            child.context["free_renovation_next_phase"] = serde_json::json!(true);
        }
        return Ok(Transition::Paused(child));
    }
    Ok(Transition::Completed)
}

#[cfg(test)]
mod d161_receipt_tests {
    use super::*;
    use crate::cards::{
        card_definition, CardDefinition, CardKind, CardSet, CardState, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{House, Improvement, Player, Space};
    use crate::other_player_interrupt_t3_ops::{
        d161_price, d161_renovation_receipt, D161ImprovementSize, D161MinorDestination,
        D161RenovationReceipt,
    };

    fn kept_minor(id: &str) -> CardDefinition {
        CardDefinition {
            use_limit: None,
            id: id.to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        }
    }

    fn empty_cards(players: usize) -> CardState {
        CardState {
            hands: vec![vec![]; players],
            undealt: vec![],
            discarded: BTreeMap::new(),
        }
    }

    #[test]
    fn d161_receipt_uses_action_and_zones_not_snapshot_diffs() {
        let mut set = CardSet {
            definitions: vec![kept_minor("M1")],
        };
        set.definitions.push(card_definition("B007").expect("B007"));
        set.definitions.push(card_definition("A027").expect("A027"));

        let mut previous = Player::new(1, 3);
        previous.house = House::Wood;
        let mut actor = previous.clone();
        actor.house = House::Clay;

        // Bare renovation + unrelated in-scan major build (E027 shape): stays None (3 food).
        let mut with_in_scan_major = actor.clone();
        with_in_scan_major.improvements.push(Improvement::Well);
        let bare = Action {
            space: Space::HouseRedevelopment,
            detail: Detail::Renovate {
                bonus_improvement: None,
                instant_bake: 0,
                pastures: vec![],
            },
        };
        let cards = empty_cards(4);
        let receipt = d161_renovation_receipt(
            Some(&bare),
            &set,
            1,
            &previous,
            &with_in_scan_major,
            &cards,
            4,
        )
        .unwrap()
        .expect("bare renovation receipt");
        assert_eq!(receipt, D161RenovationReceipt::None);
        assert_eq!(d161_price(receipt.size()), 3);

        // Free renovation (no worker action): None (3 food).
        let free_receipt =
            d161_renovation_receipt(None, &set, 1, &previous, &with_in_scan_major, &cards, 4)
                .unwrap()
                .expect("free renovation receipt");
        assert_eq!(free_receipt, D161RenovationReceipt::None);

        // Kept minor played via RenovateAndPlayMinor: Minor (2 food), PlayedArea.
        let mut played_kept = actor.clone();
        played_kept.played_cards.push("M1".to_owned());
        let kept_action = Action {
            space: Space::HouseRedevelopment,
            detail: Detail::RenovateAndPlayMinor {
                card_id: "M1".to_owned(),
                pastures: vec![],
            },
        };
        let kept_receipt = d161_renovation_receipt(
            Some(&kept_action),
            &set,
            1,
            &previous,
            &played_kept,
            &cards,
            4,
        )
        .unwrap()
        .expect("kept minor receipt");
        assert_eq!(
            kept_receipt,
            D161RenovationReceipt::Minor {
                card_id: "M1".to_owned(),
                destination: D161MinorDestination::PlayedArea,
            }
        );
        assert_eq!(d161_price(kept_receipt.size()), 2);

        // Pass-left minor (B007) moved to left neighbor's hand (seat 2): Minor (2 food).
        let mut pass_cards = empty_cards(4);
        pass_cards.hands[2].push("B007".to_owned());
        let pass_action = Action {
            space: Space::HouseRedevelopment,
            detail: Detail::RenovateAndPlayMinor {
                card_id: "B007".to_owned(),
                pastures: vec![],
            },
        };
        let pass_receipt = d161_renovation_receipt(
            Some(&pass_action),
            &set,
            1,
            &previous,
            &actor,
            &pass_cards,
            4,
        )
        .unwrap()
        .expect("pass-left minor receipt");
        assert_eq!(
            pass_receipt,
            D161RenovationReceipt::Minor {
                card_id: "B007".to_owned(),
                destination: D161MinorDestination::LeftNeighborHand { seat: 2 },
            }
        );
        assert_eq!(pass_receipt.size(), D161ImprovementSize::Minor);
        assert_eq!(d161_price(pass_receipt.size()), 2);

        // Missing pass-left card fails closed instead of falling back to None.
        assert_eq!(
            d161_renovation_receipt(Some(&pass_action), &set, 1, &previous, &actor, &cards, 4)
                .unwrap(),
            None
        );

        // Major improvement built via Renovate: Major (1 food).
        let mut built_major = actor.clone();
        built_major.improvements.push(Improvement::Fireplace2);
        let major_action = Action {
            space: Space::HouseRedevelopment,
            detail: Detail::Renovate {
                bonus_improvement: Some(Improvement::Fireplace2),
                instant_bake: 0,
                pastures: vec![],
            },
        };
        let major_receipt = d161_renovation_receipt(
            Some(&major_action),
            &set,
            1,
            &previous,
            &built_major,
            &cards,
            4,
        )
        .unwrap()
        .expect("major receipt");
        assert_eq!(
            major_receipt,
            D161RenovationReceipt::Major {
                improvement: Improvement::Fireplace2,
            }
        );
        assert_eq!(d161_price(major_receipt.size()), 1);

        // Simultaneous major+minor via RenovateAndPlayMinor(A027): explicitly unresolved -> None.
        let mut both = actor.clone();
        both.played_cards.push("A027".to_owned());
        both.improvements.push(Improvement::ClayOven);
        let both_action = Action {
            space: Space::HouseRedevelopment,
            detail: Detail::RenovateAndPlayMinor {
                card_id: "A027".to_owned(),
                pastures: vec![],
            },
        };
        assert_eq!(
            d161_renovation_receipt(Some(&both_action), &set, 1, &previous, &both, &cards, 4)
                .unwrap(),
            None
        );
    }
}

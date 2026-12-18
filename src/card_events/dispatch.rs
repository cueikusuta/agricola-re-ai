use super::*;
use crate::other_player_interrupt_t3_ops::OtherPlayerInterruptCardKind;

fn is_building_resource(good: Good) -> bool {
    matches!(good, Good::Wood | Good::Clay | Good::Reed | Good::Stone)
}

/// Building resources converted to food by a Major Improvement (for E144 Wares Salesman).
pub fn building_resources_converted_to_food_by_improvement(
    imp: crate::model::Improvement,
) -> &'static [Good] {
    use crate::model::Improvement;
    match imp {
        Improvement::Joinery => &[Good::Wood],
        Improvement::Pottery => &[Good::Clay],
        Improvement::Basketry => &[Good::Reed],
        _ => &[],
    }
}

/// Building resources converted to food by a Minor Improvement or Occupation
/// (for E144 Wares Salesman).
pub fn building_resources_converted_to_food_by_card(
    card: &crate::cards::CardDefinition,
) -> Vec<Good> {
    let mut goods = Vec::new();
    let mut push_unique = |g: Good| {
        if is_building_resource(g) && !goods.contains(&g) {
            goods.push(g);
        }
    };
    if card.id == "E054" {
        for g in [Good::Wood, Good::Clay, Good::Reed, Good::Stone] {
            push_unique(g);
        }
    }
    for eff in &card.effects {
        match eff {
            CardEffect::AfterWorkerOptionalExchange {
                give,
                receive: Good::Food,
                ..
            } => push_unique(*give),
            CardEffect::OnPlayExchange { give, receive, .. } => {
                if receive.contains(&crate::cards::ExchangeResource::Good(Good::Food)) {
                    for r in give {
                        if let crate::cards::ExchangeResource::Good(g) = r {
                            push_unique(*g);
                        }
                    }
                }
            }
            CardEffect::HarvestFeedingOptionalExchange { options, .. } => {
                for opt in options {
                    if opt.receive_food > 0 {
                        for &(g, amt) in &opt.give {
                            if amt > 0 {
                                push_unique(g);
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
    goods
}

/// E144 セールスマン (Wares Salesman): whenever any player plays/builds a card
/// or Major Improvement that converts a building resource to food, every
/// player with an active `OnAnyPlayerBuildingResourceConverterPlayed` card
/// gains 1 of that building resource (choosing 1 if multiple apply) and 1 Reed.
pub fn trigger_wares_salesman_for_building_resources(
    players: &mut [Player],
    card_set: &CardSet,
    goods: &[Good],
    chosen_override: Option<Good>,
) {
    if goods.is_empty() {
        return;
    }
    let chosen = chosen_override
        .filter(|g| goods.contains(g))
        .unwrap_or(goods[0]);
    for p in players.iter_mut() {
        let has_salesman = p.played_cards.iter().any(|cid| {
            card_set.definition(cid).is_some_and(|def| {
                def.effects
                    .iter()
                    .any(|e| matches!(e, CardEffect::OnAnyPlayerBuildingResourceConverterPlayed))
            })
        });
        if has_salesman {
            p.supply.set(chosen, p.supply.get(chosen).saturating_add(1));
            p.supply
                .set(Good::Reed, p.supply.get(Good::Reed).saturating_add(1));
        }
    }
}

// Dispatch the after-sow trigger (`EventKind::AfterSow`) for the player who
// just resolved a Sow. The engine's sow sites (`engine::execute_work`:
// GrainUtilization / Cultivation) call this right after `engine::sow`
// succeeds with a non-empty planting list. Unconditional gains only: this
// dispatcher cannot represent a pause and never creates one (the phase scan
// runs with `pause_permitted = false`).
#[allow(clippy::too_many_arguments)] // threads the same storages as the sibling dispatchers
pub fn dispatch_after_sow(
    card_set: &CardSet,
    player: usize,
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
) -> Result<Transition, String> {
    let mut card_accumulations = BTreeMap::new();
    dispatch_after_sow_with_accumulations(
        card_set,
        player,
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
    )
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_after_sow_with_accumulations(
    card_set: &CardSet,
    player: usize,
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
) -> Result<Transition, String> {
    dispatch_after_sow_with_payload(
        card_set,
        player,
        None,
        cards,
        players,
        card_accumulations,
        improvement_market,
        delayed_well,
        round,
        used_spaces,
        event_budget,
        card_uses,
        card_uses_game,
        card_use_limits,
        pending,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_after_sow_with_payload(
    card_set: &CardSet,
    player: usize,
    sow_payload: Option<&crate::sow_hooks::SowPayload>,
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
) -> Result<Transition, String> {
    // The rich payload is authoritative only for this dispatch. Legacy
    // callers without one retain their existing state and sow semantics.
    let previous_payload =
        std::mem::replace(&mut players[player].last_sow_payload, sow_payload.cloned());
    let all_players = players.to_vec();
    let mut ctx = DispatchContext {
        card_set,
        player: &mut players[player],
        card_accumulations,
        cards,
        improvement_market,
        delayed_well,
        round,
        used_spaces,
        accumulations: None,
        well_food_schedule: None,
        start_player: player,
        animal_accumulations: None,
        event_budget,
        card_uses,
        card_uses_game,
        card_use_limits,
        pending,
        actor: player,
        card_owner: player,
        beneficiary: player,
        pause_permitted: false,
        previous_accumulations: None,
        previous_animal_accumulations: None,
        worker_ordinal: 0,
    };
    let trigger = PhaseTriggerData {
        space: sow_payload.and_then(|p| p.action_space),
        improvement: None,
        baked: false,
        previous_player: None,
        used_spaces: used_spaces.clone(),
        site: EventKind::AfterSow,
        event_kind: EventKind::AfterSow,
        revealed_round_cards: Vec::new(),
        c066_take_food_instead: false,
        sow_detail: None,
        worker_gain: None,
        all_accumulated_animals_accommodated: false,
    };
    let result = resolve_phase(
        &mut ctx,
        player,
        TriggerPhase::After,
        &trigger,
        &all_players,
        false, // the after-sow chain is not the post-work chain
    );
    if sow_payload.is_none() || result.is_err() {
        ctx.player.last_sow_payload = previous_payload;
    }
    result?;
    Ok(Transition::Completed)
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_work_phase_start_with_accumulations(
    card_set: &CardSet,
    players: &mut [Player],
    card_accumulations: &mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    cards: &mut crate::cards::CardState,
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    accumulations: &mut std::collections::BTreeMap<Space, u32>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    revealed_round_cards: &[crate::model::RoundCard],
) -> Result<Transition, String> {
    // No cards means no card effects; skip the dispatch entirely so the
    // cardless hot path keeps its cost.
    if !card_set.enabled() {
        return Ok(Transition::Completed);
    }
    let all_players = players.to_vec();
    let actor = all_players[0].id;
    for (player, p_ref) in players.iter_mut().enumerate() {
        let mut ctx = DispatchContext {
            card_set,
            player: p_ref,
            card_accumulations,
            cards,
            improvement_market,
            delayed_well,
            round,
            start_player: actor,
            used_spaces,
            accumulations: Some(accumulations),
            well_food_schedule: None,
            animal_accumulations: None,
            event_budget,
            card_uses,
            card_uses_game,
            card_use_limits,
            pending,
            actor,
            card_owner: player,
            beneficiary: player,
            pause_permitted: false,
            previous_accumulations: None,
            previous_animal_accumulations: None,
            worker_ordinal: 0,
        };
        let trigger = PhaseTriggerData {
            space: None,
            improvement: None,
            baked: false,
            previous_player: None,
            used_spaces: used_spaces.clone(),
            site: EventKind::WorkPhaseStart,
            event_kind: EventKind::WorkPhaseStart,
            revealed_round_cards: revealed_round_cards.to_vec(),
            c066_take_food_instead: false,
            sow_detail: None,
            worker_gain: None,
            all_accumulated_animals_accommodated: false,
        };
        let transition = resolve_phase(
            &mut ctx,
            player,
            TriggerPhase::After,
            &trigger,
            &all_players,
            false, // no post-work chain to resume here
        )?;
        if let Transition::Paused(decision) = transition {
            // The work-phase-start site has no resolution window (a decision
            // cannot span into the work phase), so a pause is reported as a
            // precise error instead of being committed: `start_round`
            // already refuses to carry a pending decision into a new round.
            debug_assert!(false, "work-phase-start card decision: {decision:?}");
            return Err("work-phase-start card decision has no resolution window".into());
        }
    }
    Ok(Transition::Completed)
}

/// The board facts the end-of-work-phase chapter (t_7b45f356) reads.
/// Everything is captured at the moment the work phase ends — workers are
/// still standing on the action spaces (`public.used` /
/// `space_occupants` / `space_used_by` are cleared only at the next
/// `start_round`), so the 「人物が置かれた状態で判定」 conditions hold.
pub struct WorkPhaseEndFacts<'a> {
    /// Owner-wise space use this round (`PublicState::space_used_by`).
    pub space_used_by: &'a BTreeMap<Space, std::collections::BTreeSet<usize>>,
    /// Per-round farmyard placement ledger (`PublicState::farmyard_placements`).
    pub farmyard_placements: &'a BTreeMap<usize, u32>,
    /// Accumulation board state (`PublicState::accumulations`): entries hold
    /// the goods still standing on accumulation spaces (a missing entry or a
    /// zero counts as "nothing left standing").
    pub accumulations: &'a BTreeMap<Space, u32>,
}
#[allow(clippy::too_many_arguments)]
pub fn dispatch_work_phase_end(
    card_set: &CardSet,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    facts: &WorkPhaseEndFacts<'_>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    start_at: usize,
    skip_first_scan: bool,
) -> Result<Transition, String> {
    let mut card_accumulations = BTreeMap::new();
    dispatch_work_phase_end_with_accumulations(
        card_set,
        cards,
        players,
        &mut card_accumulations,
        improvement_market,
        delayed_well,
        round,
        used_spaces,
        facts,
        event_budget,
        card_uses,
        card_uses_game,
        card_use_limits,
        pending,
        start_at,
        skip_first_scan,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_work_phase_end_with_accumulations(
    card_set: &CardSet,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    card_accumulations: &mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    facts: &WorkPhaseEndFacts<'_>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    start_at: usize,
    skip_first_scan: bool,
) -> Result<Transition, String> {
    let all_players = players.to_vec();
    let trigger = PhaseTriggerData {
        space: None,
        improvement: None,
        baked: false,
        previous_player: None,
        used_spaces: used_spaces.clone(),
        site: EventKind::WorkPhaseEnd,
        event_kind: EventKind::WorkPhaseEnd,
        revealed_round_cards: Vec::new(),
        c066_take_food_instead: false,
        sow_detail: None,
        worker_gain: None,
        all_accumulated_animals_accommodated: false,
    };
    // The context borrows several `players` fields at once (`player` plus the
    // `all_players` snapshot below), so an indexed loop is the only shape the
    // borrow checker accepts here.
    #[allow(clippy::needless_range_loop)]
    for player in start_at..players.len() {
        // 1) The generic WorkPhaseEnd phase scan (B117 情報屋 / B160 飲み屋の
        //    亭主 and any future generic-scan effect). Skipped when the resume
        //    re-enters the very player whose chapter pause interrupted the
        //    queue: their scan already ran to completion BEFORE the pause,
        //    and re-running it would double the gains.
        if !(skip_first_scan && player == start_at) {
            let mut ctx = DispatchContext {
                card_set,
                player: &mut players[player],
                card_accumulations,
                cards,
                improvement_market,
                delayed_well,
                round,
                used_spaces,
                accumulations: None,
                well_food_schedule: None,
                start_player: player,
                animal_accumulations: None,
                event_budget,
                card_uses,
                card_uses_game,
                card_use_limits,
                pending,
                actor: player,
                card_owner: player,
                beneficiary: player,
                pause_permitted: false,
                previous_accumulations: None,
                previous_animal_accumulations: None,
                worker_ordinal: 0,
            };
            resolve_phase(
                &mut ctx,
                player,
                TriggerPhase::After,
                &trigger,
                &all_players,
                false, // the work-phase-end chain is not the post-work chain
            )?;
        }
        // 2) The dedicated chapter pass for this player: the ten t_7b45f356
        //    effects, judged from the frozen board facts. A qualifying offer
        //    pauses the queue (seat order); the resume continues at this
        //    player and works through the rest.
        if let Some(decision) = resolve_work_phase_end_chapter(
            card_set,
            players,
            player,
            round,
            used_spaces,
            facts,
            card_uses,
            pending,
        )? {
            return Ok(Transition::Paused(Box::new(decision)));
        }
    }
    Ok(Transition::Completed)
}

pub(crate) fn work_phase_end_ledger_key(card_id: &str, owner: usize) -> String {
    format!("{card_id}:{owner}:{:?}", EventKind::WorkPhaseEnd)
}

/// The dedicated end-of-work-phase chapter pass for ONE player: judge the
/// ten t_7b45f356 effects from the frozen board facts, apply the five
/// automatic gains, and return the FIRST qualifying optional action offer
/// (D130/E020/E023/E026/E087) as a pending decision. Cards already consumed
/// this round (ledger `>= 1`) are skipped, so a resumed queue never repeats
/// a card and the automatic gains never double-fire.
#[allow(clippy::too_many_arguments)]
fn resolve_work_phase_end_chapter(
    card_set: &CardSet,
    players: &mut [Player],
    player: usize,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    facts: &WorkPhaseEndFacts<'_>,
    card_uses: &mut BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
) -> Result<Option<PendingDecision>, String> {
    let card_ids: Vec<String> = players[player].played_cards.clone();
    for card_id in &card_ids {
        let Some(definition) = card_set.definition(card_id) else {
            continue;
        };
        for effect in definition.effects.iter() {
            let key = work_phase_end_ledger_key(card_id, player);
            if card_uses.get(&key).copied().unwrap_or(0) >= 1 {
                continue;
            }
            match effect {
                // ---- automatic gains (optional=false, decision_owner=none)
                CardEffect::WorkPhaseEndGainIfFarmyardPlacements { min, good, amount } => {
                    let placed = facts.farmyard_placements.get(&player).copied().unwrap_or(0);
                    if placed >= *min {
                        let p = &mut players[player];
                        let next = p
                            .supply
                            .get(*good)
                            .checked_add(*amount)
                            .ok_or("resource overflow")?;
                        p.supply.set(*good, next);
                        card_uses.insert(key, 1);
                    }
                }
                CardEffect::WorkPhaseEndGainIfSpacesUsedByOwner {
                    spaces,
                    good,
                    amount,
                } => {
                    if spaces.iter().all(|space| {
                        facts
                            .space_used_by
                            .get(space)
                            .is_some_and(|owners| owners.contains(&player))
                    }) {
                        let p = &mut players[player];
                        let next = p
                            .supply
                            .get(*good)
                            .checked_add(*amount)
                            .ok_or("resource overflow")?;
                        p.supply.set(*good, next);
                        card_uses.insert(key, 1);
                    }
                }
                CardEffect::WorkPhaseEndGainIfOwnerOccupiesExactlyOneOf {
                    first,
                    second,
                    good,
                    amount,
                } => {
                    let owner_used = |space: &Space| {
                        facts
                            .space_used_by
                            .get(space)
                            .is_some_and(|owners| owners.contains(&player))
                    };
                    // あなたが占有していて、もう片方が未占有: the owner's own
                    // use (owner scope, shared entries included) on exactly
                    // one side while the OTHER space stands unoccupied for
                    // everyone (a second occupant makes the space 占有済み).
                    let exactly_one = (owner_used(first) && !used_spaces.contains(second))
                        || (owner_used(second) && !used_spaces.contains(first));
                    if exactly_one {
                        let p = &mut players[player];
                        let next = p
                            .supply
                            .get(*good)
                            .checked_add(*amount)
                            .ok_or("resource overflow")?;
                        p.supply.set(*good, next);
                        card_uses.insert(key, 1);
                    }
                }
                CardEffect::WorkPhaseEndGainIfClayAccumulationsEmpty { round_min, gains } => {
                    if round >= *round_min
                        && facts
                            .accumulations
                            .iter()
                            .filter(|(space, _)| matches!(space, Space::ClayPit | Space::Hollow))
                            .all(|(_, count)| *count == 0)
                    {
                        for &(good, amount) in gains {
                            let p = &mut players[player];
                            let next = p
                                .supply
                                .get(good)
                                .checked_add(amount)
                                .ok_or("resource overflow")?;
                            p.supply.set(good, next);
                        }
                        card_uses.insert(key, 1);
                    }
                }
                CardEffect::WorkPhaseEndGainPerStoneAccumulationSpace {
                    spaces,
                    good,
                    amount,
                } => {
                    let holding = spaces
                        .iter()
                        .filter(|space| facts.accumulations.get(*space).copied().unwrap_or(0) > 0)
                        .count();
                    if holding > 0 {
                        let total = holding as u32 * (*amount);
                        let p = &mut players[player];
                        let next = p
                            .supply
                            .get(*good)
                            .checked_add(total)
                            .ok_or("resource overflow")?;
                        p.supply.set(*good, next);
                        card_uses.insert(key, 1);
                    }
                }
                // ---- optional actions (optional=true, decision_owner=owner)
                CardEffect::WorkPhaseEndOfferBuildRooms => {
                    // 「集会所」を使用しなかった: owner scope on the round's
                    // use record. Printed costs still apply per room.
                    let used_meeting_place = facts
                        .space_used_by
                        .get(&Space::MeetingPlace)
                        .is_some_and(|owners| owners.contains(&player));
                    if used_meeting_place {
                        continue;
                    }
                    let cells: Vec<usize> = crate::engine::available_room_cells(&players[player]);
                    if cells.is_empty() {
                        continue;
                    }
                    let decision = PendingDecision::new(
                        0, // stamped by the engine when it actually pauses
                        player,
                        PendingKind::WorkPhaseEndBuildRooms {
                            source_card: card_id.clone(),
                            cells,
                        },
                        card_id.clone(),
                        serde_json::json!({
                            "work_phase_end_player": player,
                            "work_phase_end_chapter": true,
                            "card": card_id,
                        }),
                    );
                    *pending = Some(decision.clone());
                    return Ok(Some(decision));
                }
                CardEffect::WorkPhaseEndOfferPlow { spaces } => {
                    let owner_used = |space: &Space| {
                        facts
                            .space_used_by
                            .get(space)
                            .is_some_and(|owners| owners.contains(&player))
                    };
                    if !spaces.iter().all(owner_used) {
                        continue;
                    }
                    let cells: Vec<usize> = crate::engine::plowable_cells(&players[player]);
                    if cells.is_empty() {
                        continue;
                    }
                    let decision = PendingDecision::new(
                        0,
                        player,
                        PendingKind::WorkPhaseEndPlow {
                            source_card: card_id.clone(),
                            cells,
                        },
                        card_id.clone(),
                        serde_json::json!({
                            "work_phase_end_player": player,
                            "work_phase_end_chapter": true,
                            "card": card_id,
                        }),
                    );
                    *pending = Some(decision.clone());
                    return Ok(Some(decision));
                }
                CardEffect::WorkPhaseEndOfferSow {
                    max_plantings,
                    allow_bake,
                    round_min,
                    round_max,
                    allowed_rounds,
                } => {
                    // Round gate check: E023=sow every round, E026=only rounds 7 and 9.
                    if let Some(allowed) = allowed_rounds {
                        if !allowed.contains(&round) {
                            continue;
                        }
                    } else if let Some(min) = round_min {
                        if round < *min {
                            continue;
                        }
                    } else if let Some(max) = round_max {
                        if round > *max {
                            continue;
                        }
                    }
                    // Needs an empty plowed field and a crop to plant; E023
                    // (max_plantings 1, no bake) offers exactly one crop.
                    let cells: Vec<usize> = crate::engine::sowable_cells(&players[player]);
                    if cells.is_empty()
                        || (players[player].supply.grain == 0
                            && players[player].supply.vegetable == 0)
                    {
                        continue;
                    }
                    let decision = PendingDecision::new(
                        0,
                        player,
                        PendingKind::WorkPhaseEndSow {
                            source_card: card_id.clone(),
                            max_plantings: *max_plantings,
                            allow_bake: *allow_bake,
                            cells,
                        },
                        card_id.clone(),
                        serde_json::json!({
                            "work_phase_end_player": player,
                            "work_phase_end_chapter": true,
                            "card": card_id,
                        }),
                    );
                    *pending = Some(decision.clone());
                    return Ok(Some(decision));
                }
                CardEffect::WorkPhaseEndOfferRenovate {
                    round_min,
                    round_max,
                    allowed_rounds,
                } => {
                    if let Some(allowed) = allowed_rounds {
                        if !allowed.contains(&round) {
                            continue;
                        }
                    } else if round < *round_min || round > *round_max {
                        continue;
                    }
                    let Some((_, material, extra_discount)) =
                        crate::engine::renovation_target(&players[player])
                    else {
                        continue;
                    };
                    let p = &players[player];
                    // The offer payload carries the FULL due (the rooms-based
                    // material units after the existing engine discounts:
                    // stone_cost_discount and C013's extra_discount). E087's
                    // printed discount is the owner's own choice of ONE
                    // material, applied at resolution
                    // (`execute_work_phase_end_offer`), so it can never be
                    // pre-baked here — otherwise the displayed price would
                    // contradict what a non-target choice actually pays
                    // (refine Round 2 P2, engine_invariants).
                    let mut material_cost = (p.rooms() as u32).saturating_sub(
                        if material == crate::model::Good::Stone {
                            p.stone_cost_discount
                        } else {
                            0
                        },
                    );
                    material_cost = material_cost.saturating_sub(extra_discount);
                    let reed_cost = crate::engine::renovation_reed_cost(p);
                    let decision = PendingDecision::new(
                        0,
                        player,
                        PendingKind::WorkPhaseEndRenovate {
                            source_card: card_id.clone(),
                            target_material: material,
                            material_cost,
                            reed_cost,
                        },
                        card_id.clone(),
                        serde_json::json!({
                            "work_phase_end_player": player,
                            "work_phase_end_chapter": true,
                            "card": card_id,
                        }),
                    );
                    *pending = Some(decision.clone());
                    return Ok(Some(decision));
                }
                _ => {}
            }
        }
    }
    Ok(None)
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
#[allow(clippy::too_many_arguments)] // threads the same storages as the legacy cards.rs fns
pub fn dispatch_play(
    card_set: &CardSet,
    player: usize,
    new_card_id: &str,
    extra_food_paid: u32,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    is_improvement_action: bool,
) -> Result<(), String> {
    let mut card_accumulations = BTreeMap::new();
    dispatch_play_with_accumulations(
        card_set,
        player,
        new_card_id,
        extra_food_paid,
        cards,
        players,
        &mut card_accumulations,
        improvement_market,
        delayed_well,
        round,
        used_spaces,
        event_budget,
        card_uses,
        card_use_limits,
        pending,
        is_improvement_action,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_play_with_accumulations(
    card_set: &CardSet,
    player: usize,
    new_card_id: &str,
    extra_food_paid: u32,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    card_accumulations: &mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    is_improvement_action: bool,
) -> Result<(), String> {
    dispatch_play_with_accumulations_and_space(
        card_set,
        player,
        new_card_id,
        extra_food_paid,
        cards,
        players,
        card_accumulations,
        improvement_market,
        delayed_well,
        round,
        used_spaces,
        event_budget,
        card_uses,
        card_use_limits,
        pending,
        is_improvement_action,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_play_with_accumulations_and_space(
    card_set: &CardSet,
    player: usize,
    new_card_id: &str,
    extra_food_paid: u32,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    card_accumulations: &mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    is_improvement_action: bool,
    played_on_space: Option<Space>,
) -> Result<(), String> {
    // Clone players for all_players parameter to avoid borrow checker issues
    let all_players = players.to_vec();
    // B109 Paper Maker: whenever an occupation is played while B109 is already
    // in play, offer paying 1 wood to gain 1 food per occupation already in play.
    if pending.is_none()
        && card_set
            .definition(new_card_id)
            .is_some_and(|d| d.kind == crate::cards::CardKind::Occupation)
    {
        let occ_before = players[player]
            .played_cards
            .iter()
            .filter(|id| {
                id.as_str() != new_card_id
                    && card_set
                        .definition(id)
                        .is_some_and(|d| d.kind == crate::cards::CardKind::Occupation)
            })
            .count();
        if occ_before > 0 {
            'b109_scan: for id in &players[player].played_cards {
                if id.as_str() == new_card_id {
                    continue;
                }
                if let Some(def) = card_set.definition(id) {
                    for effect in &def.effects {
                        if let CardEffect::AfterOccupationPlayOptionalPayForFoodPerOccupation {
                            give,
                            give_amount,
                            food_per_occupation,
                        } = effect
                        {
                            if players[player].supply.get(*give) >= *give_amount {
                                *pending = Some(PendingDecision::new(
                                    0,
                                    player,
                                    crate::pending::PendingKind::Custom {
                                        source_card: id.clone(),
                                        payload: serde_json::json!({
                                            "type": "after_worker_optional",
                                            "card": "B109",
                                            "action": "optional_food_per_occupation",
                                            "cost_good": give,
                                            "cost_amount": give_amount,
                                            "food_gain": (occ_before as u32)
                                                .saturating_mul(*food_per_occupation),
                                        }),
                                    },
                                    String::new(),
                                    serde_json::json!({}),
                                ));
                                break 'b109_scan;
                            }
                        }
                    }
                }
            }
        }
    }
    // B163 Pastor: on play, if the owner is the ONLY player with exactly
    // `rooms` rooms, immediately grant all listed goods.
    if let Some(new_card) = card_set.definition(new_card_id) {
        for effect in &new_card.effects {
            if let CardEffect::OnPlayGainIfOnlyOwnerWithRooms { rooms, gains } = effect {
                let target = usize::from(*rooms);
                let owner_rooms = players[player]
                    .farm
                    .iter()
                    .filter(|c| c.tile == crate::model::Tile::Room)
                    .count();
                let only_owner = owner_rooms == target
                    && players.iter().enumerate().all(|(i, other)| {
                        i == player
                            || other
                                .farm
                                .iter()
                                .filter(|c| c.tile == crate::model::Tile::Room)
                                .count()
                                != target
                    });
                if only_owner {
                    for (good, amount) in gains {
                        let next = players[player]
                            .supply
                            .get(*good)
                            .checked_add(*amount)
                            .ok_or("resource overflow")?;
                        players[player].supply.set(*good, next);
                    }
                }
            }
        }
    }
    // start_player and card_uses_game are only needed for AfterWorkerSpace
    // effects (first_person_of_round / once_per_game), which are dispatched
    // via dispatch_after_worker, not dispatch_play. Provide neutral values.
    let mut _card_uses_game = BTreeMap::new();
    let mut ctx = DispatchContext {
        card_set,
        player: &mut players[player],
        card_accumulations,
        cards,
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
        card_uses_game: &mut _card_uses_game,
        card_use_limits,
        pending,
        actor: player,
        card_owner: player,
        beneficiary: player,
        pause_permitted: false,
        previous_accumulations: None,
        previous_animal_accumulations: None,
        worker_ordinal: 0,
    };

    let trigger = PhaseTriggerData {
        space: played_on_space,
        improvement: None,
        baked: false,
        previous_player: None,
        used_spaces: std::collections::BTreeSet::new(),
        site: EventKind::CardPlayed,
        event_kind: EventKind::CardPlayed,
        revealed_round_cards: Vec::new(),
        c066_take_food_instead: false,
        sow_detail: None,
        worker_gain: None,
        all_accumulated_animals_accommodated: false,
    };

    // Phase 1: Replace (prerequisites) - ONLY for the new card
    if let Transition::Paused(_) = resolve_phase_for_card(
        &mut ctx,
        player,
        TriggerPhase::Replace,
        &trigger,
        new_card_id,
        &all_players,
    )? {
        // A prerequisite cannot require a choice; treat as an engine error.
        return Err("play prerequisites must resolve immediately".into());
    }

    // Phase 2: Before (on-play gains, passives) - ONLY for the new card
    if let Transition::Paused(_) = resolve_phase_for_card(
        &mut ctx,
        player,
        TriggerPhase::Before,
        &trigger,
        new_card_id,
        &all_players,
    )? {
        // A choice in a play's Before phase is a play-time interrupt. The play
        // transaction (cost payment + hand->played zone move) is already applied
        // on the caller's working clone and cannot be resumed here, so abort the
        // play with a precise `Err`. Returning it (instead of an Ok(Paused) the
        // callers dropped) is what stops the interrupt being silently discarded
        // (Issue #268 R2-P0-2). The `Err` propagates out of `execute_work`
        // before the working clone is committed, so the pre-play state stays
        // intact.
        return Err(
            "play-time interrupt during a card's Before phase is not supported by the \
             work executor"
                .into(),
        );
    }

    // Phase 3: Core action (card is moved to played zone — handled by caller via move_card)

    // Phase 4: After — card-play dependent triggers owned by EARLIER played
    // cards. C116 調度品職人 (`AfterOccupationGainPerFoodCost`): each time the owner
    // plays an occupation after it, it grants wood per food paid as that
    // occupation's occupation cost (the Lessons/ExtraLessons fee). The 2016
    // Lookout appendix defines the occupation cost as the food paid on the
    // "Lessons" action space and the card's own printed cost as the separate
    // "individual cost", so only the fee feeds the multiplier. C068 書棚
    // (`AfterOccupationGain`): each time the owner plays an occupation after it,
    // grants a fixed amount of the specified good, independent of the occupation's
    // cost. The new card is already last in `played_cards` (the caller ran the zone
    // move), so the scan covers exactly the cards played "before this one".
    if let Some(new_card) = card_set.definition(new_card_id) {
        // D118 唐変木 (Bonehead): EVERY card play (this card included, per the
        // printed effect) makes it grant 1 wood from the card, so its scan
        // covers the whole played zone.
        {
            let played = ctx.player.played_cards.clone();
            for id in &played {
                let Some(card) = card_set.definition(id) else {
                    continue;
                };
                for effect in &card.effects {
                    let CardEffect::AfterCardPlayGainFromCard { good, amount } = effect else {
                        continue;
                    };
                    consume_budget(ctx.event_budget)?;
                    let limit = ctx
                        .card_use_limits
                        .get(id.as_str())
                        .copied()
                        .unwrap_or(u32::MAX);
                    check_card_use(ctx.card_uses, id, EventKind::CardPlayed, limit)?;
                    handle_after_card_play_gain_from_card(&mut ctx, player, id, good, *amount)?;
                }
            }
        }
        // E031 室内装飾品 (Upholstery): each improvement PLAYED after it (a
        // minor improvement; major improvements go through the clay-
        // construction scan) places one reed on the card.
        if new_card.kind == crate::cards::CardKind::MinorImprovement {
            let played = ctx.player.played_cards.clone();
            let owned = played.len().saturating_sub(1);
            for id in &played[..owned] {
                let Some(card) = card_set.definition(id) else {
                    continue;
                };
                for effect in &card.effects {
                    let CardEffect::AfterAnyImprovementPlaceOnCard { good, amount, .. } = effect
                    else {
                        continue;
                    };
                    consume_budget(ctx.event_budget)?;
                    let limit = ctx
                        .card_use_limits
                        .get(id.as_str())
                        .copied()
                        .unwrap_or(u32::MAX);
                    check_card_use(ctx.card_uses, id, EventKind::CardPlayed, limit)?;
                    handle_after_any_improvement_place_on_card(
                        &mut ctx, player, id, good, *amount, &trigger,
                    )?;
                }
            }
            // A055 物置 (Junk Room): each MinorImprovement played (including
            // A055 itself when `include_self == true`) grants `amount` of `good`.
            let played = ctx.player.played_cards.clone();
            let owned = played.len().saturating_sub(1);
            for (idx, id) in played.iter().enumerate() {
                let Some(card) = card_set.definition(id) else {
                    continue;
                };
                for effect in &card.effects {
                    let CardEffect::AfterImprovementGain {
                        good,
                        amount,
                        include_self,
                    } = effect
                    else {
                        continue;
                    };
                    if idx >= owned && !*include_self {
                        continue;
                    }
                    consume_budget(ctx.event_budget)?;
                    let limit = ctx
                        .card_use_limits
                        .get(id.as_str())
                        .copied()
                        .unwrap_or(u32::MAX);
                    check_card_use(ctx.card_uses, id, EventKind::CardPlayed, limit)?;
                    let p = &mut ctx.player;
                    let next = p
                        .supply
                        .get(*good)
                        .checked_add(*amount)
                        .ok_or("resource overflow")?;
                    p.supply.set(*good, next);
                }
            }
        }
        if new_card.kind == crate::cards::CardKind::Occupation {
            // Food paid as the occupation cost (2016 Lookout appendix: "The
            // occupation cost is what you must pay when playing the occupation
            // card from your hand. It is stated on the 'Lessons' action space.
            // The (rather rare) individual cost is printed on the occupation
            // card itself."). C116 counts the occupation cost only, so the
            // Lessons/ExtraLessons fee is the whole multiplier; the played
            // occupation's own printed food cost is the individual cost and
            // never feeds it.
            let food_paid = extra_food_paid;
            let played = ctx.player.played_cards.clone();
            let owned = played.len().saturating_sub(1); // exclude the new card
            for id in &played[..owned] {
                let Some(card) = card_set.definition(id) else {
                    continue;
                };
                for effect in &card.effects {
                    // C116: AfterOccupationGainPerFoodCost — only triggers if food was paid
                    if let CardEffect::AfterOccupationGainPerFoodCost { good, amount } = effect {
                        if food_paid > 0 {
                            consume_budget(ctx.event_budget)?;
                            let limit = ctx
                                .card_use_limits
                                .get(id.as_str())
                                .copied()
                                .unwrap_or(u32::MAX);
                            check_card_use(ctx.card_uses, id, trigger.event_kind, limit)?;
                            let total = amount
                                .checked_mul(food_paid)
                                .ok_or("occupation-play bonus overflow")?;
                            let p = &mut ctx.player;
                            let next = p
                                .supply
                                .get(*good)
                                .checked_add(total)
                                .ok_or("resource overflow")?;
                            p.supply.set(*good, next);
                        }
                        continue;
                    }
                    // C068: AfterOccupationGain — triggers for any occupation, fixed amount
                    if let CardEffect::AfterOccupationGain { good, amount } = effect {
                        consume_budget(ctx.event_budget)?;
                        let limit = ctx
                            .card_use_limits
                            .get(id.as_str())
                            .copied()
                            .unwrap_or(u32::MAX);
                        check_card_use(ctx.card_uses, id, trigger.event_kind, limit)?;
                        let p = &mut ctx.player;
                        let next = p
                            .supply
                            .get(*good)
                            .checked_add(*amount)
                            .ok_or("resource overflow")?;
                        p.supply.set(*good, next);
                    }
                    // B049 天秤: after this occupation's zone move, if the
                    // improvements in front and the occupations are equal
                    // (both counts include the new occupation), gain food.
                    if let CardEffect::AfterPlacementGainIfImprovementsEqualOccupations {
                        good,
                        amount,
                    } = effect
                    {
                        handle_after_placement_gain_if_improvements_equal_occupations(
                            &mut ctx,
                            id,
                            trigger.event_kind,
                            *good,
                            *amount,
                        )?;
                    }
                    // D042 教育手当 (Education Bonus): non-retroactive reward based on
                    // the 1-indexed order of the occupation just played (already in
                    // `ctx.player.played_cards`).
                    if let CardEffect::AfterOccupationPlayOrderReward { rewards } = effect {
                        let occ_order = crate::cards::occupation_count(card_set, ctx.player);
                        if let Some(reward) =
                            occ_order.checked_sub(1).and_then(|idx| rewards.get(idx))
                        {
                            consume_budget(ctx.event_budget)?;
                            let limit = ctx
                                .card_use_limits
                                .get(id.as_str())
                                .copied()
                                .unwrap_or(u32::MAX);
                            check_card_use(ctx.card_uses, id, trigger.event_kind, limit)?;
                            match reward {
                                crate::cards::OccupationOrderReward::Gain { good, amount } => {
                                    let p = &mut ctx.player;
                                    let next = p
                                        .supply
                                        .get(*good)
                                        .checked_add(*amount)
                                        .ok_or("resource overflow")?;
                                    p.supply.set(*good, next);
                                }
                                crate::cards::OccupationOrderReward::PlowField { amount } => {
                                    let _placed = crate::engine::auto_plow_up_to_fields(
                                        ctx.player, *amount, true,
                                    )?;
                                }
                            }
                        }
                    }
                }
            }
            // E089 厩大工 (Stallwright): after playing the 2nd, 3rd, 5th, or
            // 7th occupation (including this card itself), build 1 stable for
            // free. Scans all played cards including the newly placed card.
            let occ_count = u8::try_from(crate::cards::occupation_count(ctx.card_set, ctx.player))
                .unwrap_or(u8::MAX);
            for id in &played {
                let Some(card) = card_set.definition(id) else {
                    continue;
                };
                for effect in &card.effects {
                    if let CardEffect::AfterOccupationBuildStableAtCounts { counts, wood_cost } =
                        effect
                    {
                        if counts.contains(&occ_count) {
                            consume_budget(ctx.event_budget)?;
                            let limit = ctx
                                .card_use_limits
                                .get(id.as_str())
                                .copied()
                                .unwrap_or(u32::MAX);
                            check_card_use(ctx.card_uses, id, trigger.event_kind, limit)?;
                            if let Some(cell) = crate::engine::free_stable_site_candidates(
                                ctx.player,
                                crate::cards::StablePlacementScope::AnySite,
                            )
                            .into_iter()
                            .next()
                            {
                                crate::engine::build_free_stable(ctx.player, cell, *wood_cost)?;
                            }
                        }
                    }
                }
            }
        }
    }

    // Phase 4b: After — improvement-play dependent triggers owned by EARLIER
    // played cards. A109 小商人 (`AfterImprovementPlayedGain`): each time the
    // owner takes a "Major or Minor Improvement" action to play an improvement
    // from hand (official 2016 Lookout wording), it grants food. The new card is
    // already last in `played_cards` (the caller ran the zone move), so the scan
    // covers exactly the cards played "before this one". This scan ONLY runs for
    // improvement action paths (MeetingPlace+PlayMinor, MajorImprovement+PlayMinor),
    // not for FamilyGrowthWithRoom/ModestFamilyGrowth+GrowWithMinor (family growth
    // action) or Lessons/ExtraLessons+PlayOccupation (occupation action).
    if is_improvement_action {
        if let Some(new_card) = card_set.definition(new_card_id) {
            if new_card.kind == crate::cards::CardKind::MinorImprovement {
                let played = ctx.player.played_cards.clone();
                let owned = played.len().saturating_sub(1); // exclude the new card
                for id in &played[..owned] {
                    let Some(card) = card_set.definition(id) else {
                        continue;
                    };
                    for effect in &card.effects {
                        match effect {
                            CardEffect::AfterImprovementPlayedGain { good, amount } => {
                                consume_budget(ctx.event_budget)?;
                                let limit = ctx
                                    .card_use_limits
                                    .get(id.as_str())
                                    .copied()
                                    .unwrap_or(u32::MAX);
                                check_card_use(ctx.card_uses, id, trigger.event_kind, limit)?;
                                let p = &mut ctx.player;
                                let next = p
                                    .supply
                                    .get(*good)
                                    .checked_add(*amount)
                                    .ok_or("resource overflow")?;
                                p.supply.set(*good, next);
                            }
                            // B049 天秤: after this improvement's zone move, if
                            // the improvements in front and the occupations are
                            // equal (both counts include the new improvement),
                            // gain food.
                            CardEffect::AfterPlacementGainIfImprovementsEqualOccupations {
                                good,
                                amount,
                            } => {
                                handle_after_placement_gain_if_improvements_equal_occupations(
                                    &mut ctx,
                                    id,
                                    trigger.event_kind,
                                    *good,
                                    *amount,
                                )?;
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
    }

    // Phase 4c: After — on-play effects of the newly played card that may
    // pause for a player choice after core play & card-play triggers.
    ctx.pause_permitted = true;
    if let Transition::Paused(decision) = resolve_phase_for_card(
        &mut ctx,
        player,
        TriggerPhase::After,
        &trigger,
        new_card_id,
        &all_players,
    )? {
        *ctx.pending = Some(*decision);
    }

    // C038 キリスト教 (Christianity): grant each other player amount of good.
    if let Some(card) = card_set.definition(new_card_id) {
        for effect in &card.effects {
            if let CardEffect::OnPlayGainEachOtherPlayer { good, amount } = effect {
                let grants = players
                    .iter()
                    .enumerate()
                    .filter(|(idx, _)| *idx != player)
                    .map(|(idx, p)| {
                        p.supply
                            .get(*good)
                            .checked_add(*amount)
                            .map(|next| (idx, next))
                            .ok_or("resource overflow")
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                // The single-player phase scan skips multi-seat grants. Charge
                // this effect once, regardless of the number of recipients.
                let limit = card_use_limits
                    .get(new_card_id)
                    .copied()
                    .unwrap_or(u32::MAX);
                consume_budget(event_budget)?;
                check_card_use(card_uses, new_card_id, EventKind::CardPlayed, limit)?;
                for (idx, next) in grants {
                    players[idx].supply.set(*good, next);
                }
            }
        }
    }

    // Update card points for the newly played card before post-play destination handling.
    // This ensures points are added before they might be subtracted for pass-left cards.
    if let Some(card) = card_set.definition(new_card_id) {
        crate::cards::update_card_points_on_play(&mut players[player], card.points)?;
        // E082 不当利得 (Profiteering): the printed post-Day-Laborer
        // building-resource exchange is applied by the owner through
        // `Game::apply_post_space_building_exchanges` (rule, validation and
        // application live in `card_special_ops.rs`). The play path registers
        // that rule here so the exchange works exactly from the play onward;
        // registration is idempotent and never moves the LOG_VERSION=5
        // state hash.
        crate::card_special_ops::register_played_card_special_ops(
            &mut players[player],
            new_card_id,
        );
        let converted = building_resources_converted_to_food_by_card(card);
        if !converted.is_empty() {
            trigger_wares_salesman_for_building_resources(players, card_set, &converted, None);
        }
    }

    // Post-play destination (2016 Lookout: printed "pass left" cards move to
    // the left neighbour's hand after play). Runs after every phase so the
    // card leaves the played area only once its own on-play effects resolved.
    // The shared helper accepts both definition encodings (`post_play` field
    // and the legacy `PostPlayPassLeft` effect), uses the canonical clockwise
    // left-neighbour seat, and adjusts `card_points` atomically.
    if let Some(card) = card_set.definition(new_card_id) {
        // D002 and D003 finish their pending choice before passing left
        // in the normal worker path; other play routes still pass here.
        let deferred =
            matches!(
                played_on_space,
                Some(
                    Space::MeetingPlace
                        | Space::MajorImprovement
                        | Space::FamilyGrowthWithRoom
                        | Space::ModestFamilyGrowth
                )
            ) && (crate::on_play_real_actions::can_defer_dwelling_plan(
                card,
                &players[player],
                card_set,
            ) || crate::on_play_real_actions::can_defer_furrows(card, &players[player]));
        if !deferred {
            let num_players = players.len();
            let mut move_ctx = CardMoveCtx {
                cards,
                players,
                improvement_market,
            };
            crate::card_zones::handle_post_play_destination(
                &mut move_ctx,
                card_set,
                player,
                new_card_id,
                num_players,
            )?;
        }
    }
    Ok(())
}

// Pay immediate Pig Market, woodland, and A142 Reed Bank rewards before the
// actor can pause. The resume path only continues that actor's effects, not a
// second seat scan. All other cross-seat effects keep their original timing.
#[allow(clippy::too_many_arguments)]
fn dispatch_after_worker_any_player(
    card_set: &CardSet,
    actor: usize,
    space: Space,
    players: &mut [Player],
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    trigger: &PhaseTriggerData,
    previous_accumulations: Option<&std::collections::BTreeMap<Space, u32>>,
    immediate_only: bool,
) -> Result<(), String> {
    // For each player (as card owner), check played cards for cross-player worker
    // effects, including A142's Reed Bank threshold reaction. Use index-based loops
    // to avoid borrow checker issues with mutable access.
    for card_owner in 0..players.len() {
        let played_cards = players[card_owner].played_cards.clone();
        for card_id in played_cards {
            let Some(card) = card_set.definition(&card_id) else {
                continue;
            };
            for effect in &card.effects {
                let is_immediate = matches!(
                    effect,
                    CardEffect::AfterAnyWorkerPigMarketGain { .. }
                        | CardEffect::AfterAnyWorkerWoodlandPairGain { .. }
                        | CardEffect::AfterOtherPlayerWorkerGain {
                            space: Space::Forest,
                            ..
                        }
                        | CardEffect::OtherPlayerInterruptCard {
                            kind: OtherPlayerInterruptCardKind::A142CordMaker,
                        }
                );
                if immediate_only != is_immediate {
                    continue;
                }
                let effect_space = match effect {
                    CardEffect::AfterAnyWorkerPigMarketGain { .. } => Space::PigMarket,
                    CardEffect::AfterAnyWorkerGain { space, .. } => *space,
                    CardEffect::AfterAnyWorkerOthersGain { space, .. } => *space,
                    CardEffect::AfterAnyWorkerGainByCountIfNotActor { space, .. } => *space,
                    CardEffect::AfterAnyWorkerWoodlandPairGain { .. } => {
                        let other = match space {
                            Space::Grove => Space::Forest,
                            Space::Forest => Space::Grove,
                            _ => continue,
                        };
                        if trigger.used_spaces.contains(&space)
                            || !trigger.used_spaces.contains(&other)
                        {
                            continue;
                        }
                        space
                    }
                    CardEffect::AfterOtherPlayerWorkerGain { space, .. } => {
                        if card_owner == actor && players.len() > 1 {
                            continue;
                        }
                        *space
                    }
                    CardEffect::OtherPlayerInterruptCard {
                        kind: OtherPlayerInterruptCardKind::A142CordMaker,
                    } => {
                        let reed_taken = previous_accumulations
                            .and_then(|before| before.get(&Space::ReedBank))
                            .copied()
                            .unwrap_or(0);
                        if space != Space::ReedBank || reed_taken < 2 {
                            continue;
                        }
                        Space::ReedBank
                    }
                    _ => continue,
                };

                // Check condition: space matches and event is WorkerPlaced
                if effect_space != space || trigger.site != EventKind::WorkerPlaced {
                    continue;
                }

                // Consume event budget
                consume_budget(event_budget)?;

                // Check card use limit
                let limit = card_use_limits.get(&card_id).copied().unwrap_or(u32::MAX);
                check_card_use(card_uses, &card_id, EventKind::WorkerPlaced, limit)?;

                // Apply effect based on variant
                match effect {
                    CardEffect::AfterAnyWorkerGain { good, amount, .. }
                    | CardEffect::AfterOtherPlayerWorkerGain { good, amount, .. }
                    | CardEffect::AfterAnyWorkerWoodlandPairGain { good, amount }
                    | CardEffect::AfterAnyWorkerPigMarketGain { good, amount } => {
                        // Grant to card owner
                        let p = &mut players[card_owner];
                        let next = p
                            .supply
                            .get(*good)
                            .checked_add(*amount)
                            .ok_or("resource overflow")?;
                        p.supply.set(*good, next);
                    }
                    CardEffect::AfterAnyWorkerOthersGain { good, amount, .. } => {
                        // Grant to all players EXCEPT card owner
                        handle_after_any_worker_others_gain(
                            players,
                            card_owner,
                            &effect_space,
                            good,
                            *amount,
                            trigger,
                        )?;
                    }
                    CardEffect::OtherPlayerInterruptCard {
                        kind: OtherPlayerInterruptCardKind::A142CordMaker,
                    } => {
                        // A142 applies to any Reed Bank user, including the
                        // card owner. The pre-placement pile is the number of
                        // reed taken from this accumulation space. Its printed
                        // choice is resolved by the existing deterministic
                        // policy: buy a vegetable when 2 food is affordable;
                        // otherwise take the free grain.
                        let owner = &mut players[card_owner];
                        if owner.supply.get(Good::Food) >= 2 {
                            owner.supply.pay(Good::Food, 2)?;
                            let vegetables = owner
                                .supply
                                .get(Good::Vegetable)
                                .checked_add(1)
                                .ok_or("resource overflow")?;
                            owner.supply.set(Good::Vegetable, vegetables);
                        } else {
                            let grain = owner
                                .supply
                                .get(Good::Grain)
                                .checked_add(1)
                                .ok_or("resource overflow")?;
                            owner.supply.set(Good::Grain, grain);
                        }
                    }
                    CardEffect::AfterAnyWorkerGainByCountIfNotActor {
                        base_good,
                        base_amount,
                        extra_3p_good,
                        extra_3p_amount,
                        extra_4p_good,
                        extra_4p_amount,
                        ..
                    } => {
                        // Grant to the card owner unless they are the actor,
                        // plus the player-count dependent extra (3p vs 4p).
                        handle_after_any_worker_gain_by_count_if_not_actor(
                            players,
                            actor,
                            card_owner,
                            &effect_space,
                            base_good,
                            *base_amount,
                            extra_3p_good,
                            *extra_3p_amount,
                            extra_4p_good,
                            *extra_4p_amount,
                            trigger,
                        )?;
                    }
                    _ => unreachable!(),
                }
            }
        }
    }
    Ok(())
}

/// Dispatch AfterWorker phase for a completed worker action.
/// If `allow_choose_trigger_order_pause` is true, enables ChooseTriggerOrder pause
/// for post-work chain integration (Issue #270).
#[allow(clippy::too_many_arguments)] // threads the same storages as the legacy cards.rs fns
pub fn dispatch_after_worker(
    card_set: &CardSet,
    player: usize,
    space: Space,
    sow_detail: Option<Detail>,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    start_player: usize,
    used_spaces: &std::collections::BTreeSet<Space>,
    // Public space accumulations (space -> amount) as they stand after the
    // core action resolved, threaded read-write: A140 ショベル運搬人 reads the
    // OTHER clay accumulation and B017 森林鋤 returns the paid wood to the used
    // space. Runtime-only borrow: the dispatcher never serializes it.
    accumulations: &mut std::collections::BTreeMap<Space, u32>,
    // Public animal-market accumulations (space -> standing animals) as they
    // stand after the core action resolved; the pig/sheep/cattle ledger kept
    // separately from `accumulations` because animals are not goods. Threaded
    // read-only for animal-accumulation conditions (A052 手投げ斧 reads the
    // pig_market count). Runtime-only borrow: never mutated or serialized.
    animal_accumulations: &std::collections::BTreeMap<Space, u32>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    allow_choose_trigger_order_pause: bool,
    // Public mirror of `delayed_well` (PR #265 Finding A: `delayed_well` is
    // the private source of truth, `PublicState::well_food_schedule` its
    // public mirror). Handlers that schedule well food (B047/B060) write BOTH
    // maps; the dispatcher forwards this into `DispatchContext`.
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
) -> Result<Transition, String> {
    dispatch_after_worker_with_previous(
        card_set,
        player,
        space,
        sow_detail,
        cards,
        players,
        improvement_market,
        delayed_well,
        round,
        start_player,
        used_spaces,
        accumulations,
        animal_accumulations,
        event_budget,
        card_uses,
        card_uses_game,
        card_use_limits,
        pending,
        allow_choose_trigger_order_pause,
        well_food_schedule,
        None,
        None,
        None,
        0,
        Vec::new(),
    )
}

// Same as [`dispatch_after_worker`] but threads the pre-action player state
// through `PhaseTriggerData::previous_player`. The engine needs this for
// effects that measure what THIS worker action changed (A068 counts the
// fences built by the action, not the standing fence total).
#[allow(clippy::too_many_arguments)]
pub fn dispatch_after_worker_with_previous(
    card_set: &CardSet,
    player: usize,
    space: Space,
    sow_detail: Option<Detail>,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    start_player: usize,
    used_spaces: &std::collections::BTreeSet<Space>,
    accumulations: &mut std::collections::BTreeMap<Space, u32>,
    animal_accumulations: &std::collections::BTreeMap<Space, u32>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    allow_choose_trigger_order_pause: bool,
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
    previous_player: Option<Player>,
    previous_accumulations: Option<&std::collections::BTreeMap<Space, u32>>,
    previous_animal_accumulations: Option<&std::collections::BTreeMap<Space, u32>>,
    worker_ordinal: u8,
    // t_45273004: `revealed[i]` is the round card revealed in round i+1,
    // threaded from `public.revealed` so the round-card identity
    // predicates (B112 pre-harvest card, D144 round-4 card) compare the
    // real shuffle instead of an empty list.
    revealed_round_cards: Vec<crate::model::RoundCard>,
) -> Result<Transition, String> {
    let player_count = players.len();
    dispatch_after_worker_with_board_context(
        card_set,
        player,
        space,
        sow_detail,
        cards,
        players,
        improvement_market,
        delayed_well,
        round,
        start_player,
        used_spaces,
        &[],
        player_count,
        false,
        accumulations,
        animal_accumulations,
        event_budget,
        card_uses,
        card_uses_game,
        card_use_limits,
        pending,
        allow_choose_trigger_order_pause,
        well_food_schedule,
        previous_player,
        previous_accumulations,
        previous_animal_accumulations,
        worker_ordinal,
        revealed_round_cards,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_after_worker_with_accumulations(
    card_set: &CardSet,
    player: usize,
    space: Space,
    sow_detail: Option<Detail>,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    card_accumulations: &mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    start_player: usize,
    used_spaces: &std::collections::BTreeSet<Space>,
    accumulations: &mut std::collections::BTreeMap<Space, u32>,
    animal_accumulations: &std::collections::BTreeMap<Space, u32>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    allow_choose_trigger_order_pause: bool,
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
) -> Result<Transition, String> {
    let player_count = players.len();
    dispatch_after_worker_with_board_context_and_accumulations(
        card_set,
        player,
        space,
        sow_detail,
        cards,
        players,
        card_accumulations,
        improvement_market,
        delayed_well,
        round,
        start_player,
        used_spaces,
        &[],
        player_count,
        false,
        accumulations,
        animal_accumulations,
        event_budget,
        card_uses,
        card_uses_game,
        card_use_limits,
        pending,
        allow_choose_trigger_order_pause,
        well_food_schedule,
        None,
        None,
        None,
        0,
        false,
        Vec::new(),
    )
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_after_worker_with_board_context(
    card_set: &CardSet,
    player: usize,
    space: Space,
    sow_detail: Option<Detail>,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    start_player: usize,
    used_spaces: &std::collections::BTreeSet<Space>,
    used_by_player: &[std::collections::BTreeSet<Space>],
    player_count: usize,
    additional_enabled: bool,
    accumulations: &mut std::collections::BTreeMap<Space, u32>,
    animal_accumulations: &std::collections::BTreeMap<Space, u32>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    allow_choose_trigger_order_pause: bool,
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
    previous_player: Option<Player>,
    previous_accumulations: Option<&std::collections::BTreeMap<Space, u32>>,
    previous_animal_accumulations: Option<&std::collections::BTreeMap<Space, u32>>,
    worker_ordinal: u8,
    revealed_round_cards: Vec<crate::model::RoundCard>,
) -> Result<Transition, String> {
    let mut card_accumulations = BTreeMap::new();
    dispatch_after_worker_with_board_context_and_accumulations(
        card_set,
        player,
        space,
        sow_detail,
        cards,
        players,
        &mut card_accumulations,
        improvement_market,
        delayed_well,
        round,
        start_player,
        used_spaces,
        used_by_player,
        player_count,
        additional_enabled,
        accumulations,
        animal_accumulations,
        event_budget,
        card_uses,
        card_uses_game,
        card_use_limits,
        pending,
        allow_choose_trigger_order_pause,
        well_food_schedule,
        previous_player,
        previous_accumulations,
        previous_animal_accumulations,
        worker_ordinal,
        false,
        revealed_round_cards,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_after_worker_with_board_context_and_accumulations(
    card_set: &CardSet,
    player: usize,
    space: Space,
    worker_detail: Option<Detail>,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    card_accumulations: &mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    start_player: usize,
    used_spaces: &std::collections::BTreeSet<Space>,
    used_by_player: &[std::collections::BTreeSet<Space>],
    player_count: usize,
    additional_enabled: bool,
    accumulations: &mut std::collections::BTreeMap<Space, u32>,
    animal_accumulations: &std::collections::BTreeMap<Space, u32>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    allow_choose_trigger_order_pause: bool,
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
    previous_player: Option<Player>,
    previous_accumulations: Option<&std::collections::BTreeMap<Space, u32>>,
    previous_animal_accumulations: Option<&std::collections::BTreeMap<Space, u32>>,
    worker_ordinal: u8,
    all_accumulated_animals_accommodated: bool,
    revealed_round_cards: Vec<crate::model::RoundCard>,
) -> Result<Transition, String> {
    // Clone players for all_players parameter to avoid borrow checker issues
    let all_players = players.to_vec();
    let (sow_detail, worker_gain) = match worker_detail {
        Some(Detail::DayLaborerGain(good)) => (None, Some(good)),
        other => (other, None),
    };

    let trigger = PhaseTriggerData {
        space: Some(space),
        improvement: None,
        baked: false,
        previous_player,
        used_spaces: used_spaces.clone(),
        site: EventKind::WorkerPlaced,
        event_kind: EventKind::WorkerPlaced,
        revealed_round_cards,
        c066_take_food_instead: false,
        sow_detail: sow_detail.clone(),
        worker_gain,
        all_accumulated_animals_accommodated,
    };

    if matches!(
        space,
        Space::PigMarket | Space::Forest | Space::Grove | Space::ReedBank
    ) {
        dispatch_after_worker_any_player(
            card_set,
            player,
            space,
            players,
            event_budget,
            card_uses,
            card_use_limits,
            &trigger,
            previous_accumulations,
            true,
        )?;
    }

    // AfterWorkerGain and AfterWorkerGainIfUsed are After phase.
    // (ChooseTriggerOrder, Issue #270) must reach the engine so it can build
    // the PostWork continuation — propagate instead of discarding.
    let mut ctx = DispatchContext {
        card_set,
        player: &mut players[player],
        card_accumulations,
        cards,
        improvement_market,
        delayed_well,
        round,
        start_player,
        used_spaces,
        accumulations: Some(accumulations),
        well_food_schedule: Some(well_food_schedule),
        animal_accumulations: Some(animal_accumulations),
        event_budget,
        card_uses,
        card_uses_game,
        card_use_limits,
        pending,
        actor: player,
        card_owner: player,
        beneficiary: player,
        pause_permitted: allow_choose_trigger_order_pause,
        previous_accumulations,
        previous_animal_accumulations,
        worker_ordinal,
    };
    if let Transition::Paused(p) = resolve_phase(
        &mut ctx,
        player,
        TriggerPhase::After,
        &trigger,
        &all_players,
        allow_choose_trigger_order_pause,
    )? {
        return Ok(Transition::Paused(p));
    }

    // Cross-player worker effects scan ALL players' cards (not just the
    // actor's), including A142's any-player Reed Bank trigger. We do this after
    // the actor's own effects so ChooseTriggerOrder pause only applies to the
    // active player's effects.
    dispatch_after_worker_any_player(
        card_set,
        player,
        space,
        players,
        event_budget,
        card_uses,
        card_use_limits,
        &trigger,
        previous_accumulations,
        false,
    )?;

    // Recreate ctx for Interrupt phase (re-borrow the mutables)
    let mut ctx = DispatchContext {
        card_set,
        player: &mut players[player],
        card_accumulations,
        cards,
        improvement_market,
        delayed_well,
        round,
        start_player,
        used_spaces,
        accumulations: Some(accumulations),
        well_food_schedule: Some(well_food_schedule),
        animal_accumulations: Some(animal_accumulations),
        event_budget,
        card_uses,
        card_uses_game,
        card_use_limits,
        pending,
        actor: player,
        card_owner: player,
        beneficiary: player,
        pause_permitted: allow_choose_trigger_order_pause,
        previous_accumulations,
        previous_animal_accumulations,
        worker_ordinal,
    };

    let trigger = PhaseTriggerData {
        space: Some(space),
        improvement: None,
        baked: false,
        previous_player: None,
        used_spaces: used_spaces.clone(),
        site: EventKind::WorkerPlaced,
        event_kind: EventKind::WorkerPlaced,
        revealed_round_cards: Vec::new(),
        c066_take_food_instead: false,
        sow_detail,
        worker_gain,
        all_accumulated_animals_accommodated,
    };
    // Interrupts pause the chain after the passive phase has resolved
    // (2016 Lookout p.8: the active player resolves their effects in the
    // order they choose; a choice-requiring effect stops the chain).
    let interrupt_result = resolve_phase(
        &mut ctx,
        player,
        TriggerPhase::Interrupt,
        &trigger,
        &all_players,
        allow_choose_trigger_order_pause,
    )?;

    // C117 補助作業員 (Legworker): after the worker is placed, if the player has
    // the orthogonal_adjacent_wood passive and the newly used space is
    // orthogonally adjacent to a space where the player already has a worker
    // (in used_by_player for this round), gain 1 wood.
    if players[player].orthogonal_adjacent_wood {
        // Get the player's previously used spaces this round (excluding the new one)
        if let Some(player_used) = used_by_player.get(player) {
            // Check if the new space is orthogonally adjacent to any previously used space
            let neighbors = crate::model::action_board_orthogonal_neighbors(
                space,
                player_count,
                additional_enabled,
            );
            for neighbor in neighbors {
                if player_used.contains(&neighbor) {
                    // Adjacent space found - gain 1 wood
                    let p = &mut players[player];
                    p.supply.gain(Good::Wood, 1);
                    break; // Only gain once per action, even if multiple adjacent workers
                }
            }
        }
    }

    Ok(interrupt_result)
}

// Dispatch StartRound phase for all players at round start.
#[allow(clippy::too_many_arguments)] // threads the same storages as the legacy cards.rs fns
pub fn dispatch_start_round(
    card_set: &CardSet,
    players: &mut [Player],
    cards: &mut crate::cards::CardState,
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    accumulations: &mut std::collections::BTreeMap<Space, u32>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    revealed_round_cards: &[crate::model::RoundCard],
) -> Result<Transition, String> {
    let mut card_accumulations = BTreeMap::new();
    dispatch_start_round_with_accumulations(
        card_set,
        players,
        &mut card_accumulations,
        cards,
        improvement_market,
        delayed_well,
        round,
        used_spaces,
        accumulations,
        event_budget,
        card_uses,
        card_uses_game,
        card_use_limits,
        pending,
        revealed_round_cards,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_start_round_with_accumulations(
    card_set: &CardSet,
    players: &mut [Player],
    card_accumulations: &mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    cards: &mut crate::cards::CardState,
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    accumulations: &mut std::collections::BTreeMap<Space, u32>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    revealed_round_cards: &[crate::model::RoundCard],
) -> Result<Transition, String> {
    // Clone players for all_players parameter to avoid borrow checker issues
    let all_players = players.to_vec();
    // Get actor (start player) ID before the loop to avoid borrow checker issues
    let actor = all_players[0].id;
    for (player, p_ref) in players.iter_mut().enumerate() {
        let mut ctx = DispatchContext {
            card_set,
            player: p_ref,
            card_accumulations,
            cards,
            improvement_market,
            delayed_well,
            round,
            start_player: actor,
            used_spaces,
            accumulations: Some(accumulations),
            well_food_schedule: None,
            animal_accumulations: None,
            event_budget,
            card_uses,
            card_uses_game,
            card_use_limits,
            pending,
            actor,
            card_owner: player,
            beneficiary: player,
            pause_permitted: false,
            previous_accumulations: None,
            previous_animal_accumulations: None,
            worker_ordinal: 0,
        };

        let trigger = PhaseTriggerData {
            space: None,
            improvement: None,
            baked: false,
            previous_player: None,
            used_spaces: used_spaces.clone(),
            site: EventKind::RoundStart,
            event_kind: EventKind::RoundStart,
            revealed_round_cards: revealed_round_cards.to_vec(),
            c066_take_food_instead: false,
            sow_detail: None,
            worker_gain: None,
            all_accumulated_animals_accommodated: false,
        };

        resolve_phase(
            &mut ctx,
            player,
            TriggerPhase::After,
            &trigger,
            &all_players,
            false, // start-round: not post-work chain
        )?;
        // Then the interrupt phase for this player. A pause here returns
        // immediately (mid-start-round); the round-start path stays typed:
        // the caller records the error rather than committing a partial
        // start_round, per Issue #268 scope (post-work chain only).
        if let Transition::Paused(p) = resolve_phase(
            &mut ctx,
            player,
            TriggerPhase::Interrupt,
            &trigger,
            &all_players,
            false, // start-round: not post-work chain
        )? {
            return Ok(Transition::Paused(p));
        }
    }
    Ok(Transition::Completed)
}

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

/// Award the other seats' mandatory gains once when the actor actually
/// changed house material, before the actor's pending renovation benefits.
pub(crate) fn dispatch_other_player_renovation(
    card_set: &CardSet,
    actor: usize,
    previous: &Player,
    players: &mut [Player],
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
) -> Result<(), String> {
    if previous.house == players[actor].house {
        return Ok(());
    }
    for (seat, owner) in players.iter_mut().enumerate() {
        if seat == actor {
            continue;
        }
        for id in &owner.played_cards {
            let Some(card) = card_set.definition(id) else {
                continue;
            };
            for effect in &card.effects {
                if let CardEffect::AfterOtherPlayerRenovationGain { good, amount } = *effect {
                    let supply = owner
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
                    owner.supply.set(good, supply);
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
    dispatch_other_player_renovation(
        card_set,
        player,
        previous,
        players,
        event_budget,
        card_uses,
        card_use_limits,
    )?;
    // Clone players for all_players parameter to avoid borrow checker issues
    let all_players = players.to_vec();
    let mut ctx = DispatchContext {
        card_set,
        player: &mut players[player],
        card_accumulations,
        cards,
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
    };

    // After phase first: a ChooseTriggerOrder pause (Issue #270) must reach
    // the engine — propagate instead of discarding.
    if let Transition::Paused(p) = resolve_phase(
        &mut ctx,
        player,
        TriggerPhase::After,
        &trigger,
        &all_players,
        allow_choose_trigger_order_pause,
    )? {
        return Ok(Transition::Paused(p));
    }
    // Interrupts pause the chain after the passive phase has resolved
    // (2016 Lookout p.8: the active player resolves their effects in the
    // order they choose; a choice-requiring effect stops the chain).
    if let Transition::Paused(p) = resolve_phase(
        &mut ctx,
        player,
        TriggerPhase::Interrupt,
        &trigger,
        &all_players,
        allow_choose_trigger_order_pause,
    )? {
        return Ok(Transition::Paused(p));
    }
    Ok(Transition::Completed)
}

// Dispatch HarvestField phase during harvest.
#[allow(clippy::too_many_arguments)] // threads the same storages as the legacy cards.rs fns
pub fn dispatch_harvest_field(
    card_set: &CardSet,
    player: usize,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    accumulations: &std::collections::BTreeMap<Space, u32>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
) -> Result<Transition, String> {
    let mut card_accumulations = BTreeMap::new();
    dispatch_harvest_field_with_accumulations(
        card_set,
        player,
        cards,
        players,
        &mut card_accumulations,
        improvement_market,
        delayed_well,
        round,
        used_spaces,
        accumulations,
        event_budget,
        card_uses,
        card_use_limits,
        pending,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_harvest_field_with_accumulations(
    card_set: &CardSet,
    player: usize,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    card_accumulations: &mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    accumulations: &std::collections::BTreeMap<Space, u32>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
) -> Result<Transition, String> {
    // Clone players for all_players parameter to avoid borrow checker issues
    let all_players = players.to_vec();
    // start_player and card_uses_game are only needed for AfterWorkerSpace
    // effects (first_person_of_round / once_per_game), which are dispatched
    // via dispatch_after_worker, not dispatch_harvest_field.
    let mut _card_uses_game = BTreeMap::new();
    // The harvest-field dispatch reads the public accumulation map (main:
    // A104 木材収穫者 counts the wood accumulation spaces). The shared
    // DispatchContext field is mutable because B017 森林鋤's after-worker
    // return writes through it, but no Harvest-site effect writes
    // accumulations (B017 requires the WorkerPlaced trigger), so this
    // read-only path borrows a local snapshot instead of forcing a mutable
    // borrow of the engine's public map.
    let mut harvest_accumulations = accumulations.clone();
    let mut ctx = DispatchContext {
        card_set,
        player: &mut players[player],
        card_accumulations,
        cards,
        improvement_market,
        delayed_well,
        round,
        start_player: player,
        used_spaces,
        accumulations: Some(&mut harvest_accumulations),
        well_food_schedule: None,
        animal_accumulations: None,
        event_budget,
        card_uses,
        card_uses_game: &mut _card_uses_game,
        card_use_limits,
        pending,
        actor: player,
        card_owner: player,
        beneficiary: player,
        pause_permitted: false,
        previous_accumulations: None,
        previous_animal_accumulations: None,
        worker_ordinal: 0,
    };

    let trigger = PhaseTriggerData {
        space: None,
        improvement: None,
        baked: false,
        previous_player: None,
        used_spaces: used_spaces.clone(),
        site: EventKind::Harvest,
        event_kind: EventKind::Harvest,
        revealed_round_cards: Vec::new(),
        c066_take_food_instead: false,
        sow_detail: None,
        worker_gain: None,
        all_accumulated_animals_accommodated: false,
    };

    resolve_phase(
        &mut ctx,
        player,
        TriggerPhase::After,
        &trigger,
        &all_players,
        false, // harvest-field: not post-work chain
    )?;
    // Interrupts pause the chain after the passive phase has resolved
    // (2016 Lookout p.8: the active player resolves their effects in the
    // order they choose; a choice-requiring effect stops the chain).
    if let Transition::Paused(p) = resolve_phase(
        &mut ctx,
        player,
        TriggerPhase::Interrupt,
        &trigger,
        &all_players,
        false,
    )? {
        return Ok(Transition::Paused(p));
    }
    Ok(Transition::Completed)
}

// Dispatch the "end of each harvest" phase: fields, feeding and breeding are
// all resolved. This is the site for A145 綱作り 「各収穫の終わりに葦1を得る」
// and C066 永遠のライ麦畑 「各収穫の後に」. Only effects whose trigger maps to
// `EventKind::AfterHarvestComplete` fire here — the pre-field `Harvest`
// dispatch no longer carries them (PR #385 review finding (a)).
// `c066_take_food_instead` carries the owner's instead-choice for C066
// (review finding (b)); it only matters for players who own C066.
#[allow(clippy::too_many_arguments)] // threads the same storages as the legacy cards.rs fns
pub fn dispatch_after_harvest_complete(
    card_set: &CardSet,
    player: usize,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    c066_take_food_instead: bool,
) -> Result<Transition, String> {
    let mut card_accumulations = BTreeMap::new();
    dispatch_after_harvest_complete_with_accumulations(
        card_set,
        player,
        cards,
        players,
        &mut card_accumulations,
        improvement_market,
        delayed_well,
        round,
        used_spaces,
        event_budget,
        card_uses,
        card_use_limits,
        pending,
        c066_take_food_instead,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_after_harvest_complete_with_accumulations(
    card_set: &CardSet,
    player: usize,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    card_accumulations: &mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    c066_take_food_instead: bool,
) -> Result<Transition, String> {
    let all_players = players.to_vec();
    // start_player and card_uses_game are only needed for AfterWorkerSpace
    // effects (first_person_of_round / once_per_game), which this harvest-tail
    // dispatcher never fires; provide neutral values.
    let start_player = player;
    let mut _card_uses_game = BTreeMap::new();
    let mut ctx = DispatchContext {
        card_set,
        player: &mut players[player],
        card_accumulations,
        cards,
        improvement_market,
        delayed_well,
        round,
        used_spaces,
        accumulations: None,
        well_food_schedule: None,
        start_player,
        card_uses_game: &mut _card_uses_game,
        animal_accumulations: None,
        event_budget,
        card_uses,
        card_use_limits,
        pending,
        actor: player,
        card_owner: player,
        beneficiary: player,
        pause_permitted: false,
        previous_accumulations: None,
        previous_animal_accumulations: None,
        worker_ordinal: 0,
    };

    let trigger = PhaseTriggerData {
        space: None,
        improvement: None,
        baked: false,
        previous_player: None,
        used_spaces: used_spaces.clone(),
        site: EventKind::AfterHarvestComplete,
        event_kind: EventKind::AfterHarvestComplete,
        revealed_round_cards: Vec::new(),
        c066_take_food_instead,
        sow_detail: None,
        worker_gain: None,
        all_accumulated_animals_accommodated: false,
    };

    resolve_phase(
        &mut ctx,
        player,
        TriggerPhase::After,
        &trigger,
        &all_players,
        false, // harvest tail: not post-work chain
    )?;
    Ok(Transition::Completed)
}

// Dispatch AfterHarvestBake phase when baking occurs.
// If `allow_choose_trigger_order_pause` is true, enables ChooseTriggerOrder pause
// for post-work chain integration (Issue #270).
#[allow(clippy::too_many_arguments)] // threads the same storages as the legacy cards.rs fns
pub fn dispatch_after_harvest_bake(
    card_set: &CardSet,
    player: usize,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    allow_choose_trigger_order_pause: bool,
) -> Result<Transition, String> {
    let mut card_accumulations = BTreeMap::new();
    dispatch_after_harvest_bake_with_accumulations(
        card_set,
        player,
        cards,
        players,
        &mut card_accumulations,
        improvement_market,
        delayed_well,
        round,
        used_spaces,
        event_budget,
        card_uses,
        card_use_limits,
        pending,
        allow_choose_trigger_order_pause,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_after_harvest_bake_with_accumulations(
    card_set: &CardSet,
    player: usize,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    card_accumulations: &mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    allow_choose_trigger_order_pause: bool,
) -> Result<Transition, String> {
    // Same gate as the legacy cards::after_harvest_baking: a bake bonus only
    // exists in the round immediately after a harvest round. Without this the
    // dispatcher would award bake bonuses in rounds where the legacy path (and
    // every existing test) awards nothing.
    if round < 2 || !crate::model::HARVEST_ROUNDS.contains(&(round - 1)) {
        return Ok(Transition::Completed);
    }
    // Clone players for all_players parameter to avoid borrow checker issues
    let all_players = players.to_vec();
    // start_player and card_uses_game are only needed for AfterWorkerSpace
    // effects (first_person_of_round / once_per_game), which are dispatched
    // via dispatch_after_worker, not dispatch_after_harvest_bake.
    let mut _card_uses_game = BTreeMap::new();
    let mut ctx = DispatchContext {
        card_set,
        player: &mut players[player],
        card_accumulations,
        cards,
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
        card_uses_game: &mut _card_uses_game,
        card_use_limits,
        pending,
        actor: player,
        card_owner: player,
        beneficiary: player,
        pause_permitted: allow_choose_trigger_order_pause,
        previous_accumulations: None,
        previous_animal_accumulations: None,
        worker_ordinal: 0,
    };

    let trigger = PhaseTriggerData {
        space: None,
        improvement: None,
        baked: true,
        previous_player: None,
        used_spaces: used_spaces.clone(),
        site: EventKind::Bake,
        event_kind: EventKind::Bake,
        revealed_round_cards: Vec::new(),
        c066_take_food_instead: false,
        sow_detail: None,
        worker_gain: None,
        all_accumulated_animals_accommodated: false,
    };

    // After phase first: a ChooseTriggerOrder pause (Issue #270) must reach
    // the engine — propagate instead of discarding.
    if let Transition::Paused(p) = resolve_phase(
        &mut ctx,
        player,
        TriggerPhase::After,
        &trigger,
        &all_players,
        allow_choose_trigger_order_pause,
    )? {
        return Ok(Transition::Paused(p));
    }
    // Interrupts pause the chain after the passive phase has resolved
    // (2016 Lookout p.8: the active player resolves their effects in the
    // order they choose; a choice-requiring effect stops the chain).
    if let Transition::Paused(p) = resolve_phase(
        &mut ctx,
        player,
        TriggerPhase::Interrupt,
        &trigger,
        &all_players,
        allow_choose_trigger_order_pause,
    )? {
        return Ok(Transition::Paused(p));
    }
    Ok(Transition::Completed)
}

// Dispatch the automatic Before Bake Bread phase. Optional before-bake
// choices (D066) are Interrupt-phase effects on the BeforeBakeBread site.
#[allow(clippy::too_many_arguments)]
pub fn dispatch_before_bake_bread(
    card_set: &CardSet,
    player: usize,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    space_occupant_players: &std::collections::BTreeMap<Space, Vec<usize>>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    allow_choose_trigger_order_pause: bool,
) -> Result<Transition, String> {
    let _ = space_occupant_players;
    let all_players = players.to_vec();
    let mut _card_uses_game = BTreeMap::new();
    let mut card_accumulations = BTreeMap::new();
    let mut ctx = DispatchContext {
        card_set,
        player: &mut players[player],
        card_accumulations: &mut card_accumulations,
        cards,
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
        card_uses_game: &mut _card_uses_game,
        card_use_limits,
        pending,
        actor: player,
        card_owner: player,
        beneficiary: player,
        pause_permitted: allow_choose_trigger_order_pause,
        previous_accumulations: None,
        previous_animal_accumulations: None,
        worker_ordinal: 0,
    };
    let trigger = PhaseTriggerData {
        space: None,
        improvement: None,
        baked: true,
        previous_player: None,
        used_spaces: used_spaces.clone(),
        site: EventKind::BeforeBakeBread,
        event_kind: EventKind::BeforeBakeBread,
        revealed_round_cards: Vec::new(),
        c066_take_food_instead: false,
        sow_detail: None,
        worker_gain: None,
        all_accumulated_animals_accommodated: false,
    };
    let before = resolve_phase(
        &mut ctx,
        player,
        TriggerPhase::Before,
        &trigger,
        &all_players,
        false,
    )?;
    if matches!(before, Transition::Paused(_)) {
        return Ok(before);
    }
    resolve_phase(
        &mut ctx,
        player,
        TriggerPhase::Interrupt,
        &trigger,
        &all_players,
        false,
    )
}

// Dispatch the general After Bake Bread site. Unlike the legacy Bake site,
// this fires for every actual bake, not only the harvest-round gated rewards.
#[allow(clippy::too_many_arguments)]
pub fn dispatch_after_bake_bread(
    card_set: &CardSet,
    player: usize,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    allow_choose_trigger_order_pause: bool,
) -> Result<Transition, String> {
    let all_players = players.to_vec();
    let mut card_uses_game = BTreeMap::new();
    let mut card_accumulations = BTreeMap::new();
    let mut ctx = DispatchContext {
        card_set,
        player: &mut players[player],
        card_accumulations: &mut card_accumulations,
        cards,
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
        card_uses_game: &mut card_uses_game,
        card_use_limits,
        pending,
        actor: player,
        card_owner: player,
        beneficiary: player,
        pause_permitted: allow_choose_trigger_order_pause,
        previous_accumulations: None,
        previous_animal_accumulations: None,
        worker_ordinal: 0,
    };
    let trigger = PhaseTriggerData {
        space: None,
        improvement: None,
        baked: true,
        previous_player: None,
        used_spaces: used_spaces.clone(),
        site: EventKind::AfterBakeBread,
        event_kind: EventKind::AfterBakeBread,
        revealed_round_cards: Vec::new(),
        c066_take_food_instead: false,
        sow_detail: None,
        worker_gain: None,
        all_accumulated_animals_accommodated: false,
    };
    let after = resolve_phase(
        &mut ctx,
        player,
        TriggerPhase::After,
        &trigger,
        &all_players,
        allow_choose_trigger_order_pause,
    )?;
    if matches!(after, Transition::Paused(_)) {
        return Ok(after);
    }
    resolve_phase(
        &mut ctx,
        player,
        TriggerPhase::Interrupt,
        &trigger,
        &all_players,
        false,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_round_end(
    card_set: &CardSet,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    // The live public accumulation ledger as it stands at the Return Home
    // phase. B139 森林科学者 reads it for its "no wood on the game board"
    // condition; the caller must pass the real board — an empty map reads
    // as an empty board.
    accumulations: &mut std::collections::BTreeMap<Space, u32>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
) -> Result<Transition, String> {
    let mut card_accumulations = BTreeMap::new();
    dispatch_round_end_with_accumulations(
        card_set,
        cards,
        players,
        &mut card_accumulations,
        improvement_market,
        delayed_well,
        round,
        used_spaces,
        accumulations,
        event_budget,
        card_uses,
        card_uses_game,
        card_use_limits,
        pending,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_round_end_with_accumulations(
    card_set: &CardSet,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    card_accumulations: &mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    // The live public accumulation ledger at the Return Home phase, threaded
    // read-only for board-accumulation conditions (B139 森林科学者). The
    // dispatcher never mutates it.
    accumulations: &mut std::collections::BTreeMap<Space, u32>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
) -> Result<Transition, String> {
    let all_players = players.to_vec();
    let trigger = PhaseTriggerData {
        space: None,
        improvement: None,
        baked: false,
        previous_player: None,
        used_spaces: used_spaces.clone(),
        site: EventKind::RoundEnd,
        event_kind: EventKind::RoundEnd,
        revealed_round_cards: Vec::new(),
        c066_take_food_instead: false,
        sow_detail: None,
        worker_gain: None,
        all_accumulated_animals_accommodated: false,
    };
    #[allow(clippy::needless_range_loop)]
    for player in 0..players.len() {
        let mut ctx = DispatchContext {
            card_set,
            player: &mut players[player],
            card_accumulations,
            cards,
            improvement_market,
            delayed_well,
            round,
            used_spaces,
            accumulations: Some(accumulations),
            well_food_schedule: None,
            start_player: player,
            animal_accumulations: None,
            event_budget,
            card_uses,
            card_uses_game,
            card_use_limits,
            pending,
            actor: player,
            card_owner: player,
            beneficiary: player,
            pause_permitted: false,
            previous_accumulations: None,
            previous_animal_accumulations: None,
            worker_ordinal: 0,
        };
        resolve_phase(
            &mut ctx,
            player,
            TriggerPhase::After,
            &trigger,
            &all_players,
            false,
        )?;
    }
    Ok(Transition::Completed)
}

/// Scan the acting player's played cards for pre-work triggers.
///
/// Stage `Actor` first runs the before-sow plow scan
/// (`CardEffect::PlowField { trigger: BeforeUnconditionalSow, .. }`, e.g.
/// D017 Drill Harrow) from `start_card_index`; when that scan is exhausted
/// it falls through, in the same call, to the `before_bake_bread` optional
/// exchange scan (e.g. D066 Potter Ceramics, PR #1154 foundation) when the
/// action detail actually bakes. Stage `ActorBake` skips the plow scan.
/// Returns `(decision, next_stage, next_card_index, next_owner)`.
#[allow(clippy::too_many_arguments)]
pub fn dispatch_before_work_step(
    card_set: &CardSet,
    actor: usize,
    action: &crate::engine::Action,
    players: &[Player],
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    stage: crate::pending::BeforeWorkStage,
    start_card_index: usize,
    start_owner: usize,
) -> Result<
    Option<(
        PendingDecision,
        crate::pending::BeforeWorkStage,
        usize,
        usize,
    )>,
    String,
> {
    if !card_set.enabled() || actor >= players.len() {
        return Ok(None);
    }
    if stage == crate::pending::BeforeWorkStage::Actor {
        for (card_idx, card_id) in players[actor]
            .played_cards
            .iter()
            .enumerate()
            .skip(start_card_index)
        {
            let Some(card) = card_set.definition(card_id) else {
                continue;
            };
            for effect in &card.effects {
                if let CardEffect::PlowField {
                    trigger: crate::cards::PlowFieldTrigger::BeforeUnconditionalSow,
                    amount,
                    once_per_game,
                    cost,
                    ..
                } = effect
                {
                    let hook = crate::sow_hooks::BeforeSowHook {
                        card_id: card_id.clone(),
                        require_unconditional: true,
                        optional: true,
                        sub_action: crate::sow_hooks::BeforeSowSubAction::PlowField {
                            amount: *amount,
                            cost: *cost,
                            once_per_game: *once_per_game,
                        },
                    };
                    let mut actor_snapshot = players[actor].clone();
                    let crate::sow_hooks::BeforeSowOutcome::Suspended(decision) =
                        crate::sow_hooks::evaluate_before_sow_hook(
                            &hook,
                            actor,
                            action,
                            &mut actor_snapshot,
                            card_uses_game,
                        )?
                    else {
                        continue;
                    };
                    consume_budget(event_budget)?;
                    let limit = card_use_limits.get(card_id).copied().unwrap_or(u32::MAX);
                    check_card_use(card_uses, card_id, EventKind::WorkerPlaced, limit)?;
                    if *once_per_game {
                        *card_uses_game.entry(card_id.clone()).or_insert(0) += 1;
                    }
                    return Ok(Some((
                        decision,
                        crate::pending::BeforeWorkStage::Actor,
                        card_idx + 1,
                        start_owner,
                    )));
                }
            }
        }
    }
    if matches!(
        stage,
        crate::pending::BeforeWorkStage::Actor | crate::pending::BeforeWorkStage::ActorBake
    ) && crate::engine::is_bake_bread_detail(&action.detail)
    {
        for card_id in &players[actor].played_cards {
            let Some(card) = card_set.definition(card_id) else {
                continue;
            };
            for effect in &card.effects {
                let (pay_good, pay_amount, gain_good, gain_amount) = match effect {
                    CardEffect::BeforeBakeOptionalExchange {
                        pay_good,
                        pay_amount,
                        gain_good,
                        gain_amount,
                    } => (*pay_good, *pay_amount, *gain_good, *gain_amount),
                    CardEffect::BeforeBakeBreadOptionalExchange {
                        give,
                        give_amount,
                        receive,
                        receive_amount,
                        ..
                    } => (*give, *give_amount, *receive, *receive_amount),
                    _ => continue,
                };
                if players[actor].supply.get(pay_good) < pay_amount {
                    continue;
                }
                consume_budget(event_budget)?;
                let limit = card_use_limits.get(card_id).copied().unwrap_or(u32::MAX);
                check_card_use(card_uses, card_id, EventKind::BeforeBakeBread, limit)?;
                let auto_take =
                    gain_good == crate::model::Good::Grain && players[actor].supply.grain == 0;
                let decision = PendingDecision::new(
                    0,
                    actor,
                    crate::pending::PendingKind::BeforeWorkerExchange {
                        source_card: card_id.clone(),
                        pay_good,
                        pay_amount,
                        gain_good,
                        gain_amount,
                        auto_take,
                    },
                    String::new(),
                    serde_json::json!({
                        "card": card_id,
                        "stage": "actor_bake",
                    }),
                );
                return Ok(Some((
                    decision,
                    crate::pending::BeforeWorkStage::OtherPlayers,
                    start_card_index,
                    0,
                )));
            }
        }
    }
    Ok(None)
}

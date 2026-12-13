use super::*;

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
        space: None,
        improvement: None,
        baked: false,
        previous_player: None,
        used_spaces: used_spaces.clone(),
        site: EventKind::AfterSow,
        event_kind: EventKind::AfterSow,
        revealed_round_cards: Vec::new(),
        c066_take_food_instead: false,
        sow_detail: None,
        all_accumulated_animals_accommodated: false,
        worker_placements: Vec::new(),
        taken_native_goods: 0,
        taken_animals: 0,
    };
    resolve_phase(
        &mut ctx,
        player,
        TriggerPhase::After,
        &trigger,
        &all_players,
        false, // the after-sow chain is not the post-work chain
    )?;
    Ok(Transition::Completed)
}

// Dispatch the end-of-work-phase trigger (`EventKind::WorkPhaseEnd`) for
// EVERY player once the round's worker quota is filled (the engine calls
// this from `Game::next_worker_or_round`, BEFORE the harvest starts — the
// printed trigger is the end of the work phase, which precedes the
// harvest). Each player's own played cards are scanned for
// `AfterWorkPhaseGainIfResourceGreaterThan` (B117) and
// `EndOfWorkPhaseGainIfSpacesOccupied` (B160). Unconditional gains only:
// this dispatcher cannot represent a pause and never creates one.
#[allow(clippy::too_many_arguments)] // threads the same storages as the sibling dispatchers
/// Dispatch the work-phase-start trigger (`EventKind::WorkPhaseStart`) for
/// every player (A076 わら粘土). Called by `Game::start_round` right after
/// the round-start dispatch: the preparation phase (round card reveal plus
/// accumulation refill) is over, the work phase opens, and no worker has
/// been placed yet. The dispatch budget is reset for this new event site -
/// a phase boundary is not part of one action's effect chain.
pub fn dispatch_work_phase_start(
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
    dispatch_work_phase_start_with_accumulations(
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
            all_accumulated_animals_accommodated: false,
            worker_placements: Vec::new(),
            taken_native_goods: 0,
            taken_animals: 0,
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

#[allow(clippy::too_many_arguments)]
pub fn dispatch_work_phase_end(
    card_set: &CardSet,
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
    dispatch_work_phase_end_with_accumulations(
        card_set,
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
pub fn dispatch_work_phase_end_with_accumulations(
    card_set: &CardSet,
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
        all_accumulated_animals_accommodated: false,
        worker_placements: Vec::new(),
        taken_native_goods: 0,
        taken_animals: 0,
    };
    // The context borrows several `players` fields at once (`player` plus the
    // `all_players` snapshot below), so an indexed loop is the only shape the
    // borrow checker accepts here.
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
    Ok(Transition::Completed)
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
    // Clone players for all_players parameter to avoid borrow checker issues
    let all_players = players.to_vec();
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
        space: None,
        improvement: None,
        baked: false,
        previous_player: None,
        used_spaces: std::collections::BTreeSet::new(),
        site: EventKind::CardPlayed,
        event_kind: EventKind::CardPlayed,
        revealed_round_cards: Vec::new(),
        c066_take_food_instead: false,
        sow_detail: None,
        all_accumulated_animals_accommodated: false,
        worker_placements: Vec::new(),
        taken_native_goods: 0,
        taken_animals: 0,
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
    if let Transition::Paused(decision) = resolve_phase_for_card(
        &mut ctx,
        player,
        TriggerPhase::Before,
        &trigger,
        new_card_id,
        &all_players,
    )? {
        if decision.context.get("type").and_then(|v| v.as_str()) == Some("effect_choice") {
            // Unified `other.kind: choice` (`CardEffect::OnPlayChoice`): park the
            // decision in `ctx.pending` so `apply_post_work_card_effects` pauses
            // with `ChainStep::OnPlay` and resumes cleanly after resolution.
            *ctx.pending = Some(*decision);
        } else {
            // Any other choice in a play's Before phase is an unsupported
            // play-time interrupt (Issue #268 R2-P0-2).
            return Err(
                "play-time interrupt during a card's Before phase is not supported by the \
                 work executor"
                    .into(),
            );
        }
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

    // Update card points for the newly played card before post-play destination handling.
    // This ensures points are added before they might be subtracted for pass-left cards.
    if let Some(card) = card_set.definition(new_card_id) {
        crate::cards::update_card_points_on_play(&mut players[player], card.points)?;
    }

    // Post-play destination (2016 Lookout: printed "pass left" cards move to
    // the left neighbour's hand after play). Runs after every phase so the
    // card leaves the played area only once its own on-play effects resolved.
    if let Some(card) = card_set.definition(new_card_id) {
        if matches!(
            card.post_play,
            crate::cards::PostPlayDestination::LeftNeighborHand
        ) && players.len() >= 2
        {
            let left = (player + 1) % players.len();
            // Use canonical move_card API for zone transition (Issue #266).
            let mut move_ctx = CardMoveCtx {
                cards,
                players,
                improvement_market,
            };
            move_card(
                &mut move_ctx,
                new_card_id,
                CardZone::Played { player },
                CardZone::Hand { player: left },
            )?;
            // The card left the owner's played area, so its printed points
            // (possibly negative) leave the owner's card_points cache with
            // it (validate_card_points invariant). Points were already added
            // above, so this subtraction is now safe.
            players[player].card_points = players[player]
                .card_points
                .checked_sub(card.points)
                .ok_or("card points underflow on pass-left")?;
        }
    }
    Ok(())
}

// Dispatch cross-player worker triggers (`AfterAnyWorker*` and
// `predicate: other_player_only` `AfterOtherPlayerWorker*`) for ALL players.
// Called after the actor's own After and Interrupt phases complete.
#[allow(clippy::too_many_arguments)]
pub fn dispatch_after_worker_any_player(
    card_set: &CardSet,
    actor: usize,
    space: Space,
    _cards: &mut crate::cards::CardState,
    players: &mut [Player],
    _improvement_market: &mut Vec<crate::model::Improvement>,
    _delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    _round: u8,
    _used_spaces: &std::collections::BTreeSet<Space>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    _pending: &mut Option<PendingDecision>,
    trigger: &PhaseTriggerData,
    _all_players: &[Player],
    allow_pause: bool,
) -> Result<Transition, String> {
    let actor_played_len = players[actor].played_cards.len();
    // For each player (as card owner), check their played cards for cross-player variants.
    for card_owner in 0..players.len() {
        let played_cards = players[card_owner].played_cards.clone();
        for card_id in played_cards {
            let Some(card) = card_set.definition(&card_id) else {
                continue;
            };
            for effect in &card.effects {
                if let CardEffect::AfterOtherPlayerWorkerGrantAction { spaces, grant } = effect {
                    if card_owner != actor
                        && trigger.site == EventKind::WorkerPlaced
                        && spaces.contains(&space)
                    {
                        consume_budget(event_budget)?;
                        let limit = card_use_limits.get(&card_id).copied().unwrap_or(u32::MAX);
                        check_card_use(card_uses, &card_id, EventKind::WorkerPlaced, limit)?;
                        players[card_owner]
                            .pending_grants
                            .push(crate::model::PendingGrant {
                                card_id: card_id.clone(),
                                grant: *grant,
                            });
                    }
                    continue;
                }
                let (effect_space, other_only) = match effect {
                    CardEffect::AfterAnyWorkerGain { space, .. } => (*space, false),
                    CardEffect::AfterAnyWorkerOthersGain { space, .. } => (*space, false),
                    CardEffect::AfterAnyWorkerGainByCountIfNotActor { space, .. } => (*space, true),
                    CardEffect::AfterOtherPlayerWorkerGain { space, .. } => (*space, true),
                    CardEffect::AfterOtherPlayerWorkerOptionalExchange { space, .. } => {
                        (*space, true)
                    }
                    _ => continue,
                };

                // Check condition: space matches, event is WorkerPlaced, and
                // `predicate: other_player_only` holds when required.
                if effect_space != space || trigger.site != EventKind::WorkerPlaced {
                    continue;
                }
                if other_only && !is_other_player(actor, card_owner) {
                    continue;
                }

                // Consume event budget
                consume_budget(event_budget)?;

                // Check card use limit
                let limit = card_use_limits.get(&card_id).copied().unwrap_or(u32::MAX);
                check_card_use(card_uses, &card_id, EventKind::WorkerPlaced, limit)?;

                // Apply effect based on variant
                match effect {
                    CardEffect::AfterAnyWorkerGain { good, amount, .. } => {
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
                    CardEffect::AfterOtherPlayerWorkerGain { goods, .. } => {
                        let p = &mut players[card_owner];
                        for (good, amount) in goods {
                            let next = p
                                .supply
                                .get(*good)
                                .checked_add(*amount)
                                .ok_or("resource overflow")?;
                            p.supply.set(*good, next);
                        }
                    }
                    CardEffect::AfterOtherPlayerWorkerOptionalExchange {
                        give,
                        give_amount,
                        receive,
                        receive_amount,
                        ..
                    } => {
                        if allow_pause && players[card_owner].supply.get(*give) >= *give_amount {
                            let decision = PendingDecision::new(
                                0, // stamped by the engine when committed
                                card_owner,
                                crate::pending::PendingKind::Custom {
                                    source_card: card_id.clone(),
                                    payload: serde_json::json!({
                                        "type": "after_worker_optional",
                                        "card": card_id,
                                        "space": effect_space,
                                        "action": "optional_exchange",
                                        "cost_good": give,
                                        "cost_amount": give_amount,
                                        "receive_good": receive,
                                        "receive_amount": receive_amount,
                                    }),
                                },
                                String::new(), // stamped by the engine
                                serde_json::json!({
                                    "card_index": actor_played_len,
                                    "effect_index": 0,
                                    "phase": "Interrupt",
                                }),
                            );
                            return Ok(Transition::Paused(Box::new(decision)));
                        }
                    }
                    _ => unreachable!(),
                }
            }
        }
    }
    Ok(Transition::Completed)
}

/// Dispatch `predicate: other_player_only` renovation triggers (`AfterOtherPlayerRenovationGain`)
/// for all non-actor players after a renovation resolves.
#[allow(clippy::too_many_arguments)]
pub fn dispatch_after_renovation_other_players(
    card_set: &CardSet,
    actor: usize,
    players: &mut [Player],
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    trigger: &PhaseTriggerData,
) -> Result<(), String> {
    if !renovation_qualifies(&players[actor], trigger) {
        return Ok(());
    }
    for (card_owner, p) in players.iter_mut().enumerate() {
        if !is_other_player(actor, card_owner) {
            continue;
        }
        let played_cards = p.played_cards.clone();
        for card_id in played_cards {
            let Some(card) = card_set.definition(&card_id) else {
                continue;
            };
            for effect in &card.effects {
                let CardEffect::AfterOtherPlayerRenovationGain { good, amount } = effect else {
                    continue;
                };
                consume_budget(event_budget)?;
                let limit = card_use_limits.get(&card_id).copied().unwrap_or(u32::MAX);
                check_card_use(card_uses, &card_id, EventKind::ClayConstruction, limit)?;
                let next = p
                    .supply
                    .get(*good)
                    .checked_add(*amount)
                    .ok_or("resource overflow")?;
                p.supply.set(*good, next);
            }
        }
    }
    Ok(())
}

/// Dispatch AfterWorker phase for a completed worker action.
/// If `allow_choose_trigger_order_pause` is true, enables ChooseTriggerOrder pause
/// for post-work chain integration (Issue #270).
/// Dispatch `EventKind::BeforeWorkerSpace` triggers (`TriggerPhase::Before`)
/// immediately before the active player's core worker space action executes.
#[allow(clippy::too_many_arguments)]
pub fn dispatch_before_worker(
    card_set: &CardSet,
    player: usize,
    space: Space,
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
    allow_pause: bool,
    well_food_schedule: &mut BTreeMap<u8, Vec<usize>>,
    worker_ordinal: u8,
) -> Result<Transition, String> {
    let all_players = players.to_vec();
    let trigger = PhaseTriggerData {
        space: Some(space),
        improvement: None,
        baked: false,
        previous_player: None,
        used_spaces: used_spaces.clone(),
        site: EventKind::BeforeWorkerSpace,
        event_kind: EventKind::BeforeWorkerSpace,
        revealed_round_cards: Vec::new(),
        c066_take_food_instead: false,
        sow_detail: None,

        all_accumulated_animals_accommodated: false,
        taken_native_goods: 0,
        taken_animals: 0,
        worker_placements: Vec::new(),
    };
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
        pause_permitted: allow_pause,
        previous_accumulations: None,
        previous_animal_accumulations: None,
        worker_ordinal,
    };
    resolve_phase(
        &mut ctx,
        player,
        TriggerPhase::Before,
        &trigger,
        &all_players,
        false,
    )
}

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
    )
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_after_worker_with_board_context_and_accumulations(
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
) -> Result<Transition, String> {
    // Clone players for all_players parameter to avoid borrow checker issues
    let all_players = players.to_vec();

    let trigger = PhaseTriggerData {
        space: Some(space),
        improvement: None,
        baked: false,
        previous_player,
        used_spaces: used_spaces.clone(),
        site: EventKind::WorkerPlaced,
        event_kind: EventKind::WorkerPlaced,
        revealed_round_cards: Vec::new(),
        c066_take_food_instead: false,
        sow_detail: sow_detail.clone(),
        all_accumulated_animals_accommodated,
        worker_placements: Vec::new(),
        taken_native_goods: previous_accumulations
            .and_then(|m| m.get(&space).copied())
            .unwrap_or(0),
        taken_animals: previous_animal_accumulations
            .and_then(|m| m.get(&space).copied())
            .unwrap_or(0),
    };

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

    // Interrupt phase for the actor's own cards.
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
        all_accumulated_animals_accommodated,

        taken_native_goods: 0,
        taken_animals: 0,
        worker_placements: Vec::new(),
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
    if let Transition::Paused(p) = interrupt_result {
        return Ok(Transition::Paused(p));
    }

    // Cross-player worker triggers (AfterAnyWorker* and `other_player_only`
    // AfterOtherPlayerWorker*): scan ALL players' cards after the actor's own
    // After and Interrupt phases complete.
    if let Transition::Paused(p) = dispatch_after_worker_any_player(
        card_set,
        player,
        space,
        cards,
        players,
        improvement_market,
        delayed_well,
        round,
        used_spaces,
        event_budget,
        card_uses,
        card_use_limits,
        pending,
        &trigger,
        &all_players,
        allow_choose_trigger_order_pause,
    )? {
        return Ok(Transition::Paused(p));
    }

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

    Ok(Transition::Completed)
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
            all_accumulated_animals_accommodated: false,
            worker_placements: Vec::new(),
            taken_native_goods: 0,
            taken_animals: 0,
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
        all_accumulated_animals_accommodated: false,
        worker_placements: Vec::new(),
        taken_native_goods: 0,
        taken_animals: 0,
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
    dispatch_after_renovation_other_players(
        card_set,
        player,
        players,
        event_budget,
        card_uses,
        card_use_limits,
        &trigger,
    )?;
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
        all_accumulated_animals_accommodated: false,
        worker_placements: Vec::new(),
        taken_native_goods: 0,
        taken_animals: 0,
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
        all_accumulated_animals_accommodated: false,
        worker_placements: Vec::new(),
        taken_native_goods: 0,
        taken_animals: 0,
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
    // Per-card round gates (such as AfterHarvestBakeGain's round-after-harvest
    // rule) are enforced in `effect_condition_holds` so round-agnostic
    // `after_bake_bread` effects (e.g. A030 Baking Sheet) can fire in any round.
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
        all_accumulated_animals_accommodated: false,
        worker_placements: Vec::new(),
        taken_native_goods: 0,
        taken_animals: 0,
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

#[allow(clippy::too_many_arguments)]
pub fn dispatch_round_end(
    card_set: &CardSet,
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
    dispatch_round_end_with_accumulations(
        card_set,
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
pub fn dispatch_round_end_with_accumulations(
    card_set: &CardSet,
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
    dispatch_timed_phase_with_accumulations(
        card_set,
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
        EventKind::RoundEnd,
        0,
        &[],
    )
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_timed_phase_with_accumulations(
    card_set: &CardSet,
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
    site: EventKind,
    start_player: usize,
    worker_placements: &[crate::model::WorkerPlacement],
) -> Result<Transition, String> {
    let all_players = players.to_vec();
    let trigger = PhaseTriggerData {
        space: None,
        improvement: None,
        baked: false,
        previous_player: None,
        used_spaces: used_spaces.clone(),
        site,
        event_kind: site,
        revealed_round_cards: Vec::new(),
        c066_take_food_instead: false,
        sow_detail: None,
        all_accumulated_animals_accommodated: false,
        worker_placements: worker_placements.to_vec(),
        taken_native_goods: 0,
        taken_animals: 0,
    };
    #[allow(clippy::needless_range_loop)]
    for offset in 0..players.len() {
        let player = (start_player + offset) % players.len();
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

/// Scan the acting player's played cards from `start_card_index` for pre-work
/// triggers (such as `CardEffect::PlowField { trigger: BeforeUnconditionalSow, .. }`,
/// e.g., D017 Drill Harrow). Returns `Ok(Some((decision, next_card_index)))` on
/// the first firing card, or `Ok(None)` when no before-work trigger fires.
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
    _start_owner: usize,
    start_card_index: usize,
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
    if matches!(stage, crate::pending::BeforeWorkStage::Actor) {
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
                    if *amount == 0 || !super::worker::is_unconditional_sow_action(action) {
                        continue;
                    }
                    if *once_per_game && card_uses_game.get(card_id).copied().unwrap_or(0) >= 1 {
                        continue;
                    }
                    if let Some((good, cost_amt)) = cost {
                        if players[actor].supply.get(*good) < *cost_amt {
                            continue;
                        }
                    }
                    let mut valid_sites =
                        super::worker::valid_plow_sites_for_player(&players[actor]);
                    if valid_sites.len() < *amount as usize {
                        continue;
                    }
                    if let crate::engine::Detail::Cultivate {
                        plow: Some(planned),
                        ..
                    } = &action.detail
                    {
                        if let Some(pos) = valid_sites.iter().position(|&s| s == *planned) {
                            if valid_sites.len() > 1 {
                                let cell = valid_sites.remove(pos);
                                valid_sites.push(cell);
                            }
                        }
                    }
                    consume_budget(event_budget)?;
                    let limit = card_use_limits.get(card_id).copied().unwrap_or(u32::MAX);
                    check_card_use(card_uses, card_id, EventKind::WorkerPlaced, limit)?;
                    if *once_per_game {
                        *card_uses_game.entry(card_id.clone()).or_insert(0) += 1;
                    }
                    let decision = PendingDecision::new(
                        0,
                        actor,
                        crate::pending::PendingKind::PlowFields {
                            source_card: card_id.clone(),
                            valid_sites,
                            amount: *amount,
                            trigger_space: action.space,
                            once_per_game: *once_per_game,
                            cost: *cost,
                            up_to: false,
                            from_card_tiles: false,
                        },
                        String::new(),
                        serde_json::json!({
                            "card": card_id,
                            "stage": "actor",
                            "space": action.space,
                            "amount": amount,
                        }),
                    );
                    return Ok(Some((
                        decision,
                        crate::pending::BeforeWorkStage::Actor,
                        0,
                        card_idx + 1,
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
        let bake_start = if matches!(stage, crate::pending::BeforeWorkStage::ActorBake) {
            start_card_index
        } else {
            0
        };
        for (card_idx, card_id) in players[actor]
            .played_cards
            .iter()
            .enumerate()
            .skip(bake_start)
        {
            let Some(card) = card_set.definition(card_id) else {
                continue;
            };
            for effect in &card.effects {
                if let CardEffect::BeforeBakeOptionalExchange {
                    pay_good,
                    pay_amount,
                    gain_good,
                    gain_amount,
                } = effect
                {
                    if players[actor].supply.get(*pay_good) < *pay_amount {
                        continue;
                    }
                    consume_budget(event_budget)?;
                    let limit = card_use_limits.get(card_id).copied().unwrap_or(u32::MAX);
                    check_card_use(card_uses, card_id, EventKind::BeforeBakeBread, limit)?;
                    let auto_take =
                        *gain_good == crate::model::Good::Grain && players[actor].supply.grain == 0;
                    let decision = PendingDecision::new(
                        0,
                        actor,
                        crate::pending::PendingKind::BeforeWorkerExchange {
                            source_card: card_id.clone(),
                            pay_good: *pay_good,
                            pay_amount: *pay_amount,
                            gain_good: *gain_good,
                            gain_amount: *gain_amount,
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
                        crate::pending::BeforeWorkStage::ActorBake,
                        0,
                        card_idx + 1,
                    )));
                }
            }
        }
    }
    Ok(None)
}

/// Count how many new field tiles exist in `curr_farm` compared to `prev_farm`.
pub fn count_new_fields(prev_farm: &[crate::model::Cell], curr_farm: &[crate::model::Cell]) -> u32 {
    let mut gained = 0u32;
    for i in 0..crate::model::FARM_CELLS {
        let was_field = matches!(prev_farm[i].tile, crate::model::Tile::Field { .. });
        let is_field = matches!(curr_farm[i].tile, crate::model::Tile::Field { .. });
        if !was_field && is_field {
            gained += 1;
        }
    }
    gained
}

/// Dispatch `after_field_gained` foundation effects when `fields_gained > 0`.
/// Supports pausing on `PendingKind::OptionalExchange` (e.g. C080 岩石地帯) and
/// resuming strictly after `resume_after`.
#[allow(clippy::too_many_arguments)]
pub fn dispatch_after_field_gained(
    card_set: &CardSet,
    player_idx: usize,
    player: &mut Player,
    fields_gained: u32,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    resume_after: Option<crate::pending::ChainPosition>,
) -> Result<Transition, String> {
    if !card_set.enabled() || fields_gained == 0 {
        return Ok(Transition::Completed);
    }
    let played = player.played_cards.clone();
    for (card_idx, card_id) in played.iter().enumerate() {
        let Some(card) = card_set.definition(card_id) else {
            continue;
        };
        for (eff_idx, effect) in card.effects.iter().enumerate() {
            if let Some(after) = resume_after {
                if card_idx < after.card_index
                    || (card_idx == after.card_index && eff_idx <= after.effect_index)
                {
                    continue;
                }
            }
            match effect {
                CardEffect::AfterFieldGainedGain {
                    good,
                    amount_per_field,
                } => {
                    let total = amount_per_field.saturating_mul(fields_gained);
                    if total == 0 {
                        continue;
                    }
                    consume_budget(event_budget)?;
                    let limit = card_use_limits.get(card_id).copied().unwrap_or(u32::MAX);
                    check_card_use(card_uses, card_id, EventKind::AfterFieldGained, limit)?;
                    player.supply.gain(*good, total);
                }
                CardEffect::AfterFieldGainedOptionalExchange {
                    give_good,
                    give_amount,
                    receive_good,
                    receive_amount,
                } => {
                    if player.supply.get(*give_good) < *give_amount {
                        continue;
                    }
                    consume_budget(event_budget)?;
                    let limit = card_use_limits.get(card_id).copied().unwrap_or(u32::MAX);
                    check_card_use(card_uses, card_id, EventKind::AfterFieldGained, limit)?;
                    let kind = crate::pending::PendingKind::OptionalExchange {
                        source_card: card_id.clone(),
                        pay_good: *give_good,
                        pay_amount: *give_amount,
                        gain_good: *receive_good,
                        gain_amount: *receive_amount,
                    };
                    let decision = PendingDecision::new(
                        0,
                        player_idx,
                        kind,
                        String::new(),
                        serde_json::json!({
                            "card": card_id,
                            "card_index": card_idx,
                            "effect_index": eff_idx,
                        }),
                    );
                    return Ok(Transition::Paused(Box::new(decision)));
                }
                _ => {}
            }
        }
    }
    Ok(Transition::Completed)
}

/// Dispatch `after_room_construction` effects owned by players OTHER than the
/// room-building actor (e.g. E049 Twibil with `RoomConstructionScope::AnyPlayer`).
#[allow(clippy::too_many_arguments)]
pub fn dispatch_after_room_construction_other_players(
    card_set: &CardSet,
    actor: usize,
    players: &mut [Player],
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    rooms_built: u32,
    builder_house: crate::model::House,
) -> Result<(), String> {
    if rooms_built == 0 {
        return Ok(());
    }
    let n = players.len();
    for offset in 1..n {
        let owner = (actor + offset) % n;
        let played = players[owner].played_cards.clone();
        for card_id in played {
            let Some(def) = card_set.definition(&card_id) else {
                continue;
            };
            for effect in &def.effects {
                if let CardEffect::AfterRoomConstructionGain {
                    scope: crate::cards::RoomConstructionScope::AnyPlayer,
                    house_filter,
                    min_rooms,
                    good,
                    amount,
                } = effect
                {
                    if rooms_built < *min_rooms || house_filter.is_some_and(|h| h != builder_house)
                    {
                        continue;
                    }
                    consume_budget(event_budget)?;
                    let limit = card_use_limits.get(&card_id).copied().unwrap_or(100);
                    check_card_use(card_uses, &card_id, EventKind::AfterRoomConstruction, limit)?;
                    let next = players[owner]
                        .supply
                        .get(*good)
                        .checked_add(*amount)
                        .ok_or("resource overflow")?;
                    players[owner].supply.set(*good, next);
                }
            }
        }
    }
    Ok(())
}

/// Dispatch `after_room_construction` effects after `player` built at least 1
/// room in a single construction event.
///
/// Runs the builder's own `AfterRoomConstruction` triggers (including
/// `AfterRoomConstructionPlaceOnRoundSpaces`, `AfterRoomConstructionGain`, and
/// `AfterRoomConstructionFamilyGrowth`), and once the actor phase finishes
/// without pausing, dispatches other players' `AnyPlayer` room-construction
/// effects.
#[allow(clippy::too_many_arguments)]
pub fn dispatch_after_room_construction(
    card_set: &CardSet,
    player: usize,
    previous: &Player,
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
    allow_pause: bool,
) -> Result<Transition, String> {
    let rooms_after = players[player].rooms() as u32;
    let rooms_built = rooms_after.saturating_sub(previous.rooms() as u32);
    if rooms_built == 0 {
        return Ok(Transition::Completed);
    }
    let all_players = players.to_vec();
    let house_after = players[player].house;
    let trigger = PhaseTriggerData {
        space: None,
        improvement: None,
        baked: false,
        previous_player: Some(previous.clone()),
        used_spaces: used_spaces.clone(),
        site: EventKind::AfterRoomConstruction,
        event_kind: EventKind::AfterRoomConstruction,
        revealed_round_cards: Vec::new(),
        c066_take_food_instead: false,
        sow_detail: None,

        all_accumulated_animals_accommodated: false,
        taken_native_goods: 0,
        taken_animals: 0,
        worker_placements: Vec::new(),
    };

    let mut ctx = DispatchContext {
        card_set,
        player: &mut players[player],
        card_accumulations,
        cards,
        improvement_market,
        delayed_well,
        well_food_schedule: None,
        round,
        start_player: player,
        used_spaces,
        accumulations: None,
        animal_accumulations: None,
        event_budget,
        card_uses,
        card_uses_game,
        card_use_limits,
        pending,
        actor: player,
        card_owner: player,
        beneficiary: player,
        pause_permitted: allow_pause,
        previous_accumulations: None,
        previous_animal_accumulations: None,
        worker_ordinal: 0,
    };
    if let Transition::Paused(p) = resolve_phase(
        &mut ctx,
        player,
        TriggerPhase::After,
        &trigger,
        &all_players,
        allow_pause,
    )? {
        return Ok(Transition::Paused(p));
    }

    dispatch_after_room_construction_other_players(
        card_set,
        player,
        players,
        event_budget,
        card_uses,
        card_use_limits,
        rooms_built,
        house_after,
    )?;
    Ok(Transition::Completed)
}

/// Grant `amount` of a [`crate::card_stack::CardStackToken`] to `player`.
pub(crate) fn grant_card_stack_token(
    card_set: &CardSet,
    player: &mut Player,
    token: &crate::card_stack::CardStackToken,
    amount: u32,
) -> Result<(), String> {
    if amount == 0 {
        return Ok(());
    }
    match token {
        crate::card_stack::CardStackToken::Good(good) => {
            player.supply.gain(*good, amount);
            Ok(())
        }
        crate::card_stack::CardStackToken::Animal(animal) => {
            let plan = auto_animal_plan(player, *animal, amount);
            crate::engine::place_animals(player, &plan, amount, &card_set.definitions)
                .map_err(|e| format!("card_stack animal placement failed: {e}"))?;
            award_animal_acquisition_bonuses(card_set, player)?;
            Ok(())
        }
        crate::card_stack::CardStackToken::Marker => Ok(()),
    }
}

/// Initialize per-card LIFO stacks or token multisets in `card_stacks` when
/// `card_id` is played by `player`.
pub fn load_card_stacks_on_play(
    card_set: &CardSet,
    player: usize,
    card_id: &str,
    card_stacks: &mut crate::card_stack::CardStackRegistry,
) -> Result<(), String> {
    let Some(def) = card_set.definition(card_id) else {
        return Ok(());
    };
    let key = crate::card_stack::CardStackKey::new(player, card_id);
    for effect in &def.effects {
        match effect {
            CardEffect::CardStackLoad { tokens } => {
                if !tokens.is_empty() {
                    let stack = crate::card_stack::CardStack::new_stack(tokens.clone());
                    card_stacks.insert(key.clone(), stack);
                }
            }
            CardEffect::CardStackLoadMultiset { tokens } => {
                let mut stack =
                    crate::card_stack::CardStack::new(crate::card_stack::CardStackMode::Multiset);
                for (tok, count) in tokens {
                    if *count > 0 {
                        stack.add(tok.clone(), *count)?;
                    }
                }
                if !stack.is_empty() {
                    card_stacks.insert(key.clone(), stack);
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// Dispatch worker-completion card-stack effects (owner space triggers,
/// cross-player achievement triggers like A144, and cross-player bulk-take
/// triggers like C081).
pub fn dispatch_after_worker_card_stacks(
    card_set: &CardSet,
    actor: usize,
    space: Space,
    players: &mut [Player],
    previous_actor: &Player,
    card_stacks: &mut crate::card_stack::CardStackRegistry,
) -> Result<(), String> {
    // 1. Actor's own space-triggered card stacks (E040, D156).
    let actor_cards = players[actor].played_cards.clone();
    for card_id in &actor_cards {
        let Some(def) = card_set.definition(card_id) else {
            continue;
        };
        let key = crate::card_stack::CardStackKey::new(actor, card_id);
        for effect in &def.effects {
            match effect {
                CardEffect::AfterWorkerPopCardStack { space: target } if *target == space => {
                    let popped = if let Some(stack) = card_stacks.get_mut(&key) {
                        stack.pop().ok()
                    } else {
                        None
                    };
                    if let Some(tok) = popped {
                        if card_stacks.get(&key).is_some_and(|s| s.is_empty()) {
                            card_stacks.remove(&key);
                        }
                        grant_card_stack_token(card_set, &mut players[actor], &tok, 1)?;
                    }
                }
                CardEffect::AfterWorkerTakeFromCardStack {
                    space: target,
                    tokens,
                } if *target == space => {
                    let mut granted: Vec<(crate::card_stack::CardStackToken, u32)> = Vec::new();
                    if let Some(stack) = card_stacks.get_mut(&key) {
                        for (tok, want) in tokens {
                            let avail = stack.count(tok);
                            let take = avail.min(*want);
                            if take > 0 {
                                stack.remove(tok, take)?;
                                granted.push((tok.clone(), take));
                            }
                        }
                    }
                    if card_stacks.get(&key).is_some_and(|s| s.is_empty()) {
                        card_stacks.remove(&key);
                    }
                    for (tok, amt) in granted {
                        grant_card_stack_token(card_set, &mut players[actor], &tok, amt)?;
                    }
                }
                _ => {}
            }
        }
    }

    // 2. Cross-player achievement triggers (A144): non-retroactive threshold
    //    crossing (`before < threshold && now >= threshold`) by `actor`.
    let before_pastures = previous_actor.pastures.len() as u32;
    let now_pastures = players[actor].pastures.len() as u32;
    let before_fields = previous_actor.fields() as u32;
    let now_fields = players[actor].fields() as u32;

    let player_count = players.len();
    for owner in 0..player_count {
        let owner_cards = players[owner].played_cards.clone();
        for card_id in &owner_cards {
            let Some(def) = card_set.definition(card_id) else {
                continue;
            };
            let key = crate::card_stack::CardStackKey::new(owner, card_id);
            for effect in &def.effects {
                if let CardEffect::CardStackGrantOnAchievement { grants } = effect {
                    let mut to_grant: Vec<(crate::card_stack::CardStackToken, u32)> = Vec::new();
                    if let Some(stack) = card_stacks.get_mut(&key) {
                        for g in grants {
                            let crossed = match g.kind {
                                crate::cards::CardAchievementKind::Pastures => {
                                    before_pastures < g.threshold && now_pastures >= g.threshold
                                }
                                crate::cards::CardAchievementKind::FieldTiles => {
                                    before_fields < g.threshold && now_fields >= g.threshold
                                }
                            };
                            if crossed && stack.count(&g.token) >= g.amount {
                                stack.remove(&g.token, g.amount)?;
                                to_grant.push((g.token.clone(), g.amount));
                            }
                        }
                    }
                    if card_stacks.get(&key).is_some_and(|s| s.is_empty()) {
                        card_stacks.remove(&key);
                    }
                    for (tok, amt) in to_grant {
                        grant_card_stack_token(card_set, &mut players[actor], &tok, amt)?;
                    }
                }
            }
        }
    }

    // 3. Cross-player bulk-take triggers (C081): if `actor` gained at least
    //    `threshold` of `good` during this worker action, each owner with
    //    `AfterAnyTakeGainFromCardStack` takes 1 of that good from their card.
    //    Snapshot deltas before granting so owner==actor gains don't cascade.
    let deltas = [
        (
            Good::Wood,
            players[actor]
                .supply
                .wood
                .saturating_sub(previous_actor.supply.wood),
        ),
        (
            Good::Clay,
            players[actor]
                .supply
                .clay
                .saturating_sub(previous_actor.supply.clay),
        ),
        (
            Good::Reed,
            players[actor]
                .supply
                .reed
                .saturating_sub(previous_actor.supply.reed),
        ),
        (
            Good::Stone,
            players[actor]
                .supply
                .stone
                .saturating_sub(previous_actor.supply.stone),
        ),
        (
            Good::Grain,
            players[actor]
                .supply
                .grain
                .saturating_sub(previous_actor.supply.grain),
        ),
        (
            Good::Vegetable,
            players[actor]
                .supply
                .vegetable
                .saturating_sub(previous_actor.supply.vegetable),
        ),
        (
            Good::Food,
            players[actor]
                .supply
                .food
                .saturating_sub(previous_actor.supply.food),
        ),
    ];
    for (owner, owner_player) in players.iter_mut().enumerate() {
        let owner_cards = owner_player.played_cards.clone();
        for card_id in &owner_cards {
            let Some(def) = card_set.definition(card_id) else {
                continue;
            };
            let key = crate::card_stack::CardStackKey::new(owner, card_id);
            for effect in &def.effects {
                if let CardEffect::AfterAnyTakeGainFromCardStack { thresholds } = effect {
                    let mut to_grant: Vec<Good> = Vec::new();
                    if let Some(stack) = card_stacks.get_mut(&key) {
                        for (good, threshold) in thresholds {
                            let gained = deltas
                                .iter()
                                .find(|(g, _)| g == good)
                                .map(|(_, d)| *d)
                                .unwrap_or(0);
                            let tok = crate::card_stack::CardStackToken::Good(*good);
                            if gained >= *threshold && stack.count(&tok) >= 1 {
                                stack.remove(&tok, 1)?;
                                to_grant.push(*good);
                            }
                        }
                    }
                    if card_stacks.get(&key).is_some_and(|s| s.is_empty()) {
                        card_stacks.remove(&key);
                    }
                    for good in to_grant {
                        owner_player.supply.gain(good, 1);
                    }
                }
            }
        }
    }

    Ok(())
}

/// Dispatch harvest field-phase card-stack pops (D126): for each field tile
/// harvested by `player`, pop 1 top token from any `HarvestFieldPopCardStack`
/// card owned by `player`.
pub fn dispatch_harvest_field_card_stacks(
    card_set: &CardSet,
    player: usize,
    harvested_fields: u32,
    players: &mut [Player],
    card_stacks: &mut crate::card_stack::CardStackRegistry,
) -> Result<(), String> {
    if harvested_fields == 0 {
        return Ok(());
    }
    let owner_cards = players[player].played_cards.clone();
    for card_id in &owner_cards {
        let Some(def) = card_set.definition(card_id) else {
            continue;
        };
        let has_effect = def
            .effects
            .iter()
            .any(|e| matches!(e, CardEffect::HarvestFieldPopCardStack));
        if !has_effect {
            continue;
        }
        let key = crate::card_stack::CardStackKey::new(player, card_id);
        let mut popped = Vec::new();
        if let Some(stack) = card_stacks.get_mut(&key) {
            for _ in 0..harvested_fields {
                if stack.is_empty() {
                    break;
                }
                popped.push(stack.pop()?);
            }
        }
        if card_stacks.get(&key).is_some_and(|s| s.is_empty()) {
            card_stacks.remove(&key);
        }
        for tok in popped {
            grant_card_stack_token(card_set, &mut players[player], &tok, 1)?;
        }
    }
    Ok(())
}

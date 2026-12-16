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
    let _player_count = players.len();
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
        animal_accumulations_mut: None,
        space_extra_goods: None,
        player_count: _player_count,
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
    let mut space_extra_goods = BTreeMap::new();
    dispatch_work_phase_start_with_board_spaces(
        card_set,
        players,
        card_accumulations,
        cards,
        improvement_market,
        delayed_well,
        round,
        used_spaces,
        accumulations,
        &mut space_extra_goods,
        event_budget,
        card_uses,
        card_uses_game,
        card_use_limits,
        pending,
        revealed_round_cards,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_work_phase_start_with_board_spaces(
    card_set: &CardSet,
    players: &mut [Player],
    card_accumulations: &mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    cards: &mut crate::cards::CardState,
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    accumulations: &mut std::collections::BTreeMap<Space, u32>,
    space_extra_goods: &mut BTreeMap<Space, BTreeMap<Good, u32>>,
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
    let player_count = players.len();
    let _player_count = players.len();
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
            animal_accumulations_mut: None,
            space_extra_goods: Some(space_extra_goods),
            player_count,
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
        worker_gain: None,
        all_accumulated_animals_accommodated: false,
    };
    // The context borrows several `players` fields at once (`player` plus the
    // `all_players` snapshot below), so an indexed loop is the only shape the
    // borrow checker accepts here.
    #[allow(clippy::needless_range_loop)]
    for player in 0..players.len() {
        let _player_count = players.len();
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
            animal_accumulations_mut: None,
            space_extra_goods: None,
            player_count: _player_count,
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
    dispatch_play_with_board_spaces(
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
        played_on_space,
        None,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_play_with_board_spaces(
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
    animal_accumulations_mut: Option<&mut BTreeMap<Space, u32>>,
    space_extra_goods: Option<&mut BTreeMap<Space, BTreeMap<Good, u32>>>,
) -> Result<(), String> {
    // Clone players for all_players parameter to avoid borrow checker issues
    let all_players = players.to_vec();
    let player_count = players.len();
    // start_player and card_uses_game are only needed for AfterWorkerSpace
    // effects (first_person_of_round / once_per_game), which are dispatched
    // via dispatch_after_worker, not dispatch_play. Provide neutral values.
    let mut _card_uses_game = BTreeMap::new();
    let _player_count = players.len();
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
        animal_accumulations_mut,
        space_extra_goods,
        player_count,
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
    }

    // Post-play destination (2016 Lookout: printed "pass left" cards move to
    // the left neighbour's hand after play). Runs after every phase so the
    // card leaves the played area only once its own on-play effects resolved.
    if let Some(card) = card_set.definition(new_card_id) {
        if matches!(
            card.post_play,
            crate::cards::PostPlayDestination::LeftNeighborHand
        ) && players.len() >= 2
            // D002 and D003 finish their pending choice before passing left
            // in the normal worker path; other play routes still pass here.
            && !(matches!(
                played_on_space,
                Some(Space::MeetingPlace | Space::MajorImprovement
                    | Space::FamilyGrowthWithRoom | Space::ModestFamilyGrowth)
            ) && (crate::on_play_real_actions::can_defer_dwelling_plan(card, &players[player],card_set)
                || crate::on_play_real_actions::can_defer_furrows(card, &players[player])))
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

// Pay immediate Pig Market and woodland rewards before the actor can pause.
// The resume path only continues that actor's effects, not a second seat scan.
// All other cross-seat effects keep their original timing.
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
    immediate_only: bool,
) -> Result<(), String> {
    // For each player (as card owner), check their played cards for the new variants
    // Use index-based loop to avoid borrow checker issues with mutable access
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
    let mut animal_acc = animal_accumulations.clone();
    let mut space_extra_goods = BTreeMap::new();
    dispatch_after_worker_with_board_spaces_and_accumulations(
        card_set,
        player,
        space,
        worker_detail,
        cards,
        players,
        card_accumulations,
        improvement_market,
        delayed_well,
        round,
        start_player,
        used_spaces,
        used_by_player,
        player_count,
        additional_enabled,
        accumulations,
        &mut animal_acc,
        &mut space_extra_goods,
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
        all_accumulated_animals_accommodated,
        revealed_round_cards,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_after_worker_with_board_spaces_and_accumulations(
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
    animal_accumulations: &mut std::collections::BTreeMap<Space, u32>,
    space_extra_goods: &mut BTreeMap<Space, BTreeMap<Good, u32>>,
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
    let animal_accumulations_snapshot = animal_accumulations.clone();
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

    if matches!(space, Space::PigMarket | Space::Forest | Space::Grove) {
        dispatch_after_worker_any_player(
            card_set,
            player,
            space,
            players,
            event_budget,
            card_uses,
            card_use_limits,
            &trigger,
            true,
        )?;
    }

    // AfterWorkerGain and AfterWorkerGainIfUsed are After phase.
    // (ChooseTriggerOrder, Issue #270) must reach the engine so it can build
    // the PostWork continuation — propagate instead of discarding.
    let _player_count = players.len();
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
        animal_accumulations: Some(&animal_accumulations_snapshot),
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
        animal_accumulations_mut: Some(animal_accumulations),
        space_extra_goods: Some(space_extra_goods),
        player_count,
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

    // AfterAnyWorkerGain / AfterAnyWorkerOthersGain: scan ALL players' cards
    // (not just the actor's) because these effects trigger on any player's
    // use of the space. We do this after the actor's own effects so that
    // ChooseTriggerOrder pause only applies to the active player's effects.
    dispatch_after_worker_any_player(
        card_set,
        player,
        space,
        players,
        event_budget,
        card_uses,
        card_use_limits,
        &trigger,
        false,
    )?;

    // Recreate ctx for Interrupt phase (re-borrow the mutables)
    let _player_count = players.len();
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
        animal_accumulations: Some(&animal_accumulations_snapshot),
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
        animal_accumulations_mut: Some(animal_accumulations),
        space_extra_goods: Some(space_extra_goods),
        player_count,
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
    let _player_count = players.len();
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
            animal_accumulations_mut: None,
            space_extra_goods: None,
            player_count: _player_count,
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
    let _player_count = players.len();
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
    let mut harvest_accumulations = accumulations.clone();
    let mut space_extra_goods = BTreeMap::new();
    dispatch_harvest_field_with_board_spaces(
        card_set,
        player,
        cards,
        players,
        card_accumulations,
        improvement_market,
        delayed_well,
        round,
        used_spaces,
        &mut harvest_accumulations,
        &mut space_extra_goods,
        event_budget,
        card_uses,
        card_use_limits,
        pending,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_harvest_field_with_board_spaces(
    card_set: &CardSet,
    player: usize,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    card_accumulations: &mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    accumulations: &mut std::collections::BTreeMap<Space, u32>,
    space_extra_goods: &mut BTreeMap<Space, BTreeMap<Good, u32>>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
) -> Result<Transition, String> {
    // Clone players for all_players parameter to avoid borrow checker issues
    let all_players = players.to_vec();
    let player_count = players.len();
    // start_player and card_uses_game are only needed for AfterWorkerSpace
    // effects (first_person_of_round / once_per_game), which are dispatched
    // via dispatch_after_worker, not dispatch_harvest_field.
    let mut _card_uses_game = BTreeMap::new();
    let _player_count = players.len();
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
        accumulations: Some(accumulations),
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
        animal_accumulations_mut: None,
        space_extra_goods: Some(space_extra_goods),
        player_count,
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
    let _player_count = players.len();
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
        animal_accumulations_mut: None,
        space_extra_goods: None,
        player_count: _player_count,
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
    let _player_count = players.len();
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
        animal_accumulations_mut: None,
        space_extra_goods: None,
        player_count: _player_count,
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
    let _player_count = players.len();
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
        animal_accumulations_mut: None,
        space_extra_goods: None,
        player_count: _player_count,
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
    let _player_count = players.len();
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
        animal_accumulations_mut: None,
        space_extra_goods: None,
        player_count: _player_count,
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
        let _player_count = players.len();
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
            animal_accumulations_mut: None,
            space_extra_goods: None,
            player_count: _player_count,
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
    start_card_index: usize,
) -> Result<Option<(PendingDecision, usize)>, String> {
    if !card_set.enabled() || actor >= players.len() {
        return Ok(None);
    }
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
                return Ok(Some((decision, card_idx + 1)));
            }
        }
    }
    Ok(None)
}

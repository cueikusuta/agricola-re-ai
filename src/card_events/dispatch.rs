use super::*;
use crate::cards::CardKind;
use crate::other_player_interrupt_t3_ops::{
    a142_on_reed_bank_taken, c151_grants_sow_action, A142Choice, OtherPlayerInterruptCardKind,
};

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
            // A034 剪定ばさみ: fence builds let the owner additionally swap 1
            // wood + 1 fence for food + bonus points — the wood is a building
            // resource converted to food (ledger card_text; BGA qualifying
            // list for E144).
            CardEffect::AfterFenceBuildExchange {
                wood_amount,
                food_amount,
                ..
            } => {
                if *wood_amount > 0 && *food_amount > 0 {
                    push_unique(Good::Wood);
                }
            }
            // A138 もり打ち: after Fishing the owner may pay 1 wood for food
            // per person (+ reed) — a building-resource-to-food conversion.
            CardEffect::AfterWorkerOptionalPayForFoodPerPersonAndGood {
                give,
                give_amount,
                food_per_person,
                ..
            } => {
                if *give_amount > 0 && *food_per_person > 0 {
                    push_unique(*give);
                }
            }
            // B053 彫刻学科: non-harvest round ends exchange 1 wood -> 2 food
            // or 1 stone -> 4 food.
            CardEffect::NonHarvestRoundEndChooseExchange { options } => {
                for (give, give_amount, receive, receive_amount) in options {
                    if *receive == Good::Food && *receive_amount > 0 && *give_amount > 0 {
                        push_unique(*give);
                    }
                }
            }
            // B109 紙すき: before playing an occupation the owner may pay 1
            // wood for food per occupation already in play.
            CardEffect::AfterOccupationPlayOptionalPayForFoodPerOccupation {
                give,
                give_amount,
                food_per_occupation,
            } => {
                if *give_amount > 0 && *food_per_occupation > 0 {
                    push_unique(*give);
                }
            }
            CardEffect::Anytime(crate::cards::AnytimeSpec {
                action: crate::cards::AnytimeActionKind::Exchange { rates, .. },
                ..
            }) => {
                for rate in rates {
                    if rate.gain.iter().any(|&(g, n)| g == Good::Food && n > 0) {
                        for &(good, amount) in &rate.cost {
                            if amount > 0 {
                                push_unique(good);
                            }
                        }
                    }
                }
            }
            // D046 ペレット圧縮機: once per round, pay 1 reed to place food on
            // the next round spaces — the reed is converted into (delayed) food.
            CardEffect::Anytime(spec) => {
                if let crate::cards::AnytimeActionKind::PlaceOnFutureRoundSpaces {
                    cost,
                    payload:
                        crate::model::RoundSpacePayload::Good {
                            good: Good::Food,
                            amount,
                        },
                    ..
                } = &spec.action
                {
                    if *amount > 0 {
                        for (g, amt) in cost {
                            if *amt > 0 {
                                push_unique(*g);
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

/// A multi-resource minor played by a worker is settled after that worker's
/// other effects. The salesman's seat owns the answer, not the acting seat.
pub(crate) fn wares_salesman_work_offer(
    card_set: &CardSet,
    players: &[Player],
    actor: usize,
    before: &Player,
    action: &crate::engine::Action,
) -> Option<PendingDecision> {
    use crate::engine::Detail;
    // The worker executor unwraps this payment envelope before playing the
    // minor. Inspect the same one-level detail here (not a granted purchase).
    let detail = match &action.detail {
        Detail::WithCostSubstitution { detail, .. } => detail.as_ref(),
        detail => detail,
    };
    let card_id = match detail {
        Detail::PlayMinor { card_id }
        | Detail::PlayMinorCostOption { card_id, .. }
        | Detail::PlayMinorChoice { card_id, .. }
        | Detail::GrowWithMinor { card_id } => card_id,
        // A granted improvement from a continuation (e.g. A095/Fishing)
        // already paid the immediate, existing reward in dispatch_play.
        _ => return None,
    };
    if !wares_salesman_direct_minor(Some(action.space), card_id)
        || before.played_cards.contains(card_id)
        || !players[actor].played_cards.contains(card_id)
    {
        return None;
    }
    let owner = players.iter().position(|p| {
        p.played_cards.iter().any(|id| {
            card_set.definition(id).is_some_and(|card| {
                card.effects
                    .contains(&CardEffect::OnAnyPlayerBuildingResourceConverterPlayed)
            })
        })
    })?;
    let card = card_set.definition(card_id)?;
    let options = building_resources_converted_to_food_by_card(card);
    (options.len() > 1).then(|| {
        PendingDecision::new(
            0,
            owner,
            crate::pending::PendingKind::ChooseGain {
                source_card: "E144".to_owned(),
                options: options
                    .into_iter()
                    .map(|good| crate::pending::GainOption { good, amount: 1 })
                    .collect(),
            },
            String::new(),
            // This is a final-placement pause, not a card effect cursor.
            serde_json::json!({"converter": card.id, "card_index": 0, "effect_index": 0}),
        )
    })
}

/// Only these registered multiple converters have a direct minor play followed
/// by the worker's common continuation. Purchases granted by other cards keep
/// their existing single immediate reward.
fn wares_salesman_direct_minor(space: Option<Space>, card_id: &str) -> bool {
    matches!(card_id, "B053" | "C055")
        && matches!(
            space,
            Some(
                Space::MeetingPlace
                    | Space::MajorImprovement
                    | Space::FamilyGrowthWithRoom
                    | Space::ModestFamilyGrowth
            )
        )
}

/// E144 セールスマン (Wares Salesman) on handler-driven major-improvement
/// builds: fire the converter trigger for every improvement `player` gained
/// beyond `improvements_before` (the count snapshotted before the phase scan).
/// Used by `dispatch_after_clay_construction_with_accumulations` so that free
/// builds granted by scanned card effects (E027 貯金箱's cheapest-market
/// build) are reported like every other "build" event, exactly once.
pub fn trigger_wares_salesman_for_new_improvements(
    players: &mut [Player],
    card_set: &CardSet,
    player: usize,
    improvements_before: usize,
) {
    let Some(p) = players.get_mut(player) else {
        return;
    };
    if p.improvements.len() <= improvements_before {
        return;
    }
    let gained: Vec<crate::model::Improvement> = p.improvements[improvements_before..].to_vec();
    for item in gained {
        trigger_wares_salesman_for_building_resources(
            players,
            card_set,
            building_resources_converted_to_food_by_improvement(item),
            None,
        );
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
    space_extra_goods: &mut std::collections::BTreeMap<
        Space,
        std::collections::BTreeMap<Good, u32>,
    >,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    revealed_round_cards: &[crate::model::RoundCard],
) -> Result<Transition, String> {
    // Main keeps the caller-provided `space_extra_goods` visible here (B081's
    // dedicated pass lives in `dispatch_work_phase_start_with_board_spaces`),
    // so delegate with the reference instead of a throwaway empty map.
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
        space_extra_goods,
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
    // B081 手引き車 (Handcart): before each work phase, take 1 building
    // resource from at most 1 building-resource accumulation space whose own
    // resource count meets 6 wood / 5 clay / 4 reed / 4 stone. This dedicated
    // pass needs both `accumulations` and `space_extra_goods`, which the
    // generic `DispatchContext` cannot borrow; `effect_condition_holds`
    // returns false for the variant so the generic scan does not double-run
    // it. Seat order is deterministic, and the optional choice follows the
    // fixed policy documented on the variant.
    let player_count = players.len();
    for p in players.iter_mut() {
        let played = p.played_cards.clone();
        for card_id in played {
            let Some(def) = card_set.definition(&card_id) else {
                continue;
            };
            for effect in &def.effects {
                let CardEffect::WorkPhaseStartTakeFromAccumulationThreshold {
                    wood_min,
                    clay_min,
                    reed_min,
                    stone_min,
                    take_amount,
                } = effect
                else {
                    continue;
                };
                let thresholds = [
                    (Good::Wood, *wood_min),
                    (Good::Clay, *clay_min),
                    (Good::Reed, *reed_min),
                    (Good::Stone, *stone_min),
                ];
                let Some((space, good, amount)) =
                    crate::space_accum::select_threshold_building_resource_space(
                        accumulations,
                        space_extra_goods,
                        player_count,
                        &thresholds,
                        *take_amount,
                    )
                else {
                    continue;
                };
                consume_budget(event_budget)?;
                let limit = card_use_limits
                    .get(card_id.as_str())
                    .copied()
                    .unwrap_or(u32::MAX);
                check_card_use(card_uses, &card_id, EventKind::WorkPhaseStart, limit)?;
                crate::space_accum::take_building_resource_from_accumulation_maps(
                    accumulations,
                    space_extra_goods,
                    player_count,
                    &mut p.supply,
                    space,
                    good,
                    amount,
                )?;
            }
        }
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

// Dispatch the end-of-work-phase trigger (`EventKind::WorkPhaseEnd`) for
// EVERY player once the round's worker quota is filled (the engine calls
// this from `Game::next_worker_or_round`, BEFORE the harvest starts — the
// printed trigger is the end of the work phase, which precedes the
// harvest). Each player's own played cards are scanned for
// `AfterWorkPhaseGainIfResourceGreaterThan` (B117) and
// `EndOfWorkPhaseGainIfSpacesOccupied` (B160). Unconditional gains only:
// this dispatcher cannot represent a pause and never creates one.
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
// action to play an improvement from your hand, you also get 3 food."; Issue #390 decision in
// docs/rule-decisions.md). Only when true does the Phase 4b scan fire
// `AfterImprovementPlayedGain` (A109 小商人). This excludes MeetingPlace,
// FamilyGrowthWithRoom/ModestFamilyGrowth + GrowWithMinor, Lessons/ExtraLessons +
// PlayOccupation, and card-granted Minor-only actions. B049 天秤
// (`AfterPlacementGainIfImprovementsEqualOccupations`) runs for every minor-improvement play
// regardless of `is_improvement_action`.
//
// `used_spaces` is the ACTOR's own round-scoped placement history
// (`PublicState::used_by_player[actor]`, `model::owned_used_spaces`), NOT the
// global `PublicState::used`: B004 薪の山 resolves it as the number of the
// owner's own persons standing on accumulation spaces (printed card text;
// `person_on_accumulation_space` in `docs/bga-card-effect-vocabulary.md`), and
// the CardPlayed path has no other reader of the set.
#[allow(clippy::too_many_arguments)] // threads the same storages as the legacy cards.rs fns
pub fn dispatch_play<'a>(
    card_set: &CardSet,
    player: usize,
    new_card_id: &str,
    extra_food_paid: u32,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: impl Into<super::CardPlaySpaces<'a>>,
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
pub fn dispatch_play_with_accumulations<'a>(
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
    used_spaces: impl Into<super::CardPlaySpaces<'a>>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    is_improvement_action: bool,
) -> Result<(), String> {
    // No public board accumulations or card stacks on this legacy path:
    // the C072 immediate field phase reads empty accumulations and skips
    // the D126 stack take (production callers use the `_and_space` entry).
    let accumulations = BTreeMap::new();
    let mut card_stacks = crate::card_stack::CardStackRegistry::new();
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
        &accumulations,
        &mut card_stacks,
        &mut BTreeMap::new(),
    )
}

/// Same play dispatch as `dispatch_play`, additionally threading the public
/// card accumulations and the space the play resolved on. `used_spaces` keeps
/// the same meaning: the actor's own round-scoped placements (B004's
/// per-person accumulation count).
#[allow(clippy::too_many_arguments)]
pub fn dispatch_play_with_accumulations_and_space<'a>(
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
    used_spaces: impl Into<super::CardPlaySpaces<'a>>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    is_improvement_action: bool,
    played_on_space: Option<Space>,
    // Public board accumulations (read-only) and card stacks (mutable),
    // threaded for C072's immediate field phase: harvest-field rules such
    // as A104 count the wood piles, and the D126 stack take draws from the
    // registry. Production callers pass the real public state; the legacy
    // `dispatch_play_with_accumulations` wrapper passes empty ones.
    accumulations: &BTreeMap<Space, u32>,
    card_stacks: &mut crate::card_stack::CardStackRegistry,
    card_uses_game: &mut BTreeMap<String, u32>,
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
        accumulations,
        card_stacks,
        card_uses_game,
        None,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_play_with_board_spaces<'a>(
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
    used_spaces: impl Into<super::CardPlaySpaces<'a>>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    is_improvement_action: bool,
    played_on_space: Option<Space>,
    // Public board accumulations (read-only) and card stacks (mutable),
    // threaded for C072's immediate field phase: harvest-field rules such
    // as A104 count the wood piles, and the D126 stack take draws from the
    // registry. Production callers pass the real public state; the legacy
    // `dispatch_play_with_accumulations` wrapper passes empty ones.
    accumulations: &BTreeMap<Space, u32>,
    card_stacks: &mut crate::card_stack::CardStackRegistry,
    // Per-game card use counts, threaded so on-play grain receipts (B021) and
    // use-limited effects land in the real game-lifetime ledger.
    card_uses_game: &mut BTreeMap<String, u32>,
    animal_accumulations_mut: Option<&mut BTreeMap<Space, u32>>,
    space_extra_goods: Option<&mut BTreeMap<Space, BTreeMap<Good, u32>>>,
) -> Result<(), String> {
    let player_count = players.len();
    // C100's final-scoring rule needs the round in which it was played.
    // Record it at the common dispatcher entry so every engine play route
    // (Lessons, granted plays, and other card-play actions) uses the same
    // ledger as the boardless play projection.
    if let Some(card) = card_set.definition(new_card_id) {
        crate::bonus_scoring_ops::record_play_round_for_scoring(
            card,
            &mut players[player],
            new_card_id,
            round,
        );
    }
    let placements = used_spaces.into();
    let used_spaces = placements.spaces;
    // Clone players for all_players parameter to avoid borrow checker issues
    let all_players = players.to_vec();
    let improvement_count_before = players[player].improvements.len();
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
    // E167 酪農家 (Dairy Crier): on play, every player (including the
    // owner) independently chooses one gain option
    // (`decision_owner: affected_player`). The play executor cannot pause
    // its Before phase (Issue #268 R2-P0-2), so — like B109/C072 above —
    // this dedicated scan stamps the first affected player's decision
    // into `pending` directly; each resolution queues the next affected
    // player (see the `e167_dairy_crier` arm in
    // `model::pending_resume`), and the owner's extra animal is granted
    // when the queue empties. The order is the B6 targeting rule
    // `AffectedPlayersTurnOrder` (turn order starting from the acting
    // player/owner, `player_targeting::turn_order_from`) — its ordering
    // rule is reused unchanged (Issue #2321).
    if pending.is_none() {
        if let Some(new_card) = card_set.definition(new_card_id) {
            for (effect_index, effect) in new_card.effects.iter().enumerate() {
                let CardEffect::OnPlayEachPlayerChooseGain {
                    good_options,
                    animal_option,
                    owner_extra_animal,
                    owner_extra_amount,
                } = effect
                else {
                    continue;
                };
                let order = crate::player_targeting::turn_order_from(players.len(), player);
                if let Some((&first, rest)) = order.split_first() {
                    let card_index = players[player]
                        .played_cards
                        .iter()
                        .rposition(|id| id.as_str() == new_card_id)
                        .unwrap_or(0);
                    // `Good` has no animal variants, so the sheep/food pick
                    // cannot ride `PendingKind::ChooseGain`: the offers
                    // travel as a typed `Custom` payload (the A003/C142
                    // precedent) and the resolver validates the choice
                    // against them before granting anything.
                    let good_offers = good_options
                        .iter()
                        .map(
                            |&(good, amount)| serde_json::json!({ "good": good, "amount": amount }),
                        )
                        .collect::<Vec<_>>();
                    let animal_offer = animal_option.map(|(animal, amount)| {
                        serde_json::json!({ "animal": animal, "amount": amount })
                    });
                    *pending = Some(PendingDecision::new(
                        0,
                        first,
                        crate::pending::PendingKind::Custom {
                            source_card: new_card_id.to_owned(),
                            payload: serde_json::json!({
                                "good_options": good_offers,
                                "animal_option": animal_offer,
                            }),
                        },
                        String::new(),
                        serde_json::json!({
                            "type": "e167_dairy_crier",
                            "card": new_card_id,
                            "owner": player,
                            "remaining_players": rest,
                            "owner_extra_animal": owner_extra_animal,
                            "owner_extra_amount": owner_extra_amount,
                            "card_index": card_index,
                            "effect_index": effect_index,
                            "phase": "Interrupt",
                        }),
                    ));
                }
                break;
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
    // C072 収穫祭計画 (Harvest Festival Planning): on play, immediately run
    // the owner's field phase, then grant a "Major or Minor Improvement"
    // action. The play executor cannot pause its Before phase (Issue #268
    // R2-P0-2), so — like B109 above — this dedicated scan runs the field
    // phase and stamps the decision into `pending` directly; the engine's
    // post-work pause chain (`ChainStep::AfterWorker`) then owns the
    // resume, exactly as for A095's grant. The generic Before scan stays
    // dormant for this variant (see `effect_condition_holds`).
    if pending.is_none()
        && card_set.definition(new_card_id).is_some_and(|card| {
            card.effects
                .contains(&CardEffect::OnPlayRunFieldPhaseThenGrantMajorOrMinorImprovement)
        })
    {
        // Field-phase card effects first (they count the standing fields),
        // into a throwaway pending slot: harvest-field effects never pause
        // here, mirroring `harvest_fields` discarding that dispatch's
        // Transition.
        let mut field_pending = None;
        dispatch_harvest_field_with_accumulations(
            card_set,
            player,
            cards,
            players,
            card_accumulations,
            improvement_market,
            delayed_well,
            round,
            used_spaces,
            accumulations,
            event_budget,
            card_uses,
            card_use_limits,
            &mut field_pending,
        )?;
        // Then the crops themselves (plus field stones, card fields and
        // the D126/E072 inline hooks).
        let (grain, stack_grain) = crate::harvest::yield_field_phase_for_player(
            &mut players[player],
            player,
            card_set,
            Some(card_stacks),
        )?;
        settle_grain_receipt(
            &mut players[player],
            card_accumulations,
            card_uses_game,
            round,
            grain,
            crate::trigger_phase::GainSource::HarvestField,
        )?;
        for _ in 0..stack_grain {
            settle_grain_receipt(
                &mut players[player],
                card_accumulations,
                card_uses_game,
                round,
                1,
                crate::trigger_phase::GainSource::CardEffect,
            )?;
        }
        // Candidates are computed AFTER the field phase, so a major or
        // minor the yielded crops can pay for is offered. The printed
        // action is mandatory: with candidates the owner cannot decline,
        // and with none the effect resolves without pausing (A023/A095
        // precedent).
        let options = super::worker::major_or_minor_improvement_options(
            card_set,
            &players[player],
            &cards.hands[player],
            improvement_market,
            round,
        );
        if !options.is_empty() {
            // The granting space is informational on this decision kind:
            // the play's own space when the caller knows it, else the
            // canonical Major-or-Minor action space.
            let trigger_space = played_on_space.unwrap_or(Space::MajorImprovement);
            *pending = Some(PendingDecision::new(
                0,
                player,
                crate::pending::PendingKind::MajorOrMinorImprovementAction {
                    source_card: new_card_id.to_string(),
                    options,
                    trigger_space,
                    declinable: false,
                },
                String::new(),
                serde_json::json!({ "card": new_card_id, "space": trigger_space }),
            ));
        }
    }
    // For on-play effects the actor also supplies the start-player placeholder;
    // game-lifetime receipt guards are always stored in the real ledger.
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
        placements.accumulation_people,
    )? {
        // A prerequisite cannot require a choice; treat as an engine error.
        return Err("play prerequisites must resolve immediately".into());
    }

    // D060 must still own the Pottery during the Replace check above.
    // Return it once, before resolving gains or notifying other players.
    if new_card_id == "D060" {
        let owned = &mut ctx.player.improvements;
        let index = owned
            .iter()
            .position(|&major| major == crate::model::Improvement::Pottery)
            .ok_or("D060 requires Pottery")?;
        ctx.improvement_market.push(owned.remove(index));
    }

    // Phase 2: Before (on-play gains, passives) - ONLY for the new card
    if let Transition::Paused(_) = resolve_phase_for_card(
        &mut ctx,
        player,
        TriggerPhase::Before,
        &trigger,
        new_card_id,
        &all_players,
        placements.accumulation_people,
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

    // A096: the Before phase credited the wood. During Lessons there is
    // no round-opening queue runner, so expose the same action immediately.
    if new_card_id == "A096" {
        if let Some(entry) = super::round::queue_task_artisan_minor(&mut ctx) {
            *ctx.pending = Some(PendingDecision::new(
                0,
                player,
                crate::pending::PendingKind::RoundSpace {
                    round,
                    entries: vec![entry],
                },
                String::new(),
                serde_json::json!({ "card": new_card_id }),
            ));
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
            // D080 レンガハンマー (Brick Hammer): playing a minor improvement
            // whose PRINTED cost contains at least `cost_min_amount` of
            // `cost_good` (printed: 2 clay) grants `amount` of `good` after the
            // play. The printed cost is the card's definition cost plus, for
            // choice-cost cards, the most expensive branch
            // (`cards::printed_minor_improvement_cost`) — what the owner paid
            // never changes the judgment. The new card is already last in
            // `played_cards`, and its own printed cost decides whether D080
            // itself triggers (printed wood-or-food: never).
            let printed_minor_cost =
                crate::cards::printed_minor_improvement_cost(new_card, ctx.round);
            crate::engine::grant_after_improvement_printed_cost_gain(
                ctx.player,
                &card_set.definitions,
                &printed_minor_cost,
            )?;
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
                                    gain_good(&mut ctx, *good, *amount)?;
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
            // B025 パン焼き棒 (Bread Paddle): after the owner plays an
            // occupation, the owner may immediately take 1 Bake Bread action.
            // B025 is a minor improvement, so the scan covers the EARLIER
            // played cards only (the new card is an occupation and never
            // carries the effect). Gate on the shared can_bake_bread helper
            // and the single pending slot (A024/B109 precedent): a bake
            // decision is only meaningful when the owner can actually bake,
            // and declining stays the printed "may" via
            // `PendingResolution::BakeBread { confirmed: false }`.
            if ctx.pending.is_none() && crate::engine::can_bake_bread(ctx.player) {
                'b025_scan: for id in &played[..owned] {
                    let Some(card) = card_set.definition(id) else {
                        continue;
                    };
                    for effect in &card.effects {
                        if let CardEffect::AfterOccupationBakeBread = effect {
                            consume_budget(ctx.event_budget)?;
                            let limit = ctx
                                .card_use_limits
                                .get(id.as_str())
                                .copied()
                                .unwrap_or(u32::MAX);
                            check_card_use(ctx.card_uses, id, trigger.event_kind, limit)?;
                            let trigger_space =
                                played_on_space.unwrap_or(crate::model::Space::Lessons);
                            *ctx.pending = Some(PendingDecision::new(
                                0,
                                player,
                                crate::pending::PendingKind::BakeBread {
                                    source_card: id.clone(),
                                    trigger_space,
                                },
                                String::new(),
                                serde_json::json!({ "card": id, "occupation": new_card_id }),
                            ));
                            break 'b025_scan;
                        }
                    }
                }
            }
        }
    }

    // Phase 4b: After — improvement-play dependent triggers owned by EARLIER
    // played cards. The new card is already last in `played_cards` (the caller
    // ran the zone move), so the scan covers exactly the cards played "before
    // this one".
    // - A109 小商人 (`AfterImprovementPlayedGain`): gated on
    //   `is_improvement_action` ("Major or Minor Improvement" action only;
    //   Issue #390 decision in docs/rule-decisions.md). This excludes
    //   MeetingPlace, FamilyGrowthWithRoom/ModestFamilyGrowth + GrowWithMinor,
    //   Lessons/ExtraLessons + PlayOccupation, and card-granted Minor-only
    //   actions.
    // - B049 天秤 (`AfterPlacementGainIfImprovementsEqualOccupations`): fires
    //   whenever a minor improvement is placed, independent of action type.
    if card_set
        .definition(new_card_id)
        .is_some_and(|card| card.kind == crate::cards::CardKind::MinorImprovement)
    {
        // Emit V01 AfterImprovement trigger event for minor improvements.
        // Gated on `is_improvement_action` like A109: the paid cost is only
        // well-defined for the "Major or Minor Improvement" action paths.
        if is_improvement_action {
            if let Some(new_card) = card_set.definition(new_card_id) {
                let paid_cost = crate::cards::payable_costs_with_plan(
                    new_card,
                    ctx.player,
                    extra_food_paid,
                    Some(round),
                    None,
                )
                .unwrap_or_default();
                crate::trigger_phase::emit_after_minor_improvement_event(new_card_id, &paid_cost);
            }
        }
        let played = ctx.player.played_cards.clone();
        let owned = played.len().saturating_sub(1); // exclude the new card
        for id in &played[..owned] {
            let Some(card) = card_set.definition(id) else {
                continue;
            };
            for effect in &card.effects {
                match effect {
                    CardEffect::AfterImprovementPlayedGain { good, amount }
                        if is_improvement_action =>
                    {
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
        placements.accumulation_people,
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
        // C140 包装の達人 (Packaging Artist): on play, register the persistent
        // alternative-action rule letting the owner take a Bake Bread action
        // instead of a Minor Improvement action (optional; may decline). The
        // legacy `cards::play` projection registers the same idempotent rule
        // via `cards::apply_on_play_effects_at_round`; this engine-path hook
        // keeps every dispatch play route (Lessons, granted plays, ...) on par.
        // The rule lives in the hash-invisible `alternative_action_rules`
        // field, so the LOG_VERSION=5 state hash never moves.
        if new_card_id == "C140" {
            crate::alt_action_access::register_alternative_action_rule(
                &mut players[player],
                crate::alt_action_access::AlternativeActionRule::c140_packaging_artist(),
            );
        }
        let converted = building_resources_converted_to_food_by_card(card);
        if !converted.is_empty()
            && (converted.len() == 1 || !wares_salesman_direct_minor(played_on_space, new_card_id))
        {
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
            ) || crate::on_play_real_actions::can_defer_furrows(card, &players[player])
                || crate::on_play_real_actions::shelter_work_offer(card, &players[player])
                    .is_some());
        let paper_knife = card.id == "A003";
        if paper_knife
            && !placements.granted_paper_knife
            && !crate::paper_knife::worker_play_space(played_on_space)
        {
            return Err("Paper Knife needs its worker-play continuation".into());
        }
        if !deferred && !paper_knife {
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
    // C095's on-play effect itself acquires a Major Improvement rather than
    // using the normal market action path. Preserve the existing Wares
    // Salesman trigger for acquisitions that convert a building resource to
    // food (notably Basketry converts reed), for every player at the table.
    let builds_major_on_play = card_set.definition(new_card_id).is_some_and(|card| {
        card.effects
            .iter()
            .any(|effect| matches!(effect, CardEffect::OnPlayBuildMajorImprovement { .. }))
    });
    if builds_major_on_play {
        let acquired: Vec<_> = players[player]
            .improvements
            .iter()
            .skip(improvement_count_before)
            .copied()
            .collect();
        for improvement in acquired {
            trigger_wares_salesman_for_building_resources(
                players,
                card_set,
                building_resources_converted_to_food_by_improvement(improvement),
                None,
            );
        }
    }
    Ok(())
}

// E148 怠け者 (Lazybones) other-player trigger: when a player other than the
// owner uses an action space holding one of the owner's reserved stables,
// consume that space's reservation immediately (releasing the stable into the
// owner's available supply) and, if the owner has a legal farm site, pause
// for the mandatory free placement. With no legal site the released stable
// simply stays in the owner's unbuilt supply (BGA ruling #136140) and no
// pause occurs. The deck contains a single E148, so at most one owner can
// trigger; the scan nevertheless consumes every triggered reservation it
// passes before returning the first placement decision.
#[allow(clippy::too_many_arguments)]
fn dispatch_e148_reserved_stable_trigger(
    card_set: &CardSet,
    actor: usize,
    action_space: Space,
    players: &mut [Player],
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
) -> Result<Option<PendingDecision>, String> {
    for owner in 0..players.len() {
        if owner == actor {
            continue;
        }
        let played_cards = players[owner].played_cards.clone();
        for card_id in &played_cards {
            let Some(card) = card_set.definition(card_id) else {
                continue;
            };
            for effect in &card.effects {
                let CardEffect::LazybonesReserveStables { spaces } = effect else {
                    continue;
                };
                if !spaces.contains(&action_space)
                    || !players[owner].e148_reserved_spaces.contains(&action_space)
                {
                    continue;
                }
                consume_budget(event_budget)?;
                let limit = card_use_limits.get(card_id).copied().unwrap_or(u32::MAX);
                check_card_use(card_uses, card_id, EventKind::WorkerPlaced, limit)?;
                // Single-use consumption: remove the space from the reserved
                // set immediately, releasing the stable back into the
                // owner's available unbuilt supply.
                players[owner].e148_reserved_spaces.remove(&action_space);
                let valid_sites = crate::engine::free_stable_site_candidates(
                    &players[owner],
                    crate::cards::StablePlacementScope::AnySite,
                );
                if valid_sites.is_empty() {
                    continue;
                }
                // The actor's own After/Interrupt phases have already run by
                // the time this scan fires, so the resume position sits past
                // every actor card: the paused decision's chain position uses
                // the sentinel card_index = actor's played-card count.
                let decision = PendingDecision::new(
                    0,
                    owner,
                    crate::pending::PendingKind::PlaceTriggeredReservedStable {
                        source_card: card_id.clone(),
                        trigger_space: action_space,
                        valid_sites,
                    },
                    String::new(),
                    serde_json::json!({
                        "card": card_id,
                        "card_index": players[actor].played_cards.len(),
                        "effect_index": 0,
                        "phase": "Interrupt",
                    }),
                );
                return Ok(Some(decision));
            }
        }
    }
    Ok(None)
}

pub(crate) fn cord_maker_offer(
    card_set: &CardSet,
    players: &[Player],
    space: Space,
    before: Option<&BTreeMap<Space, u32>>,
) -> Option<PendingDecision> {
    use crate::pending::{GainOption, PendingKind};
    if space != Space::ReedBank {
        return None;
    }
    let reed = *before?.get(&space)?;
    if reed < 2 {
        return None;
    }
    let owner = players.iter().position(|player| {
        player.played_cards.iter().any(|id| {
            card_set.definition(id).is_some_and(|card| {
                card.effects
                    .contains(&CardEffect::OtherPlayerInterruptCard {
                        kind: OtherPlayerInterruptCardKind::A142CordMaker,
                    })
            })
        })
    })?;
    let mut options = vec![GainOption {
        good: Good::Grain,
        amount: 1,
    }];
    if players[owner].supply.get(Good::Food) >= 2 {
        options.push(GainOption {
            good: Good::Vegetable,
            amount: 1,
        });
    }
    Some(PendingDecision::new(
        0,
        owner,
        PendingKind::ChooseGain {
            source_card: "A142".into(),
            options,
        },
        String::new(),
        serde_json::json!({"reed_taken": reed, "vegetable_food_cost": 2}),
    ))
}

/// C152 人形使い (Puppeteer): when another player uses `Traveling Players`,
/// open the owner's accept/decline decision so the owner may pay that player 1
/// food to immediately play an occupation without paying its occupation cost.
/// Returns `None` when the trigger does not match, no other-player owner holds
/// C152, or the owner cannot afford the food / has no hand occupation playable
/// at fee 0 (the printed optional then resolves without a decision).
#[allow(clippy::too_many_arguments)]
fn dispatch_c152_puppeteer_interrupt(
    card_set: &CardSet,
    actor: usize,
    space: Space,
    cards: &mut crate::cards::CardState,
    players: &mut [Player],
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
) -> Result<Option<PendingDecision>, String> {
    if space != Space::TravelingPlayers {
        return Ok(None);
    }
    for (card_owner, player) in players.iter().enumerate() {
        if card_owner == actor {
            continue;
        }
        let played_cards = player.played_cards.clone();
        for card_id in &played_cards {
            let Some(card) = card_set.definition(card_id) else {
                continue;
            };
            let is_puppeteer = card.effects.iter().any(|e| {
                matches!(
                    e,
                    CardEffect::OtherPlayerInterruptCard { kind }
                        if *kind == OtherPlayerInterruptCardKind::C152Puppeteer
                )
            });
            if !is_puppeteer {
                continue;
            }
            consume_budget(event_budget)?;
            let limit = card_use_limits.get(card_id).copied().unwrap_or(u32::MAX);
            check_card_use(card_uses, card_id, EventKind::WorkerPlaced, limit)?;
            // Only open the offer when the owner can actually pay 1 food and
            // has an occupation in hand playable at fee 0; otherwise the
            // optional effect resolves without a decision (printed "may").
            let performable = player.supply.get(Good::Food) >= 1
                && cards.hands.get(card_owner).is_some_and(|hand| {
                    hand.iter().any(|held| {
                        card_set.definition(held).is_some_and(|held_card| {
                            held_card.kind == CardKind::Occupation
                                && crate::cards::can_play_in_context(
                                    card_set,
                                    held_card,
                                    player,
                                    crate::cards::CardPlayContext::with_worker_spaces(
                                        round,
                                        Some(used_spaces),
                                    ),
                                    0,
                                )
                        })
                    })
                });
            if !performable {
                continue;
            }
            let decision = PendingDecision::new(
                0,
                card_owner,
                PendingKind::C152PuppeteerInterrupt {
                    source_card: card_id.clone(),
                    actor_seat: actor,
                },
                String::new(),
                serde_json::json!({ "card": "C152", "actor": actor, "phase": "Interrupt" }),
            );
            return Ok(Some(decision));
        }
    }
    Ok(None)
}

/// A159 海の指物師 (Joiner of the Sea): whenever another player uses the
/// Fishing (漁) or Reed Bank (葦原) accumulation space, the card owner MAY hand
/// that player 1 wood and take 2 (Fishing) or 3 (Reed Bank) food from the
/// common stock (ledger `card_text`). Opens the owner's accept/decline decision
/// after the actor's own chain completed, the same position as the E148
/// reserved-stable and C152 Puppeteer scans.
///
/// Owners are scanned clockwise from the acting seat so the resolution order is
/// deterministic, and the printed "may" only opens a decision when the owner
/// actually holds the 1 wood it hands over: without wood the effect is not
/// performable and no decision is forced. The deck holds a single A159, but the
/// scan still returns the first eligible owner (the same convention the other
/// cross-player scans use).
fn dispatch_a159_joiner_offer(
    card_set: &CardSet,
    actor: usize,
    space: Space,
    players: &mut [Player],
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
) -> Result<Option<PendingDecision>, String> {
    let accumulation = crate::multiplayer_and_pass_ops::MarineAccumSpace::from_space(space);
    if accumulation.a159_food_reward().is_none() {
        return Ok(None);
    }
    for offset in 1..players.len() {
        let owner = (actor + offset) % players.len();
        let played_cards = players[owner].played_cards.clone();
        for card_id in &played_cards {
            let Some(card) = card_set.definition(card_id) else {
                continue;
            };
            let is_joiner = card.effects.iter().any(|effect| {
                matches!(
                    effect,
                    CardEffect::OtherPlayerInterruptCard { kind }
                        if *kind == OtherPlayerInterruptCardKind::A159JoinerOfTheSea
                )
            });
            if !is_joiner {
                continue;
            }
            // The printed "may" needs 1 wood in the owner's supply: without it
            // the effect is not performable, so no decision is opened and no
            // trigger budget is spent (`marine_carpenter_can_trigger` also
            // re-checks the printed space scope and the distinct seats).
            let can_trigger = crate::multiplayer_and_pass_ops::marine_carpenter_can_trigger(
                owner,
                actor,
                accumulation,
                &players[owner].supply,
            );
            if !can_trigger {
                continue;
            }
            consume_budget(event_budget)?;
            let limit = card_use_limits.get(card_id).copied().unwrap_or(u32::MAX);
            check_card_use(card_uses, card_id, EventKind::WorkerPlaced, limit)?;
            let decision = PendingDecision::new(
                0,
                owner,
                PendingKind::Custom {
                    source_card: card_id.clone(),
                    payload: serde_json::json!({
                        "type": "a159_joiner_of_the_sea",
                        "actor": actor,
                        "space": space,
                    }),
                },
                String::new(),
                serde_json::json!({
                    "card": card_id,
                    // The actor's own After/Interrupt phases already ran, so
                    // the resume position sits past every actor card (the E148
                    // sentinel: card_index = the actor's played-card count).
                    "card_index": players[actor].played_cards.len(),
                    "effect_index": 0,
                    "phase": "Interrupt",
                }),
            );
            return Ok(Some(decision));
        }
    }
    Ok(None)
}

// Pay immediate Pig Market, woodland, A142 Reed Bank, and A160 Traveling
// Players rewards before the actor can pause. The resume path only continues
// that actor's effects, not a second seat scan. All other cross-seat effects
// keep their original timing.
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
    defer_cord_maker: bool,
    round: u8,
    card_accumulations: &mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    card_uses_game: &mut BTreeMap<String, u32>,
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
                        | CardEffect::AfterAnyWorkerQuarryGain { .. }
                        | CardEffect::AfterAnyWorkerPigMarketGainAnimal { .. }
                        | CardEffect::AfterOtherPlayerWorkerGain {
                            space: Space::Forest,
                            ..
                        }
                        | CardEffect::OtherPlayerInterruptCard {
                            kind: OtherPlayerInterruptCardKind::A142CordMaker,
                        }
                        | CardEffect::OtherPlayerInterruptCard {
                            kind: OtherPlayerInterruptCardKind::A160LutePlayer,
                        }
                );
                if immediate_only != is_immediate {
                    continue;
                }
                let effect_space = match effect {
                    CardEffect::AfterAnyWorkerPigMarketGain { .. }
                    | CardEffect::AfterAnyWorkerPigMarketGainAnimal { .. } => Space::PigMarket,
                    CardEffect::AfterAnyWorkerQuarryGain { min_taken, .. } => {
                        // The quarry pays out its whole pile, so the
                        // pre-placement snapshot is the amount taken.
                        let stone_taken = previous_accumulations
                            .and_then(|before| before.get(&space))
                            .copied()
                            .unwrap_or(0);
                        if !matches!(space, Space::WesternQuarry | Space::EasternQuarry)
                            || stone_taken < *min_taken
                        {
                            continue;
                        }
                        space
                    }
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
                    CardEffect::OtherPlayerInterruptCard {
                        kind: OtherPlayerInterruptCardKind::C151SowInstructor,
                    } => Space::GrainUtilization,
                    CardEffect::OtherPlayerInterruptCard {
                        kind: OtherPlayerInterruptCardKind::A160LutePlayer,
                    } => {
                        // A160 リュート奏者 (Lute Player) fires only on
                        // another player's use of the accumulation space
                        // 小劇場 (printed: ほかのプレイヤーが…使うたびに); the
                        // owner's own use grants nothing.
                        if card_owner == actor {
                            continue;
                        }
                        Space::TravelingPlayers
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
                    | CardEffect::AfterAnyWorkerPigMarketGain { good, amount }
                    | CardEffect::AfterAnyWorkerQuarryGain { good, amount, .. } => {
                        // Grant to card owner
                        let p = &mut players[card_owner];
                        let next = p
                            .supply
                            .get(*good)
                            .checked_add(*amount)
                            .ok_or("resource overflow")?;
                        p.supply.set(*good, next);
                        if *good == Good::Grain {
                            settle_grain_receipt(
                                p,
                                card_accumulations,
                                card_uses_game,
                                round,
                                *amount,
                                crate::trigger_phase::GainSource::CardEffect,
                            )?;
                        }
                    }
                    CardEffect::AfterAnyWorkerPigMarketGainAnimal { animal, amount } => {
                        let owner = &mut players[card_owner];
                        let plan = auto_animal_plan(owner, *animal, *amount);
                        crate::engine::place_animals(owner, &plan, *amount, &card_set.definitions)
                            .map_err(|e| format!("pig market animal gain failed: {e}"))?;
                        crate::card_events::award_animal_acquisition_bonuses(card_set, owner)?;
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
                        if *good == Good::Grain {
                            for (seat, recipient) in players.iter_mut().enumerate() {
                                if seat != card_owner {
                                    settle_grain_receipt(
                                        recipient,
                                        card_accumulations,
                                        card_uses_game,
                                        round,
                                        *amount,
                                        crate::trigger_phase::GainSource::CardEffect,
                                    )?;
                                }
                            }
                        }
                    }
                    CardEffect::OtherPlayerInterruptCard {
                        kind: OtherPlayerInterruptCardKind::A142CordMaker,
                    } => {
                        // Interactive games offer the choice at FinishPlacement,
                        // even when the actor's own effects pause first.
                        if defer_cord_maker {
                            continue;
                        }
                        let owner = &mut players[card_owner];
                        let choice = if owner.supply.get(Good::Food) >= 2 {
                            A142Choice::BuyVegetableForTwoFood
                        } else {
                            A142Choice::GainGrain
                        };
                        let reed = previous_accumulations
                            .and_then(|before| before.get(&space))
                            .copied()
                            .unwrap_or(0);
                        a142_on_reed_bank_taken(owner, space, reed, choice)?;
                        if choice == A142Choice::GainGrain {
                            settle_grain_receipt(
                                owner,
                                card_accumulations,
                                card_uses_game,
                                round,
                                1,
                                crate::trigger_phase::GainSource::CardEffect,
                            )?;
                        }
                    }
                    CardEffect::OtherPlayerInterruptCard {
                        kind: OtherPlayerInterruptCardKind::A160LutePlayer,
                    } => {
                        // A160 リュート奏者 (Lute Player): the mandatory 1 food
                        // + 1 wood first, then the printed optional purchase
                        // ("その後すぐに食料2で野菜1（だけ）を購入できる") resolved
                        // by the same deterministic policy as A142: buy the
                        // single vegetable exactly when 2 food is affordable
                        // after the gain.
                        let owner = &mut players[card_owner];
                        let food = owner
                            .supply
                            .get(Good::Food)
                            .checked_add(1)
                            .ok_or("resource overflow")?;
                        owner.supply.set(Good::Food, food);
                        let wood = owner
                            .supply
                            .get(Good::Wood)
                            .checked_add(1)
                            .ok_or("resource overflow")?;
                        owner.supply.set(Good::Wood, wood);
                        if owner.supply.get(Good::Food) >= 2 {
                            owner.supply.pay(Good::Food, 2)?;
                            let vegetables = owner
                                .supply
                                .get(Good::Vegetable)
                                .checked_add(1)
                                .ok_or("resource overflow")?;
                            owner.supply.set(Good::Vegetable, vegetables);
                        }
                    }
                    CardEffect::OtherPlayerInterruptCard {
                        kind: OtherPlayerInterruptCardKind::C151SowInstructor,
                    } => {
                        // C151 種まきの指導者 (Sowing Director): every time after
                        // another player uses `GrainUtilization`, the owner earns a
                        // Sow action. Effect basis: the card's printed effect
                        // ("after another player uses Grain Utilization, gain a Sow
                        // action each time") cross-checked on the BGA card page
                        // https://agricola.cloudfree.jp/?p=2938 and the English
                        // list https://agricola.cloudfree.jp/cardlist_en/ (both
                        // checked 2026-11-14, per data/bga-card-specs/C151.json).
                        //
                        // Take in from the printed effect / BGA: trigger is
                        // "another player's" GrainUtilization use, one grant per
                        // use, permanent, target = owner, grant = Sow action.
                        // `c151_grants_sow_action` encodes exactly
                        // `actor != owner && space == GrainUtilization`, so
                        // self-use never fires and only GrainUtilization matches
                        // the effect_space resolution above (other spaces fall
                        // out before this arm).
                        //
                        // Do not take in here: player-count gating (4 players
                        // only) is a card-pool eligibility concern
                        // (C151 spec `eligibility.4 == yes`), not part of this
                        // trigger vocabulary; the trigger itself is
                        // player-count-agnostic and is gated by card
                        // registration/eligibility elsewhere. Consuming the
                        // earned Sow action is the companion C151 card task and
                        // is intentionally not wired here. The one-grant-per-use
                        // plus self-exclusion pattern mirrors the existing
                        // `other_player_only` vocabulary (e.g. A160 Lute Player).
                        if c151_grants_sow_action(actor, card_owner, space) {
                            let owner = &mut players[card_owner];
                            owner.granted_sow_actions = owner.granted_sow_actions.saturating_add(1);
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

/// C081 資源拠点 (Material Hub): resolve `AfterAnyTakeGainFromCardStack`
/// effects for ALL players. Called from the after-worker dispatcher right
/// after the cross-player scan, in the same position relative to this
/// action's chain (before the Interrupt phase): an Interrupt pause can
/// neither skip nor replay it. Like the cross-player scan itself, an
/// After-phase ChooseTriggerOrder pause of the actor's own effects returns
/// before this pass (the resume contract re-resolves only the actor's
/// After/Interrupt phases) — the same pre-existing limitation the
/// `dispatch_after_worker_any_player` scan carries, not a C081-specific
/// behavior.
///
/// Whenever ANY player's worker action (the owner included) takes at least
/// the threshold of a good, the owner takes 1 matching token from the
/// card's own multiset — the gain comes out of the card's limited markers,
/// so an exhausted kind grants nothing.
///
/// The taken amount is read from the used accumulation space's PRE-placement
/// pile (`previous_accumulations`): an accumulation space pays out its whole
/// pile, so the pre-count equals the amount the action took — the same
/// measurement the A146/B162/D140/D143/D146/E055 family
/// (`AfterWorkerAccumulationCountGain`) applies. One worker action uses one
/// space, so at most one kind can qualify per action, and gains a card
/// grants during the same action (D143-style rewards, harvest yields) are
/// not 「取る」 and never count. The printed board reaches the wood 5 /
/// clay 4 / reed 3 / stone 3 thresholds only through these take-alls
/// (docs/bga-card-effect-vocabulary.md `after_take_from_accumulation`,
/// `snapshot=before_event`; `trigger_phase.rs` `min_stock_before_take`).
fn dispatch_after_any_take_card_stacks(
    card_set: &CardSet,
    space: Space,
    previous_accumulations: Option<&std::collections::BTreeMap<Space, u32>>,
    players: &mut [Player],
    card_stacks: &mut crate::card_stack::CardStackRegistry,
    event_budget: &mut u32,
) -> Result<(), String> {
    // No pre-action snapshot on this dispatch path: fail closed, grant nothing.
    let Some(previous_accumulations) = previous_accumulations else {
        return Ok(());
    };
    // Only the space the actor just used can have been taken from, and only
    // accumulation spaces pay out a takeable pile.
    let Some(&pre_count) = previous_accumulations.get(&space) else {
        return Ok(());
    };
    // C081 watches building materials only; animal markets never qualify.
    let Some(crate::space_accum::SpaceAccumKind::Good(good)) =
        crate::space_accum::space_accum_kind(space)
    else {
        return Ok(());
    };
    for (owner, player) in players.iter_mut().enumerate() {
        let played_cards = player.played_cards.clone();
        for card_id in played_cards {
            let Some(card) = card_set.definition(&card_id) else {
                continue;
            };
            for effect in &card.effects {
                let CardEffect::AfterAnyTakeGainFromCardStack { thresholds } = effect else {
                    continue;
                };
                let Some(threshold) = thresholds.get(&good) else {
                    continue;
                };
                if pre_count < *threshold {
                    continue;
                }
                let key = crate::card_stack::CardStackKey {
                    player: owner,
                    card_id: card_id.clone(),
                };
                let Some(stack) = card_stacks.get_mut(&key) else {
                    continue;
                };
                if stack.mode() != crate::card_stack::CardStackMode::Multiset {
                    continue; // fail closed on a foreign stack mode
                }
                let token = crate::card_stack::CardStackToken::Good(good);
                let removed = stack.remove(&token, 1).unwrap_or(0);
                if removed == 0 {
                    continue; // the card holds no marker of that kind
                }
                // The state validator requires non-empty registry
                // entries: taking the last token removes the entry.
                if stack.is_empty() {
                    card_stacks.remove(&key);
                }
                player.supply.gain(good, 1);
                consume_budget(event_budget)?;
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
        // Wrapper without registry access: this sow-filtered entry point can
        // never carry an AfterAnyTakeGainFromCardStack effect, so an empty
        // registry is semantically exact here.
        &mut crate::card_stack::CardStackRegistry::new(),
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
        // Wrapper without registry access: callers needing the real on-card
        // stacks (the engine's after-worker hook) dispatch the registry-aware
        // innermost function directly.
        &mut crate::card_stack::CardStackRegistry::new(),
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
    // C081 資源拠点: the on-card multiset registry (`PublicState::card_stacks`),
    // threaded read-write through to the board-spaces dispatch so the
    // dedicated after-worker scan can move a marker from the played card to
    // its owner. Outer wrapper entry points that cannot reach the registry
    // pass an empty one (the sow-filtered sets and test fixtures carry no
    // `AfterAnyTakeGainFromCardStack` effect, so an empty registry is
    // semantically exact there).
    card_stacks: &mut crate::card_stack::CardStackRegistry,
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
        card_stacks,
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
    // C081 資源拠点: the on-card multiset registry, threaded read-write so
    // the dedicated after-worker scan can move a marker from the played card
    // to its owner.
    card_stacks: &mut crate::card_stack::CardStackRegistry,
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

    if matches!(
        space,
        Space::PigMarket
            | Space::Forest
            | Space::Grove
            | Space::ReedBank
            | Space::TravelingPlayers
            | Space::WesternQuarry
            | Space::EasternQuarry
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
            allow_choose_trigger_order_pause,
            round,
            card_accumulations,
            card_uses_game,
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
        allow_choose_trigger_order_pause,
        round,
        card_accumulations,
        card_uses_game,
    )?;

    // C081 資源拠点: resolve AfterAnyTakeGainFromCardStack for all owners
    // (see dispatch_after_any_take_card_stacks). Same position as the
    // cross-player scan — before the Interrupt phase.
    dispatch_after_any_take_card_stacks(
        card_set,
        space,
        previous_accumulations,
        players,
        card_stacks,
        event_budget,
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

    // E148: other-player reserved-stable trigger, after the actor's own
    // After/Interrupt phases (skipped while the actor's chain is paused).
    if matches!(interrupt_result, Transition::Completed) {
        if let Some(decision) = dispatch_e148_reserved_stable_trigger(
            card_set,
            player,
            space,
            players,
            event_budget,
            card_uses,
            card_use_limits,
        )? {
            *pending = Some(decision.clone());
            return Ok(Transition::Paused(Box::new(decision)));
        }
    }

    if allow_choose_trigger_order_pause && matches!(interrupt_result, Transition::Completed) {
        if let Some(offer) = cord_maker_offer(card_set, players, space, previous_accumulations) {
            *pending = Some(offer.clone());
            return Ok(Transition::Paused(Box::new(offer)));
        }
    }

    // C152 人形使い: when another player uses Traveling Players, the owner may
    // pay them 1 food to immediately play an occupation without paying its
    // occupation cost. Open the owner's accept/decline decision here (after the
    // actor's own chain completed), mirroring the E148 reserved-stable and
    // Cord-Maker scans. The trigger fires on `space == TravelingPlayers` with
    // `card_owner != actor`; affordability and a playable hand occupation are
    // gated before opening the offer so the printed optional never forces a
    // decision the owner cannot act on.
    if matches!(interrupt_result, Transition::Completed) && space == Space::TravelingPlayers {
        if let Some(decision) = dispatch_c152_puppeteer_interrupt(
            card_set,
            player,
            space,
            cards,
            players,
            event_budget,
            card_uses,
            card_use_limits,
            round,
            used_spaces,
        )? {
            *pending = Some(decision.clone());
            return Ok(Transition::Paused(Box::new(decision)));
        }
    }

    // A159 海の指物師 (Joiner of the Sea): another player's Fishing / Reed Bank
    // use lets the owner hand that player 1 of their wood for 2 / 3 food from
    // the common stock. The owner's accept/decline decision opens here, after
    // the actor's own chain completed, mirroring the C152 scan above.
    if matches!(interrupt_result, Transition::Completed) {
        if let Some(decision) = dispatch_a159_joiner_offer(
            card_set,
            player,
            space,
            players,
            event_budget,
            card_uses,
            card_use_limits,
        )? {
            *pending = Some(decision.clone());
            return Ok(Transition::Paused(Box::new(decision)));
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
    // D048 judges the private hand before any round-start effect can play or
    // distribute cards. Both public round-start entry points share this hook.
    for (seat, player) in players.iter_mut().enumerate() {
        let hand = cards.hands.get(seat).map(Vec::as_slice).unwrap_or(&[]);
        crate::d_round_and_cooking_ops::resolve_civic_facade_round_start(card_set, player, hand)?;
    }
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
    dispatch_clay_construction_phases(
        card_set,
        player,
        previous,
        improvement,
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
        allow_choose_trigger_order_pause,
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
    if let Some(p) = paused {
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

fn is_occupation_play_detail(detail: &crate::engine::Detail) -> bool {
    match detail {
        crate::engine::Detail::PlayOccupation { .. }
        | crate::engine::Detail::PlayOccupationChoice { .. }
        | crate::engine::Detail::PlayOccupationWithRoundSpaces { .. } => true,
        crate::engine::Detail::WithCostSubstitution { detail, .. } => {
            is_occupation_play_detail(detail)
        }
        _ => false,
    }
}

fn before_space_exchange(
    effect: &CardEffect,
    card_id: &str,
    actor: usize,
    player: &crate::model::Player,
    space: Space,
) -> Option<PendingDecision> {
    use crate::action_timing_ops::{
        ActionSpaceCondition, ActionTimingEffect, ActionTimingPhase, ActionTimingRule,
    };

    let CardEffect::Passive {
        rule:
            crate::cards::PassiveRule::ActionTiming(ActionTimingRule {
                phase: ActionTimingPhase::BeforeWorkerSpace,
                condition: ActionSpaceCondition::SpaceIn(spaces),
                effect:
                    ActionTimingEffect::OptionalExchangeGood {
                        give_good,
                        give_amount,
                        receive_good,
                        receive_amount,
                    },
                optional: true,
                ..
            }),
    } = effect
    else {
        return None;
    };
    if !spaces.contains(&space) || player.supply.get(*give_good) < *give_amount {
        return None;
    }
    Some(PendingDecision::new(
        0,
        actor,
        crate::pending::PendingKind::BeforeWorkerExchange {
            source_card: card_id.to_owned(),
            pay_good: *give_good,
            pay_amount: *give_amount,
            gain_good: *receive_good,
            gain_amount: *receive_amount,
            auto_take: player.supply.get(*receive_good) == 0,
        },
        String::new(),
        serde_json::json!({ "card": card_id, "stage": "before_worker_space" }),
    ))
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
                if let Some(decision) =
                    before_space_exchange(effect, card_id, actor, &players[actor], action.space)
                {
                    consume_budget(event_budget)?;
                    return Ok(Some((
                        decision,
                        crate::pending::BeforeWorkStage::Actor,
                        card_idx + 1,
                        start_owner,
                    )));
                }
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
    // Occupation-cost triggers resolve before the core Lessons action.
    // Existing automatic `BeforeOccupationCost` passives (D049/D152) are
    // credited by the shared card-cost projection; optional exchanges pause
    // here so their received food is available to that same payment path.
    if is_occupation_play_detail(&action.detail)
        && stage != crate::pending::BeforeWorkStage::OtherPlayers
    {
        for card_id in &players[actor].played_cards {
            let Some(card) = card_set.definition(card_id) else {
                continue;
            };
            for effect in &card.effects {
                let CardEffect::BeforePayOccupationCostOptionalExchange {
                    space,
                    give,
                    give_amount,
                    receive,
                    receive_amount,
                } = effect
                else {
                    continue;
                };
                if action.space != *space || players[actor].supply.get(*give) < *give_amount {
                    continue;
                }
                consume_budget(event_budget)?;
                let occupation_count = players[actor]
                    .played_cards
                    .iter()
                    .filter(|id| {
                        card_set.definition(id).is_some_and(|definition| {
                            definition.kind == crate::cards::CardKind::Occupation
                        })
                    })
                    .count();
                let food_cost = if *space == Space::Lessons {
                    u32::from(occupation_count > 0)
                } else if players.len() == 3 || occupation_count >= 2 {
                    2
                } else {
                    1
                };
                let auto_take = players[actor].supply.food < food_cost
                    && players[actor].supply.food.saturating_add(*receive_amount) >= food_cost;
                let decision = PendingDecision::new(
                    0,
                    actor,
                    crate::pending::PendingKind::BeforeWorkerExchange {
                        source_card: card_id.clone(),
                        pay_good: *give,
                        pay_amount: *give_amount,
                        gain_good: *receive,
                        gain_amount: *receive_amount,
                        auto_take,
                    },
                    String::new(),
                    serde_json::json!({
                        "card": card_id,
                        "stage": "before_pay_occupation_cost",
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

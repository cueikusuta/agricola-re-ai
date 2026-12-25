use super::*;
use crate::cards::CardKind;

mod after_worker;
mod play;

pub(crate) use after_worker::cord_maker_offer;
pub use after_worker::{
    dispatch_after_worker, dispatch_after_worker_with_accumulations,
    dispatch_after_worker_with_board_context,
    dispatch_after_worker_with_board_context_and_accumulations,
    dispatch_after_worker_with_board_spaces_and_accumulations, dispatch_after_worker_with_previous,
};
pub use play::{
    dispatch_play, dispatch_play_with_accumulations, dispatch_play_with_accumulations_and_space,
    dispatch_play_with_board_spaces,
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

use super::*;
use crate::cards::CardKind;

mod after_worker;
mod construction;
mod harvest_and_bake;
mod play;

pub(crate) use after_worker::{
    cord_maker_offer, dispatch_after_worker_cross_player_tail,
    dispatch_after_worker_with_board_spaces_and_accumulations_from,
    dispatch_e148_reserved_stable_trigger,
};
pub use after_worker::{
    dispatch_after_worker, dispatch_after_worker_with_accumulations,
    dispatch_after_worker_with_board_context,
    dispatch_after_worker_with_board_context_and_accumulations,
    dispatch_after_worker_with_board_spaces_and_accumulations, dispatch_after_worker_with_previous,
};
pub use construction::{
    dispatch_after_clay_construction, dispatch_after_clay_construction_with_accumulations,
    dispatch_after_clay_construction_with_accumulations_and_storage,
};
pub(crate) use construction::{
    dispatch_clay_construction_phases, dispatch_other_player_renovation,
    dispatch_other_player_renovation_claim_pair, dispatch_other_player_renovation_owner_choice,
    dispatch_other_player_renovation_pattern_maker, dispatch_other_player_room_build_gains,
    dispatch_room_build_rewards, dispatch_room_construction_reactions,
    dispatch_stable_build_rewards, RenovationOwnerChoiceSuppression,
};
pub(crate) use harvest_and_bake::{
    c025_has_before_bake_enabler_with_market, c025_next_before_bake_offer,
};
pub use harvest_and_bake::{
    dispatch_after_bake_bread, dispatch_after_harvest_bake,
    dispatch_after_harvest_bake_with_accumulations, dispatch_after_harvest_complete,
    dispatch_after_harvest_complete_with_accumulations, dispatch_before_bake_bread,
    dispatch_harvest_field, dispatch_harvest_field_with_accumulations,
    dispatch_harvest_field_with_board_spaces, dispatch_round_end,
    dispatch_round_end_with_accumulations,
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

/// E156 粘土坑所有者 (Claypit Owner): the printed-cost reaction that
/// every improvement built or played by ANOTHER player can trigger.
/// Each copy of E156 in an opponent's played area gains its owner 1 food
/// and 1 clay per improvement whose PRINTED cost includes at least 1 clay
/// (major: `Improvement::cost`; minor/multi-type:
/// `cards::printed_minor_improvement_cost`; the discounts, substitutions
/// and the goods actually paid over never change the judgment, mirroring
/// the D080 2026-12-22 "printed cost" ruling and its hearth-exchange
/// "build" reading).
///
/// The actor's own seat never fires this scan, so building with E156 in
/// front of you does nothing for yourself. The grant is unconditional
/// and uncapped (printed "たびに"), so no event budget or use-limit
/// accounting is charged — the same treatment the E144 Wares Salesman
/// sites get. Seats are scanned in seat order and the two goods are
/// pre-checked before either is granted, so an overflow aborts the call
/// before any good moves.
pub fn trigger_claypit_owner_improvement(
    actor: usize,
    players: &mut [Player],
    printed_cost: &[(Good, u32)],
) -> Result<(), String> {
    if !printed_cost
        .iter()
        .any(|&(good, amount)| good == Good::Clay && amount > 0)
    {
        return Ok(());
    }
    for (seat, owner) in players.iter_mut().enumerate() {
        if seat == actor {
            continue;
        }
        let fires = owner
            .played_cards
            .iter()
            .filter(|id| id.as_str() == "E156")
            .count();
        for _ in 0..fires {
            let food = owner
                .supply
                .get(Good::Food)
                .checked_add(1)
                .ok_or("resource overflow")?;
            let clay = owner
                .supply
                .get(Good::Clay)
                .checked_add(1)
                .ok_or("resource overflow")?;
            owner.supply.set(Good::Food, food);
            owner.supply.set(Good::Clay, clay);
        }
    }
    Ok(())
}

/// Report every improvement `player` gained beyond `improvements_before`
/// (the count snapshotted before a scan) to
/// [`trigger_claypit_owner_improvement`]. Handler-driven free builds that
/// happen inside a clay-construction/on-play scan (E027 貯金箱's
/// cheapest-market build, A027 窯置き場) have no other call site that
/// hands the full seat slice to the after-improvement hook, so the
/// fresh and resumed post-work paths both call this once the scan's
/// single-seat borrow has ended. Mirrors
/// [`trigger_wares_salesman_for_new_improvements`].
pub fn trigger_claypit_owner_for_new_improvements(
    player: usize,
    players: &mut [Player],
    improvements_before: usize,
) -> Result<(), String> {
    let Some(p) = players.get_mut(player) else {
        return Ok(());
    };
    if p.improvements.len() <= improvements_before {
        return Ok(());
    }
    let gained: Vec<crate::model::Improvement> = p.improvements[improvements_before..].to_vec();
    for item in gained {
        trigger_claypit_owner_improvement(player, players, &item.cost())?;
        trigger_charcoal_burner_for_major(players, item)?;
    }
    Ok(())
}

/// C137 炭焼き (Charcoal Burner): the reaction every MAJOR build can trigger.
///
/// The printed text (ledger `card_text`) grants the owner 1 wood and 1 food
/// each time ANY player — the owner included (「あなたも含む」) — plays or builds
/// a baking improvement (one carrying the Bake Bread symbol, see
/// `cards::per_card_generated::c137`). Major improvements are typed
/// (`Improvement`), so the category is `predicate_expr::is_baking_major_improvement`;
/// the two Fireplaces, the two Cooking Hearths and the Clay/Stone Ovens match.
///
/// Every major build funnel reports the built improvement (the market purchase,
/// the granted/on-play builds, the discounted Site Manager build, and the
/// card-effect free builds reported through
/// [`trigger_claypit_owner_for_new_improvements`]). The grant is unconditional and
/// uncapped (printed 「たびに」), so no event budget or use-limit accounting is
/// charged — the same treatment the E156/E144 sites get. Baking bread with an
/// owned oven never reaches this hook ("plays or builds" is the improvement's
/// entry into play, BGG thread 2327072), and the D027 再教育 major swap is an
/// exchange, not a build (D080 2026-12-22 ruling), so neither fires.
pub fn trigger_charcoal_burner_for_major(
    players: &mut [Player],
    improvement: crate::model::Improvement,
) -> Result<(), String> {
    if !crate::predicate_expr::is_baking_major_improvement(improvement) {
        return Ok(());
    }
    crate::cards::per_card_generated::c137::grant_to_owners(players)
}

/// C137 炭焼き (Charcoal Burner): the reaction every minor/multi-type improvement
/// PLAY can trigger.
///
/// Played improvements are identified by card id, so the category is the
/// documented `BAKING_NON_MAJOR_IMPROVEMENTS` list in
/// `cards::per_card_generated::c137` (A060/D059/D064/E063/E064 — the
/// non-major cards that print their own 「パンを焼く」 grain -> food rate). The
/// engine has no per-card bake capability yet (the V04
/// `counts_as_baking_improvement` gap recorded in the E063/E064 specs), so the
/// id list is the card-specific stand-in and widening it is a vocabulary task.
///
/// The owner's own play fires the owner too, so every seat is scanned, including
/// the acting one; the grant is uncapped per event.
pub fn trigger_charcoal_burner_for_minor(
    players: &mut [Player],
    card_id: &str,
) -> Result<(), String> {
    if !crate::cards::per_card_generated::c137::is_baking_non_major_improvement(card_id) {
        return Ok(());
    }
    crate::cards::per_card_generated::c137::grant_to_owners(players)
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
    dispatch_after_sow_with_payload_mode(
        card_set,
        player,
        sow_payload,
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
        false,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_after_sow_with_payload_and_pause(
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
    dispatch_after_sow_with_payload_mode(
        card_set,
        player,
        sow_payload,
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
        true,
    )
}

#[allow(clippy::too_many_arguments)]
fn dispatch_after_sow_with_payload_mode(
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
    pause_permitted: bool,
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
        pause_permitted,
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
        worker_is_last: false,
        d074_wood_paid: 0,
        d074_qualifying: false,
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

// Each boundary owns its player snapshot, phase order and pause handling.
// The public board inputs stay constant across all seats at that boundary.
fn boundary_trigger(
    site: EventKind,
    used_spaces: &BTreeSet<Space>,
    revealed_round_cards: &[crate::model::RoundCard],
) -> PhaseTriggerData {
    PhaseTriggerData {
        space: None,
        improvement: None,
        baked: false,
        previous_player: None,
        used_spaces: used_spaces.clone(),
        site,
        event_kind: site,
        revealed_round_cards: revealed_round_cards.to_vec(),
        c066_take_food_instead: false,
        sow_detail: None,
        worker_gain: None,
        all_accumulated_animals_accommodated: false,
        worker_is_last: false,
        d074_wood_paid: 0,
        d074_qualifying: false,
    }
}

// Keep both public names for callers that pass the same board maps.
pub use dispatch_work_phase_start_with_board_spaces as dispatch_work_phase_start_with_accumulations;

#[allow(clippy::too_many_arguments)]
pub fn dispatch_work_phase_start_with_board_spaces(
    card_set: &CardSet,
    players: &mut [Player],
    card_accumulations: &mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    cards: &mut crate::cards::CardState,
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    start_player: usize,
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
    // B081 手引き車 (Handcart): the optional work-phase-start accumulation
    // take is offered through the resumable round-boundary channel
    // (`round_boundary::start_opening_offers`) so the printed "may" is the
    // owner's choice; `effect_condition_holds` returns false for the variant
    // and the generic scan does not apply it.
    let player_count = players.len();
    let all_players = players.to_vec();
    // Use the real round starter for work-phase turn-order conditions.
    let actor = if start_player < player_count {
        start_player
    } else {
        all_players[0].id
    };
    let trigger = boundary_trigger(EventKind::WorkPhaseStart, used_spaces, revealed_round_cards);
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
// `EndOfWorkPhaseGainIfSpacesOccupied` (B160) and
// `EndOfWorkPhaseGainIfFarmyardGoodPlaced` (B140). Unconditional gains only:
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
    let mut accumulations = BTreeMap::new();
    dispatch_work_phase_end_with_accumulations(
        card_set,
        cards,
        players,
        &mut card_accumulations,
        improvement_market,
        delayed_well,
        round,
        used_spaces,
        &mut accumulations,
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
    accumulations: &mut std::collections::BTreeMap<Space, u32>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
) -> Result<Transition, String> {
    let all_players = players.to_vec();
    let trigger = boundary_trigger(EventKind::WorkPhaseEnd, used_spaces, &[]);
    let player_count = players.len();
    for (player, p_ref) in players.iter_mut().enumerate() {
        let mut ctx = DispatchContext {
            card_set,
            player: p_ref,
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
            player_count,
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
        0,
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
    start_player: usize,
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
    // Round-start owner checks (LastInTurnOrder) use the real start player.
    let actor = start_player;
    let player_count = players.len();
    let trigger = boundary_trigger(EventKind::RoundStart, used_spaces, revealed_round_cards);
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
            player_count,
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
                effect,
                optional: true,
                ..
            }),
    } = effect
    else {
        return None;
    };
    if !spaces.contains(&space) {
        return None;
    }
    match effect {
        ActionTimingEffect::OptionalExchangeGood {
            give_good,
            give_amount,
            receive_good,
            receive_amount,
        } => {
            if player.supply.get(*give_good) < *give_amount {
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
        ActionTimingEffect::OptionalGainOrOneForOneExchange {
            gain_good,
            gain_amount,
            give_good,
            receive_good,
            max_exchanges,
        } => Some(PendingDecision::new(
            0,
            actor,
            crate::pending::PendingKind::Custom {
                source_card: card_id.to_owned(),
                payload: serde_json::json!({
                    "type": "before_worker_gain_or_exchange",
                    "card": card_id,
                    "gain_good": gain_good,
                    "gain_amount": gain_amount,
                    "give_good": give_good,
                    "receive_good": receive_good,
                    "max_exchanges": max_exchanges,
                }),
            },
            String::new(),
            serde_json::json!({ "card": card_id, "stage": "before_worker_space" }),
        )),
        _ => None,
    }
}

/// D016 木製ホエイ桶: the optional 1-wood (Sheep Market) or free (Cattle
/// Market) stable build immediately before using the space. Opens only when
/// the owner has an unbuilt stable, an empty farm site and the required wood.
fn before_space_optional_stable(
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
                condition,
                effect: ActionTimingEffect::OptionalBuildStable { wood_cost },
                optional: true,
                ..
            }),
    } = effect
    else {
        return None;
    };
    let matches_space = match condition {
        ActionSpaceCondition::SpaceIs(required) => *required == space,
        ActionSpaceCondition::SpaceIn(spaces) => spaces.contains(&space),
        _ => false,
    };
    if !matches_space
        || player.supply.get(Good::Wood) < *wood_cost
        || player.available_stables() == 0
    {
        return None;
    }
    let valid_sites: Vec<usize> = (0..crate::model::FARM_CELLS)
        .filter(|&cell| crate::engine::stable_site_available(player, cell))
        .collect();
    if valid_sites.is_empty() {
        return None;
    }
    Some(PendingDecision::new(
        0,
        actor,
        crate::pending::PendingKind::BuildStable {
            source_card: card_id.to_owned(),
            valid_sites,
            wood_cost: *wood_cost,
            trigger_space: space,
        },
        String::new(),
        serde_json::json!({ "card": card_id, "stage": "before_worker_space" }),
    ))
}

/// E130 やり手 (Overachiever): the optional additional "Major or Minor
/// Improvement" action offered immediately before the owner resolves a
/// 「子供がほしい」 action space (`Space::FamilyGrowthWithRoom` /
/// `Space::FamilyGrowthNoRoom`, the confirmed family in
/// `data/bga-card-specs/E130.json`).
///
/// Timing: the offer opens on placement, before the space's own family growth
/// and before Basic Wish for Children's minor improvement (BGA bug #188362
/// publisher ruling). That is why the card's effect is a
/// `PassiveRule::ActionTiming` rule with phase `BeforeWorkerSpace` and why it
/// rides this before-work scan (the C112 precedent) instead of the after-worker
/// chain every `AfterWorkerSpace*` effect uses.
///
/// Nothing is offered when the owner cannot pay for any candidate even with the
/// reduction: an offer with no legal answer would pause the game for a decision
/// nobody can take, so the effect simply resolves (the A023/A095 precedent).
#[allow(clippy::too_many_arguments)]
fn before_space_discounted_improvement(
    effect: &CardEffect,
    card_set: &CardSet,
    card_id: &str,
    actor: usize,
    players: &[crate::model::Player],
    hands: &[Vec<String>],
    improvement_market: &[crate::model::Improvement],
    round: u8,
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
                effect: ActionTimingEffect::GrantDiscountedImprovement { discount },
                optional: true,
                ..
            }),
    } = effect
    else {
        return None;
    };
    if !spaces.contains(&space) {
        return None;
    }
    let player = players.get(actor)?;
    let hand: &[String] = hands.get(actor).map_or(&[] as &[String], Vec::as_slice);
    let options = super::worker::discounted_improvement_options(
        card_set,
        player,
        hand,
        improvement_market,
        round,
        *discount,
    );
    if options.is_empty() {
        return None;
    }
    Some(PendingDecision::new(
        0,
        actor,
        crate::pending::PendingKind::DiscountedImprovementAction {
            source_card: card_id.to_owned(),
            options,
            trigger_space: space,
            discount: *discount,
            declinable: true,
        },
        String::new(),
        serde_json::json!({ "card": card_id, "space": space, "stage": "before_worker_space" }),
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
    // The actor's HAND (one card-id list per seat) and the live improvement
    // market: E130's discounted improvement offer enumerates both, and neither
    // is reachable from `players` alone. Read-only; the dispatcher never moves
    // a card itself (the resumed resolution does).
    hands: &[Vec<String>],
    improvement_market: &[crate::model::Improvement],
    round: u8,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_uses_game: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    stage: crate::pending::BeforeWorkStage,
    start_card_index: usize,
    start_owner: usize,
    turn_ordinal: u8,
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
            if card_id == "D014"
                && crate::engine::hammer_crusher_before_stone_renovation(action, &players[actor])
            {
                consume_budget(event_budget)?;
                let mut projected = players[actor].clone();
                crate::engine::apply_hammer_crusher_gain(&mut projected);
                let (valid_sites, default_sites) =
                    crate::engine::hammer_crusher_room_offer(&projected, card_set, round);
                let decision = PendingDecision::new(
                    0,
                    actor,
                    crate::pending::PendingKind::BuildRooms {
                        source_card: "D014".to_string(),
                        valid_sites: valid_sites.clone(),
                        default_sites: default_sites.clone(),
                        reed_discount_per_room: 0,
                        trigger_space: action.space,
                    },
                    String::new(),
                    serde_json::json!({
                        "card": "D014",
                        "stage": "before_worker_space",
                        "valid_sites": valid_sites,
                        "default_sites": default_sites,
                        "optional": true
                    }),
                );
                return Ok(Some((
                    decision,
                    crate::pending::BeforeWorkStage::Actor,
                    card_idx + 1,
                    start_owner,
                )));
            }
            for effect in &card.effects {
                if let CardEffect::BeforeWorkerSpaceBuildFences { space } = effect {
                    if action.space == *space && crate::engine::can_fence(&players[actor]) {
                        consume_budget(event_budget)?;
                        let decision = PendingDecision::new(
                            0,
                            actor,
                            crate::pending::PendingKind::GrantedAction {
                                source_card: card_id.clone(),
                                action: crate::turn_flow_ops::GrantedActionKind::BuildFences,
                                trigger_space: action.space,
                                optional: true,
                            },
                            String::new(),
                            serde_json::json!({"card": card_id, "stage": "before_worker_space"}),
                        );
                        return Ok(Some((
                            decision,
                            crate::pending::BeforeWorkStage::Actor,
                            card_idx + 1,
                            start_owner,
                        )));
                    }
                }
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
                if let Some(decision) = before_space_optional_stable(
                    effect,
                    card_id,
                    actor,
                    &players[actor],
                    action.space,
                ) {
                    consume_budget(event_budget)?;
                    return Ok(Some((
                        decision,
                        crate::pending::BeforeWorkStage::Actor,
                        card_idx + 1,
                        start_owner,
                    )));
                }
                // E130 やり手: the discounted additional Major-or-Minor
                // Improvement action on a 「子供がほしい」 space, resolved
                // before the space's own family growth.
                if let Some(decision) = before_space_discounted_improvement(
                    effect,
                    card_set,
                    card_id,
                    actor,
                    players,
                    hands,
                    improvement_market,
                    round,
                    action.space,
                ) {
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
        // ActorBake resumes after declining A097, before the other bake offers.
        for card_id in &players[actor].played_cards {
            let Some(card) = card_set.definition(card_id) else {
                continue;
            };
            if stage == crate::pending::BeforeWorkStage::ActorBake
                || !card.effects.iter().any(|effect| {
                    matches!(effect, CardEffect::BeforeBakeBreadReplaceWithFreeOccupation)
                })
                || crate::engine::a097_replacement_detail(action).is_none()
            {
                continue;
            }
            let turn_key = crate::pending::a097_turn_key(actor, round, turn_ordinal);
            if card_uses.get(&turn_key).copied().unwrap_or(0) > 0 {
                continue;
            }
            let completed_harvests = crate::cards::completed_harvest_count(round) as u8;
            let player = &players[actor];
            let play_context = crate::cards::CardPlayContext::with_worker_spaces(round, None);
            let hand_has_free_occupation = hands.get(actor).is_some_and(|hand| {
                hand.iter().any(|held| {
                    card_set.definition(held).is_some_and(|held_card| {
                        held_card.kind == crate::cards::CardKind::Occupation
                            && crate::cards::can_play_in_context(
                                card_set,
                                held_card,
                                player,
                                play_context,
                                0,
                            )
                    })
                })
            });
            if !hand_has_free_occupation {
                continue;
            }
            consume_budget(event_budget)?;
            let decision = PendingDecision::new(
                0,
                actor,
                crate::pending::PendingKind::A097ReplaceBakeBreadWithFreeOccupation {
                    source_card: card_id.clone(),
                    trigger_space: action.space,
                    turn_ordinal,
                    round,
                    completed_harvests,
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
        for card_id in &players[actor].played_cards {
            let Some(card) = card_set.definition(card_id) else {
                continue;
            };
            for effect in &card.effects {
                if let CardEffect::BeforeBakeBuildMajorImprovement { options } = effect {
                    let player = &players[actor];
                    let buildable: Vec<crate::model::Improvement> = options
                        .iter()
                        .copied()
                        .filter(|improvement| {
                            improvement_market.contains(improvement)
                                && crate::engine::payable_major_cost(player, *improvement).is_some()
                        })
                        .collect();
                    if buildable.is_empty() {
                        continue;
                    }
                    consume_budget(event_budget)?;
                    let decision = PendingDecision::new(
                        0,
                        actor,
                        crate::pending::PendingKind::Custom {
                            source_card: card_id.clone(),
                            payload: serde_json::json!({
                                "type": "c060_before_bake_build",
                                "options": buildable,
                            }),
                        },
                        String::new(),
                        serde_json::json!({
                            "card": card_id,
                            "stage": "before_bake_build",
                        }),
                    );
                    return Ok(Some((
                        decision,
                        crate::pending::BeforeWorkStage::OtherPlayers,
                        start_card_index,
                        0,
                    )));
                }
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
    // A132 居酒屋の店主 (Publican): before another player's unconditional Sow,
    // each other seat may hand the sower 1 grain for 1 bonus point. Scanned
    // clockwise from the acting seat after the actor's own before-work
    // triggers. Returning `OtherPlayers` with the next seat offset makes the
    // resume re-enter this scan before the worker executes, so an accepted
    // grain is already in the sower's supply when the sow pays its seed.
    if crate::sow_hooks::is_unconditional_sow_action(action) {
        let first_offset =
            if stage == crate::pending::BeforeWorkStage::OtherPlayers && start_owner > 0 {
                start_owner
            } else {
                1
            };
        for offset in first_offset..players.len() {
            let owner = (actor + offset) % players.len();
            let played_cards = players[owner].played_cards.clone();
            for card_id in &played_cards {
                let Some(card) = card_set.definition(card_id) else {
                    continue;
                };
                let is_publican = card.effects.iter().any(|effect| {
                    matches!(
                        effect,
                        CardEffect::OtherPlayerInterruptCard { kind }
                            if *kind
                                == crate::other_player_interrupt_t3_ops::OtherPlayerInterruptCardKind::A132TavernKeeper
                    )
                });
                if !is_publican || players[owner].supply.get(crate::model::Good::Grain) == 0 {
                    continue;
                }
                consume_budget(event_budget)?;
                let limit = card_use_limits.get(card_id).copied().unwrap_or(u32::MAX);
                check_card_use(card_uses, card_id, EventKind::WorkerPlaced, limit)?;
                let decision = PendingDecision::new(
                    0,
                    owner,
                    crate::pending::PendingKind::Custom {
                        source_card: card_id.clone(),
                        payload: serde_json::json!({
                            "type": "a132_publican",
                            "actor": actor,
                            "grain": 1,
                            "bonus_points": 1,
                        }),
                    },
                    String::new(),
                    serde_json::json!({
                        "card": card_id,
                        "card_index": start_card_index,
                        "effect_index": 0,
                        "phase": "Interrupt",
                    }),
                );
                return Ok(Some((
                    decision,
                    crate::pending::BeforeWorkStage::OtherPlayers,
                    start_card_index,
                    offset + 1,
                )));
            }
        }
    }
    Ok(None)
}

#[cfg(test)]
mod boundary_trigger_tests {
    use super::*;
    use crate::model::{Config, Game, RoundCard};

    #[test]
    fn work_end_grain_is_available_after_the_next_round_reveal() {
        let mut game = Game::with_cards(
            Config {
                players: 4,
                seed: 42,
                additional_action_space_enabled: false,
            },
            crate::cards::card_set_for_game(4, true),
        )
        .unwrap();
        while game.hidden_round_deck.last() != Some(&RoundCard::WesternQuarry) {
            game.start_round().unwrap();
        }
        // Leave the owner no hand minor to play from A096's optional offer.
        game.cards.undealt.append(&mut game.cards.hands[2]);
        let played = ["B160", "A096", "A076"];
        let unplayed = |id: &String| !played.contains(&id.as_str());
        for hand in &mut game.cards.hands {
            hand.retain(unplayed);
        }
        game.cards.undealt.retain(unplayed);
        game.public.players[2].played_cards = played.map(String::from).to_vec();
        game.public.players[2].supply.clay = 1;
        game.cards
            .validate_location_invariant(&game.card_set, &game.public.players)
            .unwrap();
        game.public.used = BTreeSet::from([Space::Forest, Space::ClayPit, Space::ReedBank]);

        // B160 sees the completed round's spaces. The opening effects wait.
        dispatch_work_phase_end(
            &game.card_set,
            &mut game.cards,
            &mut game.public.players,
            &mut game.public.improvement_market,
            &mut game.delayed_well,
            game.public.round,
            &game.public.used,
            &mut game.event_budget,
            &mut game.public.card_uses,
            &mut game.public.card_uses_game,
            &game.card_use_limits,
            &mut game.pending,
        )
        .unwrap();
        let stock = &game.public.players[2].supply;
        assert_eq!((stock.grain, stock.wood, stock.clay), (1, 0, 1));

        // A096 sees the new reveal. Only A076's clay counts as work-phase income.
        game.start_round().unwrap();
        while let Some(pending) = game.pending().cloned() {
            let resolution = pending
                .headless_default_resolution()
                .expect("A076's optional exchange has a headless confirm default");
            game.resolve_pending_and_resume(resolution).unwrap();
        }
        let stock = &game.public.players[2].supply;
        assert_eq!((stock.grain, stock.wood, stock.clay), (0, 1, 3));
        assert_eq!(stock.work_phase_building_resources_gained(), 2);
        let other = &game.public.players[0].supply;
        assert_eq!((other.grain, other.wood, other.clay), (0, 0, 0));
        assert!(game.pending.is_none());
    }

    #[test]
    fn boundary_trigger_keeps_the_site_and_owns_its_snapshot() {
        for site in [
            EventKind::RoundStart,
            EventKind::WorkPhaseStart,
            EventKind::WorkPhaseEnd,
        ] {
            let mut used = BTreeSet::from([Space::Forest]);
            let mut revealed = vec![RoundCard::Fencing];
            let trigger = boundary_trigger(site, &used, &revealed);
            used.clear();
            revealed.clear();
            assert_eq!(trigger.site, site);
            assert_eq!(trigger.event_kind, site);
            assert_eq!(trigger.used_spaces, BTreeSet::from([Space::Forest]));
            assert_eq!(trigger.revealed_round_cards, vec![RoundCard::Fencing]);
            assert!(trigger.space.is_none());
            assert!(trigger.improvement.is_none());
            assert!(!trigger.baked);
            assert!(trigger.previous_player.is_none());
            assert!(!trigger.c066_take_food_instead);
            assert!(trigger.sow_detail.is_none());
            assert!(trigger.worker_gain.is_none());
            assert!(!trigger.all_accumulated_animals_accommodated);
            assert!(!trigger.worker_is_last);
        }
    }
}

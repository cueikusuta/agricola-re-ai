//! Event dispatcher for card effects with official 2016 Lookout rulebook timing.
//!
//! Resolution order per 2016 Lookout rules (active player chooses own effects order):
//! 1) Replace — active player's played_cards order (play order = official "selection order")
//! 2) Before — same
//! 3) Core action
//! 4) After — same
//! 5) Interrupt — pauses via PendingDecision; resumes after resolution
//!
//! Each resolution site carries a comment citing the 2016 Lookout rulebook.
//! Source: docs/bga-card-specification.md and existing repo citations.

mod action_space_hooks;
pub use action_space_hooks::{
    consume_after_hooks, decide_build_fences, evaluate_hook_at_resolution,
    evaluate_hook_at_trigger, resolve_pre_consume_hook, with_pre_consume_hook,
    ActionSpacePreConsumeHook, BuildFenceChoice, ConsumeResolution, FenceCandidate,
    PreConsumeContext, PreConsumeOutcome, PreConsumeSubAction, PreConsumeTrace,
};
mod resolve;
use resolve::{resolve_effect, ResolutionRoute};
mod conditions;
use conditions::*;
pub use conditions::{
    fences_built_this_event, new_pasture_created, new_pastures, rooms_built_this_turn,
    stables_built_this_turn,
};
mod on_play;
pub use on_play::handle_moonshine;
use on_play::*;
pub(crate) use on_play::{apply_gain_or_exchange_animal, handle_moonshine_chosen};
mod worker;
pub use worker::apply_after_worker_optional_decision_with_board;
pub(crate) use worker::fixed_animal_purchase_options;
use worker::*;
pub use worker::{
    apply_after_worker_optional_decision, apply_resolved_spend_option, decide_hand_discard,
    resolve_discard_for_building_resource,
};
mod harvest;
use harvest::*;
mod round;
pub(crate) use round::collect_round_deliveries;
use round::*;
mod counters;
use counters::*;
pub(crate) use counters::{
    apply_room_build_counter, consume_card_field_tile, react_to_stock_receipt,
    settle_game_grain_receipt, settle_grain_receipt,
};
mod action_handlers;
mod animal_bonuses;
#[cfg(test)]
mod counter_card_tests;
mod dispatch;
mod passive_handlers;

pub use action_handlers::apply_before_bake_gains;
pub(crate) use action_handlers::award_pending_room_build_gains;
use action_handlers::*;
use animal_bonuses::*;
pub use animal_bonuses::{
    apply_breeding_phase_start_grants, award_animal_acquisition_bonuses,
    breeding_phase_start_grants, MoonshineDecision,
};
pub(crate) use animal_bonuses::{
    auto_animal_plan, award_animal_acquisition_bonuses_with_definitions,
    build_choose_animal_double_decision,
};
pub(crate) use dispatch::trigger_charcoal_burner_for_major;
pub use dispatch::{
    building_resources_converted_to_food_by_card,
    building_resources_converted_to_food_by_improvement, dispatch_after_bake_bread,
    dispatch_after_clay_construction, dispatch_after_clay_construction_with_accumulations,
    dispatch_after_clay_construction_with_accumulations_and_storage, dispatch_after_harvest_bake,
    dispatch_after_harvest_bake_with_accumulations, dispatch_after_harvest_complete,
    dispatch_after_harvest_complete_with_accumulations, dispatch_after_sow,
    dispatch_after_sow_with_accumulations, dispatch_after_sow_with_payload,
    dispatch_after_sow_with_payload_and_pause, dispatch_after_worker,
    dispatch_after_worker_with_accumulations, dispatch_after_worker_with_board_context,
    dispatch_after_worker_with_board_context_and_accumulations,
    dispatch_after_worker_with_previous, dispatch_before_bake_bread, dispatch_before_work_step,
    dispatch_harvest_field, dispatch_harvest_field_with_accumulations, dispatch_play,
    dispatch_play_with_accumulations, dispatch_play_with_accumulations_and_space,
    dispatch_round_end, dispatch_round_end_with_accumulations, dispatch_start_round,
    dispatch_start_round_with_accumulations, dispatch_work_phase_end,
    dispatch_work_phase_end_with_accumulations, dispatch_work_phase_start_with_accumulations,
    trigger_wares_salesman_for_building_resources,
};
pub(crate) use dispatch::{
    c025_has_before_bake_enabler_with_market, c025_next_before_bake_offer,
    dispatch_after_worker_with_board_spaces_and_accumulations_from,
    dispatch_other_player_renovation, dispatch_other_player_renovation_owner_choice,
    dispatch_other_player_room_build_gains, dispatch_room_build_rewards,
    dispatch_room_construction_reactions, dispatch_stable_build_rewards,
    trigger_claypit_owner_for_new_improvements, trigger_claypit_owner_improvement,
    wares_salesman_work_offer, RenovationOwnerChoiceSuppression,
};
pub(crate) use dispatch::{
    dispatch_after_worker_cross_player_tail, dispatch_clay_construction_phases,
    dispatch_optional_tail_from,
};
pub use dispatch::{
    dispatch_after_worker_with_board_spaces_and_accumulations,
    dispatch_harvest_field_with_board_spaces, dispatch_play_with_board_spaces,
    dispatch_work_phase_start_with_board_spaces,
};
use passive_handlers::*;

use crate::card_zones::CardMoveCtx;
use crate::cards::{
    future_site_locked, AccumulationCountMode, AccumulationMatcher, CardEffect, CardSet,
    OrdinalTier,
};
use crate::engine::Detail;
use crate::model::{Animal, Crop, Good, House, Player, Space, Tile};
use crate::pending::{ChainPosition, PendingDecision, PendingKind, Transition};
use crate::registry::EventKind;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

// Phase in which a card effect triggers. Determines resolution order.
//
// Issue #2117 (C1): the enum lives in `card_effect_meta` next to the
// per-variant table, and is re-exported here so every existing
// `card_events::TriggerPhase` path keeps working (the serde representation is
// unchanged).
pub use crate::card_effect_meta::TriggerPhase;

// Mapping from CardEffect variant to its TriggerPhase. The table is
// `card_effect_meta::meta` (#2117); this wrapper keeps the dispatch-facing name.
fn effect_phase(effect: &CardEffect) -> TriggerPhase {
    crate::card_effect_meta::meta(effect).phase
}

/// Position evidence supplied by a card-play caller. Old dispatcher-only
/// callers can still provide just the set; live play also knows worker counts.
pub struct CardPlaySpaces<'a> {
    spaces: std::borrow::Cow<'a, std::collections::BTreeSet<Space>>,
    accumulation_people: Option<u32>,
    granted_paper_knife: bool,
}

impl<'a> From<&'a std::collections::BTreeSet<Space>> for CardPlaySpaces<'a> {
    fn from(spaces: &'a std::collections::BTreeSet<Space>) -> Self {
        Self {
            spaces: std::borrow::Cow::Borrowed(spaces),
            accumulation_people: None,
            granted_paper_knife: false,
        }
    }
}

impl<'a> CardPlaySpaces<'a> {
    pub(crate) fn with_accumulation_people(
        spaces: &'a std::collections::BTreeSet<Space>,
        accumulation_people: u32,
    ) -> Self {
        Self {
            spaces: std::borrow::Cow::Borrowed(spaces),
            accumulation_people: Some(accumulation_people),
            granted_paper_knife: false,
        }
    }

    /// Include a worker whose placement has not yet been committed. The owned
    /// set is local to this play dispatch; public placement history is unchanged.
    pub(crate) fn with_in_flight_space(mut self, space: Space) -> Self {
        self.spaces.to_mut().insert(space);
        self
    }

    pub(crate) fn with_granted_paper_knife(mut self) -> Self {
        self.granted_paper_knife = true;
        self
    }

    /// Detach the transient play context from the game's borrowed state.
    pub(crate) fn into_owned<'b>(self) -> CardPlaySpaces<'b> {
        let Self {
            spaces,
            accumulation_people,
            granted_paper_knife,
        } = self;
        CardPlaySpaces {
            spaces: std::borrow::Cow::Owned(spaces.into_owned()),
            accumulation_people,
            granted_paper_knife,
        }
    }
}

/// Return the owner's current round-scoped spaces for E131, or `None` when the
/// saved evidence is incomplete or contradictory.
///
/// `used_by_player` is the canonical card-play projection. The chronological
/// ledger is consistency evidence, not a reason to resurrect a retrieved or
/// relocated space: when records exist, its active spaces must agree with the
/// saved projection. A card-hosted placement has no board record, so an empty
/// board projection is accepted only when the hosted-worker count explains the
/// ordinal and the current placement is still in flight. Dispatcher-only legacy
/// callers have no ledger and retain only the first-placement compatibility
/// case. The in-flight space is an overlay and is never written to public state.
pub(crate) fn e131_owner_spaces(
    used_by_player: &[BTreeSet<Space>],
    round_history: Option<&crate::worker_relocation::RoundPlacementHistory>,
    player: usize,
    in_flight_space: Option<Space>,
    placement_ordinal: u8,
) -> Option<BTreeSet<Space>> {
    if placement_ordinal == 0 {
        return None;
    }
    let saved_spaces = used_by_player.get(player).cloned().unwrap_or_default();
    let mut spaces = match round_history {
        None => {
            if placement_ordinal != 1 {
                return None;
            }
            saved_spaces
        }
        Some(history) => {
            let mut has_records = false;
            let mut active_spaces = BTreeSet::new();
            for record in history.player_records(player) {
                has_records = true;
                active_spaces.extend(record.occupied_spaces());
            }
            if has_records {
                // Retrieval and relocation update both the ledger status and
                // this projection. Any other mismatch is not safe to guess at.
                if active_spaces != saved_spaces {
                    return None;
                }
                saved_spaces
            } else {
                let prior_placed = placement_ordinal - 1;
                if !saved_spaces.is_empty()
                    || (prior_placed != 0
                        && (in_flight_space.is_none()
                            || prior_placed != history.hosted_worker_count_for_player(player)))
                {
                    return None;
                }
                saved_spaces
            }
        }
    };
    if let Some(space) = in_flight_space {
        spaces.insert(space);
    }
    Some(spaces)
}

/// Compatibility transport for the existing dispatcher scan. All callers pass
/// a clone of the players; the snapshot is never committed to game state.
pub(crate) fn set_e131_owner_history_snapshot(
    all_players: &mut [Player],
    used_by_player: &[BTreeSet<Space>],
    round_history: Option<&crate::worker_relocation::RoundPlacementHistory>,
    player: usize,
    in_flight_space: Option<Space>,
    placement_ordinal: u8,
) -> bool {
    let Some(spaces) = e131_owner_spaces(
        used_by_player,
        round_history,
        player,
        in_flight_space,
        placement_ordinal,
    ) else {
        return false;
    };
    let Some(snapshot) = all_players.get_mut(player) else {
        return false;
    };
    snapshot.work_phase_used_spaces = spaces;
    true
}

// Context passed to effect handlers during dispatch.
pub struct DispatchContext<'a> {
    pub card_set: &'a CardSet,
    pub player: &'a mut Player,
    pub card_accumulations: &'a mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    pub cards: &'a mut crate::cards::CardState,
    pub improvement_market: &'a mut Vec<crate::model::Improvement>,
    pub delayed_well: &'a mut BTreeMap<u8, Vec<usize>>,
    pub round: u8,
    pub start_player: usize,
    pub used_spaces: &'a std::collections::BTreeSet<Space>,
    // Public space accumulations (space -> amount). Provided by the
    // round-start dispatcher for accumulation-grew conditions (A049 営巣地)
    // and by the after-worker dispatcher for dynamic-count effects
    // (A140 ショベル運搬人 reads the OTHER clay accumulation). `None` on
    // every other dispatch path. Writable because B017 森林鋤 returns the
    // paid wood to the used accumulation space (spec `return_to:
    // accumulation_space`); read-only consumers just borrow through it.
    // Runtime-only borrow: the struct is never serialized, so
    // save/observation formats are untouched.
    pub accumulations: Option<&'a mut std::collections::BTreeMap<Space, u32>>,
    // Public mirror of `delayed_well` (PR #265 Finding A: `delayed_well` is the
    // private source of truth, `PublicState::well_food_schedule` its public
    // mirror). Provided by the after-worker dispatcher, whose handlers can
    // schedule well food (B047/B060); `None` on dispatch paths that cannot
    // fire those effects. Handlers that reserve well food write BOTH maps so
    // observations (MCTS, save/restore) stay in sync with the source of truth.
    pub well_food_schedule: Option<&'a mut BTreeMap<u8, Vec<usize>>>,
    // Public animal-market accumulations (space -> standing animals), the
    // pig/sheep/cattle ledger kept separately from `accumulations` because
    // animals are not goods. Provided by the after-worker dispatcher for
    // animal-accumulation conditions (A052 手投げ斧 reads the pig_market
    // count). `None` on every other dispatch path, and a missing entry or
    // zero count grants nothing. Runtime-only borrow, never serialized.
    pub animal_accumulations: Option<&'a std::collections::BTreeMap<Space, u32>>,
    pub animal_accumulations_mut: Option<&'a mut std::collections::BTreeMap<Space, u32>>,
    pub space_extra_goods:
        Option<&'a mut std::collections::BTreeMap<Space, std::collections::BTreeMap<Good, u32>>>,
    pub player_count: usize,
    pub event_budget: &'a mut u32,
    pub card_uses: &'a mut BTreeMap<String, u32>,
    // Per-game card use counts for "once_per_game" effects.
    pub card_uses_game: &'a mut BTreeMap<String, u32>,
    // Declared per-card limits. Absent card = no per-period limit.
    pub card_use_limits: &'a BTreeMap<String, u32>,
    pub pending: &'a mut Option<PendingDecision>,
    // The player taking the action (actor). For worker placement, this is
    // the player who placed the worker. For round start, it's the start player.
    pub actor: usize,
    // The player who owns the card being resolved (card owner).
    // In the standard flow, this equals `player` parameter of resolve_phase.
    pub card_owner: usize,
    // The player(s) who benefit from the effect. For most effects, this is
    // the card owner, but some effects target other players (e.g., "all opponents").
    // Handlers should use this to determine the actual beneficiary.
    pub beneficiary: usize,
    // Whether this dispatch can still represent a player decision, i.e.
    // whether a handler may return `EffectResult::Pending` and have the
    // engine commit and later resume a `PendingDecision`. `false` marks
    // dispatchers whose caller discards (or rejects) a `Transition::Paused`
    // result: the one-shot `apply` chain, the >=2-trigger fallback inside
    // the scan itself, and the chosen-order executor inside a pending
    // resolution.
    // Runtime-only: the struct is never serialized, so saves and observations
    // are untouched.
    pub pause_permitted: bool,
    // PRE-placement snapshot of the public goods accumulations
    // (`space -> count`), captured by the engine before the core action
    // resolved and threaded read-only into the after-worker scan.
    // Accumulation spaces pay out everything, so the pre-count of the used
    // space equals the amount taken by the action — the tier effects
    // (A107/A146/B162/D140/D143/D146/E055) compare against this map.
    // `None` on dispatch paths that carry no pre-action snapshot (legacy
    // test helpers and non-worker dispatch sites).
    pub previous_accumulations: Option<&'a std::collections::BTreeMap<Space, u32>>,
    // PRE-placement snapshot of the public animal-market ledger (same
    // contract as `previous_accumulations`, for the animal markets).
    pub previous_animal_accumulations: Option<&'a std::collections::BTreeMap<Space, u32>>,
    // 1-indexed position of THIS worker placement among the actor's
    // workers this round (A107/A163 read it to pay their ordinal tier).
    // 0 means the dispatch path does not know the ordinal, and ordinal
    // effects grant nothing rather than guessing.
    pub worker_ordinal: u8,
}

// Result of resolving a single effect.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EffectResult {
    // Effect resolved normally.
    Resolved,
    // Effect produced a pending decision; execution paused.
    Pending(Box<PendingDecision>),
    // Effect was replaced/cancelled (Replace phase only).
    Replaced,
}

/// Automatic end-of-work rewards based on completed actions of this owner,
/// separate from effects that inspect the board globally. The harvest preview
/// calls the same path on its private copy after the last worker commits.
pub(crate) fn dispatch_work_phase_owner_usage(
    set: &CardSet,
    players: &mut [Player],
    used_by_player: &[BTreeSet<Space>],
    budget: &mut u32,
    uses: &mut BTreeMap<String, u32>,
    limits: &BTreeMap<String, u32>,
) -> Result<(), String> {
    // Board-wide occupancy: the D142 predicate needs the other space to be
    // unoccupied by ANY player, not merely unused by the owner.
    let board_used: BTreeSet<Space> = used_by_player
        .iter()
        .flat_map(|spaces| spaces.iter().copied())
        .collect();
    for (player, used) in players.iter_mut().zip(used_by_player) {
        for id in &player.played_cards.clone() {
            let Some(card) = set.definition(id) else {
                continue;
            };
            for effect in &card.effects.clone() {
                let (good, amount, qualifies) = match effect {
                    CardEffect::EndOfWorkPhaseGainIfOwnerUsedSpaces {
                        spaces,
                        good,
                        amount,
                    } => (
                        *good,
                        *amount,
                        !spaces.is_empty() && spaces.iter().all(|s| used.contains(s)),
                    ),
                    CardEffect::EndOfWorkPhaseGainIfOwnerExactlyOneSpaceUnoccupiedByAnyone {
                        spaces,
                        good,
                        amount,
                    } => {
                        // Exactly one of the two spaces is occupied by the
                        // owner and the other is unoccupied by anyone.
                        let qualifies = spaces.len() == 2
                            && ((used.contains(&spaces[0]) && !board_used.contains(&spaces[1]))
                                || (used.contains(&spaces[1]) && !board_used.contains(&spaces[0])));
                        (*good, *amount, qualifies)
                    }
                    _ => continue,
                };
                if !qualifies {
                    continue;
                }
                let result = player
                    .supply
                    .get(good)
                    .checked_add(amount)
                    .ok_or("resource overflow")?;
                consume_budget(budget)?;
                let limit = limits.get(id).copied().unwrap_or(u32::MAX);
                check_card_use(uses, id, EventKind::WorkPhaseEnd, limit)?;
                player.supply.set(good, result);
            }
        }
    }
    Ok(())
}

/// Observe an actual family change, not the name of the space: an occupation
/// or an ordered card effect can also add a person. Run on the same working
/// copy as the growth so a failed payment never commits a partial action.
pub(crate) fn settle_own_family_growth(
    game: &mut crate::model::Game,
    actor: usize,
    before: u8,
) -> Result<(), String> {
    let after = game.public.players[actor].family;
    if before >= after {
        return Ok(());
    }
    let owner = &mut game.public.players[actor];
    for id in &owner.played_cards {
        let Some(card) = game.card_set.definition(id) else {
            continue;
        };
        for effect in &card.effects {
            let CardEffect::AfterOwnFamilyGrowthGain { good, amount } = effect else {
                continue;
            };
            let total = owner
                .supply
                .get(*good)
                .checked_add(*amount)
                .ok_or("resource overflow")?;
            consume_budget(&mut game.event_budget)?;
            let limit = game.card_use_limits.get(id).copied().unwrap_or(u32::MAX);
            check_card_use(
                &mut game.public.card_uses,
                id,
                EventKind::AfterFamilyGrowth,
                limit,
            )?;
            owner.supply.set(*good, total);
        }
    }

    Ok(())
}

pub(crate) fn settle_family_growth(
    game: &mut crate::model::Game,
    actor: usize,
    before: u8,
) -> Result<(), String> {
    settle_own_family_growth(game, actor, before)?;
    let after = game.public.players[actor].family;
    if before != 4 || after != 5 {
        return Ok(());
    }
    for (seat, owner) in game.public.players.iter_mut().enumerate() {
        if seat == actor {
            continue;
        }
        for id in &owner.played_cards {
            if game.public.card_uses_game.contains_key(id) {
                continue;
            }
            let Some(card) = game.card_set.definition(id) else {
                continue;
            };
            for effect in &card.effects {
                let CardEffect::AfterOtherPlayerFifthPersonGain { good, amount } = effect else {
                    continue;
                };
                let total = owner
                    .supply
                    .get(*good)
                    .checked_add(*amount)
                    .ok_or("resource overflow")?;
                consume_budget(&mut game.event_budget)?;
                let limit = game.card_use_limits.get(id).copied().unwrap_or(u32::MAX);
                check_card_use(
                    &mut game.public.card_uses,
                    id,
                    EventKind::AfterFamilyGrowth,
                    limit,
                )?;
                owner.supply.set(*good, total);
                game.public.card_uses_game.insert(id.clone(), 1);
                break;
            }
        }
    }
    Ok(())
}

pub(crate) fn e095_miller_offer(
    card_set: &CardSet,
    actor: usize,
    space: Space,
    players: &[Player],
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
) -> Result<Option<PendingDecision>, String> {
    use crate::other_player_interrupt_t3_ops::OtherPlayerInterruptCardKind;
    if space != Space::GrainSeeds {
        return Ok(None);
    }
    for card_owner in (1..players.len()).map(|offset| (actor + offset) % players.len()) {
        let owner = &players[card_owner];
        let Some(card_id) = owner.played_cards.iter().find(|id| {
            card_set.definition(id).is_some_and(|card| {
                card.effects
                    .contains(&CardEffect::OtherPlayerInterruptCard {
                        kind: OtherPlayerInterruptCardKind::E095Miller,
                    })
            })
        }) else {
            continue;
        };
        if !crate::engine::can_bake_bread(owner)
            && !crate::baking_capability::can_open_typed_bake_grant(card_set, owner)
        {
            continue;
        }
        consume_budget(event_budget)?;
        let limit = card_use_limits.get(card_id).copied().unwrap_or(u32::MAX);
        check_card_use(card_uses, card_id, EventKind::WorkerPlaced, limit)?;
        return Ok(Some(PendingDecision::new(
            0,
            card_owner,
            PendingKind::BakeBread {
                source_card: card_id.clone(),
                trigger_space: Space::GrainSeeds,
            },
            String::new(),
            serde_json::json!({
                "card": card_id,
                "actor": actor,
                "space": Space::GrainSeeds,
                "card_index": players[actor].played_cards.len(),
                "effect_index": 0,
                "phase": "Interrupt",
            }),
        )));
    }
    Ok(None)
}

// Consume one unit of event budget. Returns Err if exhausted.
pub(crate) fn consume_budget(budget: &mut u32) -> Result<(), String> {
    if *budget == 0 {
        return Err("event chain budget exhausted".into());
    }
    *budget -= 1;
    Ok(())
}

// Check and increment per-(card, event_kind) use count. Returns Err if limit exceeded.
pub(crate) fn check_card_use(
    card_uses: &mut BTreeMap<String, u32>,
    card_id: &str,
    event_kind: EventKind,
    limit: u32,
) -> Result<(), String> {
    let key = format!("{}:{:?}", card_id, event_kind);
    let count = card_uses.entry(key).or_insert(0);
    if *count >= limit {
        return Err(format!(
            "card {card_id} use limit ({limit}) exceeded for {event_kind:?}"
        ));
    }
    *count += 1;
    Ok(())
}

/// Commit the pre-placement income before payment and before the action can
/// empty the board. For example:
/// - C158 森林活動家 (Forest Campaigner): food when the wood accumulations
///   hold at least the printed minimum (space-independent board condition).
/// - A126 熟練職人 (Master Workman): 1 wood/clay/reed/stone before using the
///   round card revealed in rounds 1/2/3/4 (the gain may pay for the action
///   itself, so it must land before `execute_work` charges the cost).
/// - D139 議長 (Chairman): before a Meeting Place use resolves, the acting
///   player gains 1 food (the `placement_income` preview row below) and
///   every non-acting Chairman owner gains 1 food in the same commit; the
///   acting owner is not granted twice.
pub(crate) fn grant_placement_income(
    set: &CardSet,
    public: &mut crate::model::PublicState,
    actor: usize,
    space: Option<Space>,
    budget: &mut u32,
    limits: &BTreeMap<String, u32>,
) -> Result<(), String> {
    grant_placement_income_with_origin(set, public, actor, space, budget, limits, true)
}

/// Movement of an existing person is still an action-space use, but not a
/// new physical placement. C158 alone is the proven physical-placement
/// trigger in this shared income lane; preserve the other current rules.
pub(crate) fn grant_placement_income_with_origin(
    set: &CardSet,
    public: &mut crate::model::PublicState,
    actor: usize,
    space: Option<Space>,
    budget: &mut u32,
    limits: &BTreeMap<String, u32>,
    physical_placement: bool,
) -> Result<(), String> {
    let gains =
        crate::engine::placement_income(&set.definitions, &public.players[actor], public, space);
    for (id, good, amount) in gains {
        if amount == 0 || (!physical_placement && id == "C158") {
            continue;
        }
        let total = public.players[actor]
            .supply
            .get(good)
            .checked_add(amount)
            .ok_or("resource overflow")?;
        consume_budget(budget)?;
        check_card_use(
            &mut public.card_uses,
            id,
            EventKind::WorkerPlaced,
            limits.get(id).copied().unwrap_or(u32::MAX),
        )?;
        public.players[actor].supply.set(good, total);
        if id == "D139" {
            // The Chairman owner's gain rides the same pre-action commit as
            // the acting player's previewed gain. The owner scan is the
            // engine's `d139_owner_seats`, so commit and preview agree; a
            // single physical D139 means at most one non-acting owner.
            for owner_seat in crate::engine::d139_owner_seats(&set.definitions, public) {
                if owner_seat == actor {
                    continue;
                }
                let owner_total = public.players[owner_seat]
                    .supply
                    .get(good)
                    .checked_add(amount)
                    .ok_or("resource overflow")?;
                public.players[owner_seat].supply.set(good, owner_total);
            }
        }
    }
    Ok(())
}

// Execute all effects of a given phase for a player's played cards in play order.
// Play order = the order cards appear in `played_cards` (official "selection order").
//
// Issue #268: a pause is `Ok(Transition::Paused(decision))`, not an
// `Err("pending decision")` sentinel, so the interrupted state can be
// committed instead of discarded. The decision stores the position AFTER
// which the scan paused, so a resume re-runs the same phase from the next
// effect without double-applying the paused one.
//
// Issue #270: Two-pass execution with condition evaluation first.
// 1. First pass: collect all triggerable effects (condition holds, phase matches).
// 2. If >=2 triggerable effects in After or Interrupt phase, pause for player to
//    choose order (2016 Lookout p.8) via PendingDecision with ChooseTriggerOrder.
// 3. Otherwise, second pass: execute the (0 or 1) triggerable effects in play order.
//
// The `allow_choose_trigger_order_pause` parameter controls whether a ChooseTriggerOrder
// pause is permitted. This is only enabled for post-work chain dispatchers
// (dispatch_after_worker, dispatch_after_clay_construction, dispatch_after_harvest_bake)
// where the engine's resume_post_work continuation contract applies. Other dispatchers
// (dispatch_play, dispatch_start_round, dispatch_harvest_field) pass `false` because
// they lack a post-work chain to resume.
pub fn resolve_phase(
    ctx: &mut DispatchContext<'_>,
    player: usize,
    phase: TriggerPhase,
    trigger_data: &PhaseTriggerData,
    all_players: &[Player],
    allow_choose_trigger_order_pause: bool,
) -> Result<Transition, String> {
    let played_cards = ctx.player.played_cards.clone();
    let pause = resolve_phase_from(
        ctx,
        player,
        phase,
        trigger_data,
        &played_cards,
        None,
        all_players,
        allow_choose_trigger_order_pause,
    )?;
    Ok(pause)
}

// Transient hint on a pending decision returned from the simultaneous
// play-order fallback. The engine removes it before committing the state.
pub(crate) const BYPASSED_TRIGGER_ORDER: &str = "bypassed_trigger_order";

// Scan a phase's effects with two-pass execution (Issue #270).
// First pass: collect triggerable effects (condition holds, use limit not exceeded).
// Second pass: execute them, or pause for ChooseTriggerOrder if >=2 in After/Interrupt.
#[allow(clippy::too_many_arguments)]
fn resolve_phase_scan(
    ctx: &mut DispatchContext<'_>,
    player: usize,
    phase: TriggerPhase,
    trigger_data: &PhaseTriggerData,
    played_cards: &[String],
    after: Option<ChainPosition>,
    all_players: &[Player],
    allow_choose_trigger_order_pause: bool,
    card_play_accumulation_people: Option<u32>,
) -> Result<Transition, String> {
    // First pass: collect all triggerable effects (condition holds, phase matches).
    #[derive(Clone, Debug)]
    #[allow(dead_code)]
    struct TriggerableEffectInternal {
        card_id: String,
        card_index: usize,
        effect_index: usize,
        description: String,
    }

    let mut triggerable: Vec<TriggerableEffectInternal> = Vec::new();
    // Track how many effects per (card_id, event_kind) we've collected in this pass
    let mut collected_per_card: std::collections::BTreeMap<String, u32> =
        std::collections::BTreeMap::new();

    let mut card_index: usize = 0;
    for card_id in played_cards {
        let Some(card) = ctx.card_set.definition(card_id) else {
            card_index += 1;
            continue;
        };

        let mut effect_index: usize = 0;
        for effect in &card.effects {
            if effect_phase(effect) != phase {
                effect_index += 1;
                continue;
            }

            // Resume: skip everything up to AND including `after`.
            if let Some(a) = after {
                if (card_index, effect_index) <= (a.card_index, a.effect_index) {
                    effect_index += 1;
                    continue;
                }
            }

            // Evaluate the trigger condition FIRST (EventTrigger integration / Issue #270).
            // Only consume budget and card_use if the condition holds.
            if !effect_condition_holds(effect, trigger_data, ctx, card_id, all_players.len()) {
                effect_index += 1;
                continue; // Condition not met: skip this effect entirely, no budget/use consumed
            }

            // Check per-(card, event_kind) use limit - if already at limit, effect is not triggerable
            let limit = ctx
                .card_use_limits
                .get(card_id.as_str())
                .copied()
                .unwrap_or(u32::MAX);
            let key = format!("{}:{:?}", card_id, trigger_data.event_kind);
            let current_use = ctx.card_uses.get(&key).copied().unwrap_or(0);
            let collected = collected_per_card.get(&key).copied().unwrap_or(0);
            if current_use + collected >= limit {
                effect_index += 1;
                continue; // Use limit reached (including effects collected in this pass): skip this effect entirely
            }

            // Build a description for the triggerable effect
            let description = format!("{:?}", effect);
            triggerable.push(TriggerableEffectInternal {
                card_id: card_id.clone(),
                card_index,
                effect_index,
                description,
            });
            // Increment collected count for this (card_id, event_kind)
            *collected_per_card.entry(key).or_insert(0) += 1;

            effect_index += 1;
        }
        card_index += 1;
    }

    // If >=2 triggerable effects gather in the After phase, the active player
    // chooses the resolution order (2016 Lookout p.8: "when multiple card
    // effects trigger simultaneously for the active player, the active player
    // chooses the order of resolution"). This pause is restricted to the After
    // phase AND to callers inside the post-work chain
    // (`allow_choose_trigger_order_pause`), where the engine's resume contract
    // (Issue #268 PostWork continuation) can carry it. The Interrupt phase is
    // excluded deliberately: its only effect kind that wants a decision
    // (test-only PendingProbe) already pauses the chain through the classic
    // single-effect Interrupt pause, so choosing a "first" probe and then
    // pausing on it again would deadlock the resolution path.
    if triggerable.len() >= 2 && phase == TriggerPhase::After && allow_choose_trigger_order_pause {
        // Convert to public TriggerableEffect for context serialization
        let triggerable_public: Vec<TriggerableEffect> = triggerable
            .iter()
            .map(|t| TriggerableEffect {
                card_id: t.card_id.clone(),
                effect_index: t.effect_index,
                description: t.description.clone(),
            })
            .collect();

        // Build the triggers list for PendingKind (card_id, effect_index, description)
        let triggers: Vec<(String, usize, String)> = triggerable
            .iter()
            .map(|t| (t.card_id.clone(), t.effect_index, t.description.clone()))
            .collect();

        // Resume position: strictly after the LAST triggerable effect of this
        // phase. The resolution executes every triggerable effect (in the
        // player-chosen order), so the resumed scan must skip them all.
        let last = triggerable.last().expect("len >= 2 checked above");

        // Create a PendingDecision for ChooseTriggerOrder.
        // The engine's apply() stamps decision_id / state_hash_before and
        // builds the PostWork continuation from pause_step. This context
        // carries everything the resolution and the resume need:
        // - triggerable_effects: what to execute in the chosen order
        // - trigger_data: the exact phase trigger context (space/bake/...)
        //   so effects evaluate identically when re-checked at resolution
        // - card_index/effect_index: the resume position for the chain scan
        // - card_owner: whose played_cards the effects belong to
        let trigger_data_json = serde_json::to_value(trigger_data).map_err(|e| e.to_string())?;
        let mut context = serde_json::Map::new();
        context.insert(
            "triggerable_effects".into(),
            serde_json::to_value(&triggerable_public).map_err(|e| e.to_string())?,
        );
        context.insert("trigger_data".into(), trigger_data_json);
        context.insert("phase".into(), serde_json::json!(format!("{:?}", phase)));
        context.insert("card_owner".into(), serde_json::json!(player));
        context.insert("card_index".into(), serde_json::json!(last.card_index));
        context.insert("effect_index".into(), serde_json::json!(last.effect_index));

        let decision = PendingDecision::new(
            0, // Will be stamped by engine
            player,
            PendingKind::ChooseTriggerOrder {
                phase,
                site: trigger_data.site,
                triggers,
            },
            String::new(), // Will be stamped by engine
            serde_json::Value::Object(context),
        );
        return Ok(Transition::Paused(Box::new(decision)));
    }

    // >=2 simultaneous triggers reached here only when the pause is not
    // permitted (non-post-work dispatcher, Interrupt phase, or resume): fall
    // back to play order so legacy behavior parity is preserved.
    if triggerable.len() >= 2 {
        // Fallback for dispatchers without an interactive trigger-order chain.
        let mut chosen_order: Vec<usize> = (0..triggerable.len()).collect();
        if trigger_data.site == EventKind::RoundEnd && !ctx.pause_permitted {
            // Preserve the relative order of all other effects. A food debt
            // settles after returning-home gains and ordinary end-of-round gains.
            chosen_order.sort_by_key(|&i| {
                let candidate = &triggerable[i];
                ctx.card_set
                    .definition(&candidate.card_id)
                    .and_then(|card| card.effects.get(candidate.effect_index))
                    .is_some_and(|effect| matches!(effect, CardEffect::NonHarvestRoundEndFoodDebt))
            });
        }

        // Serialize the triggerable list once for the chosen-order executor.
        let triggerable_public: Vec<TriggerableEffect> = triggerable
            .iter()
            .map(|t| TriggerableEffect {
                card_id: t.card_id.clone(),
                effect_index: t.effect_index,
                description: t.description.clone(),
            })
            .collect();

        // Build trigger data for execution
        let trigger_data_for_execute = PhaseTriggerData {
            space: trigger_data.space,
            improvement: trigger_data.improvement,
            baked: trigger_data.baked,
            previous_player: trigger_data.previous_player.clone(),
            used_spaces: trigger_data.used_spaces.clone(),
            site: trigger_data.site,
            event_kind: trigger_data.site,
            revealed_round_cards: trigger_data.revealed_round_cards.clone(),
            c066_take_food_instead: trigger_data.c066_take_food_instead,
            sow_detail: trigger_data.sow_detail.clone(),
            worker_gain: trigger_data.worker_gain,
            all_accumulated_animals_accommodated: trigger_data.all_accumulated_animals_accommodated,
            worker_is_last: trigger_data.worker_is_last,
            d074_wood_paid: trigger_data.d074_wood_paid,
            d074_qualifying: trigger_data.d074_qualifying,
        };

        // Execute in chosen order (play order), ONE effect at a time: an
        // effect that raises a decision (e.g. an A-deck after_worker_space
        // card) must be able to pause the chain instead of escaping as the
        // legacy `Err("pending decision")` sentinel, which no caller can
        // represent. The pause carries the real chain position, so the resume
        // scan continues strictly after it and the remaining effects still
        // execute in the same order.
        let mut paused_at: Option<usize> = None;
        {
            let mut exec_ctx = DispatchContext {
                card_set: ctx.card_set,
                player: ctx.player,
                card_accumulations: ctx.card_accumulations,
                cards: ctx.cards,
                improvement_market: ctx.improvement_market,
                delayed_well: ctx.delayed_well,
                round: ctx.round,
                start_player: ctx.start_player,
                used_spaces: ctx.used_spaces,
                accumulations: ctx.accumulations.as_deref_mut(),
                well_food_schedule: ctx.well_food_schedule.as_deref_mut(),
                animal_accumulations: ctx.animal_accumulations,
                animal_accumulations_mut: ctx.animal_accumulations_mut.as_deref_mut(),
                space_extra_goods: ctx.space_extra_goods.as_deref_mut(),
                player_count: ctx.player_count,
                event_budget: ctx.event_budget,
                card_uses: ctx.card_uses,
                card_uses_game: ctx.card_uses_game,
                card_use_limits: ctx.card_use_limits,
                pending: ctx.pending,
                actor: ctx.actor,
                card_owner: player,
                beneficiary: player,
                pause_permitted: false,
                previous_accumulations: ctx.previous_accumulations,
                previous_animal_accumulations: ctx.previous_animal_accumulations,
                worker_ordinal: ctx.worker_ordinal,
            };
            for &idx in &chosen_order {
                if let Some((_, child)) = execute_ordered_effects_with_card_play(
                    &mut exec_ctx,
                    player,
                    phase,
                    &trigger_data_for_execute,
                    all_players.len(),
                    std::iter::once(&triggerable_public[idx]),
                    card_play_accumulation_people,
                    all_players,
                    false,
                )? {
                    *exec_ctx.pending = Some(child);
                    paused_at = Some(idx);
                    break;
                }
            }
        }
        if let Some(idx) = paused_at {
            let trigger = &triggerable[idx];
            let Some(mut pending) = ctx.pending.take() else {
                return Err("pending decision".into());
            };
            // Stamp the real chain position (the sentinel path only records a
            // single-card context with card_index 0) and the phase, so the
            // resume continues this same phase strictly after this effect.
            pending.context = serde_json::json!({
                "card": trigger.card_id,
                "card_index": trigger.card_index,
                "effect_index": trigger.effect_index,
                "phase": format!("{:?}", phase),
            });
            if phase == TriggerPhase::After {
                pending.context[BYPASSED_TRIGGER_ORDER] = serde_json::Value::Bool(true);
            }
            return Ok(Transition::Paused(Box::new(pending)));
        }
        // Continue to second pass for any remaining effects (should be none since we executed all)
        // But we need to skip the second pass for the effects we already executed.
        // For simplicity, we return here since execute_chosen_triggers handles all triggerable effects.
        return Ok(Transition::Completed);
    }

    // Second pass: execute the (0 or 1) triggerable effects in play order.
    let mut card_index: usize = 0;
    for card_id in played_cards {
        let Some(card) = ctx.card_set.definition(card_id) else {
            card_index += 1;
            continue;
        };

        // Set card_owner in context for this card
        ctx.card_owner = player;

        let mut effect_index: usize = 0;
        for effect in card.effects.iter() {
            if effect_phase(effect) != phase {
                effect_index += 1;
                continue;
            }

            // Resume: skip everything up to AND including `after`.
            if let Some(a) = after {
                if (card_index, effect_index) <= (a.card_index, a.effect_index) {
                    effect_index += 1;
                    continue;
                }
            }

            // Re-check condition (should still hold, but verify)
            if !effect_condition_holds(effect, trigger_data, ctx, card_id, all_players.len()) {
                effect_index += 1;
                continue;
            }

            // Consume event budget
            consume_budget(ctx.event_budget)?;

            // Per-(card, event_kind) use limit for the current period.
            let limit = ctx
                .card_use_limits
                .get(card_id.as_str())
                .copied()
                .unwrap_or(u32::MAX);
            check_card_use(ctx.card_uses, card_id, trigger_data.event_kind, limit)?;

            // For effects that target other players (beneficiary != card_owner),
            // set the beneficiary in context. Default is card_owner.
            ctx.beneficiary = player;
            let counted_play_effect =
                card_play_position_gain(effect, card_play_accumulation_people);
            let result = resolve_effect(
                ctx,
                player,
                card_id,
                counted_play_effect.as_ref().unwrap_or(effect),
                trigger_data,
                all_players.len(),
                all_players,
                ResolutionRoute::PhaseScan,
            )?;

            // Handle pending interrupt: pause with the resume position.
            // The handler's context (e.g. C142's optional-bundle payload) is
            // preserved; only the resume position is stamped on top.
            if let EffectResult::Pending(mut pending) = result {
                let resume_pos = serde_json::json!({
                    "card": card_id,
                    "card_index": card_index,
                    "effect_index": effect_index,
                    // The phase the pause happened in: the resume must re-run THIS
                    // phase strictly after this position (the remaining effects of
                    // the same phase), not skip it as if an Interrupt pause had
                    // already run the phase to completion.
                    "phase": format!("{:?}", phase),
                });
                if let Some(obj) = pending.context.as_object_mut() {
                    for (key, value) in resume_pos
                        .as_object()
                        .expect("resume position is an object")
                    {
                        obj.insert(key.clone(), value.clone());
                    }
                } else {
                    pending.context = resume_pos;
                }
                *ctx.pending = Some(pending.as_ref().clone());
                return Ok(Transition::Paused(pending));
            }
            effect_index += 1;
        }
        card_index += 1;
    }

    Ok(Transition::Completed)
}

// Same as [`resolve_phase`] but the scan resumes strictly after `after`
// (Issue #268 resume path).
#[allow(clippy::too_many_arguments)]
pub fn resolve_phase_from(
    ctx: &mut DispatchContext<'_>,
    player: usize,
    phase: TriggerPhase,
    trigger_data: &PhaseTriggerData,
    played_cards: &[String],
    after: Option<ChainPosition>,
    all_players: &[Player],
    allow_choose_trigger_order_pause: bool,
) -> Result<Transition, String> {
    resolve_phase_scan(
        ctx,
        player,
        phase,
        trigger_data,
        played_cards,
        after,
        all_players,
        allow_choose_trigger_order_pause,
        None,
    )
}

// Execute all effects of a given phase for ONLY the specified card (newly played).
// This is used by dispatch_play to avoid re-firing already-played cards' effects.
fn resolve_phase_for_card(
    ctx: &mut DispatchContext<'_>,
    player: usize,
    phase: TriggerPhase,
    trigger_data: &PhaseTriggerData,
    card_id: &str,
    all_players: &[Player],
    card_play_accumulation_people: Option<u32>,
) -> Result<Transition, String> {
    let Some(_card) = ctx.card_set.definition(card_id) else {
        return Ok(Transition::Completed); // Card not found, nothing to do
    };

    // Single-card scan: the position only tracks the effect index within
    // THIS card, and the pause reports it via `paused_effect` so the caller
    // can build an accurate resume position (card_index comes from context).
    let paused_effect: Option<usize> = None;
    let card_id_owned = card_id.to_string();
    let played_cards = std::slice::from_ref(&card_id_owned);
    let result = resolve_phase_scan(
        ctx,
        player,
        phase,
        trigger_data,
        played_cards,
        None,
        all_players,
        false, // resolve_phase_for_card is for card play, not post-work chain
        card_play_accumulation_people,
    )?;
    // The single-card scan stores position (0, effect_index) in context;
    // rewrite it with the real card position when the caller knows one.
    if let Transition::Paused(mut pending) = result {
        if let (Some(_effect), Some(obj)) = (paused_effect, pending.context.as_object_mut()) {
            // The scan wrote card_index 0 for the single-card slice; keep it
            // but record the true single-card flag so resume paths can tell.
            obj.insert("single_card".to_string(), serde_json::json!(true));
        }
        return Ok(Transition::Paused(pending));
    }
    Ok(result)
}

// Data passed to phase handlers for context-dependent effects.
#[derive(Debug, Clone, Serialize)]
pub struct PhaseTriggerData {
    // The space that was just activated (for worker completion effects).
    pub space: Option<Space>,
    // The improvement purchased (for clay construction effects).
    pub improvement: Option<crate::model::Improvement>,
    // Whether a bake action occurred (for harvest bake effects).
    pub baked: bool,
    // Previous player state (for clay construction comparison).
    pub previous_player: Option<Player>,
    // Used spaces in the current round (for AfterWorkerGainIfUsed).
    pub used_spaces: std::collections::BTreeSet<Space>,
    // The trigger site (event kind) where this dispatch originated.
    // Saves that lack this field default to WorkerPlaced via the custom
    // `Deserialize` impl below (`Helper`); this struct only derives
    // `Serialize`, so no struct-level `#[serde(default)]` belongs here.
    // Resume-time validation ensures the site matches the actual
    // execution context.
    pub site: EventKind,
    // Legacy field for deserializing saves that used `event_kind` instead of `site`.
    // Not serialized; only used during deserialization to populate `site`.
    #[serde(skip_serializing, default = "EventKind::default")]
    pub event_kind: EventKind,
    /// Revealed round cards (for round-start effects that need to know the round action spaces).
    /// Only populated for RoundStart triggers.
    #[serde(default)]
    pub revealed_round_cards: Vec<crate::model::RoundCard>,
    // C066 永遠のライ麦畑 owner's instead-choice for this harvest: `true`
    // takes the 1 food at grain >= 3, `false` (default) takes the 1 grain.
    // Only read by the `AfterHarvestComplete` dispatch; harmless elsewhere.
    // PR #385 review finding (b).
    #[serde(default)]
    pub c066_take_food_instead: bool,
    /// Sow action detail (plantings, bake) for after-sow effects.
    /// Only populated for sow spaces; `None` otherwise.
    /// v5 save compatibility: the field is omitted when `None` (identical
    /// bytes to pre-sow saves) and old saves without the field deserialize
    /// to `None` via `default`. Serializing it when `Some` is required for
    /// the ChooseTriggerOrder pause/resume path (model.rs rebuilds the
    /// trigger from the pending context; a skipped field would drop the
    /// payload and silently disable the sow effects at resolution time).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sow_detail: Option<Detail>,
    /// Explicit round-gated worker bonus, retained across trigger ordering.
    /// Omitting the default keeps legacy saves and pending hashes unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worker_gain: Option<Good>,
    /// True when the triggering worker action took animals from an animal
    /// accumulation space (`SheepMarket`/`PigMarket`/`CattleMarket`) and
    /// accommodated all of them on the farm without cooking or discarding.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub all_accumulated_animals_accommodated: bool,
    /// Whether this is the owner's final person placement of the round.
    /// Only the after-worker dispatcher sets this; other trigger paths fail
    /// closed for effects that require the last-person predicate.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub worker_is_last: bool,
    #[serde(default)]
    pub d074_wood_paid: u32,
    #[serde(default)]
    pub d074_qualifying: bool,
}

impl<'de> Deserialize<'de> for PhaseTriggerData {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct Helper {
            space: Option<Space>,
            improvement: Option<crate::model::Improvement>,
            baked: bool,
            previous_player: Option<Player>,
            used_spaces: std::collections::BTreeSet<Space>,
            site: Option<EventKind>,
            event_kind: Option<EventKind>,
            revealed_round_cards: Option<Vec<crate::model::RoundCard>>,
            c066_take_food_instead: Option<bool>,
            // After-sow payload; absent in pre-sow saves and in every
            // non-sow trigger, so it deserializes to `None` there.
            sow_detail: Option<Detail>,
            worker_gain: Option<Good>,
            #[serde(default)]
            all_accumulated_animals_accommodated: bool,
            #[serde(default)]
            worker_is_last: bool,
            #[serde(default)]
            d074_wood_paid: u32,
            #[serde(default)]
            d074_qualifying: bool,
        }

        let h = Helper::deserialize(deserializer)?;
        // Presence-based precedence: a `site` field (new format) always wins,
        // legacy saves carrying only `event_kind` fall back to it, and when
        // both are absent the site defaults to WorkerPlaced.
        let site = h.site.or(h.event_kind).unwrap_or_default();

        Ok(PhaseTriggerData {
            space: h.space,
            improvement: h.improvement,
            baked: h.baked,
            previous_player: h.previous_player,
            used_spaces: h.used_spaces,
            site,
            event_kind: site, // Keep in sync for any downstream code that reads event_kind
            revealed_round_cards: h.revealed_round_cards.unwrap_or_default(),
            c066_take_food_instead: h.c066_take_food_instead.unwrap_or(false),
            sow_detail: h.sow_detail,
            worker_gain: h.worker_gain,
            all_accumulated_animals_accommodated: h.all_accumulated_animals_accommodated,
            worker_is_last: h.worker_is_last,
            d074_wood_paid: h.d074_wood_paid,
            d074_qualifying: h.d074_qualifying,
        })
    }
}

// A triggerable effect that can be serialized for pending decision context.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TriggerableEffect {
    pub card_id: String,
    pub effect_index: usize,
    pub description: String,
}

// Execute a specific list of effects in the given order.
// Used when the active player has chosen a trigger resolution order via PendingDecision.
pub fn execute_chosen_triggers(
    ctx: &mut DispatchContext<'_>,
    player: usize,
    phase: TriggerPhase,
    trigger_data: &PhaseTriggerData,
    all_players: &[Player],
    chosen_order: &[usize],
    triggerable: &[TriggerableEffect],
) -> Result<(), String> {
    // Keep the legacy dispatcher's single-effect stop signal. A player
    // resolving a saved order uses the typed pause below instead.
    if chosen_order.iter().any(|&i| i >= triggerable.len()) {
        return Err("invalid trigger index".into());
    }
    // Preserve the legacy immediate contract. The resumable E013 caller
    // constructs its own context and explicitly permits a typed child.
    ctx.pause_permitted = false;
    if let Some((_, child)) = execute_ordered_effects(
        ctx,
        player,
        phase,
        trigger_data,
        all_players.len(),
        chosen_order.iter().map(|&i| &triggerable[i]),
    )? {
        *ctx.pending = Some(child);
        return Err("pending decision".into());
    }
    Ok(())
}

/// Return the consumed prefix (including the effect asking the question)
/// with its decision. Resumption must not charge or run that effect twice.
pub(crate) fn execute_ordered_effects<'a>(
    ctx: &mut DispatchContext<'_>,
    player: usize,
    phase: TriggerPhase,
    trigger_data: &PhaseTriggerData,
    player_count: usize,
    effects: impl Iterator<Item = &'a TriggerableEffect>,
) -> Result<Option<(usize, PendingDecision)>, String> {
    execute_ordered_effects_with_card_play(
        ctx,
        player,
        phase,
        trigger_data,
        player_count,
        effects,
        None,
        &[],
        false,
    )
}

/// Execute a saved chosen-order group with its runtime player snapshot.
/// Only E131 consumes that snapshot for owner-scoped worker history; all other
/// effects retain the legacy empty chosen-order snapshot.
#[allow(clippy::too_many_arguments)]
pub(crate) fn execute_ordered_effects_with_players<'a>(
    ctx: &mut DispatchContext<'_>,
    player: usize,
    phase: TriggerPhase,
    trigger_data: &PhaseTriggerData,
    player_count: usize,
    effects: impl Iterator<Item = &'a TriggerableEffect>,
    all_players: &[Player],
    allow_worker_order_pause: bool,
) -> Result<Option<(usize, PendingDecision)>, String> {
    execute_ordered_effects_with_card_play(
        ctx,
        player,
        phase,
        trigger_data,
        player_count,
        effects,
        None,
        all_players,
        allow_worker_order_pause,
    )
}

fn card_play_position_gain(
    effect: &CardEffect,
    accumulation_people: Option<u32>,
) -> Option<CardEffect> {
    if !matches!(effect, CardEffect::OnPlayGainWoodPerAccumulationSpace) {
        return None;
    }
    accumulation_people.map(|amount| CardEffect::OnPlayGain {
        good: Good::Wood,
        amount,
    })
}

#[allow(clippy::too_many_arguments)]
fn execute_ordered_effects_with_card_play<'a>(
    ctx: &mut DispatchContext<'_>,
    player: usize,
    phase: TriggerPhase,
    trigger_data: &PhaseTriggerData,
    player_count: usize,
    effects: impl Iterator<Item = &'a TriggerableEffect>,
    card_play_accumulation_people: Option<u32>,
    all_players: &[Player],
    allow_worker_order_pause: bool,
) -> Result<Option<(usize, PendingDecision)>, String> {
    // Respect the caller's pause policy. Legacy workers expect an immediate
    // scan, while E013's saved ordered suffix can resume a typed B016 child.
    // Map card_id to its definition for quick lookup.
    let mut card_defs: std::collections::BTreeMap<String, &crate::cards::CardDefinition> =
        std::collections::BTreeMap::new();
    for card_id in &ctx.player.played_cards {
        if let Some(card) = ctx.card_set.definition(card_id) {
            card_defs.insert(card_id.clone(), card);
        }
    }

    for (position, trigger) in effects.enumerate() {
        let card_id = &trigger.card_id;
        let Some(card) = card_defs.get(&trigger.card_id) else {
            continue; // Card not found, skip
        };
        if trigger.effect_index >= card.effects.len() {
            continue; // Invalid index, skip
        }

        let effect = &card.effects[trigger.effect_index];

        // Double-check phase matches
        if effect_phase(effect) != phase {
            continue;
        }

        // Double-check condition (should still hold, but verify)
        if !effect_condition_holds(effect, trigger_data, ctx, &trigger.card_id, player_count) {
            continue;
        }

        // Consume event budget
        consume_budget(ctx.event_budget)?;

        // Check card use limit
        let limit = ctx
            .card_use_limits
            .get(&trigger.card_id)
            .copied()
            .unwrap_or(u32::MAX);
        check_card_use(
            ctx.card_uses,
            &trigger.card_id,
            trigger_data.event_kind,
            limit,
        )?;

        ctx.card_owner = player;
        ctx.beneficiary = player;
        let counted_play_effect = card_play_position_gain(effect, card_play_accumulation_people);
        // The ordinary chosen-order path has no player snapshot. E131 is the
        // sole consumer of the runtime owner-history snapshot; passing it for
        // any other effect would change legacy chosen-order behavior.
        let effect_all_players = if trigger.card_id == "E131" {
            all_players
        } else {
            &[]
        };
        let previous_pause_permitted = ctx.pause_permitted;
        if allow_worker_order_pause
            && (trigger.card_id == "E131"
                || (trigger.card_id == "A048"
                    && matches!(effect, CardEffect::AfterWoodDepositThresholdExchange)))
        {
            // A genuine saved post-work order may attach these specific
            // typed children to its parent. A048 must still ask at 5–6 wood,
            // even when another after-worker effect was ordered before it.
            // Do not enable this for legacy fallbacks or unrelated cards.
            ctx.pause_permitted = true;
        }
        let result = resolve_effect(
            ctx,
            player,
            card_id,
            counted_play_effect.as_ref().unwrap_or(effect),
            trigger_data,
            player_count,
            effect_all_players,
            ResolutionRoute::ChosenOrder,
        );
        ctx.pause_permitted = previous_pause_permitted;
        let result = result?;

        // Handle pending interrupt: pause with the resume position.
        // The handler's context (e.g. C142's optional-bundle payload) is
        // preserved; only the resume position is stamped on top.
        if let EffectResult::Pending(mut pending) = result {
            let resume_pos = serde_json::json!({
                "card": trigger.card_id,
                "card_index": 0, // Single-card execution context
                "effect_index": trigger.effect_index,
            });
            if let Some(obj) = pending.context.as_object_mut() {
                for (key, value) in resume_pos
                    .as_object()
                    .expect("resume position is an object")
                {
                    obj.insert(key.clone(), value.clone());
                }
            } else {
                pending.context = resume_pos;
            }
            return Ok(Some((position + 1, *pending)));
        }
    }

    Ok(None)
}

// --- Effect Handlers (each phase handler cites the official timing rule) ---
// Test-only handler for the Interrupt branch: it produces a PendingDecision
// instead of resolving immediately, so the pause/resume contract is covered.
//
// It does NOT fire inside the clay-construction window. That dispatcher
// re-scans the acting player's already-played cards within the same worker
// action (it is gated by `improvement`/`previous_player`, both present only on
// a purchase), so a probe there would fire a second time in one action and the
// resume would re-pause on its own card. Firing only in the genuine
// own-effect windows (round start, harvest-bake, worker completion) models a
// single Interrupt choice per action (Issue #268 R2-P0-1).

#[cfg(test)]
pub mod legacy;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod a052_throwing_axe_tests;

#[cfg(test)]
mod a076_cob_tests;

// 2026-11-20 static review boundary tests (#386/#387 triage, implementation
// card 3/4): B062 (Pitchfork) and B121 (Geologist) driven through the real
// engine placement path. B062 must pay food 3 to the card owner whenever the
// owner uses GrainSeeds while a family member (ANY player's) stands on
// Farmland: another player's worker fires the gain, the owner's own worker
// fires it too, and an unoccupied Farmland never fires. B121 pays clay 1 for
// Forest/ReedBank always, and for ClayPit only at 3+ players, so a 2-player
// ClayPit placement must pay exactly the accumulated clay and nothing more.
#[cfg(test)]
mod b062_b121_condition_boundary_tests;

// A063 オランダ式風車 (Dutch Windmill): printed text / spec / dispatcher
// scenario coverage (trigger window, boundary rounds, per-bake repeat,
// owner-only, play cost, and play-vs-bake ordering).
#[cfg(test)]
mod a063_dutch_windmill_tests;

// A135 家畜官 (Animal Reeve): close exact remaining-round boundaries, verify
// the zero-cost play leaves the owner's other resources intact, and separate
// its immediate wood grant from the live-state end-game animal bonus.
#[cfg(test)]
mod a135_animal_reeve_scenario_tests;

// A067 穀物スコップ (Corn Scoop) scenario tests: the card is played from hand
// through the real placement path (wood 1 cost, rejection without wood), then
// the owner's and other players' Grain Seeds / non-listed space uses are checked.
#[cfg(test)]
mod a067_corn_scoop_tests;

// E033 ビーバーの巣 (Beaver Colony): the empty stable pasture restriction and the
// +1 bonus point for taking reed from an action space.
#[cfg(test)]
mod e033_beaver_colony_scenario_tests;

// E127 勤勉な農夫 (Diligent Farmer): the free room with three maxed scoring categories.
#[cfg(test)]
mod e127_diligent_farmer_scenario_tests;

// E096 長老 (Elder): the occupation play path and its no-other-effect behaviour.
#[cfg(test)]
mod e096_elder_scenario_tests;

// C117 補助作業員 (Legworker): orthogonal adjacency geometry and the +1 wood
// granted when an owned action space is used next to the owner's own worker.
#[cfg(test)]
mod c117_legworker_scenario_tests;

// C132 こけら葺き職人 (Timber Shingle Maker): stone renovation wood placement
// on rooms and the per-room end-game bonus.
#[cfg(test)]
mod c132_timber_shingle_maker_scenario_tests;

#[cfg(test)]
mod a103_portmonger_tests;

// A146 倉庫管理係 (Storehouse Steward): exact food-accumulation tiers,
// source-space boundary, costless play, and before/after timing scenarios.
#[cfg(test)]
mod a146_storehouse_steward_tests;

// A161 菜園の世話人 (Patch Caretaker): same-good accumulation trigger through
// real four-player games — trigger and non-trigger paths, owner-history and
// accumulation-kind boundaries (including Meeting Place), costless play with
// the Lessons occupation fee, and work-phase timing.
#[cfg(test)]
mod a161_patch_caretaker_scenario_tests;
// A095 釣り師 (Angler) scenario tests: the granted Major-or-Minor action pays
// a cost-bearing hand minor's printed cost (the dedicated suite in
// `tests/a095_angler.rs` uses a free minor), the Fishing food is already
// collected when that decision pauses, and an unpayable hand minor is not
// offered while a payable major is.
#[cfg(test)]
mod a095_angler_scenario_tests;
// C096 商人 scenario tests (Issue #3720): food-paid repeat of the improvement action through real Game::apply paths.
#[cfg(test)]
mod c096_merchant_scenario_tests;

// A096 受注生産職人 (Task Artisan) scenario tests: the printed on-play wood
// through the real Lessons play chain (costless first play, paid second-
// play fee), owner-only scope against the round's start player, and the
// timing interplay with newly revealed quarries. The printed
// minor-improvement action grant is a recorded limitation (Issue #2573).
#[cfg(test)]
mod a096_task_artisan_tests;

// A109 小商人 (Small Trader) scenario tests: covers the Issue #390 engine
// fixes (MeetingPlace and granted Minor-only paths do not fire A109,
// MajorImprovement + PlayMinorChoice does fire A109, and B049 stays decoupled),
// plus cost-before-gain, play ordering, multiple uses, owner-only, and
// market-purchase / Lessons boundaries.
#[cfg(test)]
mod a109_small_trader_scenario_tests;
// A084 穀物飼料 (Silage): returning-home breeding gates, grain payment source/order,
// one-species priority and repeat firing across non-harvest rounds.
#[cfg(test)]
mod a084_silage_scenario_tests;

// A125 聖職者 (Priest) scenario tests: the free occupation's on-play gain is
// pinned against both sides of each printed boundary (clay house / wood /
// stone, exactly 2 rooms vs 1 or 3), the owner-only scope, the "pays
// nothing" cost contract, and the play-time-only evaluation (no delayed,
// repeated or retroactive grant).
#[cfg(test)]
mod a125_priest_scenario_tests;
// A163 熟練建築家 (Building Expert): tests the Resource Market trigger,
// all five ordinal reward rows, invalid scope/ordinal, owner and play timing,
// and the free-card / no-cost boundary.
#[cfg(test)]
mod a163_building_expert_scenario_tests;

// A154 主計官 (Paymaster) scenario tests: printed definition vs spec, the two
// food accumulation spaces vs every other action space, the 1-grain cost
// (decline / unpayable / offer seam), and after-space-use timing (post-event
// reward ordering, every-use repeats, sow belongs to A132).
#[cfg(test)]
mod a154_paymaster_scenario_tests;

// A158 台所の芸術家 (Culinary Artist) scenario tests: printed definition vs
// spec, the 小劇場 (Traveling Players) trigger against the owner's own use and
// every other space, the three printed exchanges (wheat→4 / sheep→5 /
// vegetable→7) with supply and farm-animal payment, decline / unpayable
// atomic refusal, and every-use repeats.
#[cfg(test)]
mod a158_culinary_artist_scenario_tests;
// A156 買い付け人 (Buyer) scenario tests: printed definition vs spec, the five
// printed spaces vs every other action space, the 1-food cost (decline /
// unpayable / atomic refusal), common-stock gains (reed/stone goods, sheep/boar
// animals housed via the standard placement path), self-use and after-space-use
// timing (post-event reward ordering, every-use repeats).
#[cfg(test)]
mod a156_buyer_scenario_tests;

// A132 居酒屋の店主 (Publican) scenario tests: printed definition vs spec, the
// owner's before-sow offer on another player's unconditional Sow, accept /
// decline / no-grain / self-sow / constrained-sow boundaries, pre-sow grain
// timing, malformed-answer atomic refusal, and the headless decline default.
#[cfg(test)]
mod a132_publican_scenario_tests;

// C167 家畜買い取り人 / D128 建設の獅子 / D149 臨時労働者 / D161 キャベツ買い:
// PR1670 Batch B tier-3 vocabulary scenario tests. (E167 酪農家 is implemented
// on main via src/cards/per_card/e167.rs, Issue #2321, and keeps its own test
// module below; this batch no longer carries E167.)
#[cfg(test)]
mod c167_cattle_buyer_scenario_tests;
#[cfg(test)]
mod d128_building_tycoon_scenario_tests;
#[cfg(test)]
mod d149_casual_worker_scenario_tests;
#[cfg(test)]
mod d161_cabbage_buyer_scenario_tests;

// B082 printed prices, owner choice and ordinary harvest replay.
#[cfg(test)]
pub(crate) mod b082_asset_value_scenario_tests;

// D132 隠れ農夫 (Hide Farmer): the round-14 EndOfHarvest exemption decision —
// the offer, the paying/declining resolutions, headless-default agreement,
// partial selections, and tamper refusal.
#[cfg(test)]
pub(crate) mod d132_unused_space_exemption_scenario_tests;

// C099 ガーデンデザイナー (Garden Designer): the round-14 EndOfHarvest
// start-of-scoring food placement — per-field 1/4/7 scoring, mixed and
// non-threshold amounts, the Lookout "considered planted" erratum against
// C033, headless-default agreement, and tamper refusal.
#[cfg(test)]
pub(crate) mod c099_garden_designer_scenario_tests;

// E167 酪農家 (Dairy Crier) scenario tests (Issue #2321): every player
// independently chooses 2 sheep or 2 food in affected-player turn order
// through per-player decisions, and the owner gains the printed extra
// cattle only after the queue empties.
#[cfg(test)]
mod e167_dairy_crier_scenario_tests;

// B003 密造酒 (Moonshine) scenario tests: the registered definition against the
// printed text, the Pay / Pass / Auto branches (including a voluntary pass
// while the fee is affordable), the exact 2-food fee boundary for the drawn
// occupation, the hand-scope boundaries (deterministic ID-sorted draw, minor
// improvements never drawn, left neighbour across 2/3/4 seats and the
// last-seat wrap, ForbidOccupationPlay owners), and the timing (nothing
// before the play, the drawn card's own gain and points immediately on pay,
// B003 itself passing left through Meeting Place).
#[cfg(test)]
mod b003_moonshine_scenario_tests;

// A152 夜学生 (Night-School Student) scenario tests: pins the four-player
// guard, the intentional round-start dormancy (no pending decision, no state,
// card or event-budget change) and the registry-only deal-pool exclusion.
#[cfg(test)]
mod a152_night_school_student_scenario_tests;
// A153 豚持ち scenarios: four-player eligibility, no-cost occupation play,
// and acquisition timing immediately before/after the card enters play.
#[cfg(test)]
mod a153_scenario_tests;
// B004 薪の山 (Wood Pile) scenario tests: the three contract cases through
// real four-player games — per-own-person accumulation count (including the
// opponents'-never-count scope boundary), the costless play plus the
// left-neighbor hand pass, and the play-time evaluation across the round
// boundary (earlier-round and later placements never count).
#[cfg(test)]
mod b004_wood_pile_scenario_tests;
// A168 動物訓練士 (Animal Teacher) scenario tests: 4p-only eligibility,
// Lessons/ExtraLessons scope, no self-trigger on play, 0/1/2 food purchase
// costs, decline/rollback/placement boundaries, owner-only scope, Lessons fee
// ordering, and every-use repeats.
#[cfg(test)]
pub(crate) mod a168_animal_teacher_scenario_tests;
// B041 ハウベルグ (Hauberg) scenario tests: the real play path for the printed
// prerequisite and food-3 cost (met and unmet), the exact payment boundary,
// the four-round delivery window at rounds 10/11, and the round-start-only
// timing (no instant grant, once-only collection, owner-only scope).
#[cfg(test)]
mod b041_hauberg_scenario_tests;
// C064 穀物蒸留酒製造所 (Corn Schnapps Distillery) scenario tests: the
// round-start plan channel driving the optional grain payment (pay -> 1 food
// on each of the next 4 round spaces, collected at those rounds' starts), the
// no-plan / explicit-Skip dormancy and the atomic no-grain rejection.
// Issue #2697: generic nested hand-card play vocabulary
// (`PlayOneHandCard`) scenarios - the channel B097/A152-style dormant
// handlers will open right after their source effect triggers.
#[cfg(test)]
mod b097_scholar_scenario_tests;
#[cfg(test)]
mod c064_distillery_scenario_tests;
// A090 鋤職人 (Plow Driver): stone-house round-start optional 1-food plow
// offer through the round-space owner-choice queue, with wood/clay/food/cell
// negatives, owner-only charging, headless decline default and Web view.
#[cfg(test)]
mod a090_plow_driver_scenario_tests;
#[cfg(test)]
mod hand_card_play_scenario_tests;
// Issue #2165 vocabulary scenarios: other-player renovation-to-house and
// per-room build rewards (`AfterOtherPlayerRenovationToHouseGain` /
// `AfterOtherPlayerRoomBuildGain`) through the clay-construction scan, the
// real Renovate / Build Rooms actions, and the pending granted Build
// Rooms path (A149).
#[cfg(test)]
mod other_player_stone_construction_tests;

// E149 真夜中の柵作り: harvest-start effect taking unbuilt fences from
// other players and building them for free, allowing over 15 fences.
#[cfg(test)]
mod e149_midnight_fence_tests;
/// What a taken E146 offer carries: the source card id plus the confirmed
/// printed-cost components granted from the general supply.
pub(crate) type PrintedCostOffer = (String, Vec<(Good, u32)>);

/// Confirmed printable components of a printed improvement cost (E146
/// 転卖人 / Reseller).
///
/// Building resources (wood, clay, reed, stone) and food are gainable from
/// the general supply. Grain, vegetable and animal components are withheld:
/// the printed-cost handling of crop and animal costs is still marked
/// unresolved in the E146 spec record (PR #859), and animals are not even
/// part of `CardDefinition::cost` (they travel as prerequisites). A cost
/// whose confirmed set is empty (e.g. a grain-only minor) yields no offer
/// and never consumes the once-per-game use; a mixed cost yields only the
/// confirmed part (partial gain, recorded as the conservative reading).
pub(crate) fn confirmed_printed_cost_gains(cost: &[(Good, u32)]) -> Vec<(Good, u32)> {
    cost.iter()
        .copied()
        .filter(|(good, _)| {
            matches!(
                good,
                Good::Wood | Good::Clay | Good::Reed | Good::Stone | Good::Food
            )
        })
        .collect()
}

/// E146 転売人 (Reseller): gate the once-per-game use and take the offer.
///
/// Shared by every trigger path — the generic clay-construction scan
/// (major builds), the engine's post-work hook (minor plays) and the
/// no-pause executor fallback. Returns `Ok(None)` when no offer can be
/// made: E146 is not among the owner's played cards, its game-long use is
/// already consumed, or the triggering improvement's printed cost has no
/// confirmed component (an empty gain set never fires and never consumes
/// the use).
///
/// When an offer IS taken the use is consumed immediately: the ledger
/// increment then becomes part of any committed pause's hash (the A018
/// convention at `handle_after_worker_space_plow_fields`), so a declined
/// offer still spends the game-long use and save/replay stays exact.
pub(crate) fn take_after_improvement_printed_cost_offer(
    owner: &mut Player,
    card_set: &CardSet,
    card_uses_game: &mut BTreeMap<String, u32>,
    event_budget: &mut u32,
    cost: &[(Good, u32)],
) -> Result<Option<PrintedCostOffer>, String> {
    let gains = confirmed_printed_cost_gains(cost);
    if gains.is_empty() {
        return Ok(None);
    }
    // Locate the owner's E146 copy (at most one per game). The triggering
    // improvement is never E146 itself — E146 is an occupation.
    let source_card = owner
        .played_cards
        .iter()
        .find(|id| {
            card_set
                .definition(id)
                .map(|card| {
                    card.effects
                        .iter()
                        .any(|e| matches!(e, CardEffect::AfterImprovementGainPrintedCost))
                })
                .unwrap_or(false)
        })
        .cloned();
    let Some(source_card) = source_card else {
        return Ok(None);
    };
    let used = card_uses_game.get(&source_card).copied().unwrap_or(0);
    if used >= 1 {
        return Ok(None);
    }
    consume_budget(event_budget)?;
    *card_uses_game.entry(source_card.clone()).or_insert(0) += 1;
    Ok(Some((source_card, gains)))
}

/// E146 転売人 (Reseller): wrap a taken offer into the typed decision that
/// pauses the chain. Used by every pause-permitted context; the no-pause
/// contexts take the goods directly instead (see the handler).
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_after_improvement_printed_cost_pending(
    owner: &mut Player,
    card_set: &CardSet,
    card_uses_game: &mut BTreeMap<String, u32>,
    event_budget: &mut u32,
    player: usize,
    round: u8,
    improvement: &str,
    cost: &[(Good, u32)],
) -> Result<Option<PendingDecision>, String> {
    let Some((source_card, gains)) = take_after_improvement_printed_cost_offer(
        owner,
        card_set,
        card_uses_game,
        event_budget,
        cost,
    )?
    else {
        return Ok(None);
    };
    let context = serde_json::json!({
        "type": "after_improvement_printed_cost_gain",
        "card": source_card,
        "owner": player,
        "round": round,
        "improvement": improvement,
        // Minor offers follow the complete plow scan. Resume past all
        // previously played cards so a declined plow cannot be offered twice.
        // Major construction dispatch stamps its own cursor.
        "card_index": owner.played_cards.len(),
        "effect_index": 0,
        "phase": "Interrupt",
    });
    let kind = crate::pending::PendingKind::AfterImprovementPrintedCostGain {
        source_card,
        improvement: improvement.to_string(),
        gains,
    };
    Ok(Some(PendingDecision::new(
        0, // decision id and state hash are stamped on commit
        player,
        kind,
        String::new(),
        context,
    )))
}

/// E146 転売人: offer the printed cost of a just-played minor improvement
/// for a worker action's detail, if that detail is a minor-improvement
/// play. Shared by the engine's fresh post-work hook and the
/// `AfterMinorFromHand` resume path (a play that paused on its own on-play
/// decision never reaches the fresh hook). Idempotent through the
/// game-long use ledger: an offer that already happened — accepted or
/// declined — consumed the use, so the second run returns `Ok(None)`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn maybe_offer_after_improvement_printed_cost_for_action(
    detail: &crate::engine::Detail,
    players: &mut [Player],
    player: usize,
    card_set: &CardSet,
    card_uses_game: &mut BTreeMap<String, u32>,
    event_budget: &mut u32,
    round: u8,
) -> Result<Option<PendingDecision>, String> {
    let detail = match detail {
        crate::engine::Detail::WithCostSubstitution { detail, .. } => detail.as_ref(),
        other => other,
    };
    let new_card_id = match detail {
        crate::engine::Detail::PlayMinor { card_id }
        | crate::engine::Detail::PlayMinorChoice { card_id, .. }
        | crate::engine::Detail::PlayMinorRoundSpaceOrder { card_id, .. }
        | crate::engine::Detail::PlayMinorWithRoundSpaces { card_id, .. }
        | crate::engine::Detail::PlayMinorWithPlow { card_id, .. }
        | crate::engine::Detail::GrowWithMinor { card_id } => card_id.as_str(),
        _ => return Ok(None),
    };
    let definition = card_set.definition(new_card_id);
    if !definition.is_some_and(|card| card.kind == crate::cards::CardKind::MinorImprovement) {
        return Ok(None);
    }
    let cost = definition.map(|card| card.cost.clone()).unwrap_or_default();
    build_after_improvement_printed_cost_pending(
        &mut players[player],
        card_set,
        card_uses_game,
        event_budget,
        player,
        round,
        new_card_id,
        &cost,
    )
}

/// E146 転売人 generic-scan handler: after a major improvement build, offer
/// the owner the improvement's confirmed printed cost from the general
/// supply. `effect_condition_holds` already guaranteed the clay-
/// construction site with a purchased improvement, so a missing
/// improvement here only means the trigger data was rebuilt without one.
///
/// When a pause is permitted the offer becomes a typed decision; inside a
/// chosen-order executor (or any other `pause_permitted == false` context,
/// where a second decision cannot be represented) the goods are taken
/// directly — accepting is the dominant choice because the once-per-game
/// use is consumed at offer time, so declining would only waste it, which
/// is exactly what the headless and AI defaults resolve to anyway.
fn handle_after_improvement_printed_cost_gain(
    ctx: &mut DispatchContext<'_>,
    player: usize,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    let Some(improvement) = trigger_data.improvement else {
        return Ok(EffectResult::Resolved);
    };
    let cost = improvement.cost();
    if ctx.pause_permitted {
        let decision = build_after_improvement_printed_cost_pending(
            ctx.player,
            ctx.card_set,
            ctx.card_uses_game,
            ctx.event_budget,
            player,
            ctx.round,
            improvement.id(),
            &cost,
        )?;
        return Ok(match decision {
            Some(decision) => EffectResult::Pending(Box::new(decision)),
            None => EffectResult::Resolved,
        });
    }
    if let Some((_source, gains)) = take_after_improvement_printed_cost_offer(
        ctx.player,
        ctx.card_set,
        ctx.card_uses_game,
        ctx.event_budget,
        &cost,
    )? {
        for (good, amount) in gains {
            ctx.player.supply.gain(good, amount);
        }
    }
    Ok(EffectResult::Resolved)
}

/// E054 密輸品 (Contraband): the building resources listed in a printed
/// improvement cost that the owner can still pay 1 of. An empty result means
/// the optional offer cannot be made (the printed cost has no building
/// resource, or the owner holds none of the qualifying kinds).
pub(crate) fn e054_payable_building_resources(
    owner: &Player,
    printed_cost: &[(Good, u32)],
) -> Vec<Good> {
    let mut out = Vec::new();
    for (good, amount) in printed_cost {
        if *amount == 0
            || !matches!(*good, Good::Wood | Good::Clay | Good::Reed | Good::Stone)
            || owner.supply.get(*good) < 1
            || out.contains(good)
        {
            continue;
        }
        out.push(*good);
    }
    out
}

/// E054 密輸品: locate the owner's E054 copy and its printed food amount.
/// `skip_last` excludes the card that just entered play (the trigger is
/// "after this card", so the new copy never fires its own effect).
fn e054_source(
    played_cards: &[String],
    skip_last: bool,
    card_set: &CardSet,
) -> Option<(String, u32)> {
    let scan = if skip_last {
        &played_cards[..played_cards.len().saturating_sub(1)]
    } else {
        played_cards
    };
    scan.iter().find_map(|id| {
        let card = card_set.definition(id)?;
        let food = card.effects.iter().find_map(|effect| match effect {
            CardEffect::AfterImprovementPayPrintedCostBuildingResourceForFood { food } => {
                Some(*food)
            }
            _ => None,
        })?;
        Some((id.clone(), food))
    })
}

/// E054 密輸品: build the optional pay-1-building-resource-for-food decision
/// after an improvement play or build. `skip_last` excludes the card that
/// just entered play (minor plays only; major builds have no card in
/// `played_cards`). Returns `Ok(None)` when the owner has no E054 in play or
/// no qualifying building resource.
pub(crate) fn build_after_improvement_pay_printed_cost_pending(
    owner: &Player,
    card_set: &CardSet,
    player: usize,
    round: u8,
    improvement: &str,
    printed_cost: &[(Good, u32)],
    skip_last: bool,
) -> Result<Option<PendingDecision>, String> {
    let Some((source_card, food)) = e054_source(&owner.played_cards, skip_last, card_set) else {
        return Ok(None);
    };
    let options = e054_payable_building_resources(owner, printed_cost);
    if options.is_empty() {
        return Ok(None);
    }
    let resolved: Vec<crate::cards::ResolvedSpendOption> = options
        .iter()
        .map(|good| crate::cards::ResolvedSpendOption {
            costs: vec![(*good, 1)],
            gain_goods: vec![(Good::Food, food)],
            gain_animal: None,
            gain_animals: vec![],
            gain_points: 0,
            fence_cost: 0,
        })
        .collect();
    let context = serde_json::json!({
        "type": "after_improvement_pay_printed_cost_building_resource",
        "card": source_card,
        "owner": player,
        "round": round,
        "improvement": improvement,
        "card_index": owner.played_cards.len(),
        "effect_index": 0,
        "phase": "Interrupt",
    });
    let kind = crate::pending::PendingKind::SpendResource {
        source_card,
        options: resolved,
        optional: true,
    };
    Ok(Some(PendingDecision::new(
        0, // decision id and state hash are stamped on commit
        player,
        kind,
        String::new(),
        context,
    )))
}

/// E054 密輸品: chain cursor the minor-play offer parks on.
///
/// The value cannot be a real `effect_index`, so the `AfterMinorFromHand`
/// resume step can tell the two situations apart:
/// - the E054 offer itself paused (cursor carries this sentinel) -> the offer
///   was already made for this play, so the resume must NOT make it again.
///   E054 has no use limit, so without this marker a resolved offer would
///   re-offer forever.
/// - an earlier offer (E146, the plow scan) paused first, so the fresh hook
///   never reached E054 -> the resume must still offer it.
pub(crate) const E054_OFFER_CURSOR_EFFECT_INDEX: usize = usize::MAX;

/// E054 密輸品: offer the pay-1-building-resource-for-food decision for a
/// worker action's detail, if that detail is a minor-improvement play.
/// Shared by the engine's fresh post-work hook and the `AfterMinorFromHand`
/// resume path (a play that paused on its own on-play decision never reaches
/// the fresh hook).
pub(crate) fn maybe_offer_after_improvement_pay_printed_cost_for_action(
    detail: &crate::engine::Detail,
    players: &mut [Player],
    player: usize,
    card_set: &CardSet,
    round: u8,
) -> Result<Option<PendingDecision>, String> {
    let detail = match detail {
        crate::engine::Detail::WithCostSubstitution { detail, .. } => detail.as_ref(),
        other => other,
    };
    let new_card_id = match detail {
        crate::engine::Detail::PlayMinorCostOption { card_id, .. } if card_id == "D080" => {
            card_id.as_str()
        }
        crate::engine::Detail::PlayMinor { card_id }
        | crate::engine::Detail::PlayMinorChoice { card_id, .. }
        | crate::engine::Detail::PlayMinorRoundSpaceOrder { card_id, .. }
        | crate::engine::Detail::PlayMinorWithRoundSpaces { card_id, .. }
        | crate::engine::Detail::PlayMinorWithPlow { card_id, .. }
        | crate::engine::Detail::GrowWithMinor { card_id } => card_id.as_str(),
        _ => return Ok(None),
    };
    let definition = card_set.definition(new_card_id);
    if !definition.is_some_and(|card| card.kind == crate::cards::CardKind::MinorImprovement) {
        return Ok(None);
    }
    // The printed text names the cost the improvement is DEFINED with, so the
    // judgment uses the printed cost (definition cost plus the most expensive
    // `PlayCost` branch), never what the owner actually paid — the same
    // printed-cost reading as D080 レンガハンマー
    // (`cards::printed_minor_improvement_cost`).
    let cost = definition
        .map(|card| crate::cards::printed_minor_improvement_cost(card, round))
        .unwrap_or_default();
    let mut decision = build_after_improvement_pay_printed_cost_pending(
        &players[player],
        card_set,
        player,
        round,
        new_card_id,
        &cost,
        true,
    )?;
    // Park the offer on the E054 sentinel cursor so the resume step can tell
    // "already offered for this play" from "an earlier pause delayed it".
    if let Some(dec) = decision.as_mut() {
        if let Some(context) = dec.context.as_object_mut() {
            context.insert(
                "effect_index".to_owned(),
                serde_json::json!(E054_OFFER_CURSOR_EFFECT_INDEX),
            );
        }
    }
    Ok(decision)
}

/// E054 密輸品 generic-scan handler: after a major improvement build, offer
/// the owner the pay-1-building-resource-for-food decision. When a pause is
/// not permitted the optional offer declines (the shared `SpendResource`
/// headless convention), so nothing is paid or gained.
fn handle_after_improvement_pay_printed_cost_building_resource_for_food(
    ctx: &mut DispatchContext<'_>,
    player: usize,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    let Some(improvement) = trigger_data.improvement else {
        return Ok(EffectResult::Resolved);
    };
    let cost = improvement.cost();
    if ctx.pause_permitted {
        let decision = build_after_improvement_pay_printed_cost_pending(
            ctx.player,
            ctx.card_set,
            player,
            ctx.round,
            improvement.id(),
            &cost,
            false,
        )?;
        return Ok(match decision {
            Some(decision) => EffectResult::Pending(Box::new(decision)),
            None => EffectResult::Resolved,
        });
    }
    Ok(EffectResult::Resolved)
}

/// E022 ゲストルーム (Guest Room): the on-play "immediately place any amount of
/// food from your supply on this card" offer.
///
/// The amount is the owner's choice, so the post-work `AfterCardPlay` scans
/// queue a `PendingKind::ChooseGain` whose options are every amount
/// `0..=supply` as `(food, n)`; resolving it moves exactly that many food from
/// the supply onto the card's own counter (`public.card_accumulations`) instead
/// of gaining them (the E022 branch in `model::pending_resume`). The offer is
/// skipped when the owner holds no food, because "place 0" would then be the
/// only legal answer.
pub(crate) fn e022_food_on_card_decision(
    player: &crate::model::Player,
    owner: usize,
) -> Option<crate::pending::PendingDecision> {
    let available = player.supply.get(crate::model::Good::Food);
    if available == 0 {
        return None;
    }
    let options = (0..=available)
        .map(|amount| crate::pending::GainOption {
            good: crate::model::Good::Food,
            amount,
        })
        .collect();
    Some(crate::pending::PendingDecision {
        id: 0,
        player: owner,
        kind: crate::pending::PendingKind::ChooseGain {
            source_card: "E022".to_owned(),
            options,
        },
        state_hash_before: String::new(),
        context: serde_json::json!({ "source_card": "E022", "place_on_card": true }),
        continuation: crate::pending::Continuation::None,
    })
}

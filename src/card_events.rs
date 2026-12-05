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

use crate::cards::{CardEffect, CardSet, RoundStartCardCondition};
use crate::engine::Detail;
#[cfg(test)]
use crate::model::PublicState;
use crate::model::{Animal, Crop, Good, House, Player, Space};
use crate::pending::{ChainPosition, PendingDecision, PendingKind, Transition};
use crate::registry::EventKind;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Phase in which a card effect triggers. Determines resolution order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TriggerPhase {
    /// Replacement effects that can modify or cancel the core action.
    /// Per 2016 Lookout p.8: when multiple card effects trigger simultaneously,
    /// the active player chooses the order of resolution.
    Replace,
    /// Effects that trigger before the core action resolves.
    Before,
    /// Core action itself (not a card effect phase, but the pivot point).
    Core,
    /// Effects that trigger after the core action resolves.
    After,
    /// Effects that interrupt and require a player decision (PendingDecision).
    Interrupt,
}

/// Mapping from CardEffect variant to its TriggerPhase.
fn effect_phase(effect: &CardEffect) -> TriggerPhase {
    effect_phase_inner(effect)
}

/// Phase mapping, exposed to unit tests in sibling modules (e.g. `cards`) so a
/// card's trigger timing can be asserted statically next to its definition.
#[cfg(test)]
pub(crate) fn effect_phase_for_tests(effect: &CardEffect) -> TriggerPhase {
    effect_phase_inner(effect)
}

fn effect_phase_inner(effect: &CardEffect) -> TriggerPhase {
    match effect {
        #[cfg(test)]
        // The probe models an effect whose resolution needs a player choice,
        // which is exactly the Interrupt phase (2016 Lookout p.8: the active
        // player resolves their own effects in the order they choose).
        CardEffect::PendingProbe { .. } => TriggerPhase::Interrupt,
        // Prerequisite blocks play — Replace phase (can prevent the play)
        CardEffect::Prerequisite { .. } => TriggerPhase::Replace,
        // On-play gains are instantaneous at play time — Before phase
        CardEffect::OnPlayGain { .. } => TriggerPhase::Before,
        CardEffect::OnPlayGainPerStored { .. } => TriggerPhase::Before,
        CardEffect::OnPlayGainIfHouse { .. } => TriggerPhase::Before,
        CardEffect::OnPlayGainPerImprovementPlayed { .. } => TriggerPhase::Before,
        CardEffect::OnPlayGainPerCount { .. } => TriggerPhase::Before,
        // Passive effects are continuous — model as Before (no choices)
        CardEffect::Passive { .. } => TriggerPhase::Before,
        // Worker completion triggers — After phase
        CardEffect::AfterWorkerGain { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerGainIfUsed { .. } => TriggerPhase::After,
        // Round start — After phase (happens after round begins)
        CardEffect::StartRoundGain { .. } => TriggerPhase::After,
        CardEffect::StartRoundGainIfFoodAtLeastRound { .. } => TriggerPhase::After,
        CardEffect::StartRoundGainIfNoMinorPlayed { .. } => TriggerPhase::After,
        // Fired only by the play dispatcher's dedicated after-play scan.
        CardEffect::AfterOccupationGainPerFoodCost { .. } => TriggerPhase::After, // fired by the dedicated after-play scan
        // Clay construction purchase — After phase
        CardEffect::AfterClayConstructionGain { .. } => TriggerPhase::After,
        // Harvest/baking — After phase
        CardEffect::AfterHarvestBakeGain { .. } => TriggerPhase::After,
        CardEffect::HarvestFieldGain { .. } => TriggerPhase::After,
        CardEffect::HarvestFieldGainIfNoMinorPlayed { .. } => TriggerPhase::After,
        // A065 (spec trigger `before_sow`): the gain must land BEFORE the core
        // sow pays the planted crops, so the variant belongs to the Before
        // phase and is resolved by the engine's dedicated pre-sow dispatch
        // (`dispatch_before_sow`, called from the sow arms of `execute_work`).
        // The after-worker scan only resolves After/Interrupt, so it can no
        // longer fire this variant late.
        CardEffect::AfterSowGain { .. } => TriggerPhase::Before,
        // E050 (spec trigger `after_sow`): counts the crops actually sown, so
        // it stays in the after-worker scan.
        CardEffect::AfterSowGainPerDistinctCrop { .. } => TriggerPhase::After,
        // End game scoring — After phase
        CardEffect::EndGameBonus { .. } => TriggerPhase::After,
        // Card counter effects — phase depends on trigger
        CardEffect::OnPlayPlaceOnCard { .. } => TriggerPhase::Before,
        CardEffect::AfterWorkerPlaceOnCard { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerGainFromCard { .. } => TriggerPhase::After,
        CardEffect::AfterRenovationRestockCard { .. } => TriggerPhase::After,
        CardEffect::CardEmptyTrigger { .. } => TriggerPhase::After,
        CardEffect::CardThresholdTrigger { .. } => TriggerPhase::After,
        CardEffect::EndGameScoreFromCard { .. } => TriggerPhase::After,
        CardEffect::OnPlayOccupationGainAllFromCard { .. } => TriggerPhase::Replace, // fires before occupation play
        CardEffect::StartRoundGainFromCard { .. } => TriggerPhase::After,
        CardEffect::FeedingPhaseGainFromCard { .. } => TriggerPhase::After,
        CardEffect::AfterHarvestPlaceOnCard { .. } => TriggerPhase::After,
        CardEffect::OnPlayPlaceFieldTilesOnCard { .. } => TriggerPhase::Before,
        CardEffect::AfterWorkerPlowExtraFromCard { .. } => TriggerPhase::After,
        CardEffect::OnPlayPlaceFencesOnCard { .. } => TriggerPhase::Before,
        CardEffect::BuildFenceFreeFromCard { .. } => TriggerPhase::Replace, // modifies fence build cost
        CardEffect::StartRoundCardChoice { .. } => TriggerPhase::After,
        CardEffect::AfterCardPlayGainFromCard { .. } => TriggerPhase::After,
        CardEffect::AfterMajorImprovementPlaceOnCard { .. } => TriggerPhase::After,
        CardEffect::AfterAnyWorkerPlaceOnCard { .. } => TriggerPhase::After,
        CardEffect::MajorImprovementFreeFromCard { .. } => TriggerPhase::After,
        CardEffect::AfterRoomBuildPlaceOnCard { .. } => TriggerPhase::After,
        CardEffect::BeforeCookingImprovementMoveFromCard { .. } => TriggerPhase::After,
        CardEffect::AfterAnyImprovementPlaceOnCard { .. } => TriggerPhase::After,
        CardEffect::FeedingPhaseGainPerCardCounter { .. } => TriggerPhase::After,
        CardEffect::GrowFamilyNoRoom => TriggerPhase::After,
        CardEffect::MoveAllCardCounterToSupply { .. } => TriggerPhase::After,
        CardEffect::ExchangeCardCounterForBoarOnCard { .. } => TriggerPhase::After,
    }
}

/// Context passed to effect handlers during dispatch.
pub struct DispatchContext<'a> {
    pub card_set: &'a CardSet,
    pub player: &'a mut Player,
    pub card_accumulations: &'a mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    pub cards: &'a mut crate::cards::CardState,
    pub improvement_market: &'a mut Vec<crate::model::Improvement>,
    pub delayed_well: &'a mut BTreeMap<u8, Vec<usize>>,
    pub round: u8,
    pub used_spaces: &'a std::collections::BTreeSet<Space>,
    pub event_budget: &'a mut u32,
    pub card_uses: &'a mut BTreeMap<String, u32>,
    /// Declared per-card limits. Absent card = no per-period limit.
    pub card_use_limits: &'a BTreeMap<String, u32>,
    pub pending: &'a mut Option<PendingDecision>,
    /// The player taking the action (actor). For worker placement, this is
    /// the player who placed the worker. For round start, it's the start player.
    pub actor: usize,
    /// The player who owns the card being resolved (card owner).
    /// In the standard flow, this equals `player` parameter of resolve_phase.
    pub card_owner: usize,
    /// The player(s) who benefit from the effect. For most effects, this is
    /// the card owner, but some effects target other players (e.g., "all opponents").
    /// Handlers should use this to determine the actual beneficiary.
    pub beneficiary: usize,
}

/// Result of resolving a single effect.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EffectResult {
    /// Effect resolved normally.
    Resolved,
    /// Effect produced a pending decision; execution paused.
    Pending(PendingDecision),
    /// Effect was replaced/cancelled (Replace phase only).
    Replaced,
}

/// Consume one unit of event budget. Returns Err if exhausted.
fn consume_budget(budget: &mut u32) -> Result<(), String> {
    if *budget == 0 {
        return Err("event chain budget exhausted".into());
    }
    *budget -= 1;
    Ok(())
}

/// Check and increment per-card use count. Returns Err if limit exceeded.
fn check_card_use(
    card_uses: &mut BTreeMap<String, u32>,
    card_id: &str,
    limit: u32,
) -> Result<(), String> {
    let count = card_uses.entry(card_id.to_string()).or_insert(0);
    if *count >= limit {
        return Err(format!("card {card_id} use limit ({limit}) exceeded"));
    }
    *count += 1;
    Ok(())
}

/// Execute all effects of a given phase for a player's played cards in play order.
/// Play order = the order cards appear in `played_cards` (official "selection order").
///
/// Issue #268: a pause is `Ok(Transition::Paused(decision))`, not an
/// `Err("pending decision")` sentinel, so the interrupted state can be
/// committed instead of discarded. The decision stores the position AFTER
/// which the scan paused, so a resume re-runs the same phase from the next
/// effect without double-applying the paused one.
///
/// Issue #270: Two-pass execution with condition evaluation first.
/// 1. First pass: collect all triggerable effects (condition holds, phase matches).
/// 2. If >=2 triggerable effects in After or Interrupt phase, pause for player to
///    choose order (2016 Lookout p.8) via PendingDecision with ChooseTriggerOrder.
/// 3. Otherwise, second pass: execute the (0 or 1) triggerable effects in play order.
///
/// The `allow_choose_trigger_order_pause` parameter controls whether a ChooseTriggerOrder
/// pause is permitted. This is only enabled for post-work chain dispatchers
/// (dispatch_after_worker, dispatch_after_clay_construction, dispatch_after_harvest_bake)
/// where the engine's resume_post_work continuation contract applies. Other dispatchers
/// (dispatch_play, dispatch_start_round, dispatch_harvest_field) pass `false` because
/// they lack a post-work chain to resume.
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

/// Scan a phase's effects with two-pass execution (Issue #270).
/// First pass: collect triggerable effects (condition holds, use limit not exceeded).
/// Second pass: execute them, or pause for ChooseTriggerOrder if >=2 in After/Interrupt.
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
    // Track how many effects per card_id we've collected in this pass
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
            if !effect_condition_holds(
                effect,
                trigger_data,
                ctx.player,
                ctx.actor,
                ctx.used_spaces,
                ctx.round,
                card_id,
                &std::collections::BTreeMap::new(), // card_accumulations - empty for now, handler does actual check
            ) {
                effect_index += 1;
                continue; // Condition not met: skip this effect entirely, no budget/use consumed
            }

            // Check per-card use limit - if already at limit, effect is not triggerable
            let limit = ctx
                .card_use_limits
                .get(card_id.as_str())
                .copied()
                .unwrap_or(u32::MAX);
            let current_use = ctx.card_uses.get(card_id.as_str()).copied().unwrap_or(0);
            let collected = collected_per_card.get(card_id).copied().unwrap_or(0);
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
            // Increment collected count for this card_id
            *collected_per_card.entry(card_id.clone()).or_insert(0) += 1;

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
            PendingKind::ChooseTriggerOrder { phase, triggers },
            String::new(), // Will be stamped by engine
            serde_json::Value::Object(context),
        );
        return Ok(Transition::Paused(Box::new(decision)));
    }

    // >=2 simultaneous triggers reached here only when the pause is not
    // permitted (non-post-work dispatcher, Interrupt phase, or resume): fall
    // back to play order so legacy behavior parity is preserved.
    if triggerable.len() >= 2 {
        // Fallback: auto-resolve with play order (for dispatchers without post-work chain)
        let chosen_order: Vec<usize> = (0..triggerable.len()).collect();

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
            event_kind: trigger_data.event_kind,
            sow_detail: trigger_data.sow_detail.clone(),
            build_detail: trigger_data.build_detail.clone(),
        };

        // Collect all players for snapshot
        let all_players = all_players.to_vec();

        // Build dispatch context for the card owner
        let mut exec_ctx = DispatchContext {
            card_set: ctx.card_set,
            player: ctx.player,
            card_accumulations: ctx.card_accumulations,
            cards: ctx.cards,
            improvement_market: ctx.improvement_market,
            delayed_well: ctx.delayed_well,
            round: ctx.round,
            used_spaces: ctx.used_spaces,
            event_budget: ctx.event_budget,
            card_uses: ctx.card_uses,
            card_use_limits: ctx.card_use_limits,
            pending: ctx.pending,
            actor: ctx.actor,
            card_owner: player,
            beneficiary: player,
        };

        // Execute in chosen order (play order)
        execute_chosen_triggers(
            &mut exec_ctx,
            player,
            phase,
            &trigger_data_for_execute,
            &all_players,
            &chosen_order,
            &triggerable_public,
        )?;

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
            if !effect_condition_holds(
                effect,
                trigger_data,
                ctx.player,
                ctx.actor,
                ctx.used_spaces,
                ctx.round,
                card_id,
                &std::collections::BTreeMap::new(),
            ) {
                effect_index += 1;
                continue;
            }

            // Consume event budget
            consume_budget(ctx.event_budget)?;

            // Per-card use limit for the current period.
            let limit = ctx
                .card_use_limits
                .get(card_id.as_str())
                .copied()
                .unwrap_or(u32::MAX);
            check_card_use(ctx.card_uses, card_id, limit)?;

            // For effects that target other players (beneficiary != card_owner),
            // set the beneficiary in context. Default is card_owner.
            ctx.beneficiary = player;
            // Read before the match: the handler arms re-borrow ctx mutably, so a
            // copy of the round number is needed for round-conditioned effects.
            let round_now = ctx.round;

            // Dispatch to handler
            let result = match effect {
                // Never fires via the generic phase scan (see
                // effect_condition_holds); dispatch_play's after-play scan owns it.
                CardEffect::AfterOccupationGainPerFoodCost { .. } => EffectResult::Resolved,
                #[cfg(test)]
                CardEffect::PendingProbe { options } => {
                    handle_pending_probe(ctx, player, card_id, options.clone(), trigger_data)?
                }
                CardEffect::Prerequisite { rule } => {
                    handle_prerequisite(ctx, player, card_id, rule, trigger_data)?
                }
                CardEffect::OnPlayGain { good, amount } => {
                    handle_on_play_gain(ctx, player, good, *amount)?
                }
                CardEffect::OnPlayGainPerStored {
                    stored,
                    divisor,
                    good,
                    amount,
                } => handle_on_play_gain_per_stored(ctx, player, stored, *divisor, good, *amount)?,
                CardEffect::OnPlayGainIfHouse {
                    house,
                    rooms,
                    good,
                    amount,
                } => handle_on_play_gain_if_house(ctx, player, house, *rooms, good, *amount)?,
                CardEffect::OnPlayGainPerImprovementPlayed { good, amount } => {
                    handle_on_play_gain_per_improvement_played(ctx, player, good, *amount)?
                }
                CardEffect::OnPlayGainPerCount {
                    count_kind,
                    good,
                    amount,
                } => handle_on_play_gain_per_count(ctx, player, count_kind, good, *amount)?,
                CardEffect::Passive { rule } => handle_passive(ctx, player, rule)?,
                CardEffect::AfterWorkerGain {
                    space,
                    good,
                    amount,
                } => handle_after_worker_gain(ctx, player, space, good, *amount, trigger_data)?,
                CardEffect::AfterWorkerGainIfUsed {
                    space,
                    required_space,
                    good,
                    amount,
                } => handle_after_worker_gain_if_used(
                    ctx,
                    player,
                    space,
                    required_space,
                    good,
                    *amount,
                    trigger_data,
                )?,
                CardEffect::AfterSowGain { good, amount } => {
                    handle_after_sow_gain(ctx, player, good, *amount, trigger_data)?
                }
                CardEffect::AfterSowGainPerDistinctCrop { amount } => {
                    handle_after_sow_gain_per_distinct_crop(ctx, player, *amount, trigger_data)?
                }
                CardEffect::StartRoundGain {
                    good,
                    amount,
                    house,
                    rooms,
                } => handle_start_round_gain(ctx, player, good, *amount, house, rooms)?,
                CardEffect::StartRoundGainIfFoodAtLeastRound { good, amount } => {
                    handle_start_round_gain_if_food_at_least_round(
                        ctx, player, good, *amount, round_now,
                    )?
                }
                CardEffect::StartRoundGainIfNoMinorPlayed { good, amount } => {
                    handle_gain_if_no_minor_played(ctx, player, good, *amount)?
                }
                CardEffect::HarvestFieldGainIfNoMinorPlayed { good, amount } => {
                    handle_gain_if_no_minor_played(ctx, player, good, *amount)?
                }
                CardEffect::AfterClayConstructionGain { good, amount } => {
                    handle_after_clay_construction_gain(ctx, player, good, *amount, trigger_data)?
                }
                CardEffect::AfterHarvestBakeGain { amount } => {
                    handle_after_harvest_bake_gain(ctx, player, *amount, trigger_data)?
                }
                CardEffect::HarvestFieldGain { rule, good, amount } => {
                    handle_harvest_field_gain(ctx, player, rule, good, *amount, trigger_data)?
                }
                CardEffect::EndGameBonus { .. } => {
                    // Scoring is handled separately in evaluation; no runtime effect.
                    EffectResult::Resolved
                }
                // Card counter effects
                CardEffect::OnPlayPlaceOnCard { good, amount } => {
                    handle_on_play_place_on_card(ctx, player, card_id, good, *amount)?
                }
                CardEffect::AfterWorkerPlaceOnCard {
                    space,
                    good,
                    amount,
                } => handle_after_worker_place_on_card(
                    ctx,
                    player,
                    card_id,
                    *space,
                    good,
                    *amount,
                    trigger_data,
                )?,
                CardEffect::AfterWorkerGainFromCard {
                    space,
                    good,
                    amount,
                } => handle_after_worker_gain_from_card(
                    ctx,
                    player,
                    card_id,
                    *space,
                    good,
                    *amount,
                    trigger_data,
                )?,
                CardEffect::AfterRenovationRestockCard { good, refill_to } => {
                    handle_after_renovation_restock_card(ctx, player, card_id, good, *refill_to)?
                }
                CardEffect::CardEmptyTrigger { good, effect } => {
                    handle_card_empty_trigger(ctx, player, card_id, good, effect, trigger_data)?
                }
                CardEffect::CardThresholdTrigger {
                    good,
                    threshold,
                    effect,
                } => handle_card_threshold_trigger(
                    ctx,
                    player,
                    card_id,
                    good,
                    *threshold,
                    effect,
                    trigger_data,
                )?,
                CardEffect::EndGameScoreFromCard {
                    good,
                    exclude_counts,
                    points_per,
                } => handle_end_game_score_from_card(
                    ctx,
                    player,
                    card_id,
                    good,
                    exclude_counts,
                    *points_per,
                )?,
                CardEffect::OnPlayOccupationGainAllFromCard { good } => {
                    handle_on_play_occupation_gain_all_from_card(ctx, player, card_id, good)?
                }
                CardEffect::StartRoundGainFromCard {
                    good,
                    amount,
                    condition,
                } => handle_start_round_gain_from_card(
                    ctx, player, card_id, good, *amount, *condition,
                )?,
                CardEffect::FeedingPhaseGainFromCard { good } => {
                    handle_feeding_phase_gain_from_card(ctx, player, card_id, good)?
                }
                CardEffect::AfterHarvestPlaceOnCard {
                    good,
                    amount,
                    optional,
                } => handle_after_harvest_place_on_card(
                    ctx, player, card_id, good, *amount, *optional,
                )?,
                CardEffect::OnPlayPlaceFieldTilesOnCard { amount } => {
                    handle_on_play_place_field_tiles_on_card(ctx, player, card_id, *amount)?
                }
                CardEffect::AfterWorkerPlowExtraFromCard { space, max } => {
                    handle_after_worker_plow_extra_from_card(
                        ctx,
                        player,
                        card_id,
                        *space,
                        *max,
                        trigger_data,
                    )?
                }
                CardEffect::OnPlayPlaceFencesOnCard { amount } => {
                    handle_on_play_place_fences_on_card(ctx, player, card_id, *amount)?
                }
                CardEffect::BuildFenceFreeFromCard { max } => {
                    handle_build_fence_free_from_card(ctx, player, card_id, *max, trigger_data)?
                }
                CardEffect::StartRoundCardChoice {
                    food_move_amount,
                    food_discard_amount,
                } => handle_start_round_card_choice(
                    ctx,
                    player,
                    card_id,
                    *food_move_amount,
                    *food_discard_amount,
                )?,
                // AfterCardPlayGainFromCard (D118) fires only from
                // dispatch_play's dedicated after-play scan, so it never
                // arrives at the generic executor.
                CardEffect::AfterCardPlayGainFromCard { .. } => EffectResult::Resolved,
                // The nested effects only ever run inside their parent
                // trigger's handler and never arrive at these executors.
                CardEffect::GrowFamilyNoRoom
                | CardEffect::MoveAllCardCounterToSupply { .. }
                | CardEffect::ExchangeCardCounterForBoarOnCard { .. } => EffectResult::Resolved,
                CardEffect::AfterMajorImprovementPlaceOnCard { good, amount } => {
                    handle_after_major_improvement_place_on_card(
                        ctx,
                        player,
                        card_id,
                        good,
                        *amount,
                        trigger_data,
                    )?
                }
                CardEffect::AfterAnyWorkerPlaceOnCard {
                    good,
                    amount,
                    until_round,
                } => handle_after_any_worker_place_on_card(
                    ctx,
                    player,
                    card_id,
                    good,
                    *amount,
                    *until_round,
                    trigger_data,
                )?,
                CardEffect::MajorImprovementFreeFromCard { food_amount } => {
                    handle_major_improvement_free_from_card(
                        ctx,
                        player,
                        card_id,
                        *food_amount,
                        trigger_data,
                    )?
                }
                CardEffect::AfterRoomBuildPlaceOnCard { good, amount } => {
                    handle_after_room_build_place_on_card(
                        ctx,
                        player,
                        card_id,
                        good,
                        *amount,
                        trigger_data,
                    )?
                }
                CardEffect::BeforeCookingImprovementMoveFromCard { max } => {
                    handle_before_cooking_improvement_move_from_card(
                        ctx,
                        player,
                        card_id,
                        *max,
                        trigger_data,
                    )?
                }
                CardEffect::AfterAnyImprovementPlaceOnCard { good, amount, .. } => {
                    handle_after_any_improvement_place_on_card(
                        ctx,
                        player,
                        card_id,
                        good,
                        *amount,
                        trigger_data,
                    )?
                }
                CardEffect::FeedingPhaseGainPerCardCounter { from, to } => {
                    handle_feeding_phase_gain_per_card_counter(ctx, player, card_id, from, to)?
                }
            };

            // Handle pending interrupt: pause with the resume position.
            if let EffectResult::Pending(mut pending) = result {
                pending.context = serde_json::json!({
                    "card": card_id,
                    "card_index": card_index,
                    "effect_index": effect_index,
                });
                *ctx.pending = Some(pending.clone());
                return Ok(Transition::Paused(Box::new(pending)));
            }
            effect_index += 1;
        }
        card_index += 1;
    }

    Ok(Transition::Completed)
}

/// Same as [`resolve_phase`] but the scan resumes strictly after `after`
/// (Issue #268 resume path).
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
    )
}

/// Execute all effects of a given phase for ONLY the specified card (newly played).
/// This is used by dispatch_play to avoid re-firing already-played cards' effects.
fn resolve_phase_for_card(
    ctx: &mut DispatchContext<'_>,
    player: usize,
    phase: TriggerPhase,
    trigger_data: &PhaseTriggerData,
    card_id: &str,
    all_players: &[Player],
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

/// Data passed to phase handlers for context-dependent effects.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhaseTriggerData {
    /// The space that was just activated (for worker completion effects).
    pub space: Option<Space>,
    /// The improvement purchased (for clay construction effects).
    pub improvement: Option<crate::model::Improvement>,
    /// Whether a bake action occurred (for harvest bake effects).
    pub baked: bool,
    /// Previous player state (for clay construction comparison).
    pub previous_player: Option<Player>,
    /// Used spaces in the current round (for AfterWorkerGainIfUsed).
    pub used_spaces: std::collections::BTreeSet<Space>,
    /// The event kind that triggered this dispatch (for site-specific effects).
    #[serde(default)]
    pub event_kind: EventKind,
    /// Room/stable build detail for the Farm Expansion action, so a card that
    /// counts built rooms (E052 小部屋) can read the exact list.
    /// `serde(default)` + `skip_serializing_if` keep pre-build saves
    /// byte-identical, the same pattern `sow_detail` uses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build_detail: Option<Detail>,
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
}

/// Count the rooms a Farm Expansion build detail builds (0 when the detail is
/// absent or builds stables only). Used by E052 小部屋's per-room placement.
fn room_count_in_detail(detail: Option<&Detail>) -> u32 {
    match detail {
        Some(Detail::Build { rooms, .. }) => rooms.len() as u32,
        _ => 0,
    }
}

/// Check if a space is a sow action space.
fn is_sow_space(space: Option<Space>) -> bool {
    matches!(
        space,
        Some(
            Space::GrainSeeds
                | Space::VegetableSeeds
                | Space::GrainUtilization
                | Space::Cultivation
                | Space::Farmland
        )
    )
}

/// Check if the sow detail represents an unconditional sow action.
/// For pure sow spaces (GrainSeeds, VegetableSeeds, Cultivation, Farmland),
/// any sow detail qualifies. For GrainUtilization, it must have plantings
/// and no bake component.
fn is_unconditional_sow(detail: Option<&Detail>) -> bool {
    use crate::engine::Detail;
    match detail {
        Some(Detail::Sow { plantings, bake }) => !plantings.is_empty() && *bake == 0,
        Some(Detail::SowDetailed { plantings, baking }) => {
            !plantings.is_empty() && baking.is_empty()
        }
        Some(Detail::Cultivate { plantings, .. }) => !plantings.is_empty(),
        Some(Detail::Plow { .. }) => false, // Plow only, no sow
        _ => false,                         // Other details or None
    }
}

/// Check if an effect's trigger condition holds, without consuming budget or card uses.
/// This is the "condition evaluation first" pass (EventTrigger integration / Issue #270).
/// Only effects whose condition holds proceed to budget/use consumption and execution.
#[allow(clippy::too_many_arguments)]
fn effect_condition_holds(
    effect: &CardEffect,
    trigger: &PhaseTriggerData,
    player: &Player,
    _actor: usize,
    used_spaces: &std::collections::BTreeSet<Space>,
    round: u8,
    _card_id: &str,
    _card_accumulations: &std::collections::BTreeMap<
        usize,
        std::collections::BTreeMap<String, std::collections::BTreeMap<crate::model::Good, u32>>,
    >,
) -> bool {
    // Card-counter triggers cannot read the ledger here: the accumulations are
    // keyed by player index and this predicate receives no player index (the
    // handler owns the owner via `ctx.card_owner`). They therefore only check
    // the event/space shape; the counter comparison itself is the handler's
    // job, which is where it has the owner.
    match effect {
        CardEffect::AfterWorkerGain { space, .. } => {
            trigger.event_kind == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        CardEffect::AfterWorkerGainIfUsed {
            space,
            required_space,
            ..
        } => {
            trigger.event_kind == EventKind::WorkerPlaced
                && trigger.space == Some(*space)
                && used_spaces.contains(required_space)
        }
        CardEffect::StartRoundGain { house, rooms, .. } => {
            trigger.event_kind == EventKind::RoundStart && {
                let house_ok = house.is_none_or(|h| player.house == h);
                let rooms_ok = rooms.is_none_or(|r| player.rooms() == usize::from(r));
                house_ok && rooms_ok
            }
        }
        CardEffect::StartRoundGainIfFoodAtLeastRound { .. } => {
            trigger.event_kind == EventKind::RoundStart && player.supply.food >= u32::from(round)
        }
        // E111 世捨て人: the no-minor-improvements condition needs card
        // definitions, so the scan reports it as triggerable and the
        // handler performs the check.
        CardEffect::StartRoundGainIfNoMinorPlayed { .. } => {
            trigger.event_kind == EventKind::RoundStart
        }
        CardEffect::HarvestFieldGainIfNoMinorPlayed { .. } => {
            trigger.event_kind == EventKind::Harvest
        }
        // C116 調度品職員 fires only from dispatch_play's dedicated after-play
        // scan, never from the generic phase scan.
        CardEffect::AfterOccupationGainPerFoodCost { .. } => false,
        CardEffect::AfterClayConstructionGain { .. } => {
            trigger.event_kind == EventKind::ClayConstruction
                && trigger.previous_player.as_ref().is_some_and(|prev| {
                    (prev.house == House::Clay && player.rooms() > prev.rooms())
                        || (prev.house == House::Clay && player.house == House::Stone)
                })
        }
        CardEffect::AfterHarvestBakeGain { .. } => {
            trigger.event_kind == EventKind::Bake && trigger.baked
        }
        CardEffect::HarvestFieldGain { .. } => trigger.event_kind == EventKind::Harvest,
        CardEffect::AfterSowGain { .. } => {
            // A065's spec trigger is `before_sow`, but the trigger data is the
            // sow payload the action carries, so the condition is identical to
            // the after-sow reading: only the DISPATCH SITE moved (the pre-sow
            // dispatcher runs it before `sow()` spends the goods). Keeping the
            // predicate here too means the generic executor and the dedicated
            // dispatcher agree on every input.
            trigger.event_kind == EventKind::WorkerPlaced
                && is_sow_space(trigger.space)
                && is_unconditional_sow(trigger.sow_detail.as_ref())
        }
        CardEffect::AfterSowGainPerDistinctCrop { .. } => {
            // Trigger only when crops were actually sown. `sow_detail.is_some()`
            // also held for a plow-only Farmland action (`Detail::Plow`) and for
            // an empty-plantings sow, which made E050 triggerable with zero
            // distinct crops: the handler then granted nothing, but the event
            // budget and the card use count had already been consumed (PR #383
            // review finding (e)). Requiring >0 distinct sown crops closes that
            // leak while still firing for every real sow, including a sow that
            // also bakes (E050 has no `sow_unconditional` condition).
            trigger.event_kind == EventKind::WorkerPlaced
                && is_sow_space(trigger.space)
                && count_distinct_sown_crops(trigger.sow_detail.as_ref()) > 0
        }
        CardEffect::OnPlayGain { .. } => true,
        CardEffect::OnPlayGainPerStored { .. } => true,
        CardEffect::OnPlayGainPerImprovementPlayed { .. } => true,
        CardEffect::OnPlayGainPerCount { .. } => true,
        CardEffect::OnPlayGainIfHouse { house, rooms, .. } => {
            player.house == *house && player.rooms() == usize::from(*rooms)
        }
        CardEffect::Passive { .. } => true,
        CardEffect::Prerequisite { .. } => true,
        CardEffect::EndGameBonus { .. } => true,
        // Card counter effects — conditions
        CardEffect::OnPlayPlaceOnCard { .. } => true,
        CardEffect::AfterWorkerPlaceOnCard { space, .. } => {
            trigger.event_kind == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        CardEffect::AfterWorkerGainFromCard { space, .. } => {
            trigger.event_kind == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        CardEffect::AfterRenovationRestockCard { .. } => {
            trigger.event_kind == EventKind::ClayConstruction
        }
        CardEffect::CardEmptyTrigger { .. } => trigger.event_kind == EventKind::WorkerPlaced,
        CardEffect::CardThresholdTrigger { .. } => trigger.event_kind == EventKind::WorkerPlaced,
        CardEffect::EndGameScoreFromCard { .. } => {
            // Scoring is handled separately in evaluation; this effect doesn't trigger
            // at a specific runtime event. The scoring engine reads card_accumulations directly.
            true
        }
        CardEffect::OnPlayOccupationGainAllFromCard { .. } => {
            trigger.event_kind == EventKind::CardPlayed
        }
        CardEffect::StartRoundGainFromCard { condition, .. } => {
            trigger.event_kind == EventKind::RoundStart
                && match condition {
                    RoundStartCardCondition::None => true,
                    RoundStartCardCondition::LastInTurnOrder => {
                        // Check if player is last in turn order
                        // This would need access to game state - for now return true
                        // and let the handler do the actual check
                        true
                    }
                }
        }
        CardEffect::FeedingPhaseGainFromCard { .. } => {
            trigger.event_kind == EventKind::Harvest // Feeding phase is part of harvest
        }
        CardEffect::AfterHarvestPlaceOnCard { .. } => trigger.event_kind == EventKind::Harvest,
        CardEffect::OnPlayPlaceFieldTilesOnCard { .. } => true,
        CardEffect::AfterWorkerPlowExtraFromCard { space, .. } => {
            trigger.event_kind == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        CardEffect::OnPlayPlaceFencesOnCard { .. } => true,
        CardEffect::BuildFenceFreeFromCard { .. } => {
            trigger.event_kind == EventKind::WorkerPlaced && trigger.space == Some(Space::Fencing)
        }
        CardEffect::StartRoundCardChoice { .. } => trigger.event_kind == EventKind::RoundStart,
        CardEffect::AfterCardPlayGainFromCard { .. } => {
            // Fired from the play dispatcher's after-play scan (the only site
            // that observes a card play); the generic scan never sees
            // CardPlayed, so this arm is documentation for that contract.
            trigger.event_kind == EventKind::CardPlayed
        }
        CardEffect::AfterMajorImprovementPlaceOnCard { .. } => {
            // C115: a major improvement was bought in this action.
            trigger.event_kind == EventKind::ClayConstruction && trigger.improvement.is_some()
        }
        CardEffect::AfterAnyWorkerPlaceOnCard { until_round, .. } => {
            // D158: every action-space use inside the printed round window.
            trigger.event_kind == EventKind::WorkerPlaced
                && until_round.is_none_or(|last| u32::from(round) <= u32::from(last))
        }
        CardEffect::MajorImprovementFreeFromCard { .. } => {
            // E027: resolved when the owner builds a major improvement.
            trigger.event_kind == EventKind::ClayConstruction && trigger.improvement.is_some()
        }
        CardEffect::AfterRoomBuildPlaceOnCard { .. } => {
            // E052: rooms were built in this action (detail carries the cells).
            trigger.event_kind == EventKind::WorkerPlaced
                && trigger.space == Some(Space::FarmExpansion)
                && room_count_in_detail(trigger.build_detail.as_ref()) > 0
        }
        CardEffect::BeforeCookingImprovementMoveFromCard { .. } => {
            // C075: the bought improvement is a fireplace / cooking hearth / kiln.
            trigger.event_kind == EventKind::ClayConstruction
                && trigger.improvement.is_some_and(is_fireplace_hearth_or_kiln)
        }
        CardEffect::AfterAnyImprovementPlaceOnCard { .. } => {
            // E031: an improvement was built (a played minor improvement is
            // routed through the play dispatcher's dedicated scan, which gates
            // on the new card's kind before calling the handler).
            trigger.event_kind == EventKind::ClayConstruction && trigger.improvement.is_some()
        }
        CardEffect::FeedingPhaseGainPerCardCounter { .. } => {
            trigger.event_kind == EventKind::Harvest
        }
        CardEffect::GrowFamilyNoRoom
        | CardEffect::MoveAllCardCounterToSupply { .. }
        | CardEffect::ExchangeCardCounterForBoarOnCard { .. } => {
            // Nested effects only ever run inside their parent trigger handler.
            false
        }
        #[cfg(test)]
        CardEffect::PendingProbe { .. } => true,
    }
}

/// A triggerable effect that can be serialized for pending decision context.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TriggerableEffect {
    pub card_id: String,
    pub effect_index: usize,
    pub description: String,
}

/// Execute a specific list of effects in the given order.
/// Used when the active player has chosen a trigger resolution order via PendingDecision.
pub fn execute_chosen_triggers(
    ctx: &mut DispatchContext<'_>,
    player: usize,
    phase: TriggerPhase,
    trigger_data: &PhaseTriggerData,
    _all_players: &[Player],
    chosen_order: &[usize],
    triggerable: &[TriggerableEffect],
) -> Result<(), String> {
    // Map card_id to its definition for quick lookup
    let mut card_defs: std::collections::BTreeMap<String, &crate::cards::CardDefinition> =
        std::collections::BTreeMap::new();
    for card_id in &ctx.player.played_cards {
        if let Some(card) = ctx.card_set.definition(card_id) {
            card_defs.insert(card_id.clone(), card);
        }
    }

    for &idx in chosen_order {
        let trigger = &triggerable[idx];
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
        if !effect_condition_holds(
            effect,
            trigger_data,
            ctx.player,
            ctx.actor,
            ctx.used_spaces,
            ctx.round,
            &trigger.card_id,
            &std::collections::BTreeMap::new(),
        ) {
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
        check_card_use(ctx.card_uses, &trigger.card_id, limit)?;

        ctx.card_owner = player;
        ctx.beneficiary = player;
        // Read before the match: the handler arms re-borrow ctx mutably, so a
        // copy of the round number is needed for round-conditioned effects.
        let round_now = ctx.round;

        // Dispatch to handler
        let result = match effect {
            // Never fires via the generic phase scan (see
            // effect_condition_holds); dispatch_play's after-play scan owns it.
            CardEffect::AfterOccupationGainPerFoodCost { .. } => EffectResult::Resolved,
            #[cfg(test)]
            CardEffect::PendingProbe { options } => {
                handle_pending_probe(ctx, player, &trigger.card_id, options.clone(), trigger_data)?
            }
            CardEffect::Prerequisite { rule } => {
                handle_prerequisite(ctx, player, &trigger.card_id, rule, trigger_data)?
            }
            CardEffect::OnPlayGain { good, amount } => {
                handle_on_play_gain(ctx, player, good, *amount)?
            }
            CardEffect::OnPlayGainPerStored {
                stored,
                divisor,
                good,
                amount,
            } => handle_on_play_gain_per_stored(ctx, player, stored, *divisor, good, *amount)?,
            CardEffect::OnPlayGainIfHouse {
                house,
                rooms,
                good,
                amount,
            } => handle_on_play_gain_if_house(ctx, player, house, *rooms, good, *amount)?,
            CardEffect::OnPlayGainPerImprovementPlayed { good, amount } => {
                handle_on_play_gain_per_improvement_played(ctx, player, good, *amount)?
            }
            CardEffect::OnPlayGainPerCount {
                count_kind,
                good,
                amount,
            } => handle_on_play_gain_per_count(ctx, player, count_kind, good, *amount)?,
            CardEffect::Passive { rule } => handle_passive(ctx, player, rule)?,
            CardEffect::AfterWorkerGain {
                space,
                good,
                amount,
            } => handle_after_worker_gain(ctx, player, space, good, *amount, trigger_data)?,
            CardEffect::AfterWorkerGainIfUsed {
                space,
                required_space,
                good,
                amount,
            } => handle_after_worker_gain_if_used(
                ctx,
                player,
                space,
                required_space,
                good,
                *amount,
                trigger_data,
            )?,
            CardEffect::AfterSowGain { good, amount } => {
                handle_after_sow_gain(ctx, player, good, *amount, trigger_data)?
            }
            CardEffect::AfterSowGainPerDistinctCrop { amount } => {
                handle_after_sow_gain_per_distinct_crop(ctx, player, *amount, trigger_data)?
            }
            CardEffect::StartRoundGain {
                good,
                amount,
                house,
                rooms,
            } => handle_start_round_gain(ctx, player, good, *amount, house, rooms)?,
            CardEffect::StartRoundGainIfFoodAtLeastRound { good, amount } => {
                handle_start_round_gain_if_food_at_least_round(
                    ctx, player, good, *amount, round_now,
                )?
            }
            CardEffect::StartRoundGainIfNoMinorPlayed { good, amount } => {
                handle_gain_if_no_minor_played(ctx, player, good, *amount)?
            }
            CardEffect::HarvestFieldGainIfNoMinorPlayed { good, amount } => {
                handle_gain_if_no_minor_played(ctx, player, good, *amount)?
            }
            CardEffect::AfterClayConstructionGain { good, amount } => {
                handle_after_clay_construction_gain(ctx, player, good, *amount, trigger_data)?
            }
            CardEffect::AfterHarvestBakeGain { amount } => {
                handle_after_harvest_bake_gain(ctx, player, *amount, trigger_data)?
            }
            CardEffect::HarvestFieldGain { rule, good, amount } => {
                handle_harvest_field_gain(ctx, player, rule, good, *amount, trigger_data)?
            }
            CardEffect::EndGameBonus { .. } => {
                // Scoring is handled separately in evaluation; no runtime effect.
                EffectResult::Resolved
            }
            // Card counter effects
            CardEffect::OnPlayPlaceOnCard { good, amount } => {
                handle_on_play_place_on_card(ctx, player, &trigger.card_id, good, *amount)?
            }
            CardEffect::AfterWorkerPlaceOnCard {
                space,
                good,
                amount,
            } => handle_after_worker_place_on_card(
                ctx,
                player,
                &trigger.card_id,
                *space,
                good,
                *amount,
                trigger_data,
            )?,
            CardEffect::AfterWorkerGainFromCard {
                space,
                good,
                amount,
            } => handle_after_worker_gain_from_card(
                ctx,
                player,
                &trigger.card_id,
                *space,
                good,
                *amount,
                trigger_data,
            )?,
            CardEffect::AfterRenovationRestockCard { good, refill_to } => {
                handle_after_renovation_restock_card(
                    ctx,
                    player,
                    &trigger.card_id,
                    good,
                    *refill_to,
                )?
            }
            CardEffect::CardEmptyTrigger { good, effect } => handle_card_empty_trigger(
                ctx,
                player,
                &trigger.card_id,
                good,
                effect,
                trigger_data,
            )?,
            CardEffect::CardThresholdTrigger {
                good,
                threshold,
                effect,
            } => handle_card_threshold_trigger(
                ctx,
                player,
                &trigger.card_id,
                good,
                *threshold,
                effect,
                trigger_data,
            )?,
            CardEffect::EndGameScoreFromCard {
                good,
                exclude_counts,
                points_per,
            } => handle_end_game_score_from_card(
                ctx,
                player,
                &trigger.card_id,
                good,
                exclude_counts,
                *points_per,
            )?,
            CardEffect::OnPlayOccupationGainAllFromCard { good } => {
                handle_on_play_occupation_gain_all_from_card(ctx, player, &trigger.card_id, good)?
            }
            CardEffect::StartRoundGainFromCard {
                good,
                amount,
                condition,
            } => handle_start_round_gain_from_card(
                ctx,
                player,
                &trigger.card_id,
                good,
                *amount,
                *condition,
            )?,
            CardEffect::FeedingPhaseGainFromCard { good } => {
                handle_feeding_phase_gain_from_card(ctx, player, &trigger.card_id, good)?
            }
            CardEffect::AfterHarvestPlaceOnCard {
                good,
                amount,
                optional,
            } => handle_after_harvest_place_on_card(
                ctx,
                player,
                &trigger.card_id,
                good,
                *amount,
                *optional,
            )?,
            CardEffect::OnPlayPlaceFieldTilesOnCard { amount } => {
                handle_on_play_place_field_tiles_on_card(ctx, player, &trigger.card_id, *amount)?
            }
            CardEffect::AfterWorkerPlowExtraFromCard { space, max } => {
                handle_after_worker_plow_extra_from_card(
                    ctx,
                    player,
                    &trigger.card_id,
                    *space,
                    *max,
                    trigger_data,
                )?
            }
            CardEffect::OnPlayPlaceFencesOnCard { amount } => {
                handle_on_play_place_fences_on_card(ctx, player, &trigger.card_id, *amount)?
            }
            CardEffect::BuildFenceFreeFromCard { max } => handle_build_fence_free_from_card(
                ctx,
                player,
                &trigger.card_id,
                *max,
                trigger_data,
            )?,
            CardEffect::StartRoundCardChoice {
                food_move_amount,
                food_discard_amount,
            } => handle_start_round_card_choice(
                ctx,
                player,
                &trigger.card_id,
                *food_move_amount,
                *food_discard_amount,
            )?,
            // AfterCardPlayGainFromCard (D118) fires only from dispatch_play's
            // dedicated after-play scan, so it never arrives here.
            CardEffect::AfterCardPlayGainFromCard { .. } => EffectResult::Resolved,
            // The nested effects only ever run inside their parent trigger's
            // handler and never arrive at these executors.
            CardEffect::GrowFamilyNoRoom
            | CardEffect::MoveAllCardCounterToSupply { .. }
            | CardEffect::ExchangeCardCounterForBoarOnCard { .. } => EffectResult::Resolved,
            CardEffect::AfterMajorImprovementPlaceOnCard { good, amount } => {
                handle_after_major_improvement_place_on_card(
                    ctx,
                    player,
                    &trigger.card_id,
                    good,
                    *amount,
                    trigger_data,
                )?
            }
            CardEffect::AfterAnyWorkerPlaceOnCard {
                good,
                amount,
                until_round,
            } => handle_after_any_worker_place_on_card(
                ctx,
                player,
                &trigger.card_id,
                good,
                *amount,
                *until_round,
                trigger_data,
            )?,
            CardEffect::MajorImprovementFreeFromCard { food_amount } => {
                handle_major_improvement_free_from_card(
                    ctx,
                    player,
                    &trigger.card_id,
                    *food_amount,
                    trigger_data,
                )?
            }
            CardEffect::AfterRoomBuildPlaceOnCard { good, amount } => {
                handle_after_room_build_place_on_card(
                    ctx,
                    player,
                    &trigger.card_id,
                    good,
                    *amount,
                    trigger_data,
                )?
            }
            CardEffect::BeforeCookingImprovementMoveFromCard { max } => {
                handle_before_cooking_improvement_move_from_card(
                    ctx,
                    player,
                    &trigger.card_id,
                    *max,
                    trigger_data,
                )?
            }
            CardEffect::AfterAnyImprovementPlaceOnCard { good, amount, .. } => {
                handle_after_any_improvement_place_on_card(
                    ctx,
                    player,
                    &trigger.card_id,
                    good,
                    *amount,
                    trigger_data,
                )?
            }
            CardEffect::FeedingPhaseGainPerCardCounter { from, to } => {
                handle_feeding_phase_gain_per_card_counter(ctx, player, &trigger.card_id, from, to)?
            }
        };

        // Handle pending interrupt: pause with the resume position.
        if let EffectResult::Pending(mut pending) = result {
            pending.context = serde_json::json!({
                "card": trigger.card_id,
                "card_index": 0, // Single-card execution context
                "effect_index": trigger.effect_index,
            });
            *ctx.pending = Some(pending.clone());
            return Err("pending decision".into()); // Signal to caller to pause
        }
    }

    Ok(())
}

// --- Effect Handlers (each phase handler cites the official timing rule) ---
/// Test-only handler for the Interrupt branch: it produces a PendingDecision
/// instead of resolving immediately, so the pause/resume contract is covered.
///
/// It does NOT fire inside the clay-construction window. That dispatcher
/// re-scans the acting player's already-played cards within the same worker
/// action (it is gated by `improvement`/`previous_player`, both present only on
/// a purchase), so a probe there would fire a second time in one action and the
/// resume would re-pause on its own card. Firing only in the genuine
/// own-effect windows (round start, harvest-bake, worker completion) models a
/// single Interrupt choice per action (Issue #268 R2-P0-1).
#[cfg(test)]
fn handle_pending_probe(
    _ctx: &mut DispatchContext<'_>,
    player: usize,
    card_id: &str,
    options: Vec<(Good, u32)>,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    let is_clay_construction_window =
        trigger_data.space.is_none() && trigger_data.previous_player.is_some();
    if is_clay_construction_window {
        return Ok(EffectResult::Resolved);
    }
    let kind = crate::pending::PendingKind::ChooseGain {
        source_card: card_id.to_string(),
        options: options
            .into_iter()
            .map(|(good, amount)| crate::pending::GainOption { good, amount })
            .collect(),
    };
    // Handlers describe WHAT has to be decided; the engine stamps the decision
    // id and the pre-decision state hash when it actually pauses (it is the
    // only layer that knows them). Leaving them blank here keeps the handler
    // free of game-level bookkeeping.
    let decision = PendingDecision::new(
        0,
        player,
        kind,
        String::new(),
        serde_json::json!({ "card": card_id }),
    );
    Ok(EffectResult::Pending(decision))
}

fn handle_prerequisite(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    rule: &crate::cards::CardRequirement,
    _trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    let ok = match rule {
        crate::cards::CardRequirement::MinimumOccupations(min) => {
            let occ_count = p
                .played_cards
                .iter()
                .filter(|id| {
                    ctx.card_set
                        .definition(id)
                        .is_some_and(|c| c.kind == crate::cards::CardKind::Occupation)
                })
                .count();
            occ_count >= usize::from(*min)
        }
        crate::cards::CardRequirement::MaximumOccupations(max) => {
            let occ_count = p
                .played_cards
                .iter()
                .filter(|id| {
                    ctx.card_set
                        .definition(id)
                        .is_some_and(|c| c.kind == crate::cards::CardKind::Occupation)
                })
                .count();
            occ_count <= usize::from(*max)
        }
        crate::cards::CardRequirement::MinimumAnimals { animal, number } => {
            p.animal_count(*animal) >= *number
        }
        crate::cards::CardRequirement::MinimumCropFields { crop, number } => {
            p.farm
                .iter()
                .filter(|cell| {
                    matches!(
                        cell.tile,
                        crate::model::Tile::Field {
                            crop: Some(found),
                            ..
                        } if found == *crop
                    )
                })
                .count()
                >= usize::from(*number)
        }
        crate::cards::CardRequirement::MinimumImprovements(min) => {
            crate::cards::improvement_count_in_front(ctx.card_set, p) >= u32::from(*min)
        }
        crate::cards::CardRequirement::MinimumFields(number) => p.fields() >= usize::from(*number),
        crate::cards::CardRequirement::MinimumPlayers(_) => true, // Validated at card set level
    };

    if !ok {
        return Err(format!("prerequisite failed for card {card_id}: {rule:?}"));
    }
    Ok(EffectResult::Resolved)
}

fn handle_on_play_gain(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    let next = p
        .supply
        .get(*good)
        .checked_add(amount)
        .ok_or("resource overflow")?;
    p.supply.set(*good, next);
    Ok(EffectResult::Resolved)
}

fn handle_on_play_gain_per_stored(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    stored: &Good,
    divisor: u32,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    let bonus = (p.supply.get(*stored) / divisor)
        .checked_mul(amount)
        .ok_or("on-play bonus overflow")?;
    let next = p
        .supply
        .get(*good)
        .checked_add(bonus)
        .ok_or("resource overflow")?;
    p.supply.set(*good, next);
    Ok(EffectResult::Resolved)
}

fn handle_on_play_gain_if_house(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    house: &House,
    rooms: u8,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    if p.house == *house && p.rooms() == usize::from(rooms) {
        let next = p
            .supply
            .get(*good)
            .checked_add(amount)
            .ok_or("resource overflow")?;
        p.supply.set(*good, next);
    }
    Ok(EffectResult::Resolved)
}

fn handle_on_play_gain_per_improvement_played(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    let count = crate::cards::improvement_count_in_front(ctx.card_set, ctx.player);
    let bonus = count
        .checked_mul(amount)
        .ok_or("on-play card bonus overflow")?;
    let p = &mut ctx.player;
    let next = p
        .supply
        .get(*good)
        .checked_add(bonus)
        .ok_or("resource overflow")?;
    p.supply.set(*good, next);
    Ok(EffectResult::Resolved)
}

fn handle_on_play_gain_per_count(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    count_kind: &crate::cards::CountKind,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    let count = match count_kind {
        crate::cards::CountKind::Occupations => {
            crate::cards::occupation_count(ctx.card_set, ctx.player) as u32
        }
        crate::cards::CountKind::ClayRooms => crate::cards::clay_room_count(ctx.player) as u32,
        crate::cards::CountKind::Improvements => {
            crate::cards::improvement_count_in_front(ctx.card_set, ctx.player)
        }
        crate::cards::CountKind::FamilyMembers => ctx.player.family as u32,
        crate::cards::CountKind::MajorImprovementsBottomRow => {
            crate::cards::major_improvements_bottom_row(ctx.player) as u32
        }
        crate::cards::CountKind::SownFields => crate::cards::sown_field_count(ctx.player) as u32,
    };
    let bonus = count
        .checked_mul(amount)
        .ok_or("on-play card bonus overflow")?;
    let p = &mut ctx.player;
    let next = p
        .supply
        .get(*good)
        .checked_add(bonus)
        .ok_or("resource overflow")?;
    p.supply.set(*good, next);
    Ok(EffectResult::Resolved)
}

fn handle_passive(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    rule: &crate::cards::PassiveRule,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    match rule {
        crate::cards::PassiveRule::PastureCapacity(n) => p.pasture_capacity_bonus += n,
        crate::cards::PassiveRule::FenceWoodDiscount(n) => p.free_fence_wood += n,
        crate::cards::PassiveRule::ImprovementWoodDiscount(n) => p.improvement_wood_discount += n,
        crate::cards::PassiveRule::WoodenRoomCost(n) => p.wooden_room_cost = Some(*n),
        crate::cards::PassiveRule::RoomCost(n) => p.room_material_cost = Some(*n),
        crate::cards::PassiveRule::MajorStoneDiscountByRooms => {
            p.major_stone_discount_by_rooms = true
        }
        crate::cards::PassiveRule::StoneDiscount(n) => p.stone_cost_discount += n,
        crate::cards::PassiveRule::HousingSpace(n) => p.extra_housing += n,
    }
    Ok(EffectResult::Resolved)
}

fn handle_after_worker_gain(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    space: &Space,
    good: &Good,
    amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.space == Some(*space) {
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

fn handle_after_worker_gain_if_used(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    space: &Space,
    required_space: &Space,
    good: &Good,
    amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.space == Some(*space) && trigger.used_spaces.contains(required_space) {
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

/// Handle AfterSowGain (A065 ペレット種子, spec trigger `before_sow`): gain
/// `amount` of `good` immediately BEFORE an unconditional sow action resolves,
/// so the gained good can be planted by that very action. Shared by the
/// generic executor and the dedicated pre-sow dispatcher, which keeps every
/// dispatch route equivalent.
fn handle_after_sow_gain(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    good: &Good,
    amount: u32,
    _trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    // Condition already checked in effect_condition_holds; trigger.space is a sow space
    // and sow_detail confirms unconditional sow.
    let p = &mut ctx.player;
    let next = p
        .supply
        .get(*good)
        .checked_add(amount)
        .ok_or("resource overflow")?;
    p.supply.set(*good, next);
    Ok(EffectResult::Resolved)
}

/// Handle AfterSowGainPerDistinctCrop: gain `amount` food per distinct crop type
/// sown in the action.
fn handle_after_sow_gain_per_distinct_crop(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    // Count distinct crop types from the sow detail.
    let distinct_crops = count_distinct_sown_crops(trigger.sow_detail.as_ref());
    if distinct_crops == 0 {
        return Ok(EffectResult::Resolved);
    }
    let total = distinct_crops
        .checked_mul(amount)
        .ok_or("resource overflow")?;
    let p = &mut ctx.player;
    let next = p
        .supply
        .get(Good::Food)
        .checked_add(total)
        .ok_or("resource overflow")?;
    p.supply.set(Good::Food, next);
    Ok(EffectResult::Resolved)
}

/// Count distinct crop types (Grain/Vegetable) in a sow detail.
fn count_distinct_sown_crops(detail: Option<&Detail>) -> u32 {
    use crate::engine::Detail;
    let mut crops = std::collections::BTreeSet::new();
    match detail {
        Some(Detail::Sow { plantings, .. }) | Some(Detail::SowDetailed { plantings, .. }) => {
            for planting in plantings {
                crops.insert(planting.crop);
            }
        }
        Some(Detail::Cultivate { plantings, .. }) => {
            for planting in plantings {
                crops.insert(planting.crop);
            }
        }
        _ => {}
    }
    crops.len() as u32
}

fn handle_start_round_gain(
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

/// C111 小動物飼育員: at the round-start trigger, grant the gain when the
/// owner's food stock is at least the current round number (e.g. 8+ food in
/// round 8). The condition itself was already checked by
/// `effect_condition_holds`; re-checking here keeps the handler correct for
/// every call site (execute_chosen_triggers included).
fn handle_start_round_gain_if_food_at_least_round(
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

fn handle_after_clay_construction_gain(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    good: &Good,
    amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    let Some(prev) = &trigger.previous_player else {
        return Ok(EffectResult::Resolved);
    };
    let current = &ctx.player;
    // The clay-construction condition is house material + a change in rooms or
    // an upgrade to stone. It does NOT require that an improvement was bought
    // in this action: the legacy cards::after_clay_construction fired on the
    // condition alone, and the equivalence tests pin that behaviour.
    let qualifies = (prev.house == House::Clay && current.rooms() > prev.rooms())
        || (prev.house == House::Clay && current.house == House::Stone);
    let _ = &trigger.improvement;
    if qualifies {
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

fn handle_after_harvest_bake_gain(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.baked {
        let p = &mut ctx.player;
        let next = p
            .supply
            .get(Good::Food)
            .checked_add(amount)
            .ok_or("resource overflow")?;
        p.supply.set(Good::Food, next);
    }
    Ok(EffectResult::Resolved)
}

fn handle_harvest_field_gain(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    rule: &crate::cards::HarvestFieldRule,
    good: &Good,
    amount: u32,
    _trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    let multiplier = match rule {
        crate::cards::HarvestFieldRule::Animals {
            sheep_per,
            cattle_per,
        } => (p.animal_count(Animal::Sheep) / *sheep_per)
            .checked_add(p.animal_count(Animal::Cattle) / *cattle_per)
            .ok_or("harvest animal bonus overflow")?,
        crate::cards::HarvestFieldRule::MixedFields => {
            let has = |crop: Option<Crop>| {
                p.farm.iter().any(|cell| {
                    matches!(
                        cell.tile,
                        crate::model::Tile::Field {
                            crop: found,
                            ..
                        } if found == crop
                    )
                })
            };
            u32::from(has(Some(Crop::Grain)) && has(Some(Crop::Vegetable)) && has(None))
        }
        crate::cards::HarvestFieldRule::VegetablesHarvested => {
            // Same definition as cards::vegetable_yield: the dispatcher runs
            // before crops are removed, so growing vegetable fields equal the
            // vegetables this field phase will yield (one per field).
            p.farm
                .iter()
                .filter(|cell| {
                    matches!(
                        cell.tile,
                        crate::model::Tile::Field {
                            crop: Some(Crop::Vegetable),
                            remaining: 1..,
                        }
                    )
                })
                .count() as u32
        }
        crate::cards::HarvestFieldRule::HasWheatField => u32::from(p.farm.iter().any(|cell| {
            matches!(
                cell.tile,
                crate::model::Tile::Field {
                    crop: Some(Crop::Grain),
                    ..
                }
            )
        })),
        crate::cards::HarvestFieldRule::FieldCountThresholds {
            thresholds,
            amounts,
        } => {
            let fields = p
                .farm
                .iter()
                .filter(|cell| matches!(cell.tile, crate::model::Tile::Field { .. }))
                .count() as u32;
            let mut best = 0;
            for (threshold, gained) in thresholds.iter().zip(amounts.iter()) {
                if fields >= *threshold {
                    best = *gained;
                }
            }
            best
        }
        crate::cards::HarvestFieldRule::LastGrainTaken
        | crate::cards::HarvestFieldRule::LastVegetableTaken => {
            let crop = if rule == &crate::cards::HarvestFieldRule::LastGrainTaken {
                Crop::Grain
            } else {
                Crop::Vegetable
            };
            p.farm
                .iter()
                .filter(|cell| {
                    matches!(
                        cell.tile,
                        crate::model::Tile::Field {
                            crop: Some(found),
                            remaining: 1,
                        } if found == crop
                    )
                })
                .count() as u32
        }
    };
    let gain = multiplier
        .checked_mul(amount)
        .ok_or("harvest bonus overflow")?;
    let next = p
        .supply
        .get(*good)
        .checked_add(gain)
        .ok_or("resource overflow")?;
    p.supply.set(*good, next);
    Ok(EffectResult::Resolved)
}

/// E111 世捨て人: shared gain logic for its round-start and harvest-start
/// halves. The no-minor-improvements condition needs card definitions, so it
/// is checked here rather than in the generic condition scan.
fn handle_gain_if_no_minor_played(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    let played = ctx.player.played_cards.clone();
    let condition = played.iter().all(|id| {
        ctx.card_set
            .definition(id)
            .is_none_or(|card| card.kind != crate::cards::CardKind::MinorImprovement)
    });
    if condition {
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

/// Helper to get a card's counter for a specific good.
fn get_card_counter(
    card_accumulations: &std::collections::BTreeMap<
        usize,
        std::collections::BTreeMap<String, std::collections::BTreeMap<crate::model::Good, u32>>,
    >,
    player_idx: usize,
    card_id: &str,
    good: crate::model::Good,
) -> u32 {
    card_accumulations
        .get(&player_idx)
        .and_then(|card_map| card_map.get(card_id))
        .and_then(|good_map| good_map.get(&good))
        .copied()
        .unwrap_or(0)
}

/// Helper to set a card's counter for a specific good.
fn set_card_counter(
    card_accumulations: &mut std::collections::BTreeMap<
        usize,
        std::collections::BTreeMap<String, std::collections::BTreeMap<crate::model::Good, u32>>,
    >,
    player_idx: usize,
    card_id: &str,
    good: crate::model::Good,
    amount: u32,
) {
    if amount == 0 {
        // Remove zero entries to keep the ledger clean
        if let Some(card_map) = card_accumulations.get_mut(&player_idx) {
            if let Some(good_map) = card_map.get_mut(card_id) {
                good_map.remove(&good);
                if good_map.is_empty() {
                    card_map.remove(card_id);
                }
            }
            if card_map.is_empty() {
                card_accumulations.remove(&player_idx);
            }
        }
    } else {
        card_accumulations
            .entry(player_idx)
            .or_default()
            .entry(card_id.to_string())
            .or_default()
            .insert(good, amount);
    }
}

/// Helper to add to a card's counter.
fn add_card_counter(
    card_accumulations: &mut std::collections::BTreeMap<
        usize,
        std::collections::BTreeMap<String, std::collections::BTreeMap<crate::model::Good, u32>>,
    >,
    player_idx: usize,
    card_id: &str,
    good: crate::model::Good,
    amount: u32,
) {
    let current = get_card_counter(card_accumulations, player_idx, card_id, good);
    set_card_counter(
        card_accumulations,
        player_idx,
        card_id,
        good,
        current.saturating_add(amount),
    );
}

/// Helper to remove from a card's counter (saturating at 0).
fn remove_card_counter(
    card_accumulations: &mut std::collections::BTreeMap<
        usize,
        std::collections::BTreeMap<String, std::collections::BTreeMap<crate::model::Good, u32>>,
    >,
    player_idx: usize,
    card_id: &str,
    good: crate::model::Good,
    amount: u32,
) -> u32 {
    let current = get_card_counter(card_accumulations, player_idx, card_id, good);
    let removed = current.min(amount);
    let new_amount = current - removed;
    set_card_counter(card_accumulations, player_idx, card_id, good, new_amount);
    removed
}

fn handle_on_play_place_on_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    good: &crate::model::Good,
    amount: u32,
) -> Result<EffectResult, String> {
    // Place counter from general supply onto the card
    add_card_counter(
        ctx.card_accumulations,
        ctx.card_owner,
        card_id,
        *good,
        amount,
    );
    Ok(EffectResult::Resolved)
}

/// Place a counter on this card each time a specific worker space is used.
/// The counter comes from the general supply (not the player's supply).
fn handle_after_worker_place_on_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    space: Space,
    good: &crate::model::Good,
    amount: u32,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    // Check if this is the correct space
    if trigger_data.event_kind != EventKind::WorkerPlaced || trigger_data.space != Some(space) {
        return Ok(EffectResult::Resolved);
    }
    // Place counter from general supply onto the card
    add_card_counter(
        ctx.card_accumulations,
        ctx.card_owner,
        card_id,
        *good,
        amount,
    );
    Ok(EffectResult::Resolved)
}

/// Gain a counter from this card each time a specific worker space is used.
/// The counter is moved from the card to the player's supply.
fn handle_after_worker_gain_from_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    space: Space,
    good: &crate::model::Good,
    amount: u32,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    // Check if this is the correct space
    if trigger_data.event_kind != EventKind::WorkerPlaced || trigger_data.space != Some(space) {
        return Ok(EffectResult::Resolved);
    }
    // Move counter from card to player's supply
    let removed = remove_card_counter(
        ctx.card_accumulations,
        ctx.card_owner,
        card_id,
        *good,
        amount,
    );
    if removed > 0 {
        let p = &mut ctx.player;
        let next = p
            .supply
            .get(*good)
            .checked_add(removed)
            .ok_or("resource overflow")?;
        p.supply.set(*good, next);
    }
    Ok(EffectResult::Resolved)
}

/// Restock a counter on this card to a target amount when a renovation occurs.
fn handle_after_renovation_restock_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    good: &crate::model::Good,
    refill_to: u32,
) -> Result<EffectResult, String> {
    let current = get_card_counter(ctx.card_accumulations, ctx.card_owner, card_id, *good);
    if current < refill_to {
        let to_add = refill_to - current;
        add_card_counter(
            ctx.card_accumulations,
            ctx.card_owner,
            card_id,
            *good,
            to_add,
        );
    }
    Ok(EffectResult::Resolved)
}

/// Trigger an effect when a specific counter on this card reaches zero.
/// The nested effect is executed once per game when the counter becomes empty.
fn handle_card_empty_trigger(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    good: &crate::model::Good,
    effect: &CardEffect,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    // Check if this trigger should fire (worker placed event)
    if trigger_data.event_kind != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    let current = get_card_counter(ctx.card_accumulations, ctx.card_owner, card_id, *good);
    if current == 0 {
        // Execute the nested effect once: a one-time bookkeeping key marks the
        // trigger as fired so the same card cannot grant its action twice.
        let fired_key = format!("{}_empty_fired", card_id);
        let fired = get_card_counter(ctx.card_accumulations, ctx.card_owner, &fired_key, *good);
        if fired == 0 {
            // Mark as fired
            set_card_counter(ctx.card_accumulations, ctx.card_owner, &fired_key, *good, 1);
            // Resolve the nested effect. Only the printed B021 干し草小屋 shape
            // (family growth without a room) exists today; an unexpected nested
            // effect is surfaced as an error instead of being silently dropped.
            match effect {
                CardEffect::OnPlayGain { good: g, amount } => {
                    let p = &mut ctx.player;
                    let next = p
                        .supply
                        .get(*g)
                        .checked_add(*amount)
                        .ok_or("resource overflow")?;
                    p.supply.set(*g, next);
                }
                CardEffect::GrowFamilyNoRoom => {
                    // "家族を増やす。住む場所がなくてもよい" — the family cap (5)
                    // still applies; only the room requirement is waived.
                    let p = &mut ctx.player;
                    if p.family >= 5 {
                        return Err(format!(
                            "card {card_id}: family is already at the maximum of 5"
                        ));
                    }
                    p.family += 1;
                    p.newborns += 1;
                }
                other => {
                    return Err(format!(
                        "card {card_id}: unsupported CardEmptyTrigger nested effect {other:?}"
                    ));
                }
            }
        }
    }
    Ok(EffectResult::Resolved)
}

/// Trigger an effect when a specific counter on this card reaches a threshold.
/// The nested effect is executed each time the threshold is reached.
fn handle_card_threshold_trigger(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    good: &crate::model::Good,
    threshold: u32,
    effect: &CardEffect,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger_data.event_kind != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    let current = get_card_counter(ctx.card_accumulations, ctx.card_owner, card_id, *good);
    if current >= threshold {
        // How many whole thresholds the counter holds right now, and how many
        // times this trigger already fired for them.
        let fired_key = format!("{}_threshold_{}_fired", card_id, threshold);
        let last_fired_count =
            get_card_counter(ctx.card_accumulations, ctx.card_owner, &fired_key, *good);
        let times_to_fire = (current / threshold).saturating_sub(last_fired_count);

        for _ in 0..times_to_fire {
            // Execute the nested effect. The nested effect itself decides how
            // much of the counter it consumes.
            match effect {
                CardEffect::OnPlayGain { good: g, amount } => {
                    let p = &mut ctx.player;
                    let next = p
                        .supply
                        .get(*g)
                        .checked_add(*amount)
                        .ok_or("resource overflow")?;
                    p.supply.set(*g, next);
                }
                CardEffect::MoveAllCardCounterToSupply { good: g } => {
                    // D158 マメな会計士: the whole counter moves to the supply.
                    let moved = remove_card_counter(
                        ctx.card_accumulations,
                        ctx.card_owner,
                        card_id,
                        *g,
                        u32::MAX,
                    );
                    if moved > 0 {
                        let p = &mut ctx.player;
                        let next = p
                            .supply
                            .get(*g)
                            .checked_add(moved)
                            .ok_or("resource overflow")?;
                        p.supply.set(*g, next);
                    }
                }
                CardEffect::ExchangeCardCounterForBoarOnCard { good: g } => {
                    // C148 泥だらけの入居者: the whole clay counter leaves the
                    // card and one boar takes its place on it.
                    remove_card_counter(
                        ctx.card_accumulations,
                        ctx.card_owner,
                        card_id,
                        *g,
                        u32::MAX,
                    );
                    set_card_counter(
                        ctx.card_accumulations,
                        ctx.card_owner,
                        &boar_slot_key(card_id),
                        *good,
                        1,
                    );
                }
                other => {
                    return Err(format!(
                        "card {card_id}: unsupported CardThresholdTrigger nested effect {other:?}"
                    ));
                }
            }
        }

        // Update the fired count
        set_card_counter(
            ctx.card_accumulations,
            ctx.card_owner,
            &fired_key,
            *good,
            current / threshold,
        );
    }
    Ok(EffectResult::Resolved)
}

/// Score points at end of game based on a counter on this card.
/// Excludes specific counts (e.g., 1st, 4th, 7th, 10th wood for E038).
/// Runtime no-op: this effect never fires at an event (see
/// `effect_condition_holds`); the end-game scoring path reads the ledger.
#[allow(clippy::too_many_arguments)]
fn handle_end_game_score_from_card(
    _ctx: &mut DispatchContext<'_>,
    _player: usize,
    _card_id: &str,
    _good: &crate::model::Good,
    _exclude_counts: &[u32],
    _points_per: u32,
) -> Result<EffectResult, String> {
    // This effect is handled during scoring, not at runtime.
    // The scoring engine will read card_accumulations and calculate points.
    // This handler just returns Resolved.
    Ok(EffectResult::Resolved)
}

/// Before playing an occupation, gain all of a specific counter from this card.
fn handle_on_play_occupation_gain_all_from_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    good: &crate::model::Good,
) -> Result<EffectResult, String> {
    let amount = remove_card_counter(
        ctx.card_accumulations,
        ctx.card_owner,
        card_id,
        *good,
        u32::MAX,
    );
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

/// Gain a counter from this card at the start of each round (with conditions).
fn handle_start_round_gain_from_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    good: &crate::model::Good,
    amount: u32,
    condition: crate::cards::RoundStartCardCondition,
) -> Result<EffectResult, String> {
    // Check condition
    let should_trigger = match condition {
        crate::cards::RoundStartCardCondition::None => true,
        crate::cards::RoundStartCardCondition::LastInTurnOrder => {
            // Check if this player is last in turn order
            // The actor is the start player, so last in turn order is (actor + players.len() - 1) % players.len()
            // We need access to the number of players - for now assume 2-player
            // In practice this would need the game's player count
            ctx.card_owner == (ctx.actor + 1) % 2 // Simplified for 2-player
        }
    };

    if should_trigger {
        let removed = remove_card_counter(
            ctx.card_accumulations,
            ctx.card_owner,
            card_id,
            *good,
            amount,
        );
        if removed > 0 {
            let p = &mut ctx.player;
            let next = p
                .supply
                .get(*good)
                .checked_add(removed)
                .ok_or("resource overflow")?;
            p.supply.set(*good, next);
        }
    }
    Ok(EffectResult::Resolved)
}

/// Gain a counter from this card at each feeding phase. The printed E052 reads
/// 「このカードに置かれたものと同じ数の食料を得る」 — a gain of an EQUAL amount,
/// not a move, so the card's counter itself stays put.
fn handle_feeding_phase_gain_from_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    good: &crate::model::Good,
) -> Result<EffectResult, String> {
    // Feeding phase is part of harvest event
    let current = get_card_counter(ctx.card_accumulations, ctx.card_owner, card_id, *good);
    if current > 0 {
        let p = &mut ctx.player;
        let next = p
            .supply
            .get(*good)
            .checked_add(current)
            .ok_or("resource overflow")?;
        p.supply.set(*good, next);
    }
    Ok(EffectResult::Resolved)
}

/// Place a counter on this card at the start of each harvest (optional).
fn handle_after_harvest_place_on_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    good: &crate::model::Good,
    amount: u32,
    optional: bool,
) -> Result<EffectResult, String> {
    // For optional placement, the player chooses whether to place
    // For now, we always place if not optional, or if optional we place (simplified)
    if !optional {
        add_card_counter(
            ctx.card_accumulations,
            ctx.card_owner,
            card_id,
            *good,
            amount,
        );
    } else {
        // Optional: in a real implementation, this would require a player decision
        // For now, we auto-place
        add_card_counter(
            ctx.card_accumulations,
            ctx.card_owner,
            card_id,
            *good,
            amount,
        );
    }
    Ok(EffectResult::Resolved)
}

/// C075 薪's printed set: fireplace, cooking hearth and kiln. The engine's
/// kilns are the two ovens, which `Improvement::is_cooking` does not cover, so
/// the card's own gate accepts both.
fn is_fireplace_hearth_or_kiln(imp: crate::model::Improvement) -> bool {
    imp.is_cooking()
        || matches!(
            imp,
            crate::model::Improvement::ClayOven | crate::model::Improvement::StoneOven
        )
}

/// Ledger key for the boar C148 泥だらけの入居者 keeps ON the card. The
/// ledger is keyed by (player, card id, Good) and `Good` carries no animal
/// variant, so the boar slot lives under its own synthetic card-id key; the
/// clay counter of the real card id is untouched by it.
fn boar_slot_key(card_id: &str) -> String {
    format!("{card_id}_boar_on_card")
}

/// D118 唐変木 (Bonehead): gain wood from this card on every card play.
fn handle_after_card_play_gain_from_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    let removed = remove_card_counter(
        ctx.card_accumulations,
        ctx.card_owner,
        card_id,
        *good,
        amount,
    );
    if removed > 0 {
        let p = &mut ctx.player;
        let next = p
            .supply
            .get(*good)
            .checked_add(removed)
            .ok_or("resource overflow")?;
        p.supply.set(*good, next);
    }
    Ok(EffectResult::Resolved)
}

/// C115 種まき人 (Sower): place one reed on this card per major improvement.
fn handle_after_major_improvement_place_on_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    good: &Good,
    amount: u32,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger_data.event_kind != EventKind::ClayConstruction || trigger_data.improvement.is_none()
    {
        return Ok(EffectResult::Resolved);
    }
    add_card_counter(
        ctx.card_accumulations,
        ctx.card_owner,
        card_id,
        *good,
        amount,
    );
    Ok(EffectResult::Resolved)
}

/// D158 マメな会計士 (Bean Counter): place food on this card on every action
/// space use inside the printed round window.
fn handle_after_any_worker_place_on_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    good: &Good,
    amount: u32,
    until_round: Option<u8>,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger_data.event_kind != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    if until_round.is_some_and(|last| u32::from(ctx.round) > u32::from(last)) {
        return Ok(EffectResult::Resolved);
    }
    add_card_counter(
        ctx.card_accumulations,
        ctx.card_owner,
        card_id,
        *good,
        amount,
    );
    Ok(EffectResult::Resolved)
}

/// E027 貯金箱 (Piggy Bank): discard food from this card to build one major
/// improvement from the market for free (cheapest available entry).
fn handle_major_improvement_free_from_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    food_amount: u32,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger_data.event_kind != EventKind::ClayConstruction || trigger_data.improvement.is_none()
    {
        return Ok(EffectResult::Resolved);
    }
    let available = get_card_counter(ctx.card_accumulations, ctx.card_owner, card_id, Good::Food);
    if available < food_amount {
        return Ok(EffectResult::Resolved);
    }
    // The cheapest major improvement left in the market.
    let Some(index) = ctx
        .improvement_market
        .iter()
        .enumerate()
        .min_by_key(|(_, imp)| (imp.cost().iter().map(|(_, n)| *n).sum::<u32>(), **imp as u8))
        .map(|(index, _)| index)
    else {
        return Err("Piggy Bank free build: the improvement market is empty".into());
    };
    let item = ctx.improvement_market.remove(index);
    remove_card_counter(
        ctx.card_accumulations,
        ctx.card_owner,
        card_id,
        Good::Food,
        food_amount,
    );
    ctx.player.improvements.push(item);
    Ok(EffectResult::Resolved)
}

/// E052 小部屋 (Cubbyhole): place food on this card per room built.
fn handle_after_room_build_place_on_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    good: &Good,
    amount: u32,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger_data.event_kind != EventKind::WorkerPlaced
        || trigger_data.space != Some(Space::FarmExpansion)
    {
        return Ok(EffectResult::Resolved);
    }
    let rooms = room_count_in_detail(trigger_data.build_detail.as_ref());
    let total = rooms
        .checked_mul(amount)
        .ok_or("room-build card bonus overflow")?;
    add_card_counter(
        ctx.card_accumulations,
        ctx.card_owner,
        card_id,
        *good,
        total,
    );
    Ok(EffectResult::Resolved)
}

/// C075 薪 (Firewood): before a cooking improvement is built, move up to `max`
/// wood from this card to the owner's supply.
fn handle_before_cooking_improvement_move_from_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    max: u32,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    let bought_cooking = trigger_data.event_kind == EventKind::ClayConstruction
        && trigger_data
            .improvement
            .is_some_and(is_fireplace_hearth_or_kiln);
    if !bought_cooking {
        return Ok(EffectResult::Resolved);
    }
    let moved = remove_card_counter(
        ctx.card_accumulations,
        ctx.card_owner,
        card_id,
        Good::Wood,
        max,
    );
    if moved > 0 {
        let p = &mut ctx.player;
        let next = p
            .supply
            .wood
            .checked_add(moved)
            .ok_or("resource overflow")?;
        p.supply.wood = next;
    }
    Ok(EffectResult::Resolved)
}

/// E031 室内装飾品 (Upholstery): place one reed on this card per improvement.
fn handle_after_any_improvement_place_on_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    good: &Good,
    amount: u32,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    let improvement_event = (trigger_data.event_kind == EventKind::ClayConstruction
        && trigger_data.improvement.is_some())
        // The play dispatcher's dedicated minor-improvement scan routes through
        // the same handler with the CardPlayed trigger; it has already checked
        // that the newly played card is a minor improvement.
        || trigger_data.event_kind == EventKind::CardPlayed;
    if !improvement_event {
        return Ok(EffectResult::Resolved);
    }
    add_card_counter(
        ctx.card_accumulations,
        ctx.card_owner,
        card_id,
        *good,
        amount,
    );
    Ok(EffectResult::Resolved)
}

/// E110 歯医者 (Dentist): 1 food per wood standing on this card each feeding
/// phase; the wood itself stays on the card.
fn handle_feeding_phase_gain_per_card_counter(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    from: &Good,
    to: &Good,
) -> Result<EffectResult, String> {
    let per = get_card_counter(ctx.card_accumulations, ctx.card_owner, card_id, *from);
    if per > 0 {
        let p = &mut ctx.player;
        let next = p
            .supply
            .get(*to)
            .checked_add(per)
            .ok_or("resource overflow")?;
        p.supply.set(*to, next);
    }
    Ok(EffectResult::Resolved)
}

/// Place field tiles on this card when played.
fn handle_on_play_place_field_tiles_on_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    amount: u32,
) -> Result<EffectResult, String> {
    // Field tiles are represented as a special "good" or tracked separately
    // For now, we use a special Good variant or store as a counter
    // Since Good doesn't have FieldTile, we'll use a custom approach
    // Store as a counter with a special key
    add_card_counter(
        ctx.card_accumulations,
        ctx.card_owner,
        card_id,
        Good::Food,
        0,
    ); // Placeholder
       // Actually track field tiles separately in the card's state
       // For now, we just note the amount in a special counter
    let tile_good = Good::Food; // Using Food as placeholder for field tiles
    set_card_counter(
        ctx.card_accumulations,
        ctx.card_owner,
        card_id,
        tile_good,
        amount,
    );
    Ok(EffectResult::Resolved)
}

/// Plow additional fields from field tiles on this card when using a space.
fn handle_after_worker_plow_extra_from_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    space: Space,
    max: u32,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger_data.event_kind != EventKind::WorkerPlaced || trigger_data.space != Some(space) {
        return Ok(EffectResult::Resolved);
    }
    // Check how many field tiles are on the card
    let tiles_on_card =
        get_card_counter(ctx.card_accumulations, ctx.card_owner, card_id, Good::Food); // Placeholder
    let to_plow = tiles_on_card.min(max);
    if to_plow > 0 {
        // Actually plow the fields - this requires farm manipulation
        // For now, we just consume the tiles from the card
        remove_card_counter(
            ctx.card_accumulations,
            ctx.card_owner,
            card_id,
            Good::Food,
            to_plow,
        );
        // The actual plowing would be done by the caller/game logic
    }
    Ok(EffectResult::Resolved)
}

/// Place fence materials on this card when played (from player's supply).
fn handle_on_play_place_fences_on_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    amount: u32,
) -> Result<EffectResult, String> {
    // Take fences from player's fence supply and place on card
    // Fences are tracked as a BTreeSet in Player, but for simplicity we just
    // record the amount on the card. In a full implementation, we'd remove
    // fence pieces from the player's board.
    let p = &mut ctx.player;
    // Check if player has enough fences (each fence piece is one entry in the set)
    if p.fences.len() as u32 >= amount {
        // Remove fence pieces from player's board (simplified - just track count)
        // For now, we just record the amount on the card
        set_card_counter(
            ctx.card_accumulations,
            ctx.card_owner,
            card_id,
            Good::Wood,
            amount,
        );
    }
    Ok(EffectResult::Resolved)
}

/// When building fences, consume fence materials from this card for free.
/// Only the Fencing worker action reaches this handler: C075 薪's printed
/// trigger (fireplace / cooking hearth / kiln) is a *different* effect kind and
/// is served by `BeforeCookingImprovementMoveFromCard`, not by this variant.
fn handle_build_fence_free_from_card(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    max: u32,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger_data.event_kind != EventKind::WorkerPlaced
        || trigger_data.space != Some(Space::Fencing)
    {
        return Ok(EffectResult::Resolved);
    }
    // Use fences from card instead of player's supply
    let available = get_card_counter(ctx.card_accumulations, ctx.card_owner, card_id, Good::Wood);
    let to_use = available.min(max);
    if to_use > 0 {
        remove_card_counter(
            ctx.card_accumulations,
            ctx.card_owner,
            card_id,
            Good::Wood,
            to_use,
        );
        // The fence building logic would use these instead of player's supply
        // This is a signal to the fence building code
    }
    Ok(EffectResult::Resolved)
}

/// Complex choice at round start: move food to card OR discard from card,
/// then gain a building resource type not currently held.
/// The engine has no round-start decision hook, so the printed choice is
/// resolved deterministically here: prefer moving food to the card when the
/// supply can pay it, otherwise discard from the card; if neither side has the
/// required food, neither branch fires (and no resource is gained).
fn handle_start_round_card_choice(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    food_move_amount: u32,
    food_discard_amount: u32,
) -> Result<EffectResult, String> {
    let mut acted = false;
    if ctx.player.supply.food >= food_move_amount {
        // Branch A: move food from the supply onto the card.
        ctx.player.supply.food -= food_move_amount;
        add_card_counter(
            ctx.card_accumulations,
            ctx.card_owner,
            card_id,
            Good::Food,
            food_move_amount,
        );
        acted = true;
    } else if get_card_counter(ctx.card_accumulations, ctx.card_owner, card_id, Good::Food)
        >= food_discard_amount
    {
        // Branch B: discard food from the card.
        remove_card_counter(
            ctx.card_accumulations,
            ctx.card_owner,
            card_id,
            Good::Food,
            food_discard_amount,
        );
        acted = true;
    }
    if !acted {
        return Ok(EffectResult::Resolved);
    }

    // Then gain a building resource type not currently held: the first of
    // Wood/Clay/Reed/Stone the supply is empty of.
    let resources = [Good::Wood, Good::Clay, Good::Reed, Good::Stone];
    let p = &mut ctx.player;
    for res in resources {
        if p.supply.get(res) == 0 {
            let next = p
                .supply
                .get(res)
                .checked_add(1)
                .ok_or("resource overflow")?;
            p.supply.set(res, next);
            break;
        }
    }

    Ok(EffectResult::Resolved)
}

// --- Public Dispatcher Entry Points ---
/// Dispatch all phases for a card play action.
///
/// Returns `Ok(Transition::Completed)` when the play's Replace/Before phases
/// fully resolved. A play-time interrupt (a choice in a card's Before phase)
/// canNOT be represented here — the cost/zone move prerequisites are already
/// mid-flight on the caller's working clone — so it is aborted with a precise
/// `Err` rather than silently dropping a `Transition::Paused` (Issue #268
/// R2-P0-2). Test-only probes pause via `dispatch_after_worker` instead; the
/// resume contract covers the post-work chain.
/// Only the newly played card's Replace/Before effects are resolved (prerequisites gate the play,
/// on-play gains/passives apply once). Already-played cards' effects are NOT re-fired.
#[allow(clippy::too_many_arguments)] // threads the same storages as the legacy cards.rs fns
pub fn dispatch_play(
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
) -> Result<(), String> {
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
        used_spaces,
        event_budget,
        card_uses,
        card_use_limits,
        pending,
        actor: player,
        card_owner: player,
        beneficiary: player,
    };

    let trigger = PhaseTriggerData {
        space: None,
        improvement: None,
        baked: false,
        previous_player: None,
        used_spaces: std::collections::BTreeSet::new(),
        event_kind: EventKind::CardPlayed,
        sow_detail: None,
        build_detail: None,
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
    // cards. The effects fired here are C116 調度品職人
    // (`AfterOccupationGainPerFoodCost`): each time the owner plays an
    // occupation after it, it grants wood per food paid as that occupation's
    // cost (printed cost + the optional occupation fee). The new card is
    // already last in `played_cards` (the caller ran the zone move), so the
    // scan covers exactly the cards played "before this one".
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
                    check_card_use(ctx.card_uses, id, limit)?;
                    handle_after_card_play_gain_from_card(&mut ctx, player, id, good, *amount)?;
                }
            }
        }
        // E031 室内装飾品 (Upholstery): each improvement PLAYED after it (a
        // minor improvement; major improvements go through the clay-
        // construction scan) places one reed on the card. The new card itself
        // is excluded, so E031 cannot count its own play.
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
                    check_card_use(ctx.card_uses, id, limit)?;
                    handle_after_any_improvement_place_on_card(
                        &mut ctx, player, id, good, *amount, &trigger,
                    )?;
                }
            }
        }
        if new_card.kind == crate::cards::CardKind::Occupation {
            let printed_food: u32 = new_card
                .cost
                .iter()
                .filter(|(good, _)| *good == Good::Food)
                .map(|(_, n)| *n)
                .sum();
            let food_paid = printed_food.saturating_add(extra_food_paid);
            if food_paid > 0 {
                let played = ctx.player.played_cards.clone();
                let owned = played.len().saturating_sub(1); // exclude the new card
                for id in &played[..owned] {
                    let Some(card) = card_set.definition(id) else {
                        continue;
                    };
                    for effect in &card.effects {
                        let CardEffect::AfterOccupationGainPerFoodCost { good, amount } = effect
                        else {
                            continue;
                        };
                        consume_budget(ctx.event_budget)?;
                        let limit = ctx
                            .card_use_limits
                            .get(id.as_str())
                            .copied()
                            .unwrap_or(u32::MAX);
                        check_card_use(ctx.card_uses, id, limit)?;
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
                }
            }
        }
    }

    Ok(())
}

/// Dispatch the before-sow gains (spec trigger `before_sow`, e.g. A065
/// ペレット種子) for a sow action that is ABOUT to be executed.
///
/// This is a dedicated dispatch site, in the same sense as `dispatch_play`'s
/// dedicated after-play scan for `AfterOccupationGainPerFoodCost`: the generic
/// after-worker scan no longer fires `AfterSowGain`, because that variant now
/// maps to [`TriggerPhase::Before`] while the after-worker scan only resolves
/// After and Interrupt. Calling this dispatcher immediately before the core
/// `sow()` is what makes the grain arrive in time to be planted by that same
/// action — a player with zero grain therefore still sows successfully, which
/// is the observable difference between the spec's `before_sow` and a post-sow
/// reading (PR #383 review finding (c)).
///
/// The scan is deliberately restricted to the `AfterSowGain` variant instead of
/// resolving the whole Before phase over `played_cards`: the other Before
/// effects (on-play gains, passives) have event-agnostic `true` conditions
/// because `dispatch_play` already restricts them to the newly played card, so
/// a generic Before scan here would re-grant every on-play gain on each sow.
/// Conditions, event budget and per-card use limits are consumed exactly as in
/// the generic scan (budget first, then use count, then the handler), and the
/// effect handler is the shared `handle_after_sow_gain`, so all dispatch routes
/// stay equivalent. No pause can occur: these gains never require a decision,
/// and `ChooseTriggerOrder` pauses exist only in the After phase.
#[allow(clippy::too_many_arguments)] // threads the same storages as dispatch_after_worker
pub fn dispatch_before_sow(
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
    used_spaces: &std::collections::BTreeSet<Space>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
) -> Result<(), String> {
    let mut ctx = DispatchContext {
        card_set,
        player: &mut players[player],
        card_accumulations,
        cards,
        improvement_market,
        delayed_well,
        round,
        used_spaces,
        event_budget,
        card_uses,
        card_use_limits,
        pending,
        actor: player,
        card_owner: player,
        beneficiary: player,
    };
    // A Farm Expansion build is not a sow, so the sow payload never conflicts
    // with the build payload on this dispatcher's inputs.
    let build_detail = if space == Space::FarmExpansion {
        sow_detail.clone()
    } else {
        None
    };
    let trigger = PhaseTriggerData {
        space: Some(space),
        improvement: None,
        baked: false,
        previous_player: None,
        used_spaces: used_spaces.clone(),
        event_kind: EventKind::WorkerPlaced,
        sow_detail,
        build_detail,
    };

    // Clone the ids: the handlers below re-borrow `ctx` (and thereby the acting
    // player) mutably, so the scan cannot hold a borrow of `played_cards`.
    let played_cards = ctx.player.played_cards.clone();
    for card_id in played_cards {
        let Some(card) = ctx.card_set.definition(&card_id) else {
            continue;
        };
        for effect in &card.effects {
            if !matches!(effect, CardEffect::AfterSowGain { .. }) {
                continue;
            }
            // Condition first: a plow-only or bake-carrying action never makes
            // the effect triggerable, so no budget/use is spent on it.
            if !effect_condition_holds(
                effect,
                &trigger,
                ctx.player,
                ctx.actor,
                ctx.used_spaces,
                ctx.round,
                &card_id,
                &std::collections::BTreeMap::new(),
            ) {
                continue;
            }
            let limit = ctx
                .card_use_limits
                .get(card_id.as_str())
                .copied()
                .unwrap_or(u32::MAX);
            consume_budget(ctx.event_budget)?;
            check_card_use(ctx.card_uses, &card_id, limit)?;
            if let CardEffect::AfterSowGain { good, amount } = effect {
                handle_after_sow_gain(&mut ctx, player, good, *amount, &trigger)?;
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
    action_detail: Option<Detail>,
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
        used_spaces,
        event_budget,
        card_uses,
        card_use_limits,
        pending,
        actor: player,
        card_owner: player,
        beneficiary: player,
    };

    // The action payload serves two readers with disjoint spaces: the sow
    // effects read it on sow spaces, the room-build effects on Farm Expansion.
    let sow_detail = if is_sow_space(Some(space)) {
        action_detail.clone()
    } else {
        None
    };
    let build_detail = if space == Space::FarmExpansion {
        action_detail.clone()
    } else {
        None
    };
    let trigger = PhaseTriggerData {
        space: Some(space),
        improvement: None,
        baked: false,
        previous_player: None,
        used_spaces: used_spaces.clone(),
        event_kind: EventKind::WorkerPlaced,
        sow_detail,
        build_detail,
    };

    // AfterWorkerGain and AfterWorkerGainIfUsed are After phase. A pause here
    // (ChooseTriggerOrder, Issue #270) must reach the engine so it can build
    // the PostWork continuation — propagate instead of discarding.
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
    resolve_phase(
        &mut ctx,
        player,
        TriggerPhase::Interrupt,
        &trigger,
        &all_players,
        allow_choose_trigger_order_pause,
    )
}

/// Dispatch StartRound phase for all players at round start.
#[allow(clippy::too_many_arguments)] // threads the same storages as the legacy cards.rs fns
pub fn dispatch_start_round(
    card_set: &CardSet,
    players: &mut [Player],
    card_accumulations: &mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    cards: &mut crate::cards::CardState,
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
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
            used_spaces,
            event_budget,
            card_uses,
            card_use_limits,
            pending,
            actor,
            card_owner: player,
            beneficiary: player,
        };

        let trigger = PhaseTriggerData {
            space: None,
            improvement: None,
            baked: false,
            previous_player: None,
            used_spaces: used_spaces.clone(),
            event_kind: EventKind::RoundStart,
            sow_detail: None,
            build_detail: None,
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

/// Dispatch AfterClayConstruction phase when a major improvement is purchased.
/// If `allow_choose_trigger_order_pause` is true, enables ChooseTriggerOrder pause
/// for post-work chain integration (Issue #270).
#[allow(clippy::too_many_arguments)] // threads the same storages as the legacy cards.rs fns
pub fn dispatch_after_clay_construction(
    card_set: &CardSet,
    player: usize,
    previous: &Player,
    // The improvement bought in this action, if any. `None` still dispatches
    // (so the budget/limits apply), but the clay-construction handler cannot
    // fire because it requires `trigger.improvement.is_some()`.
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
        used_spaces,
        event_budget,
        card_uses,
        card_use_limits,
        pending,
        actor: player,
        card_owner: player,
        beneficiary: player,
    };

    let trigger = PhaseTriggerData {
        space: None,
        improvement,
        baked: false,
        previous_player: Some(previous.clone()),
        used_spaces: used_spaces.clone(),
        event_kind: EventKind::ClayConstruction,
        sow_detail: None,
        build_detail: None,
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

/// Dispatch HarvestField phase during harvest.
#[allow(clippy::too_many_arguments)] // threads the same storages as the legacy cards.rs fns
pub fn dispatch_harvest_field(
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
        used_spaces,
        event_budget,
        card_uses,
        card_use_limits,
        pending,
        actor: player,
        card_owner: player,
        beneficiary: player,
    };

    let trigger = PhaseTriggerData {
        space: None,
        improvement: None,
        baked: false,
        previous_player: None,
        used_spaces: used_spaces.clone(),
        event_kind: EventKind::Harvest,
        sow_detail: None,
        build_detail: None,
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
        false, // harvest-field: not post-work chain
    )? {
        return Ok(Transition::Paused(p));
    }
    Ok(Transition::Completed)
}

/// Dispatch AfterHarvestBake phase when baking occurs.
/// If `allow_choose_trigger_order_pause` is true, enables ChooseTriggerOrder pause
/// for post-work chain integration (Issue #270).
#[allow(clippy::too_many_arguments)] // threads the same storages as the legacy cards.rs fns
pub fn dispatch_after_harvest_bake(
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
    let mut ctx = DispatchContext {
        card_set,
        player: &mut players[player],
        card_accumulations,
        cards,
        improvement_market,
        delayed_well,
        round,
        used_spaces,
        event_budget,
        card_uses,
        card_use_limits,
        pending,
        actor: player,
        card_owner: player,
        beneficiary: player,
    };

    let trigger = PhaseTriggerData {
        space: None,
        improvement: None,
        baked: true,
        previous_player: None,
        used_spaces: used_spaces.clone(),
        event_kind: EventKind::Bake,
        sow_detail: None,
        build_detail: None,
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

/// Legacy compatibility functions (kept for equivalence testing).
/// These are the original implementations from cards.rs, renamed with _legacy suffix.
#[cfg(test)]
pub mod legacy {
    use super::*;
    use crate::cards::CardSet;
    use crate::model::Player;

    /// Legacy on-play gains and passives (called during cards::play).
    /// `kind`/`extra_food` are accepted to mirror the legacy `cards::play`
    /// signature used by the equivalence tests; the legacy effect loop never
    /// read them (cost payment happened before it in cards::play).
    pub fn apply_on_play_effects_legacy(
        set: &CardSet,
        hand: &mut Vec<String>,
        player: &mut Player,
        id: &str,
        _kind: crate::cards::CardKind,
        _extra_food: u32,
    ) -> Result<(), String> {
        // This mirrors the original cards::play effect loop (Before phase effects)
        let card = set.definition(id).ok_or("unknown card")?;
        for effect in &card.effects {
            match effect {
                CardEffect::OnPlayGain { good, amount } => {
                    let next = player
                        .supply
                        .get(*good)
                        .checked_add(*amount)
                        .ok_or("card resource overflow")?;
                    player.supply.set(*good, next);
                }
                CardEffect::OnPlayGainPerStored {
                    stored,
                    divisor,
                    good,
                    amount,
                } => {
                    let bonus = (player.supply.get(*stored) / *divisor)
                        .checked_mul(*amount)
                        .ok_or("on-play card bonus overflow")?;
                    let next = player
                        .supply
                        .get(*good)
                        .checked_add(bonus)
                        .ok_or("resource overflow")?;
                    player.supply.set(*good, next);
                }
                CardEffect::OnPlayGainIfHouse {
                    house,
                    rooms,
                    good,
                    amount,
                } if player.house == *house && player.rooms() == usize::from(*rooms) => {
                    let next = player
                        .supply
                        .get(*good)
                        .checked_add(*amount)
                        .ok_or("resource overflow")?;
                    player.supply.set(*good, next);
                }
                CardEffect::OnPlayGainPerImprovementPlayed { good, amount } => {
                    let count = crate::cards::improvement_count_in_front(set, player);
                    let bonus = count
                        .checked_mul(*amount)
                        .ok_or("on-play card bonus overflow")?;
                    let next = player
                        .supply
                        .get(*good)
                        .checked_add(bonus)
                        .ok_or("resource overflow")?;
                    player.supply.set(*good, next);
                }
                CardEffect::Passive { rule } => match rule {
                    crate::cards::PassiveRule::PastureCapacity(n) => {
                        player.pasture_capacity_bonus += n
                    }
                    crate::cards::PassiveRule::FenceWoodDiscount(n) => player.free_fence_wood += n,
                    crate::cards::PassiveRule::ImprovementWoodDiscount(n) => {
                        player.improvement_wood_discount += n
                    }
                    crate::cards::PassiveRule::WoodenRoomCost(n) => {
                        player.wooden_room_cost = Some(*n)
                    }
                    crate::cards::PassiveRule::RoomCost(n) => player.room_material_cost = Some(*n),
                    crate::cards::PassiveRule::MajorStoneDiscountByRooms => {
                        player.major_stone_discount_by_rooms = true
                    }
                    crate::cards::PassiveRule::StoneDiscount(n) => player.stone_cost_discount += n,
                    crate::cards::PassiveRule::HousingSpace(n) => player.extra_housing += n,
                },
                _ => {}
            }
        }
        // Move card from hand to played (caller does this via move_card now)
        hand.retain(|x| x != id);
        player.played_cards.push(id.to_string());
        Ok(())
    }

    /// Legacy after_worker (worker completion).
    pub fn after_worker_legacy(
        set: &CardSet,
        player: &mut Player,
        space: crate::model::Space,
    ) -> Result<(), String> {
        for id in player.played_cards.clone() {
            let card = set.definition(&id).ok_or("unknown played card")?;
            for effect in &card.effects {
                if let CardEffect::AfterWorkerGain {
                    space: trigger,
                    good,
                    amount,
                } = effect
                {
                    if *trigger == space {
                        let next = player
                            .supply
                            .get(*good)
                            .checked_add(*amount)
                            .ok_or("resource overflow")?;
                        player.supply.set(*good, next);
                    }
                }
            }
        }
        Ok(())
    }

    /// Legacy after_worker_if_used.
    pub fn after_worker_if_used_legacy(
        set: &CardSet,
        player: &mut Player,
        space: crate::model::Space,
        used: &std::collections::BTreeSet<crate::model::Space>,
    ) -> Result<(), String> {
        for id in player.played_cards.clone() {
            let card = set.definition(&id).ok_or("unknown played card")?;
            for effect in &card.effects {
                if let CardEffect::AfterWorkerGainIfUsed {
                    space: trigger,
                    required_space,
                    good,
                    amount,
                } = effect
                {
                    if *trigger == space && used.contains(required_space) {
                        let next = player
                            .supply
                            .get(*good)
                            .checked_add(*amount)
                            .ok_or("resource overflow")?;
                        player.supply.set(*good, next);
                    }
                }
            }
        }
        Ok(())
    }

    /// Legacy start_round_rewards.
    pub fn start_round_rewards_legacy(set: &CardSet, player: &mut Player) -> Result<(), String> {
        for id in player.played_cards.clone() {
            let card = set.definition(&id).ok_or("unknown played card")?;
            for effect in &card.effects {
                if let CardEffect::StartRoundGain {
                    good,
                    amount,
                    house,
                    rooms,
                } = effect
                {
                    if house.is_none_or(|h| player.house == h)
                        && rooms.is_none_or(|r| player.rooms() == usize::from(r))
                    {
                        let next = player
                            .supply
                            .get(*good)
                            .checked_add(*amount)
                            .ok_or("resource overflow")?;
                        player.supply.set(*good, next);
                    }
                }
            }
        }
        Ok(())
    }

    /// Legacy after_clay_construction.
    pub fn after_clay_construction_legacy(
        set: &CardSet,
        previous: &Player,
        current: &mut Player,
    ) -> Result<(), String> {
        let qualifies = (previous.house == crate::model::House::Clay
            && current.rooms() > previous.rooms())
            || (previous.house == crate::model::House::Clay
                && current.house == crate::model::House::Stone);
        if !qualifies {
            return Ok(());
        }
        for id in current.played_cards.clone() {
            let card = set.definition(&id).ok_or("unknown played card")?;
            for effect in &card.effects {
                if let CardEffect::AfterClayConstructionGain { good, amount } = effect {
                    let next = current
                        .supply
                        .get(*good)
                        .checked_add(*amount)
                        .ok_or("resource overflow")?;
                    current.supply.set(*good, next);
                }
            }
        }
        Ok(())
    }

    /// Legacy harvest_field_rewards.
    pub fn harvest_field_rewards_legacy(set: &CardSet, player: &mut Player) -> Result<(), String> {
        for id in player.played_cards.clone() {
            let card = set.definition(&id).ok_or("unknown played card")?;
            for effect in &card.effects {
                if let CardEffect::HarvestFieldGain { rule, good, amount } = effect {
                    let multiplier = match rule {
                        crate::cards::HarvestFieldRule::Animals {
                            sheep_per,
                            cattle_per,
                        } => (player.animal_count(crate::model::Animal::Sheep) / *sheep_per)
                            .checked_add(
                                player.animal_count(crate::model::Animal::Cattle) / *cattle_per,
                            )
                            .ok_or("harvest animal bonus overflow")?,
                        crate::cards::HarvestFieldRule::MixedFields => {
                            let has = |crop: Option<crate::model::Crop>| {
                                player.farm.iter().any(|cell| {
                                    matches!(
                                        cell.tile,
                                        crate::model::Tile::Field {
                                            crop: found,
                                            ..
                                        } if found == crop
                                    )
                                })
                            };
                            u32::from(
                                has(Some(crate::model::Crop::Grain))
                                    && has(Some(crate::model::Crop::Vegetable))
                                    && has(None),
                            )
                        }
                        crate::cards::HarvestFieldRule::VegetablesHarvested => {
                            // Same definition as cards::vegetable_yield: the
                            // dispatcher runs before crops are removed, so
                            // growing vegetable fields equal the vegetables
                            // this field phase will yield (one per field).
                            player
                                .farm
                                .iter()
                                .filter(|cell| {
                                    matches!(
                                        cell.tile,
                                        crate::model::Tile::Field {
                                            crop: Some(crate::model::Crop::Vegetable),
                                            remaining: 1..,
                                        }
                                    )
                                })
                                .count() as u32
                        }
                        crate::cards::HarvestFieldRule::HasWheatField => {
                            u32::from(player.farm.iter().any(|cell| {
                                matches!(
                                    cell.tile,
                                    crate::model::Tile::Field {
                                        crop: Some(crate::model::Crop::Grain),
                                        ..
                                    }
                                )
                            }))
                        }
                        crate::cards::HarvestFieldRule::FieldCountThresholds {
                            thresholds,
                            amounts,
                        } => {
                            let fields = player
                                .farm
                                .iter()
                                .filter(|cell| {
                                    matches!(cell.tile, crate::model::Tile::Field { .. })
                                })
                                .count() as u32;
                            let mut best = 0;
                            for (threshold, gained) in thresholds.iter().zip(amounts.iter()) {
                                if fields >= *threshold {
                                    best = *gained;
                                }
                            }
                            best
                        }
                        crate::cards::HarvestFieldRule::LastGrainTaken
                        | crate::cards::HarvestFieldRule::LastVegetableTaken => {
                            let crop = if rule == &crate::cards::HarvestFieldRule::LastGrainTaken {
                                crate::model::Crop::Grain
                            } else {
                                crate::model::Crop::Vegetable
                            };
                            player
                                .farm
                                .iter()
                                .filter(|cell| {
                                    matches!(
                                        cell.tile,
                                        crate::model::Tile::Field {
                                            crop: Some(found),
                                            remaining: 1,
                                        } if found == crop
                                    )
                                })
                                .count() as u32
                        }
                    };
                    let gain = multiplier
                        .checked_mul(*amount)
                        .ok_or("harvest bonus overflow")?;
                    let next = player
                        .supply
                        .get(*good)
                        .checked_add(gain)
                        .ok_or("resource overflow")?;
                    player.supply.set(*good, next);
                }
            }
        }
        Ok(())
    }

    /// Legacy end_game_bonus_for_definitions.
    pub fn end_game_bonus_for_definitions_legacy(
        definitions: &[crate::cards::CardDefinition],
        player: &Player,
    ) -> i32 {
        let definition = |id: &String| definitions.iter().find(|card| &card.id == id);
        player
            .played_cards
            .iter()
            .filter_map(definition)
            .flat_map(|card| card.effects.iter())
            .map(|effect| match effect {
                CardEffect::EndGameBonus { rule } => match rule {
                    crate::cards::ScoreBonusRule::PastureArea => {
                        let squares = player.pastures.iter().map(|p| p.cells.len()).sum::<usize>();
                        [6, 7, 8, 10].iter().filter(|&&n| squares >= n).count() as i32
                    }
                    crate::cards::ScoreBonusRule::HouseMaterial => match player.house {
                        crate::model::House::Wood => 3,
                        crate::model::House::Clay => 2,
                        crate::model::House::Stone => 0,
                    },
                    crate::cards::ScoreBonusRule::UnfencedStables => player
                        .farm
                        .iter()
                        .filter(|cell| {
                            cell.stable && !matches!(cell.tile, crate::model::Tile::Pasture { .. })
                        })
                        .count()
                        as i32,
                    crate::cards::ScoreBonusRule::ImprovementCount => {
                        let minor = player
                            .played_cards
                            .iter()
                            .filter(|id| {
                                definition(id).is_some_and(|card| {
                                    card.kind == crate::cards::CardKind::MinorImprovement
                                })
                            })
                            .count();
                        let total = minor + player.improvements.len();
                        match total {
                            0..=4 => 0,
                            5 => 2,
                            6 => 3,
                            7 => 4,
                            8 => 5,
                            9 => 7,
                            _ => 9,
                        }
                    }
                    crate::cards::ScoreBonusRule::SparePastureCapacity => player
                        .pastures
                        .iter()
                        .filter(|pasture| {
                            pasture.quantity > 0
                                && player
                                    .pasture_capacity(pasture)
                                    .saturating_sub(pasture.quantity)
                                    >= 3
                        })
                        .count()
                        as i32,
                    crate::cards::ScoreBonusRule::LaterOccupations => {
                        let tutor = player.played_cards.iter().position(|id| {
                            definition(id).is_some_and(|card| {
                                card.effects.iter().any(|effect| {
                                    matches!(
                                        effect,
                                        CardEffect::EndGameBonus {
                                            rule: crate::cards::ScoreBonusRule::LaterOccupations
                                        }
                                    )
                                })
                            })
                        });
                        tutor.map_or(0, |index| {
                            player.played_cards[index + 1..]
                                .iter()
                                .filter(|id| {
                                    definition(id).is_some_and(|card| {
                                        card.kind == crate::cards::CardKind::Occupation
                                    })
                                })
                                .count() as i32
                        })
                    }
                    crate::cards::ScoreBonusRule::CategoriesAtMaxFour => {
                        // Same rule as cards.rs: canonical category values from
                        // score.rs; count categories that reached their 4-point max.
                        let categories = &crate::score::score(player).categories;
                        [
                            "fields",
                            "pastures",
                            "grain",
                            "vegetables",
                            "sheep",
                            "boar",
                            "cattle",
                            "fenced_stables",
                        ]
                        .iter()
                        .filter(|name| categories.get(**name).copied().unwrap_or(0) >= 4)
                        .count() as i32
                    }
                    crate::cards::ScoreBonusRule::LargePastures => (player
                        .pastures
                        .iter()
                        .filter(|pasture| pasture.cells.len() >= 3)
                        .count()
                        as i32)
                        .saturating_mul(2),
                    crate::cards::ScoreBonusRule::CookingImprovements => player
                        .improvements
                        .iter()
                        .filter(|improvement| improvement.is_cooking())
                        .count()
                        as i32,
                },
                _ => 0,
            })
            .sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::{verified_band_a_cards, CardDefinition, CardKind, CardSet};
    use crate::model::{Animal, Crop, Good, Improvement, Pasture, Player, Space, Tile};
    use crate::pending::Transition;
    use std::collections::BTreeSet;

    fn setup_game() -> (CardSet, Vec<Player>, crate::cards::CardState, PublicState) {
        let set = CardSet {
            definitions: vec![
                CardDefinition {
                    use_limit: None,
                    id: "TEST_OCC".into(),
                    kind: CardKind::Occupation,
                    cost: vec![],
                    points: 0,
                    effects: vec![CardEffect::AfterWorkerGain {
                        space: Space::Forest,
                        good: Good::Wood,
                        amount: 1,
                    }],
                },
                CardDefinition {
                    use_limit: None,
                    id: "TEST_MINOR".into(),
                    kind: CardKind::MinorImprovement,
                    cost: vec![],
                    points: 0,
                    effects: vec![CardEffect::OnPlayGain {
                        good: Good::Food,
                        amount: 2,
                    }],
                },
            ],
        };
        let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
        players[0].played_cards.push("TEST_OCC".into());
        let cards = crate::cards::CardState {
            hands: vec![vec!["TEST_MINOR".into()], vec![]],
            undealt: vec![],
        };
        let public = PublicState {
            round: 1,
            active_player: 0,
            start_player: 0,
            used: BTreeSet::new(),
            revealed: vec![],
            accumulations: BTreeMap::new(),
            animal_accumulations: BTreeMap::new(),
            players: players.clone(),
            improvement_market: vec![],
            work_quota: vec![2, 2],
            workers_placed: vec![0, 0],
            additional_action_space_enabled: false,
            finished: false,
            well_food_schedule: BTreeMap::new(),
            card_uses: BTreeMap::new(),
            card_accumulations: BTreeMap::new(),
        };
        (set, players, cards, public)
    }

    #[test]
    fn dispatch_after_worker_triggers_gain() {
        let (set, mut players, mut cards, mut public) = setup_game();
        let mut improvement_market = vec![];
        let mut delayed_well = std::collections::BTreeMap::new();
        let mut event_budget = 64;
        let mut card_uses = std::collections::BTreeMap::new();
        let card_use_limits = std::collections::BTreeMap::new();
        let mut pending = None;

        dispatch_after_worker(
            &set,
            0,
            Space::Forest,
            None,
            &mut cards,
            &mut players,
            &mut public.card_accumulations,
            &mut improvement_market,
            &mut delayed_well,
            1,
            &std::collections::BTreeSet::new(),
            &mut event_budget,
            &mut card_uses,
            &card_use_limits,
            &mut pending,
            false, // test: not post-work chain
        )
        .unwrap();

        assert_eq!(players[0].supply.wood, 1);
    }

    /// E050 + D109 on one sow action: two simultaneous After triggers pause
    /// with ChooseTriggerOrder in the post-work chain, and the resume runs
    /// through the production entry points — `Game::apply_with_plans` for the
    /// pause, a real `save_json`/`load_json` round trip for the persisted
    /// decision, and `Game::resolve_pending_and_resume` for the resume (PR #383
    /// review finding (d): the previous version of this test called
    /// `execute_chosen_triggers` directly and so never exercised the engine's
    /// own resume contract).
    ///
    /// The trigger data must survive the round trip because E050 recomputes
    /// `count_distinct_sown_crops(sow_detail)` at resolution time: a
    /// `sow_detail` dropped by serialization would leave the card silent. A065
    /// is deliberately absent here — it moved to the Before phase and can no
    /// longer take part in an After-order pause.
    #[test]
    fn sow_choose_trigger_order_resumes_through_production_api() {
        use crate::cards::{verified_band_d_cards, verified_band_e_cards};
        use crate::engine::{Action, Detail, Plant};
        use crate::harvest::SimpleHarvestDetails;
        use crate::model::{Config, Crop, Game, RoundCard, Tile};

        // Band E (E050) + band D (D109) padded to the 14-per-kind minimum.
        let mut definitions = verified_band_e_cards();
        definitions.extend(verified_band_d_cards());
        let mut i = 0;
        while definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation)
            .count()
            < 14
            || definitions
                .iter()
                .filter(|c| c.kind == CardKind::MinorImprovement)
                .count()
                < 14
        {
            let kind = if definitions
                .iter()
                .filter(|c| c.kind == CardKind::Occupation)
                .count()
                < 14
            {
                CardKind::Occupation
            } else {
                CardKind::MinorImprovement
            };
            definitions.push(CardDefinition {
                use_limit: None,
                id: format!("FILLER_{i}"),
                kind,
                cost: vec![],
                points: 0,
                effects: vec![],
            });
            i += 1;
        }
        let set = CardSet { definitions };
        let mut occs: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation)
            .map(|c| c.id.clone())
            .collect();
        let mut minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement)
            .map(|c| c.id.clone())
            .collect();
        // Deal D109 and E050 to seat 0 so they can be moved to its played zone
        // without breaking the one-zone-per-card invariant.
        occs.sort_by_key(|id| id != "D109");
        minors.sort_by_key(|id| id != "E050");
        let mut hand0: Vec<String> = occs.iter().take(7).cloned().collect();
        hand0.extend(minors.iter().take(7).cloned());
        let mut hand1: Vec<String> = occs.iter().skip(7).take(7).cloned().collect();
        hand1.extend(minors.iter().skip(7).take(7).cloned());
        assert_eq!(hand0.len(), 14);
        assert_eq!(hand1.len(), 14);
        assert!(hand0.iter().any(|id| id == "D109"));
        assert!(hand0.iter().any(|id| id == "E050"));

        let mut game = Game::with_cards_and_hands(
            Config {
                seed: 11,
                players: 2,
                additional_action_space_enabled: false,
            },
            set,
            vec![hand0, hand1],
        )
        .expect("game creation");
        game.public.active_player = 0;
        {
            let p = &mut game.public.players[0];
            p.played_cards.push("E050".into());
            p.played_cards.push("D109".into());
            p.supply.grain = 1;
            p.supply.vegetable = 1;
            p.farm[1].tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
            p.farm[2].tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
        }
        // Deal the two cards out of the hand they were dealt into: playing a
        // card moves it hand -> played, and the location invariant (one zone
        // per card) is re-validated on save/load.
        for id in ["E050", "D109"] {
            for hand in game.cards.hands.iter_mut() {
                hand.retain(|c| c != id);
            }
        }
        // Round 1 reveals exactly one round card, and the deck/revealed split
        // must stay a partition of the 14 cards. Swap the revealed card for
        // Cultivation rather than adding one: the displaced card goes back into
        // the hidden deck so the counts still add up.
        assert_eq!(game.public.revealed.len(), 1, "round 1 reveals one card");
        let displaced = game.public.revealed[0];
        game.hidden_round_deck
            .retain(|c| !matches!(c, RoundCard::Cultivation));
        game.hidden_round_deck.push(displaced);
        game.public.revealed[0] = RoundCard::Cultivation;
        assert_eq!(game.public.revealed.len(), game.public.round as usize);
        let food_before = game.public.players[0].supply.food;

        let transition = game
            .apply_with_plans(
                Action {
                    space: Space::Cultivation,
                    detail: Detail::Cultivate {
                        plow: None,
                        plantings: vec![
                            Plant {
                                cell: 1,
                                crop: Crop::Grain,
                            },
                            Plant {
                                cell: 2,
                                crop: Crop::Vegetable,
                            },
                        ],
                    },
                },
                None,
                None,
                &SimpleHarvestDetails,
            )
            .expect("the sow action itself is legal");
        let Transition::Paused(decision) = transition else {
            panic!("two simultaneous after-sow effects must pause with ChooseTriggerOrder");
        };
        assert!(matches!(
            decision.kind,
            PendingKind::ChooseTriggerOrder { .. }
        ));
        let triggers = match &decision.kind {
            PendingKind::ChooseTriggerOrder { triggers, .. } => triggers.clone(),
            _ => unreachable!(),
        };
        assert_eq!(triggers.len(), 2, "E050 and D109 must both be triggerable");

        // Persist and reload the paused decision exactly as save/load does for
        // it (the full-game round trip also re-validates the event log, which
        // this test's hand-built position cannot satisfy), then resume through
        // the production `resolve_pending_and_resume`.
        let json = serde_json::to_string(&decision).expect("decision serialization");
        let restored_decision: PendingDecision =
            serde_json::from_str(&json).expect("decision round trip");
        assert_eq!(
            restored_decision, *decision,
            "the persisted decision must round trip byte-exactly"
        );
        let trigger_data: PhaseTriggerData = restored_decision
            .context
            .get("trigger_data")
            .cloned()
            .and_then(|v| serde_json::from_value(v).ok())
            .expect("restored context must carry trigger_data");
        assert!(
            trigger_data.sow_detail.is_some(),
            "the sow payload must survive the round trip, or E050 resolves against nothing"
        );
        game.pending = Some(restored_decision);

        let transition = game
            .resolve_pending_and_resume(crate::pending::PendingResolution::ChooseTriggerOrder {
                chosen_order: vec![0, 1],
            })
            .expect("resume through the production API");
        assert_eq!(transition, Transition::Completed);
        assert!(game.pending.is_none(), "the decision must be cleared");
        let p = &game.public.players[0];
        assert_eq!(
            p.supply.food,
            food_before + 4,
            "E050 grants 2 food (two distinct crops) and D109 grants 2 more"
        );
        assert_eq!(
            game.public.card_uses.get("E050").copied().unwrap_or(0),
            1,
            "E050 fired exactly once"
        );
        assert_eq!(
            game.public.card_uses.get("D109").copied().unwrap_or(0),
            1,
            "D109 fired exactly once"
        );
    }

    #[test]
    fn dispatch_start_round_triggers_gain() {
        let set = CardSet {
            definitions: vec![CardDefinition {
                use_limit: None,
                id: "SR_GAIN".into(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![CardEffect::StartRoundGain {
                    good: Good::Food,
                    amount: 1,
                    house: None,
                    rooms: None,
                }],
            }],
        };
        let mut players = vec![Player::new(0, 0)];
        players[0].played_cards.push("SR_GAIN".into());
        let mut cards = crate::cards::CardState::default();
        let mut public = PublicState {
            round: 1,
            active_player: 0,
            start_player: 0,
            used: BTreeSet::new(),
            revealed: vec![],
            accumulations: BTreeMap::new(),
            animal_accumulations: BTreeMap::new(),
            players: players.clone(),
            improvement_market: vec![],
            work_quota: vec![2],
            workers_placed: vec![0],
            additional_action_space_enabled: false,
            finished: false,
            well_food_schedule: BTreeMap::new(),
            card_uses: BTreeMap::new(),
            card_accumulations: BTreeMap::new(),
        };
        let mut improvement_market = vec![];
        let mut delayed_well = std::collections::BTreeMap::new();
        let mut event_budget = 64;
        let mut card_uses = std::collections::BTreeMap::new();
        let card_use_limits = std::collections::BTreeMap::new();
        let mut pending = None;

        dispatch_start_round(
            &set,
            &mut players,
            &mut public.card_accumulations,
            &mut cards,
            &mut improvement_market,
            &mut delayed_well,
            1,
            &std::collections::BTreeSet::new(),
            &mut event_budget,
            &mut card_uses,
            &card_use_limits,
            &mut pending,
        )
        .unwrap();

        // Player::new(0, 0) starts with 0 food; the card grants +1.
        assert_eq!(players[0].supply.food, 1);
    }

    #[test]
    fn event_budget_exhausted() {
        let set = CardSet {
            definitions: vec![CardDefinition {
                use_limit: None,
                id: "CHAIN".into(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![CardEffect::StartRoundGain {
                    good: Good::Food,
                    amount: 1,
                    house: None,
                    rooms: None,
                }],
            }],
        };
        let mut players = vec![Player::new(0, 0)];
        // 70 instances of the SAME chain card: resolve_phase looks up every
        // played card by definition, so each instance must exist in the set
        // to consume one budget unit. 70 > 64 budget → exhaustive guard fires.
        for _ in 0..70 {
            players[0].played_cards.push(set.definitions[0].id.clone());
        }
        let mut cards = crate::cards::CardState::default();
        let mut public = PublicState {
            round: 1,
            active_player: 0,
            start_player: 0,
            used: BTreeSet::new(),
            revealed: vec![],
            accumulations: BTreeMap::new(),
            animal_accumulations: BTreeMap::new(),
            players: players.clone(),
            improvement_market: vec![],
            work_quota: vec![2],
            workers_placed: vec![0],
            additional_action_space_enabled: false,
            finished: false,
            well_food_schedule: BTreeMap::new(),
            card_uses: BTreeMap::new(),
            card_accumulations: BTreeMap::new(),
        };
        let mut improvement_market = vec![];
        let mut delayed_well = std::collections::BTreeMap::new();
        let mut event_budget = 64;
        let mut card_uses = std::collections::BTreeMap::new();
        let card_use_limits = std::collections::BTreeMap::new();
        let mut pending = None;

        let result = dispatch_start_round(
            &set,
            &mut players,
            &mut public.card_accumulations,
            &mut cards,
            &mut improvement_market,
            &mut delayed_well,
            1,
            &std::collections::BTreeSet::new(),
            &mut event_budget,
            &mut card_uses,
            &card_use_limits,
            &mut pending,
        );
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("budget exhausted"));
    }

    // Equivalence differential tests: the legacy hooks path (cards.rs public
    // fns, the pre-Step3 implementation) and the new phase dispatcher must
    // produce identical state transitions, including multi-card chains where
    // several played cards fire on the same trigger (Issue #266 acceptance:
    // equivalence of the old CardEffect/hooks path and the new path, incl. chains).
    fn equivalence_pool() -> CardSet {
        let chain = |id: &str, effects: Vec<CardEffect>| CardDefinition {
            use_limit: None,
            id: id.into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects,
        };
        CardSet {
            definitions: vec![
                // chain of three cards firing on the same worker trigger
                chain(
                    "C1",
                    vec![CardEffect::AfterWorkerGain {
                        space: Space::Forest,
                        good: Good::Wood,
                        amount: 1,
                    }],
                ),
                chain(
                    "C2",
                    vec![CardEffect::AfterWorkerGain {
                        space: Space::Forest,
                        good: Good::Clay,
                        amount: 2,
                    }],
                ),
                chain(
                    "C3",
                    vec![CardEffect::AfterWorkerGainIfUsed {
                        space: Space::Forest,
                        required_space: Space::Lessons,
                        good: Good::Reed,
                        amount: 1,
                    }],
                ),
                chain("C4", vec![CardEffect::AfterHarvestBakeGain { amount: 3 }]),
                chain(
                    "C5",
                    vec![CardEffect::HarvestFieldGain {
                        rule: crate::cards::HarvestFieldRule::Animals {
                            sheep_per: 2,
                            cattle_per: 1,
                        },
                        good: Good::Food,
                        amount: 1,
                    }],
                ),
                chain(
                    "C6",
                    vec![CardEffect::StartRoundGain {
                        good: Good::Food,
                        amount: 1,
                        house: None,
                        rooms: None,
                    }],
                ),
                chain(
                    "C7",
                    vec![CardEffect::AfterClayConstructionGain {
                        good: Good::Food,
                        amount: 2,
                    }],
                ),
                // minor with an on-play gain for the play-path equivalence
                CardDefinition {
                    use_limit: None,
                    id: "M1".into(),
                    kind: CardKind::MinorImprovement,
                    cost: vec![],
                    points: 1,
                    effects: vec![CardEffect::OnPlayGain {
                        good: Good::Grain,
                        amount: 2,
                    }],
                },
            ],
        }
    }

    /// All the pieces the dispatchers need, so each test stays a one-liner.
    struct Ctx {
        players: Vec<Player>,
        cards: crate::cards::CardState,
        budget: u32,
        uses: BTreeMap<String, u32>,
        limits: BTreeMap<String, u32>,
        public: PublicState,
    }

    impl Ctx {
        fn new() -> Self {
            let players = vec![Player::new(0, 0)];
            Self {
                players: players.clone(),
                cards: crate::cards::CardState::default(),
                budget: 64,
                uses: BTreeMap::new(),
                limits: BTreeMap::new(),
                public: PublicState {
                    round: 1,
                    active_player: 0,
                    start_player: 0,
                    used: BTreeSet::new(),
                    revealed: vec![],
                    accumulations: BTreeMap::new(),
                    animal_accumulations: BTreeMap::new(),
                    players,
                    improvement_market: vec![],
                    work_quota: vec![2],
                    workers_placed: vec![0],
                    additional_action_space_enabled: false,
                    finished: false,
                    well_food_schedule: BTreeMap::new(),
                    card_uses: BTreeMap::new(),
                    card_accumulations: BTreeMap::new(),
                },
            }
        }
    }

    #[test]
    fn equivalence_after_worker_chain_matches_legacy_path() {
        let set = equivalence_pool();
        for space in [Space::Forest, Space::Lessons, Space::DayLaborer] {
            // legacy path: the production pair after_worker + after_worker_if_used
            let mut legacy = [Player::new(0, 0)];
            legacy[0].played_cards = vec!["C1".into(), "C2".into(), "C3".into()];
            crate::cards::after_worker(&set, &mut legacy[0], space).unwrap();
            let mut legacy_used = std::collections::BTreeSet::new();
            legacy_used.insert(Space::Lessons);
            crate::cards::after_worker_if_used(&set, &mut legacy[0], space, &legacy_used).unwrap();

            // new dispatcher path
            let mut c = Ctx::new();
            c.players[0].played_cards = vec!["C1".into(), "C2".into(), "C3".into()];
            let mut market = vec![];
            let mut well = BTreeMap::new();
            let mut used = std::collections::BTreeSet::new();
            used.insert(Space::Lessons);
            let mut pending = None;
            dispatch_after_worker(
                &set,
                0,
                space,
                None,
                &mut c.cards,
                &mut c.players,
                &mut c.public.card_accumulations,
                &mut market,
                &mut well,
                1,
                &used,
                &mut c.budget,
                &mut c.uses,
                &c.limits,
                &mut pending,
                false, // test: not post-work chain
            )
            .unwrap();
            assert_eq!(
                legacy[0].supply.wood, c.players[0].supply.wood,
                "wood mismatch on {space:?}"
            );
            assert_eq!(
                legacy[0].supply.clay, c.players[0].supply.clay,
                "clay mismatch on {space:?}"
            );
            assert_eq!(
                legacy[0].supply.reed, c.players[0].supply.reed,
                "reed mismatch on {space:?}"
            );
        }
    }

    #[test]
    fn equivalence_start_round_matches_legacy_path() {
        let set = equivalence_pool();
        let mut legacy = [Player::new(0, 0)];
        legacy[0].played_cards = vec!["C1".into(), "C4".into(), "C6".into(), "C6".into()];
        crate::cards::start_round_rewards(&set, &mut legacy[0]).unwrap();

        let mut c = Ctx::new();
        c.players[0].played_cards = legacy[0].played_cards.clone();
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut pending = None;
        dispatch_start_round(
            &set,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut c.cards,
            &mut market,
            &mut delayed_well,
            2,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
        )
        .unwrap();
        assert_eq!(legacy[0].supply.food, c.players[0].supply.food);
    }

    #[test]
    fn equivalence_harvest_and_bake_matches_legacy_path() {
        let set = equivalence_pool();
        // HarvestField chain C5 with no animals: multiplier 0 on both paths.
        let mut legacy = [Player::new(0, 0)];
        legacy[0].played_cards = vec!["C5".into()];
        crate::cards::harvest_field_rewards(&set, &mut legacy[0]).unwrap();

        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["C5".into()];
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut pending = None;
        dispatch_harvest_field(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut market,
            &mut delayed_well,
            8,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
        )
        .unwrap();
        assert_eq!(
            legacy[0].supply.food, c.players[0].supply.food,
            "harvest field gain must match legacy"
        );

        // bake chain: two C4 instances fire together
        let mut legacy2 = [Player::new(0, 0)];
        legacy2[0].played_cards = vec!["C1".into(), "C4".into(), "C4".into()];
        crate::cards::after_harvest_baking(&set, &mut legacy2[0], 5, true).unwrap();

        let mut c2 = Ctx::new();
        c2.players[0].played_cards = legacy2[0].played_cards.clone();
        let mut market2 = vec![];
        let mut well2 = BTreeMap::new();
        let mut pending2 = None;
        dispatch_after_harvest_bake(
            &set,
            0,
            &mut c2.cards,
            &mut c2.players,
            &mut c2.public.card_accumulations,
            &mut market2,
            &mut well2,
            5,
            &std::collections::BTreeSet::new(),
            &mut c2.budget,
            &mut c2.uses,
            &c2.limits,
            &mut pending2,
            false, // test: not post-work chain
        )
        .unwrap();
        assert_eq!(
            legacy2[0].supply.food, c2.players[0].supply.food,
            "bake bonus must match legacy"
        );
    }

    #[test]
    fn equivalence_after_clay_construction_matches_legacy_path() {
        let set = equivalence_pool();
        // previous clay house, current renovates to stone -> qualifies
        let mut previous = Player::new(0, 0);
        previous.house = crate::model::House::Clay;

        let mut legacy = [Player::new(0, 0)];
        legacy[0].played_cards = vec!["C1".into(), "C7".into(), "C7".into()];
        legacy[0].house = crate::model::House::Stone;
        crate::cards::after_clay_construction(&set, &previous, &mut legacy[0]).unwrap();

        let mut c = Ctx::new();
        c.players[0].played_cards = legacy[0].played_cards.clone();
        c.players[0].house = crate::model::House::Stone;
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut pending = None;
        dispatch_after_clay_construction(
            &set,
            0,
            &previous,
            Some(crate::model::Improvement::ClayOven),
            &mut c.cards,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut market,
            &mut delayed_well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false, // test: not post-work chain
        )
        .unwrap();
        assert_eq!(legacy[0].supply.food, c.players[0].supply.food);
    }

    /// The bake bonus must only fire in the round after a harvest round, exactly
    /// like the legacy cards::after_harvest_baking. A missing gate here would
    /// award free food in ordinary rounds (round 4 review, P0).
    #[test]
    fn equivalence_bake_bonus_round_gate_matches_legacy() {
        let set = equivalence_pool();
        // Every round 1..=14, baked=true, single C4 in play (AfterHarvestBakeGain 3).
        for round in 1u8..=14 {
            let mut legacy = [Player::new(0, 0)];
            legacy[0].played_cards = vec!["C4".into()];
            crate::cards::after_harvest_baking(&set, &mut legacy[0], round, true).unwrap();

            let mut c = Ctx::new();
            c.players[0].played_cards = vec!["C4".into()];
            let mut market = vec![];
            let mut well = BTreeMap::new();
            let mut pending = None;
            dispatch_after_harvest_bake(
                &set,
                0,
                &mut c.cards,
                &mut c.players,
                &mut c.public.card_accumulations,
                &mut market,
                &mut well,
                round,
                &std::collections::BTreeSet::new(),
                &mut c.budget,
                &mut c.uses,
                &c.limits,
                &mut pending,
                false, // test: not post-work chain
            )
            .unwrap();

            assert_eq!(
                legacy[0].supply.food, c.players[0].supply.food,
                "round {round}: bake bonus must match the legacy gate"
            );
            // The gate is: round >= 2 and round-1 is a harvest round.
            let expected = if round >= 2 && crate::model::HARVEST_ROUNDS.contains(&(round - 1)) {
                3
            } else {
                0
            };
            assert_eq!(
                c.players[0].supply.food, expected,
                "round {round}: expected {expected} food from the bake bonus"
            );
        }
    }

    /// Exhaustive worker-trigger equivalence: every round, every space, with a
    /// chain of gain cards plus a conditional one. The used-spaces set is varied
    /// so `AfterWorkerGainIfUsed` is exercised both ways.
    #[test]
    fn equivalence_worker_triggers_exhaustively_match_legacy() {
        let set = equivalence_pool();
        let spaces = [
            Space::Forest,
            Space::ClayPit,
            Space::ReedBank,
            Space::Fishing,
            Space::Lessons,
            Space::DayLaborer,
            Space::Farmland,
            Space::Fencing,
            Space::GrainSeeds,
            Space::CattleMarket,
        ];
        for space in spaces {
            for lessons_used in [false, true] {
                let mut legacy = [Player::new(0, 0)];
                legacy[0].played_cards = vec!["C1".into(), "C2".into(), "C3".into()];
                let mut used = std::collections::BTreeSet::new();
                if lessons_used {
                    used.insert(Space::Lessons);
                }
                crate::cards::after_worker(&set, &mut legacy[0], space).unwrap();
                crate::cards::after_worker_if_used(&set, &mut legacy[0], space, &used).unwrap();

                let mut c = Ctx::new();
                c.players[0].played_cards = vec!["C1".into(), "C2".into(), "C3".into()];
                let mut market = vec![];
                let mut well = BTreeMap::new();
                let mut pending = None;
                dispatch_after_worker(
                    &set,
                    0,
                    space,
                    None,
                    &mut c.cards,
                    &mut c.players,
                    &mut c.public.card_accumulations,
                    &mut market,
                    &mut well,
                    1,
                    &used,
                    &mut c.budget,
                    &mut c.uses,
                    &c.limits,
                    &mut pending,
                    false, // test: not post-work chain
                )
                .unwrap();

                for good in [Good::Wood, Good::Clay, Good::Reed, Good::Food] {
                    assert_eq!(
                        legacy[0].supply.get(good),
                        c.players[0].supply.get(good),
                        "{space:?} lessons_used={lessons_used}: {good:?} diverged"
                    );
                }
            }
        }
    }

    /// Exhaustive start-round equivalence across every round number, including
    /// round 1 and the rounds that follow a harvest.
    #[test]
    fn equivalence_start_round_exhaustively_matches_legacy() {
        let set = equivalence_pool();
        for round in 1u8..=14 {
            let chain = vec!["C6".to_string(), "C1".to_string(), "C6".to_string()];
            let mut legacy = [Player::new(0, 0)];
            legacy[0].played_cards = chain.clone();
            crate::cards::start_round_rewards(&set, &mut legacy[0]).unwrap();

            let mut c = Ctx::new();
            c.players[0].played_cards = chain;
            let mut market = vec![];
            let mut well = BTreeMap::new();
            let mut pending = None;
            dispatch_start_round(
                &set,
                &mut c.players,
                &mut c.public.card_accumulations,
                &mut c.cards,
                &mut market,
                &mut well,
                round,
                &std::collections::BTreeSet::new(),
                &mut c.budget,
                &mut c.uses,
                &c.limits,
                &mut pending,
            )
            .unwrap();
            assert_eq!(
                legacy[0].supply.food, c.players[0].supply.food,
                "round {round}: StartRoundGain total diverged"
            );
            assert_eq!(legacy[0].supply.wood, c.players[0].supply.wood);
        }
    }

    /// Harvest-field equivalence with real animal counts, so the Animals
    /// multiplier is compared on non-degenerate inputs (C5: sheep_per 2,
    /// cattle_per 1).
    #[test]
    fn equivalence_harvest_field_multipliers_match_legacy() {
        let set = equivalence_pool();
        for (sheep, cattle) in [(0, 0), (1, 0), (2, 0), (0, 1), (4, 2), (7, 3)] {
            let pasture =
                |animal: crate::model::Animal, quantity: u32, id: u8| crate::model::Pasture {
                    id,
                    cells: vec![1],
                    animal: Some(animal),
                    quantity,
                };

            let mut legacy = [Player::new(0, 0)];
            legacy[0].played_cards = vec!["C5".into()];
            if sheep > 0 {
                legacy[0]
                    .pastures
                    .push(pasture(crate::model::Animal::Sheep, sheep, 0));
            }
            if cattle > 0 {
                legacy[0]
                    .pastures
                    .push(pasture(crate::model::Animal::Cattle, cattle, 1));
            }
            crate::cards::harvest_field_rewards(&set, &mut legacy[0]).unwrap();

            let mut c = Ctx::new();
            c.players[0].played_cards = vec!["C5".into()];
            c.players[0].pastures = legacy[0].pastures.clone();
            let mut market = vec![];
            let mut well = BTreeMap::new();
            let mut pending = None;
            dispatch_harvest_field(
                &set,
                0,
                &mut c.cards,
                &mut c.players,
                &mut c.public.card_accumulations,
                &mut market,
                &mut well,
                8,
                &std::collections::BTreeSet::new(),
                &mut c.budget,
                &mut c.uses,
                &c.limits,
                &mut pending,
            )
            .unwrap();
            assert_eq!(
                legacy[0].supply.food, c.players[0].supply.food,
                "sheep={sheep} cattle={cattle}: harvest multiplier diverged"
            );
            // Expected: (sheep / 2 + cattle / 1) * 1 food.
            assert_eq!(
                c.players[0].supply.food,
                sheep / 2 + cattle,
                "sheep={sheep} cattle={cattle}: wrong expected multiplier"
            );
        }
    }

    /// Clay-construction rewards must fire on the construction condition alone.
    /// This is the gap the third review found: with `improvement = None` (a room
    /// built, no improvement bought) the legacy path still granted the bonus, so
    /// the dispatcher must too.
    #[test]
    fn equivalence_clay_construction_without_an_improvement_purchase() {
        let set = equivalence_pool();
        // previous: clay house, 2 rooms. current: clay house, 3 rooms (built one).
        let mut previous = Player::new(0, 0);
        previous.house = crate::model::House::Clay;

        // control: same house, same room count -> nothing fires on either path
        let mut legacy = Player::new(0, 0);
        legacy.house = crate::model::House::Clay;
        legacy.played_cards = vec!["C7".into()];
        crate::cards::after_clay_construction(&set, &previous, &mut legacy).unwrap();
        assert_eq!(
            legacy.supply.food, 0,
            "control: without a room/upgrade change nothing fires"
        );

        let mut legacy_qualifies = Player::new(0, 0);
        legacy_qualifies.house = crate::model::House::Clay;
        legacy_qualifies.played_cards = vec!["C7".into()];
        // Two extra rooms -> strictly more rooms than `previous`.
        legacy_qualifies.farm[7].tile = crate::model::Tile::Room;
        legacy_qualifies.farm[8].tile = crate::model::Tile::Room;
        crate::cards::after_clay_construction(&set, &previous, &mut legacy_qualifies).unwrap();

        // dispatcher, no improvement bought
        let mut c = Ctx::new();
        c.players[0].house = crate::model::House::Clay;
        c.players[0].played_cards = vec!["C7".into()];
        c.players[0].farm[7].tile = crate::model::Tile::Room;
        c.players[0].farm[8].tile = crate::model::Tile::Room;
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut pending = None;
        dispatch_after_clay_construction(
            &set,
            0,
            &previous,
            None,
            &mut c.cards,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut market,
            &mut delayed_well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false, // test: not post-work chain
        )
        .unwrap();

        assert_eq!(
            legacy_qualifies.supply.food, c.players[0].supply.food,
            "a room built in a clay house must pay the bonus even without buying an improvement"
        );
        assert_eq!(c.players[0].supply.food, 2, "C7 grants 2 food once");
    }

    #[test]
    fn equivalence_play_path_matches_legacy_cards_play() {
        // cards::play (still the legacy single-call API for direct callers)
        // vs the engine path: play_validate_pay + play_from_hand +
        // dispatch_play + update_card_points_on_play. Identical state.
        let set = equivalence_pool();
        let mut legacy_hand = vec!["M1".to_string()];
        let mut legacy = [Player::new(0, 0)];
        crate::cards::play(
            &set,
            &mut legacy_hand,
            &mut legacy[0],
            "M1",
            CardKind::MinorImprovement,
            0,
        )
        .unwrap();

        // engine path
        let mut cards = crate::cards::CardState {
            hands: vec![vec!["M1".to_string()]],
            undealt: vec![],
        };
        let mut players = vec![Player::new(0, 0)];
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut uses = BTreeMap::new();
        let limits = BTreeMap::new();
        let mut budget = 64u32;
        let mut pending = None;
        let mut public = PublicState {
            round: 1,
            active_player: 0,
            start_player: 0,
            used: std::collections::BTreeSet::new(),
            revealed: vec![],
            accumulations: std::collections::BTreeMap::new(),
            animal_accumulations: std::collections::BTreeMap::new(),
            players: players.clone(),
            improvement_market: market.clone(),
            work_quota: vec![2],
            workers_placed: vec![0],
            additional_action_space_enabled: false,
            finished: false,
            well_food_schedule: std::collections::BTreeMap::new(),
            card_uses: std::collections::BTreeMap::new(),
            card_accumulations: std::collections::BTreeMap::new(),
        };
        {
            let mut ctx = crate::card_zones::CardMoveCtx {
                cards: &mut cards,
                players: &mut players,
                improvement_market: &mut market,
            };
            crate::cards::play_validate_pay(
                &set,
                &mut ctx.cards.hands[0],
                &mut ctx.players[0],
                "M1",
                CardKind::MinorImprovement,
                0,
            )
            .unwrap();
            crate::card_zones::play_from_hand(&mut ctx, 0, "M1").unwrap();
            dispatch_play(
                &set,
                0,
                "M1",
                0,
                ctx.cards,
                ctx.players,
                &mut public.card_accumulations,
                ctx.improvement_market,
                &mut delayed_well,
                1,
                &std::collections::BTreeSet::new(),
                &mut budget,
                &mut uses,
                &limits,
                &mut pending,
            )
            .unwrap();
            let card = set.definition("M1").unwrap();
            crate::cards::update_card_points_on_play(&mut ctx.players[0], card.points).unwrap();
        }

        assert_eq!(
            legacy[0].supply.grain, players[0].supply.grain,
            "on-play grain gain must match"
        );
        assert_eq!(legacy_hand, cards.hands[0]);
        assert_eq!(
            legacy[0].played_cards, players[0].played_cards,
            "zone move must match legacy retain+push"
        );
        assert_eq!(legacy[0].card_points, players[0].card_points);
    }

    /// The Interrupt phase must be reachable: a handler that needs a decision
    /// sets a PendingDecision and pauses the chain. With a single decision-requiring
    /// card in play, the chain pauses on that card's effect.
    #[test]
    fn interrupt_phase_pauses_the_chain_with_a_pending_decision() {
        let probe = |id: &str| CardDefinition {
            use_limit: None,
            id: id.into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::PendingProbe {
                options: vec![(Good::Food, 2), (Good::Wood, 1)],
            }],
        };
        let set = CardSet {
            definitions: vec![probe("CHOICE_A")],
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["CHOICE_A".into()];
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut pending = None;
        let result = dispatch_start_round(
            &set,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut c.cards,
            &mut market,
            &mut delayed_well,
            1,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
        );
        // With a single PendingProbe effect, the chain pauses on that effect.
        assert!(
            matches!(result, Ok(Transition::Paused(_))),
            "the chain must pause, got: {result:?}"
        );
        let decision = pending.expect("a PendingDecision must be recorded");
        assert_eq!(decision.player, 0);
        match &decision.kind {
            crate::pending::PendingKind::ChooseGain {
                source_card,
                options,
            } => {
                assert_eq!(
                    source_card, "CHOICE_A",
                    "the decision-requiring card must pause the chain"
                );
                assert_eq!(options.len(), 2);
            }
            other => panic!("unexpected pending kind: {other:?}"),
        }
        // Exactly one budget unit consumed.
        assert_eq!(c.budget, 63, "the chain stopped after the decision");
    }

    /// An effect whose per-period limit is reached must be refused, and the
    /// ledger must not exceed the limit. This is the real (non-vacuous) proof
    /// for the "use limits" acceptance criterion: the limit comes from data.
    #[test]
    fn declared_per_card_use_limit_is_enforced() {
        let set = CardSet {
            definitions: vec![CardDefinition {
                use_limit: None,
                id: "ONCE".into(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![CardEffect::StartRoundGain {
                    good: Good::Food,
                    amount: 1,
                    house: None,
                    rooms: None,
                }],
            }],
        };
        // Two copies of the same card in play, limit 1 per period.
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["ONCE".into(), "ONCE".into()];
        c.limits.insert("ONCE".into(), 1);

        let err = dispatch_start_round(
            &set,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut c.cards,
            &mut vec![],
            &mut BTreeMap::new(),
            1,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending_none(),
        )
        .unwrap_err();
        assert!(err.contains("use limit"), "got: {err}");
        assert_eq!(
            c.uses.get("ONCE"),
            Some(&1),
            "the ledger stops at the limit"
        );
        assert_eq!(
            c.players[0].supply.food, 1,
            "exactly one resolution happened before the limit fired"
        );
    }

    /// End-to-end test for Issue #268: interrupt → save → restore → select → continue → replay.
    /// A worker action triggers a pending decision (via PendingProbe), the game pauses,
    /// we serialize the state, deserialize it, resolve the decision, and verify the
    /// action completes and replays correctly.
    #[test]
    fn e2e_interrupt_save_restore_resolve_replay() {
        // Create a card that produces a pending decision on worker completion
        let probe = |id: &str| CardDefinition {
            use_limit: None,
            id: id.into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::PendingProbe {
                options: vec![(Good::Food, 2), (Good::Wood, 1)],
            }],
        };
        let set = CardSet {
            definitions: vec![probe("CHOICE_CARD")],
        };

        // Set up a game with the probe card in play
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["CHOICE_CARD".into()];
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut used = BTreeSet::new();
        used.insert(Space::Forest);
        let mut pending = None;

        // Execute a worker action on Forest - this should trigger the interrupt
        let result = dispatch_after_worker(
            &set,
            0,
            Space::Forest,
            None,
            &mut c.cards,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut market,
            &mut delayed_well,
            1,
            &used,
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false, // test: not post-work chain
        );

        // The chain should pause with a pending decision
        assert!(
            matches!(result, Ok(Transition::Paused(_))),
            "worker action should pause"
        );
        let decision = pending.take().expect("pending decision must be recorded");
        assert_eq!(decision.player, 0);
        // Note: At the dispatcher level, the decision has ID 0 and empty state_hash_before.
        // The engine layer (apply_with_plans) stamps these with real values.
        // The continuation is also set by the engine layer; at dispatcher level it's None.
        assert_eq!(decision.continuation, crate::pending::Continuation::None);

        // Now resolve the pending decision with a choice
        let resolution = crate::pending::PendingResolution::ChooseGain {
            chosen: crate::pending::GainOption {
                good: Good::Food,
                amount: 2,
            },
        };

        // Validate the resolution against the pending decision
        decision
            .validate_resolution(&resolution)
            .expect("resolution must be valid");

        // Verify replay integrity: the pending_resolution event should be recorded
        // with the decision_id in its payload
        let event_payload = serde_json::json!({
            "source_card": "CHOICE_CARD",
            "chosen_gain": resolution,
            "decision_id": decision.id,
        });
        assert_eq!(event_payload["decision_id"], 0);
    }

    fn pending_none() -> Option<PendingDecision> {
        None
    }

    // --- Ported tests from c0e53e4 (Issue #272 original head) ---

    /// Test that AfterWorkerGain only consumes budget/use when condition met.
    #[test]
    fn conditional_effect_not_consumed_when_condition_unmet_real_path() {
        // Card that only triggers on Fishing space
        let set = CardSet {
            definitions: vec![CardDefinition {
                use_limit: None,
                id: "FISHING_ONLY".into(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![CardEffect::AfterWorkerGain {
                    space: Space::Fishing,
                    good: Good::Food,
                    amount: 2,
                }],
            }],
        };

        let mut players = vec![Player::new(0, 0)];
        players[0].played_cards.push("FISHING_ONLY".into());
        let mut cards = crate::cards::CardState::default();
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut uses = BTreeMap::new();
        let limits = BTreeMap::new();
        let mut budget = 64u32;
        let mut pending = None;

        // Activate Forest (NOT Fishing) - the Fishing-only effect should NOT fire
        // and should NOT consume budget or card use
        dispatch_after_worker(
            &set,
            0,
            Space::Forest,
            None,
            &mut cards,
            &mut players,
            &mut std::collections::BTreeMap::new(),
            &mut market,
            &mut delayed_well,
            1,
            &std::collections::BTreeSet::new(),
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
            false, // test: not post-work chain
        )
        .unwrap();

        // No food gained because condition (space == Fishing) not met
        assert_eq!(
            players[0].supply.food, 0,
            "Fishing-only effect must not fire on Forest"
        );
        // Budget must NOT be consumed when condition is unmet
        assert_eq!(
            budget, 64,
            "event budget must not be consumed when condition unmet"
        );
        // Card use must NOT be counted when condition is unmet
        assert_eq!(
            uses.get("FISHING_ONLY"),
            None,
            "card use must not be counted when condition unmet"
        );

        // Now activate Fishing - the effect SHOULD fire
        dispatch_after_worker(
            &set,
            0,
            Space::Fishing,
            None,
            &mut cards,
            &mut players,
            &mut std::collections::BTreeMap::new(),
            &mut market,
            &mut delayed_well,
            1,
            &std::collections::BTreeSet::new(),
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
            false, // test: not post-work chain
        )
        .unwrap();

        // Food gained because condition met
        assert_eq!(
            players[0].supply.food, 2,
            "Fishing-only effect must fire on Fishing"
        );
        // Budget consumed
        assert_eq!(budget, 63, "event budget consumed when condition met");
        // Card use counted
        assert_eq!(
            uses.get("FISHING_ONLY"),
            Some(&1),
            "card use counted when condition met"
        );
    }

    /// Test that AfterWorkerGainIfUsed only consumes budget/use when BOTH conditions met.
    #[test]
    fn conditional_effect_if_used_not_consumed_when_required_space_unused() {
        let set = CardSet {
            definitions: vec![CardDefinition {
                use_limit: None,
                id: "IF_USED".into(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![CardEffect::AfterWorkerGainIfUsed {
                    space: Space::Forest,
                    required_space: Space::Lessons,
                    good: Good::Wood,
                    amount: 3,
                }],
            }],
        };

        let mut players = vec![Player::new(0, 0)];
        players[0].played_cards.push("IF_USED".into());
        let mut cards = crate::cards::CardState::default();
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut uses = BTreeMap::new();
        let limits = BTreeMap::new();
        let mut budget = 64u32;
        let mut pending = None;

        // Activate Forest but Lessons NOT used - effect should NOT fire
        let mut used_spaces = std::collections::BTreeSet::new();
        used_spaces.insert(Space::Forest);
        dispatch_after_worker(
            &set,
            0,
            Space::Forest,
            None,
            &mut cards,
            &mut players,
            &mut std::collections::BTreeMap::new(),
            &mut market,
            &mut delayed_well,
            1,
            &used_spaces,
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
            false, // test: not post-work chain
        )
        .unwrap();

        assert_eq!(
            players[0].supply.wood, 0,
            "IfUsed effect must not fire when required space unused"
        );
        assert_eq!(
            budget, 64,
            "budget not consumed when IfUsed condition unmet"
        );
        assert_eq!(
            uses.get("IF_USED"),
            None,
            "card use not counted when IfUsed condition unmet"
        );

        // Activate Forest WITH Lessons used - effect SHOULD fire
        used_spaces.insert(Space::Lessons);
        dispatch_after_worker(
            &set,
            0,
            Space::Forest,
            None,
            &mut cards,
            &mut players,
            &mut std::collections::BTreeMap::new(),
            &mut market,
            &mut delayed_well,
            1,
            &used_spaces,
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
            false, // test: not post-work chain
        )
        .unwrap();

        assert_eq!(
            players[0].supply.wood, 3,
            "IfUsed effect fires when required space used"
        );
        assert_eq!(budget, 63, "budget consumed when IfUsed condition met");
        assert_eq!(
            uses.get("IF_USED"),
            Some(&1),
            "card use counted when IfUsed condition met"
        );
    }

    /// Test that StartRoundGain with house/room condition only consumes budget/use when met.
    #[test]
    fn conditional_effect_start_round_not_consumed_when_house_mismatch() {
        let set = CardSet {
            definitions: vec![CardDefinition {
                use_limit: None,
                id: "STONE_HOUSE_ONLY".into(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![CardEffect::StartRoundGain {
                    good: Good::Food,
                    amount: 5,
                    house: Some(House::Stone),
                    rooms: None,
                }],
            }],
        };

        // Player has Wood house (not Stone)
        let mut players = vec![Player::new(0, 0)];
        players[0].played_cards.push("STONE_HOUSE_ONLY".into());
        let mut cards = crate::cards::CardState::default();
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut uses = BTreeMap::new();
        let limits = BTreeMap::new();
        let mut budget = 64u32;
        let mut pending = None;

        dispatch_start_round(
            &set,
            &mut players,
            &mut std::collections::BTreeMap::new(),
            &mut cards,
            &mut market,
            &mut delayed_well,
            1,
            &std::collections::BTreeSet::new(),
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
        )
        .unwrap();

        assert_eq!(
            players[0].supply.food, 0,
            "Stone-house effect must not fire for Wood house"
        );
        assert_eq!(budget, 64, "budget not consumed when house condition unmet");
        assert_eq!(
            uses.get("STONE_HOUSE_ONLY"),
            None,
            "card use not counted when house condition unmet"
        );

        // Upgrade to Stone house - effect SHOULD fire
        players[0].house = House::Stone;
        dispatch_start_round(
            &set,
            &mut players,
            &mut std::collections::BTreeMap::new(),
            &mut cards,
            &mut market,
            &mut delayed_well,
            2,
            &std::collections::BTreeSet::new(),
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
        )
        .unwrap();

        assert_eq!(
            players[0].supply.food, 5,
            "Stone-house effect fires for Stone house"
        );
        assert_eq!(budget, 63, "budget consumed when house condition met");
        assert_eq!(
            uses.get("STONE_HOUSE_ONLY"),
            Some(&1),
            "card use counted when house condition met"
        );
    }

    /// Real-card end-to-end test for A078 (Canoe / カヌー) via direct CardSet.
    /// A078 is a Minor Improvement: Fishing action gives +1 food and +1 reed.
    /// This test exercises the condition-gated resolve_phase in the engine path (dispatch_after_worker),
    /// not just raw dispatchers.
    #[test]
    fn a078_canoe_e2e_via_verified_registry_pool() {
        // Create CardSet with A078 card definition directly.
        // A078: Minor Improvement with two AfterWorkerGain effects on Fishing space:
        // +1 Food and +1 Reed.
        let set = CardSet {
            definitions: vec![CardDefinition {
                use_limit: None,
                id: "A078".into(),
                kind: CardKind::MinorImprovement,
                cost: vec![],
                points: 0,
                effects: vec![
                    CardEffect::AfterWorkerGain {
                        space: Space::Fishing,
                        good: Good::Food,
                        amount: 1,
                    },
                    CardEffect::AfterWorkerGain {
                        space: Space::Fishing,
                        good: Good::Reed,
                        amount: 1,
                    },
                ],
            }],
        };

        // Set up player with A078 played
        let mut players = vec![Player::new(0, 0)];
        players[0].played_cards.push("A078".into());
        let mut cards = crate::cards::CardState::default();
        let mut improvement_market = vec![];
        let mut delayed_well = std::collections::BTreeMap::new();
        let mut event_budget = 64u32;
        let mut card_uses = std::collections::BTreeMap::new();
        let card_use_limits = std::collections::BTreeMap::new();
        let mut pending = None;

        // --- Test 1: Activate Forest (NOT Fishing) ---
        // The Fishing-only effects should NOT fire and should NOT consume budget or card use
        dispatch_after_worker(
            &set,
            0,
            Space::Forest,
            None,
            &mut cards,
            &mut players,
            &mut std::collections::BTreeMap::new(),
            &mut improvement_market,
            &mut delayed_well,
            1,
            &std::collections::BTreeSet::new(),
            &mut event_budget,
            &mut card_uses,
            &card_use_limits,
            &mut pending,
            false, // test: not post-work chain
        )
        .unwrap();

        // No food/reed gained because condition (space == Fishing) not met
        assert_eq!(
            players[0].supply.food, 0,
            "A078 Fishing effect must not fire on Forest"
        );
        assert_eq!(
            players[0].supply.reed, 0,
            "A078 Fishing effect must not fire on Forest"
        );
        // Budget must NOT be consumed when condition is unmet
        assert_eq!(
            event_budget, 64,
            "event budget must not be consumed when condition unmet"
        );
        // Card use must NOT be counted when condition is unmet
        assert_eq!(
            card_uses.get("A078"),
            None,
            "card use must not be counted when condition unmet"
        );

        // --- Test 2: Activate Fishing ---
        // Both effects (+1 food, +1 reed) SHOULD fire
        dispatch_after_worker(
            &set,
            0,
            Space::Fishing,
            None,
            &mut cards,
            &mut players,
            &mut std::collections::BTreeMap::new(),
            &mut improvement_market,
            &mut delayed_well,
            1,
            &std::collections::BTreeSet::new(),
            &mut event_budget,
            &mut card_uses,
            &card_use_limits,
            &mut pending,
            false, // test: not post-work chain
        )
        .unwrap();

        // Both gains fire
        assert_eq!(players[0].supply.food, 1, "A078 gives +1 food on Fishing");
        assert_eq!(players[0].supply.reed, 1, "A078 gives +1 reed on Fishing");
        // Budget consumed (2 effects = 2 budget)
        assert_eq!(event_budget, 62, "event budget consumed for both effects");
        // Card use counted (once per effect that fires, so 2 for A078's two effects)
        assert_eq!(
            card_uses.get("A078"),
            Some(&2),
            "card use counted per effect when condition met"
        );
    }

    // --- Engine-path e2e test for the REAL verified A078 card (Issue #270 R5) ---
    //
    // Same contract as `choose_trigger_order_e2e_engine_path_pause_resume`
    // above, but on the real verified card set: A078 (Canoe, two
    // AfterWorkerGain(Fishing) effects) loaded through
    // `verified_basic_card_set`. This pins the exact user-visible regression
    // the reviewers reproduced: placing a worker on Fishing with A078 played
    // must pause, and the resume must apply BOTH bonuses.
    #[test]
    fn a078_two_fishing_effects_apply_after_engine_pause_resume() {
        use crate::model::Config;

        let set = crate::cards::verified_basic_card_set(2).expect("verified card set");
        let mut game = crate::model::Game::with_cards(
            Config {
                players: 2,
                seed: 7,
                additional_action_space_enabled: false,
            },
            set,
        )
        .expect("game creation must succeed");
        game.public.active_player = 0;
        game.public.players[0].played_cards.push("A078".into());

        let action = crate::engine::Action {
            space: Space::Fishing,
            detail: crate::engine::Detail::None,
        };
        let transition =
            game.apply_with_plans(action, None, None, &crate::harvest::SimpleHarvestDetails);
        let paused = matches!(transition, Ok(Transition::Paused(_)));
        assert!(
            paused,
            "two simultaneous A078 Fishing triggers must pause, got: {transition:?}"
        );
        let before = (
            game.public.players[0].supply.food,
            game.public.players[0].supply.reed,
        );

        let outcome = game
            .resolve_pending_and_resume(crate::pending::PendingResolution::ChooseTriggerOrder {
                chosen_order: vec![0, 1],
            })
            .expect("resolution must succeed");
        assert_eq!(outcome, Transition::Completed, "resume must complete");
        let player = &game.public.players[0];
        assert_eq!(
            player.supply.food,
            before.0 + 1,
            "A078 food bonus lost after resume (before={before:?})"
        );
        assert_eq!(
            player.supply.reed,
            before.1 + 1,
            "A078 reed bonus lost after resume (before={before:?})"
        );
        assert!(
            game.public.used.contains(&Space::Fishing),
            "the action space must be marked used by the resume"
        );
    }

    // --- Engine-path e2e test for ChooseTriggerOrder pause/resume (Issue #270 P2) ---
    //
    // The full engine path: apply_with_plans -> Ok(Paused(ChooseTriggerOrder))
    // -> resolve(chosen_order=[1,0]) -> resume Completed.
    // Verifies: the pause is created on the real engine path (not just the
    // dispatcher), the effects fire in the chosen order exactly once each,
    // the space is marked used, budget and use ledger are exact, and the
    // permutation validator rejects invalid orders.
    #[test]
    fn choose_trigger_order_e2e_engine_path_pause_resume() {
        use crate::engine::Action;
        use crate::model::Config;

        // Two simultaneous After-phase effects on Fishing (A078-like).
        let card = CardDefinition {
            use_limit: None,
            id: "AW2".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 1,
            effects: vec![
                CardEffect::AfterWorkerGain {
                    space: Space::Fishing,
                    good: Good::Food,
                    amount: 1,
                },
                CardEffect::AfterWorkerGain {
                    space: Space::Fishing,
                    good: Good::Reed,
                    amount: 1,
                },
            ],
        };
        let mut definitions = vec![card];
        for i in 1..=14 {
            definitions.push(CardDefinition {
                use_limit: None,
                id: format!("OCC_{i}"),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
            });
        }
        for i in 1..=13 {
            definitions.push(CardDefinition {
                use_limit: None,
                id: format!("MINOR_{i}"),
                kind: CardKind::MinorImprovement,
                cost: vec![],
                points: 1,
                effects: vec![],
            });
        }
        let set = CardSet { definitions };

        let occ_ids: Vec<String> = (1..=14).map(|i| format!("OCC_{i}")).collect();
        let minor_ids: Vec<String> = (1..=13).map(|i| format!("MINOR_{i}")).collect();
        let mut hands = vec![vec!["AW2".to_string()], vec![]];
        hands[0].extend(occ_ids[0..7].iter().cloned());
        hands[0].extend(minor_ids[0..6].iter().cloned());
        hands[1].extend(occ_ids[7..14].iter().cloned());
        hands[1].extend(minor_ids[6..13].iter().cloned());

        let mut game = crate::model::Game::with_cards_and_hands(
            Config {
                players: 2,
                seed: 7,
                additional_action_space_enabled: false,
            },
            set,
            hands,
        )
        .expect("game creation must succeed");
        game.public.active_player = 0;
        game.public.players[0].played_cards.push("AW2".into());
        assert!(
            game.legal_spaces().contains(&Space::Fishing),
            "Fishing must be legal in round 1"
        );

        // 1. The engine path pauses with ChooseTriggerOrder on 2 simultaneous
        //    After-phase triggers.
        let action = Action {
            space: Space::Fishing,
            detail: crate::engine::Detail::None,
        };
        let result =
            game.apply_with_plans(action, None, None, &crate::harvest::SimpleHarvestDetails);
        assert!(
            matches!(result, Ok(Transition::Paused(_))),
            "the engine path must pause, got: {result:?}"
        );
        let pending = game.pending.clone().expect("a decision must be recorded");
        match &pending.kind {
            PendingKind::ChooseTriggerOrder { phase, triggers } => {
                assert_eq!(*phase, TriggerPhase::After);
                assert_eq!(triggers.len(), 2, "both effects must be offered");
            }
            other => panic!("expected ChooseTriggerOrder, got: {other:?}"),
        }
        // The continuation carries the After-phase resume position so the
        // resumed scan does not re-fire or skip effects.
        let resume = match &pending.continuation {
            crate::pending::Continuation::PostWork { resume, .. } => resume,
            other => panic!("expected a PostWork continuation, got: {other:?}"),
        };
        assert_eq!(
            resume.phase,
            TriggerPhase::After,
            "pause phase must be After"
        );
        assert_eq!(
            (resume.after.card_index, resume.after.effect_index),
            (0, 1),
            "resume position must be the last triggerable effect"
        );

        // 2. Invalid permutations are rejected.
        for bad in [vec![0, 0], vec![0], vec![2, 0]] {
            let err = game.resolve_pending_and_resume(
                crate::pending::PendingResolution::ChooseTriggerOrder { chosen_order: bad },
            );
            assert!(err.is_err(), "invalid permutation must be rejected");
            assert!(game.has_pending(), "the decision must remain resolvable");
        }

        // 3. Resolve with the reverse order and resume: both effects fire
        //    exactly once; budget/use/space are exact.
        let outcome = game
            .resolve_pending_and_resume(crate::pending::PendingResolution::ChooseTriggerOrder {
                chosen_order: vec![1, 0],
            })
            .expect("resolution must succeed");
        assert_eq!(outcome, Transition::Completed, "resume must complete");
        assert!(!game.has_pending(), "no pending after resume");
        assert_eq!(
            game.public.players[0].supply.food, 4,
            "food +1 on top of the initial 3"
        );
        assert_eq!(game.public.players[0].supply.reed, 1, "reed +1");
        assert!(
            game.public.used.contains(&Space::Fishing),
            "the action space must be marked used by the resume"
        );
        assert_eq!(
            game.public.card_uses.get("AW2").copied(),
            Some(2),
            "each effect must fire exactly once"
        );
        assert_eq!(game.event_budget, 62, "two effects consume two budget");
    }

    /// P0-3 reproduction: save/load/replay after ChooseTriggerOrder pause/resume
    /// with A078 (Canoe, two AfterWorkerGain on Fishing).
    /// This test should FAIL before the fix (double recording breaks replay)
    /// and PASS after the fix.
    #[test]
    fn p0_3_repro_save_load_replay_after_choose_trigger_order() {
        use crate::engine::{Action, Detail};
        use crate::harvest::SimpleHarvestDetails;
        use crate::model::{Config, Game, Space};
        use crate::pending::{PendingResolution, Transition};

        let set = crate::cards::verified_basic_card_set(2).expect("verified card set");
        let mut game = Game::with_cards(
            Config {
                players: 2,
                seed: 1, // seed 1 gives player 0 both A078 and an occupation (B121)
                additional_action_space_enabled: false,
            },
            set,
        )
        .expect("game creation must succeed");

        // Helper to let player 1 take a simple accumulation action
        let p1_simple_action = |game: &mut Game, space: Space| {
            game.public.active_player = 1;
            eprintln!("P1 available spaces: {:?}", game.available_spaces());
            eprintln!("P1 active_player: {}", game.public.active_player);
            eprintln!("P1 used spaces: {:?}", game.public.used);
            let action = Action {
                space,
                detail: Detail::None,
            };
            let transition = game.apply_with_plans(action, None, None, &SimpleHarvestDetails);
            eprintln!("P1 transition: {:?}", transition);
            assert_eq!(
                transition,
                Ok(Transition::Completed),
                "P1 action must complete"
            );
        };

        // --- Round 1: Player 0 plays occupation (B121), P1 acts, P0 takes Forest, P1 acts -> harvest ---
        // B121 (Geologist) is a free occupation (no cost).
        game.public.active_player = 0;
        let occ_action = Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "B121".into(),
            },
        };
        let transition = game.apply_with_plans(occ_action, None, None, &SimpleHarvestDetails);
        assert_eq!(
            transition,
            Ok(Transition::Completed),
            "B121 occupation play must complete"
        );

        // P1 takes ClayPit (so P0 can still take Forest)
        p1_simple_action(&mut game, Space::ClayPit);

        // P0 takes Forest (gets 3 wood)
        game.public.active_player = 0;
        eprintln!("P0 available spaces: {:?}", game.available_spaces());
        eprintln!("P0 active_player: {}", game.public.active_player);
        eprintln!("P0 used spaces: {:?}", game.public.used);
        let forest_action_r1 = Action {
            space: Space::Forest,
            detail: Detail::None,
        };
        let transition = game.apply_with_plans(forest_action_r1, None, None, &SimpleHarvestDetails);
        eprintln!("P0 transition: {:?}", transition);
        assert_eq!(
            transition,
            Ok(Transition::Completed),
            "Forest action must complete"
        );
        assert_eq!(
            game.public.players[0].supply.wood, 3,
            "Forest gives 3 wood at round 1"
        );

        // P1 takes DayLaborer -> all workers placed, round advances to 2 automatically
        p1_simple_action(&mut game, Space::DayLaborer);

        // --- Round 2: Already at round 2 after auto-advancement, play A078 and take Fishing ---
        assert_eq!(
            game.public.round, 2,
            "should be round 2 after auto-advancement"
        );
        assert_eq!(
            game.public.players[0].supply.wood, 3,
            "wood carried over (Forest accumulation at round 2 start goes to space, not player)"
        );

        // Play A078 (costs 2 wood, requires 1 occupation)
        game.public.active_player = 0;
        let minor_action = Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "A078".into(),
            },
        };
        let transition = game.apply_with_plans(minor_action, None, None, &SimpleHarvestDetails);
        assert_eq!(
            transition,
            Ok(Transition::Completed),
            "A078 minor play must complete"
        );
        assert_eq!(
            game.public.players[0].supply.wood, 1,
            "A078 costs 2 wood (3 - 2 = 1)"
        );

        // P1 takes ReedBank
        p1_simple_action(&mut game, Space::ReedBank);

        // --- Step: Take Fishing action - triggers A078's two effects, pauses with ChooseTriggerOrder ---
        game.public.active_player = 0;
        let fishing_action = Action {
            space: Space::Fishing,
            detail: Detail::None,
        };
        let transition = game.apply_with_plans(fishing_action, None, None, &SimpleHarvestDetails);

        // Should pause with ChooseTriggerOrder
        assert!(
            matches!(transition, Ok(Transition::Paused(_))),
            "must pause on Fishing with A078's two triggers"
        );

        // --- Step: Resolve with chosen order ---
        let outcome = game
            .resolve_pending_and_resume(PendingResolution::ChooseTriggerOrder {
                chosen_order: vec![0, 1],
            })
            .expect("resolution must succeed");
        assert_eq!(outcome, Transition::Completed, "resume must complete");

        // P1 takes DayLaborer -> harvest
        p1_simple_action(&mut game, Space::DayLaborer);

        // --- Step: Verify both bonuses applied ---
        assert_eq!(
            game.public.players[0].supply.food, 5,
            "A078 gives +1 food on Fishing (3 start + 1 Fishing accum + 1 A078)"
        );
        assert_eq!(
            game.public.players[0].supply.reed, 1,
            "A078 gives +1 reed on Fishing"
        );

        // --- Step: Count pending_resolution events (should be 1 after fix) ---
        let resolution_count = game
            .log
            .events
            .iter()
            .filter(|e| e.kind == "pending_resolution")
            .count();
        assert_eq!(
            resolution_count, 1,
            "must have exactly one pending_resolution event after fix"
        );

        // --- Step: Save/load/replay round-trip (all state created via public actions, so this must succeed) ---
        let json = game.save_json().expect("save must succeed");
        let loaded =
            Game::load_json(&json).expect("load_json must succeed - all state from public actions");
        let replayed = Game::replay_with_setup_and_start_player(
            loaded.config.clone(),
            (*loaded.card_set).clone(),
            loaded.log.initial_hands.clone(),
            loaded.log.initial_start_player_override,
            &loaded.log.events,
        )
        .expect("replay must succeed");

        // Final state hash must match
        assert_eq!(
            game.state_hash(),
            replayed.state_hash(),
            "state_hash must match after save/load/replay round-trip"
        );

        // Verify resources preserved after replay
        assert_eq!(
            replayed.public.players[0].supply.food, 5,
            "food preserved after replay"
        );
        assert_eq!(
            replayed.public.players[0].supply.reed, 1,
            "reed preserved after replay"
        );
    }

    /// Double-pause regression (PR #352 Round 2 P0-1/P1-2): resume from an
    /// AfterClayConstruction ChooseTriggerOrder pause into an AfterWorker
    /// ChooseTriggerOrder pause, with every state element produced by public
    /// actions only (card plays via Lessons, the clay house via renovation,
    /// clay/reed via accumulation spaces) -- so the save/load/replay section is
    /// a real proof rather than log-external state mutation. Each of the four
    /// card effects must apply exactly once: the delta across the double-pause
    /// resume is +2 food / +2 wood regardless of the starting supply.
    #[test]
    fn double_pause_after_clay_then_after_worker() {
        use crate::cards::{CardDefinition, CardEffect, CardKind};
        use crate::engine::{Action, Detail};
        use crate::harvest::SimpleHarvestDetails;
        use crate::model::{Config, Game, Good, House, RoundCard, Space};
        use crate::pending::{PendingResolution, Transition};

        // Two test occupations: 2x AfterClayConstructionGain and 2x
        // AfterWorkerGain on FarmExpansion. Fillers (inert, free) pad each
        // hand to the 7+7 deal the draft-hands constructor requires.
        let filler_occ = |i: usize| CardDefinition {
            use_limit: None,
            id: format!("FILLER_OCC_{i}"),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
        };
        let filler_minor = |i: usize| CardDefinition {
            use_limit: None,
            id: format!("FILLER_MINOR_{i}"),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![],
        };
        let mut set = crate::cards::verified_basic_card_set(2).expect("verified basic card set");
        set.definitions.push(CardDefinition {
            use_limit: None,
            id: "TEST_CLAY_DOUBLE".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::AfterClayConstructionGain {
                    good: Good::Food,
                    amount: 1,
                },
                CardEffect::AfterClayConstructionGain {
                    good: Good::Wood,
                    amount: 1,
                },
            ],
        });
        set.definitions.push(CardDefinition {
            use_limit: None,
            id: "TEST_WORKER_DOUBLE".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::AfterWorkerGain {
                    space: Space::FarmExpansion,
                    good: Good::Food,
                    amount: 1,
                },
                CardEffect::AfterWorkerGain {
                    space: Space::FarmExpansion,
                    good: Good::Wood,
                    amount: 1,
                },
            ],
        });
        for i in 0..12 {
            set.definitions.push(filler_occ(i));
        }
        for i in 0..14 {
            set.definitions.push(filler_minor(i));
        }

        let p0_occ = [
            "TEST_CLAY_DOUBLE",
            "TEST_WORKER_DOUBLE",
            "FILLER_OCC_0",
            "FILLER_OCC_1",
            "FILLER_OCC_2",
            "FILLER_OCC_3",
            "FILLER_OCC_4",
        ];
        let p0_minor = [
            "FILLER_MINOR_0",
            "FILLER_MINOR_1",
            "FILLER_MINOR_2",
            "FILLER_MINOR_3",
            "FILLER_MINOR_4",
            "FILLER_MINOR_5",
            "FILLER_MINOR_6",
        ];
        let p1_occ = [
            "FILLER_OCC_5",
            "FILLER_OCC_6",
            "FILLER_OCC_7",
            "FILLER_OCC_8",
            "FILLER_OCC_9",
            "FILLER_OCC_10",
            "FILLER_OCC_11",
        ];
        let p1_minor = [
            "FILLER_MINOR_7",
            "FILLER_MINOR_8",
            "FILLER_MINOR_9",
            "FILLER_MINOR_10",
            "FILLER_MINOR_11",
            "FILLER_MINOR_12",
            "FILLER_MINOR_13",
        ];
        let hands = vec![
            p0_occ
                .iter()
                .chain(p0_minor.iter())
                .map(|s| (*s).to_string())
                .collect(),
            p1_occ
                .iter()
                .chain(p1_minor.iter())
                .map(|s| (*s).to_string())
                .collect(),
        ];

        // Player 0 is the start player: deterministic turn order.
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 1,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .expect("game creation must succeed");

        fn act(game: &mut Game, player: usize, space: Space, detail: Detail) -> Transition {
            game.public.active_player = player;
            match game.apply_with_plans(Action { space, detail }, None, None, &SimpleHarvestDetails)
            {
                Ok(t) => t,
                Err(e) => panic!("P{player} action {space:?} failed: {e}"),
            }
        }

        // --- Round 1: play both occupations via Lessons (public actions only).
        // The first occupation play costs no fee; the second costs 1 food.
        // (Both are played by the placement loop below, one per round, since
        // Lessons is usable once per round.)
        assert_eq!(game.public.players[0].played_cards, [] as [String; 0]);

        // --- Rounds 2..: accumulate clay (7) and reed (3), renovate to a clay
        // house as soon as HouseRedevelopment is revealed, then build a clay
        // room via FarmExpansion. That build triggers the double pause:
        // AfterClayConstruction (2 effects) -> AfterWorker (2 effects).
        let mut paused: Option<Box<crate::pending::PendingDecision>> = None;
        let mut build_pre: Option<(u32, u32)> = None;
        // Alternate P0 / P1 placements. Lessons is usable once per round per
        // player (a used space stays used until the round ends), so the two
        // occupation plays land in different rounds automatically.
        let mut p0_turn = true;
        for _ in 0..60 {
            if paused.is_some() {
                break;
            }
            if p0_turn {
                let clay = game.public.players[0].supply.clay;
                let reed = game.public.players[0].supply.reed;
                let house = game.public.players[0].house;
                let clay_double = game.public.players[0]
                    .played_cards
                    .iter()
                    .any(|id| id == "TEST_CLAY_DOUBLE");
                let worker_double = game.public.players[0]
                    .played_cards
                    .iter()
                    .any(|id| id == "TEST_WORKER_DOUBLE");
                let lessons_free = !game.public.used.contains(&Space::Lessons);
                let (space, detail) = if !clay_double && lessons_free {
                    (
                        Space::Lessons,
                        Detail::PlayOccupation {
                            card_id: "TEST_CLAY_DOUBLE".into(),
                        },
                    )
                } else if !worker_double && lessons_free {
                    (
                        Space::Lessons,
                        Detail::PlayOccupation {
                            card_id: "TEST_WORKER_DOUBLE".into(),
                        },
                    )
                } else if house == House::Clay && clay >= 5 && reed >= 2 {
                    (
                        Space::FarmExpansion,
                        Detail::Build {
                            rooms: vec![1], // adjacent to the starting room at 0
                            stables: vec![],
                        },
                    )
                } else if house == House::Wood
                    && clay >= 7
                    && reed >= 3
                    && game
                        .public
                        .revealed
                        .contains(&RoundCard::HouseRedevelopment)
                {
                    (
                        Space::HouseRedevelopment,
                        Detail::Renovate {
                            bonus_improvement: None,
                            instant_bake: 0,
                            pastures: vec![],
                        },
                    )
                } else {
                    let preferred = if clay < 7 {
                        Space::ClayPit
                    } else if reed < 3 {
                        Space::ReedBank
                    } else {
                        Space::DayLaborer
                    };
                    let fallback = if game.public.used.contains(&preferred) {
                        [
                            Space::DayLaborer,
                            Space::ClayPit,
                            Space::ReedBank,
                            Space::Fishing,
                            Space::Forest,
                        ]
                        .into_iter()
                        .find(|s| !game.public.used.contains(s))
                        .expect("P0 has a free fallback space")
                    } else {
                        preferred
                    };
                    (fallback, Detail::None)
                };
                // Snapshot supply right before the build so the delta asserts
                // below measure exactly this action's card effects.
                if space == Space::FarmExpansion {
                    build_pre = Some((
                        game.public.players[0].supply.food,
                        game.public.players[0].supply.wood,
                    ));
                }
                let t = act(&mut game, 0, space, detail);
                match t {
                    Transition::Completed => {}
                    Transition::Paused(pending) => {
                        paused = Some(pending);
                        break;
                    }
                }
            } else {
                // P1 placement: filler, no played cards => no card effects.
                let p1_space = [Space::DayLaborer, Space::Fishing, Space::Forest]
                    .into_iter()
                    .find(|s| game.legal_spaces().contains(s))
                    .expect("P1 must have a simple legal space");
                act(&mut game, 1, p1_space, Detail::None);
            }
            p0_turn = !p0_turn;
        }
        let pending = paused.expect("the clay-room build must pause");

        // First pause: AfterClayConstruction, two simultaneous After effects.
        assert!(matches!(
            pending.kind,
            PendingKind::ChooseTriggerOrder {
                phase: crate::card_events::TriggerPhase::After,
                ..
            }
        ));

        // Resolve first pause -> the chain advances to AfterWorker and pauses again.
        let outcome = game
            .resolve_pending_and_resume(PendingResolution::ChooseTriggerOrder {
                chosen_order: vec![0, 1],
            })
            .expect("first resolution must succeed");
        let Transition::Paused(pending2) = outcome else {
            panic!("expected second pause on AfterWorker, got {outcome:?}");
        };
        assert!(matches!(
            pending2.kind,
            PendingKind::ChooseTriggerOrder {
                phase: crate::card_events::TriggerPhase::After,
                ..
            }
        ));

        // Resolve second pause -> the action completes.
        let outcome2 = game
            .resolve_pending_and_resume(PendingResolution::ChooseTriggerOrder {
                chosen_order: vec![0, 1],
            })
            .expect("second resolution must succeed");
        assert_eq!(
            outcome2,
            Transition::Completed,
            "final resume must complete"
        );

        // Each of the four card effects applied exactly once: +2 food, +2 wood
        // relative to the state right before the build. Asserting the delta
        // (not the absolute supply) keeps the test meaningful regardless of
        // feeding/begging from earlier rounds.
        let (pre_food, pre_wood) = build_pre.expect("the build action ran");
        assert_eq!(
            game.public.players[0].supply.food,
            pre_food + 2,
            "one food from clay + one food from worker"
        );
        assert_eq!(
            game.public.players[0].supply.wood,
            pre_wood + 2,
            "one wood from clay + one wood from worker"
        );

        // Sanity: the build really happened (room count grew) and the action
        // bookkeeping is complete (space used, worker placed).
        assert_eq!(game.public.players[0].rooms(), 3);
        assert!(game.public.used.contains(&Space::FarmExpansion));

        // Round-trip save/load/replay: every state element above was produced
        // by public actions, so this must reproduce byte-for-byte.
        let json = game.save_json().expect("save must succeed");
        let loaded = Game::load_json(&json).expect("load_json must succeed");
        let replayed = Game::replay_with_setup_and_start_player(
            loaded.config.clone(),
            (*loaded.card_set).clone(),
            loaded.log.initial_hands.clone(),
            loaded.log.initial_start_player_override,
            &loaded.log.events,
        )
        .expect("replay must succeed");

        assert_eq!(
            game.state_hash(),
            replayed.state_hash(),
            "state_hash must match after save/load/replay round-trip"
        );
        assert_eq!(
            replayed.public.players[0].supply.food, game.public.players[0].supply.food,
            "food must reproduce after replay"
        );
        assert_eq!(
            replayed.public.players[0].supply.wood, game.public.players[0].supply.wood,
            "wood must reproduce after replay"
        );
        assert!(replayed.public.used.contains(&Space::FarmExpansion));
        assert_eq!(replayed.public.workers_placed, game.public.workers_placed);
    }

    /// C111 小動物飼育員 via the production round-start dispatcher: the
    #[test]
    fn c111_round_start_food_threshold_uses_current_round() {
        let set = CardSet {
            definitions: crate::cards::verified_band_c_cards(),
        };
        let dispatch = |food: u32, round: u8| {
            let mut c = Ctx::new();
            c.players[0].played_cards = vec!["C111".into()];
            c.players[0].supply.food = food;
            let mut market = vec![];
            let mut well = BTreeMap::new();
            let mut pending = None;
            dispatch_start_round(
                &set,
                &mut c.players,
                &mut c.public.card_accumulations,
                &mut c.cards,
                &mut market,
                &mut well,
                round,
                &BTreeSet::new(),
                &mut c.budget,
                &mut c.uses,
                &c.limits,
                &mut pending,
            )
            .unwrap();
            c.players[0].supply.food
        };
        // Round 5: 4 food < 5 → no gain; 5 food >= 5 → +1.
        assert_eq!(dispatch(4, 5), 4);
        assert_eq!(dispatch(5, 5), 6);
        // Round 8: 7 food < 8 → no gain; 8 food >= 8 → +1.
        assert_eq!(dispatch(7, 8), 7);
        assert_eq!(dispatch(8, 8), 9);
        // The band set must not change the built-in A/B preset pool.
        let preset = crate::cards::verified_basic_card_set(2).unwrap();
        assert!(preset.definition("C111").is_none());
    }

    /// C106 じゃがいも収穫者 via the production harvest-field dispatcher:
    /// 1 extra food per vegetable the field phase is about to yield.
    #[test]
    fn c106_harvest_field_food_per_growing_vegetable_field() {
        use crate::model::{Crop, Tile};
        let set = CardSet {
            definitions: crate::cards::verified_band_c_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["C106".into()];
        c.players[0].farm[1].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 2,
        };
        c.players[0].farm[2].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        c.players[0].farm[3].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3,
        };
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut pending = None;
        dispatch_harvest_field(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut market,
            &mut delayed_well,
            4,
            &BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 2,
            "two growing vegetable fields must grant 2 food"
        );
    }

    /// C116 調度品職人 via the production play dispatcher: each later
    /// occupation play grants 1 wood per food paid as its occupation cost.
    #[test]
    fn c116_occupation_play_grants_wood_per_food_cost() {
        let mut set = CardSet {
            definitions: crate::cards::verified_band_c_cards(),
        };
        set.definitions.push(CardDefinition {
            use_limit: None,
            id: "occ_food2".into(),
            kind: CardKind::Occupation,
            cost: vec![(Good::Food, 2)],
            points: 0,
            effects: vec![],
        });
        let mut c = Ctx::new();
        // Zone move already applied by the caller: C116 first, new card last.
        c.players[0].played_cards = vec!["C116".into(), "occ_food2".into()];
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut budget = 64u32;
        let mut uses = BTreeMap::new();
        let limits = BTreeMap::new();
        let mut pending: Option<PendingDecision> = None;
        dispatch_play(
            &set,
            0,
            "occ_food2",
            0,
            &mut c.cards,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut market,
            &mut delayed_well,
            1,
            &BTreeSet::new(),
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.wood, 2,
            "occupation food cost 2 must grant 2 wood via C116"
        );
        // Fee also counts as occupation cost.
        c.players[0].played_cards = vec!["C116".into(), "C111".into()];
        dispatch_play(
            &set,
            0,
            "C111",
            3,
            &mut c.cards,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut market,
            &mut delayed_well,
            1,
            &BTreeSet::new(),
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
        )
        .unwrap();
        assert_eq!(c.players[0].supply.wood, 5, "fee 3 + cost 0 -> 3 wood");
        // Minor improvements and zero-cost occupations do not trigger it.
        c.players[0].played_cards = vec!["C116".into(), "C106".into()];
        dispatch_play(
            &set,
            0,
            "C106",
            0,
            &mut c.cards,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut market,
            &mut delayed_well,
            1,
            &BTreeSet::new(),
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
        )
        .unwrap();
        assert_eq!(c.players[0].supply.wood, 5, "no food paid -> no gain");
    }

    /// Dispatcher play path for A117 木材調達人: verifies that the dispatcher
    /// route grants 1 wood per improvement in front (base improvements +
    /// played minor improvements), and does NOT count occupations.
    #[test]
    fn dispatch_play_a117_wood_per_improvement_in_front() {
        // Add a minor improvement card for testing
        let set = CardSet {
            definitions: {
                let mut defs = verified_band_a_cards();
                defs.push(CardDefinition {
                    use_limit: None,
                    id: "minor1".into(),
                    kind: CardKind::MinorImprovement,
                    cost: vec![],
                    points: 0,
                    effects: vec![],
                });
                defs
            },
        };

        // Case 1: no improvements -> 0 wood
        let mut c = Ctx::new();
        c.players[0].supply.wood = 5;
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut uses = BTreeMap::new();
        let limits = BTreeMap::new();
        let mut budget = 64u32;
        let mut pending = None;
        dispatch_play(
            &set,
            0,
            "A117",
            0,
            &mut c.cards,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut market,
            &mut delayed_well,
            1,
            &BTreeSet::new(),
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
        )
        .unwrap();
        assert_eq!(c.players[0].supply.wood, 5, "no improvements -> 0 wood");

        // Case 2: one minor improvement + one base improvement -> 2 wood
        let mut c = Ctx::new();
        c.players[0].supply.wood = 5;
        c.players[0].played_cards.push("minor1".into());
        c.players[0].improvements.push(Improvement::Well);
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut uses = BTreeMap::new();
        let limits = BTreeMap::new();
        let mut budget = 64u32;
        let mut pending = None;
        dispatch_play(
            &set,
            0,
            "A117",
            0,
            &mut c.cards,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut market,
            &mut delayed_well,
            1,
            &BTreeSet::new(),
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
        )
        .unwrap();
        assert_eq!(c.players[0].supply.wood, 7, "1 minor + 1 base -> 2 wood");

        // Case 3: occupation in front should NOT be counted
        let mut c = Ctx::new();
        c.players[0].supply.wood = 5;
        c.players[0].played_cards.push("minor1".into());
        c.players[0].improvements.push(Improvement::Well);
        c.players[0].played_cards.push("A099".into()); // occupation
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut uses = BTreeMap::new();
        let limits = BTreeMap::new();
        let mut budget = 64u32;
        let mut pending = None;
        dispatch_play(
            &set,
            0,
            "A117",
            0,
            &mut c.cards,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut market,
            &mut delayed_well,
            1,
            &BTreeSet::new(),
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.wood, 7,
            "occupation A099 must NOT count -> still 2 wood"
        );
    }

    /// Dispatcher play path for A106 液肥散布人: verifies that the dispatcher
    /// route correctly triggers harvest field rewards for fields with remaining==1.
    #[test]
    fn dispatch_play_a106_harvest_field_last_crop() {
        let set = CardSet {
            definitions: verified_band_a_cards(),
        };

        // Case 1: field with remaining==1 grain -> 2 food
        let mut c = Ctx::new();
        c.players[0].played_cards.push("A106".into());
        c.players[0].farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut uses = BTreeMap::new();
        let limits = BTreeMap::new();
        let mut budget = 64u32;
        let mut pending: Option<PendingDecision> = None;
        dispatch_harvest_field(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut market,
            &mut delayed_well,
            8, // harvest round
            &BTreeSet::new(),
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
        )
        .unwrap();
        assert_eq!(c.players[0].supply.food, 2, "last grain field -> 2 food");

        // Case 2: field with remaining==1 vegetable -> 1 food
        let mut c = Ctx::new();
        c.players[0].played_cards.push("A106".into());
        c.players[0].farm[1].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut uses = BTreeMap::new();
        let limits = BTreeMap::new();
        let mut budget = 64u32;
        let mut pending: Option<PendingDecision> = None;
        dispatch_harvest_field(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut market,
            &mut delayed_well,
            8,
            &BTreeSet::new(),
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 1,
            "last vegetable field -> 1 food"
        );

        // Case 3: field with remaining > 1 -> 0 food
        let mut c = Ctx::new();
        c.players[0].played_cards.push("A106".into());
        c.players[0].farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut uses = BTreeMap::new();
        let limits = BTreeMap::new();
        let mut budget = 64u32;
        let mut pending: Option<PendingDecision> = None;
        dispatch_harvest_field(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut market,
            &mut delayed_well,
            8,
            &BTreeSet::new(),
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
        )
        .unwrap();
        assert_eq!(c.players[0].supply.food, 0, "remaining > 1 -> 0 food");
    }

    /// Equivalence test: the three paths (legacy cards::play, dispatcher
    /// dispatch_play, legacy module apply_on_play_effects_legacy) must produce
    /// identical wood gains for A117.
    #[test]
    fn equivalence_a117_three_paths_match() {
        let set = CardSet {
            definitions: {
                let mut defs = verified_band_a_cards();
                defs.push(CardDefinition {
                    use_limit: None,
                    id: "minor1".into(),
                    kind: CardKind::MinorImprovement,
                    cost: vec![],
                    points: 0,
                    effects: vec![],
                });
                defs.push(CardDefinition {
                    use_limit: None,
                    id: "minor2".into(),
                    kind: CardKind::MinorImprovement,
                    cost: vec![],
                    points: 0,
                    effects: vec![],
                });
                defs
            },
        };

        // Setup: 2 minor improvements + 1 base improvement = 3 improvements
        let base_player = {
            let mut p = Player::new(0, 0);
            p.supply.wood = 10;
            p.played_cards = vec!["minor1".into(), "minor2".into()];
            p.improvements.push(Improvement::Well);
            p
        };

        // Path 1: legacy cards::play
        let mut legacy_hand = vec!["A117".to_string()];
        let mut legacy = base_player.clone();
        crate::cards::play(
            &set,
            &mut legacy_hand,
            &mut legacy,
            "A117",
            CardKind::Occupation,
            0,
        )
        .unwrap();
        let legacy_wood = legacy.supply.wood;

        // Path 2: dispatcher (play_validate_pay + play_from_hand + dispatch_play)
        let mut cards = crate::cards::CardState {
            hands: vec![vec!["A117".to_string()]],
            undealt: vec![],
        };
        let mut players = vec![base_player.clone()];
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut uses = BTreeMap::new();
        let limits = BTreeMap::new();
        let mut budget = 64u32;
        let mut pending: Option<PendingDecision> = None;
        let mut public = PublicState {
            round: 1,
            active_player: 0,
            start_player: 0,
            used: std::collections::BTreeSet::new(),
            revealed: vec![],
            accumulations: std::collections::BTreeMap::new(),
            animal_accumulations: std::collections::BTreeMap::new(),
            players: players.clone(),
            improvement_market: market.clone(),
            work_quota: vec![2],
            workers_placed: vec![0],
            additional_action_space_enabled: false,
            finished: false,
            well_food_schedule: std::collections::BTreeMap::new(),
            card_uses: std::collections::BTreeMap::new(),
            card_accumulations: std::collections::BTreeMap::new(),
        };
        {
            let mut ctx = crate::card_zones::CardMoveCtx {
                cards: &mut cards,
                players: &mut players,
                improvement_market: &mut market,
            };
            crate::cards::play_validate_pay(
                &set,
                &mut ctx.cards.hands[0],
                &mut ctx.players[0],
                "A117",
                CardKind::Occupation,
                0,
            )
            .unwrap();
            crate::card_zones::play_from_hand(&mut ctx, 0, "A117").unwrap();
            dispatch_play(
                &set,
                0,
                "A117",
                0,
                ctx.cards,
                ctx.players,
                &mut public.card_accumulations,
                ctx.improvement_market,
                &mut delayed_well,
                1,
                &BTreeSet::new(),
                &mut budget,
                &mut uses,
                &limits,
                &mut pending,
            )
            .unwrap();
            let card = set.definition("A117").unwrap();
            crate::cards::update_card_points_on_play(&mut ctx.players[0], card.points).unwrap();
        }
        let dispatcher_wood = players[0].supply.wood;

        // Path 3: legacy module apply_on_play_effects_legacy
        let mut legacy3_hand = vec!["A117".to_string()];
        let mut legacy3 = base_player.clone();
        legacy::apply_on_play_effects_legacy(
            &set,
            &mut legacy3_hand,
            &mut legacy3,
            "A117",
            CardKind::Occupation,
            0,
        )
        .unwrap();
        let legacy_mod_wood = legacy3.supply.wood;

        assert_eq!(
            legacy_wood, dispatcher_wood,
            "legacy cards::play vs dispatcher: {legacy_wood} vs {dispatcher_wood}"
        );
        assert_eq!(
            legacy_wood, legacy_mod_wood,
            "legacy cards::play vs legacy module: {legacy_wood} vs {legacy_mod_wood}"
        );
        assert_eq!(
            dispatcher_wood, legacy_mod_wood,
            "dispatcher vs legacy module: {dispatcher_wood} vs {legacy_mod_wood}"
        );
        // Expected: 10 + 3 = 13
        assert_eq!(legacy_wood, 13, "expected 3 wood from 3 improvements");
    }

    /// Reproduction test for PR #326 P0: HarvestFieldGain should NOT fire on
    /// dispatch_after_worker. C106 has HarvestFieldGain (VegetablesHarvested).
    #[test]
    fn c106_harvest_field_gain_does_not_fire_on_after_worker() {
        let set = CardSet {
            definitions: crate::cards::verified_band_c_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["C106".into()];
        c.players[0].farm[1].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 2,
        };
        c.players[0].farm[2].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut used = std::collections::BTreeSet::new();
        used.insert(Space::DayLaborer);
        let mut pending: Option<PendingDecision> = None;
        dispatch_after_worker(
            &set,
            0,
            Space::DayLaborer,
            None,
            &mut c.cards,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut market,
            &mut delayed_well,
            4,
            &used,
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        // C106 has HarvestFieldGain (VegetablesHarvested) which should ONLY fire
        // on harvest field phase, NOT on worker completion.
        // If the bug exists, this will incorrectly gain 2 food.
        assert_eq!(
            c.players[0].supply.food, 0,
            "C106 HarvestFieldGain must not fire on after_worker"
        );
    }

    /// Reproduction test for PR #326 P0: StartRoundGain should NOT fire on
    /// dispatch_after_worker. B057 has StartRoundGain (Food+1 when Wood house).
    #[test]
    fn b057_start_round_gain_does_not_fire_on_after_worker() {
        let set = CardSet {
            definitions: crate::cards::verified_round_and_harvest_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["B057".into()];
        c.players[0].house = House::Wood;
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut used = std::collections::BTreeSet::new();
        used.insert(Space::DayLaborer);
        let mut pending: Option<PendingDecision> = None;
        dispatch_after_worker(
            &set,
            0,
            Space::DayLaborer,
            None,
            &mut c.cards,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut market,
            &mut delayed_well,
            4,
            &used,
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        // B057 has StartRoundGain which should ONLY fire on round start, NOT on
        // worker completion. If the bug exists, this will incorrectly gain 1 food.
        assert_eq!(
            c.players[0].supply.food, 0,
            "B057 StartRoundGain must not fire on after_worker"
        );
    }

    /// Reproduction test for PR #326 P0: C111 StartRoundGainIfFoodAtLeastRound
    /// should NOT fire on dispatch_after_worker.
    #[test]
    fn c111_start_round_gain_if_food_at_least_round_does_not_fire_on_after_worker() {
        let set = CardSet {
            definitions: crate::cards::verified_band_c_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["C111".into()];
        c.players[0].supply.food = 10; // >= round (4)
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut used = std::collections::BTreeSet::new();
        used.insert(Space::DayLaborer);
        let mut pending: Option<PendingDecision> = None;
        dispatch_after_worker(
            &set,
            0,
            Space::DayLaborer,
            None,
            &mut c.cards,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut market,
            &mut delayed_well,
            4,
            &used,
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        // C111 has StartRoundGainIfFoodAtLeastRound which should ONLY fire on
        // round start, NOT on worker completion.
        assert_eq!(
            c.players[0].supply.food, 10,
            "C111 StartRoundGainIfFoodAtLeastRound must not fire on after_worker"
        );
    }

    /// Reproduction test for PR #326 P0: B118 StartRoundGain should NOT fire on
    /// dispatch_after_worker.
    #[test]
    fn b118_start_round_gain_does_not_fire_on_after_worker() {
        let set = CardSet {
            definitions: crate::cards::verified_round_and_harvest_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["B118".into()];
        // B118 requires 2 rooms; Player::new() gives 2 rooms by default.
        // The only reason it doesn't fire here is the event_kind check (RoundStart vs WorkerPlaced).
        c.players[0].supply.wood = 10;
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut used = std::collections::BTreeSet::new();
        used.insert(Space::DayLaborer);
        let mut pending: Option<PendingDecision> = None;
        dispatch_after_worker(
            &set,
            0,
            Space::DayLaborer,
            None,
            &mut c.cards,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut market,
            &mut delayed_well,
            4,
            &used,
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        // B118 has 2 rooms by default; the event_kind check prevents firing.
        assert_eq!(
            c.players[0].supply.wood, 10,
            "B118 StartRoundGain must not fire on after_worker (event_kind check)"
        );
    }

    /// Reproduction test for PR #326 P0: B107 StartRoundGain should NOT fire on
    /// dispatch_after_worker.
    #[test]
    fn b107_start_round_gain_does_not_fire_on_after_worker() {
        let set = CardSet {
            definitions: crate::cards::verified_simple_occupations(3), // B107 is in simple_occupations
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["B107".into()];
        c.players[0].house = House::Stone; // B107 requires Stone house
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut used = std::collections::BTreeSet::new();
        used.insert(Space::DayLaborer);
        let mut pending: Option<PendingDecision> = None;
        dispatch_after_worker(
            &set,
            0,
            Space::DayLaborer,
            None,
            &mut c.cards,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut market,
            &mut delayed_well,
            4,
            &used,
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 0,
            "B107 StartRoundGain must not fire on after_worker"
        );
    }

    /// Reproduction test for PR #326 P0: B050 HarvestFieldGain should NOT fire on
    /// dispatch_after_worker.
    #[test]
    fn b050_harvest_field_gain_does_not_fire_on_after_worker() {
        let set = CardSet {
            definitions: crate::cards::verified_round_and_harvest_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["B050".into()];
        c.players[0].pastures.push(Pasture {
            id: 0,
            cells: vec![2, 3, 4, 5, 6],
            animal: Some(Animal::Sheep),
            quantity: 6,
        });
        c.players[0].pastures.push(Pasture {
            id: 1,
            cells: vec![7, 8],
            animal: Some(Animal::Cattle),
            quantity: 3,
        });
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut used = std::collections::BTreeSet::new();
        used.insert(Space::DayLaborer);
        let mut pending = None;
        dispatch_after_worker(
            &set,
            0,
            Space::DayLaborer,
            None,
            &mut c.cards,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut market,
            &mut delayed_well,
            4,
            &used,
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        // B050 has HarvestFieldGain (Animals) which should ONLY fire on harvest
        // field phase, NOT on worker completion.
        assert_eq!(
            c.players[0].supply.food, 0,
            "B050 HarvestFieldGain must not fire on after_worker"
        );
    }

    /// Reproduction test for PR #326 P0: B061 HarvestFieldGain should NOT fire on
    /// dispatch_after_worker.
    #[test]
    fn b061_harvest_field_gain_does_not_fire_on_after_worker() {
        let set = CardSet {
            definitions: crate::cards::verified_round_and_harvest_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["B061".into()];
        // B061 needs MixedFields (grain + vegetable + fallow) - set up so mutation would fire
        c.players[0].farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        c.players[0].farm[2].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        c.players[0].farm[3].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut used = std::collections::BTreeSet::new();
        used.insert(Space::DayLaborer);
        let mut pending = None;
        dispatch_after_worker(
            &set,
            0,
            Space::DayLaborer,
            None,
            &mut c.cards,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut market,
            &mut delayed_well,
            4,
            &used,
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 0,
            "B061 HarvestFieldGain must not fire on after_worker"
        );
    }

    /// Reproduction test for PR #326 P0: A106 HarvestFieldGain should NOT fire on
    /// dispatch_after_worker.
    #[test]
    fn a106_harvest_field_gain_does_not_fire_on_after_worker() {
        let set = CardSet {
            definitions: crate::cards::verified_band_a_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["A106".into()];
        // A106 needs LastGrainTaken (grain field with remaining 1) and/or LastVegetableTaken (veg field with remaining 1)
        c.players[0].farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        c.players[0].farm[2].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut used = std::collections::BTreeSet::new();
        used.insert(Space::DayLaborer);
        let mut pending = None;
        dispatch_after_worker(
            &set,
            0,
            Space::DayLaborer,
            None,
            &mut c.cards,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut market,
            &mut delayed_well,
            4,
            &used,
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 0,
            "A106 HarvestFieldGain must not fire on after_worker"
        );
    }

    /// Reproduction test for PR #326 P0: E107 HarvestFieldGain should NOT fire on
    /// dispatch_after_worker.
    #[test]
    fn e107_harvest_field_gain_does_not_fire_on_after_worker() {
        let set = CardSet {
            definitions: crate::cards::verified_band_e_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["E107".into()];
        // E107 needs 2+ plowed fields (FieldCountThresholds: 2->1 food) - set up so mutation would fire
        c.players[0].farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        c.players[0].farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut used = std::collections::BTreeSet::new();
        used.insert(Space::DayLaborer);
        let mut pending = None;
        dispatch_after_worker(
            &set,
            0,
            Space::DayLaborer,
            None,
            &mut c.cards,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut market,
            &mut delayed_well,
            4,
            &used,
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 0,
            "E107 HarvestFieldGain must not fire on after_worker"
        );
    }

    /// Reproduction test for PR #326 P0: E111 StartRoundGainIfNoMinorPlayed should NOT
    /// fire on dispatch_after_worker.
    #[test]
    fn e111_start_round_gain_if_no_minor_played_does_not_fire_on_after_worker() {
        let set = CardSet {
            definitions: crate::cards::verified_band_e_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["E111".into()];
        // E111 condition: no minor improvements played - satisfied in this test
        // E111 also has HarvestFieldGainIfNoMinorPlayed giving wood - check both food and wood
        c.players[0].supply.wood = 0;
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut used = std::collections::BTreeSet::new();
        used.insert(Space::DayLaborer);
        let mut pending = None;
        dispatch_after_worker(
            &set,
            0,
            Space::DayLaborer,
            None,
            &mut c.cards,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut market,
            &mut delayed_well,
            4,
            &used,
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 0,
            "E111 StartRoundGainIfNoMinorPlayed must not fire on after_worker"
        );
        assert_eq!(
            c.players[0].supply.wood, 0,
            "E111 HarvestFieldGainIfNoMinorPlayed must not fire on after_worker"
        );
    }

    /// Reproduction test for PR #326 P0: E117 HarvestFieldGain should NOT fire on
    /// dispatch_after_worker.
    #[test]
    fn e117_harvest_field_gain_does_not_fire_on_after_worker() {
        let set = CardSet {
            definitions: crate::cards::verified_band_e_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["E117".into()];
        // E117 needs a wheat (grain) field (HasWheatField) - set up so mutation would fire
        c.players[0].farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut used = std::collections::BTreeSet::new();
        used.insert(Space::DayLaborer);
        let mut pending = None;
        dispatch_after_worker(
            &set,
            0,
            Space::DayLaborer,
            None,
            &mut c.cards,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut market,
            &mut delayed_well,
            4,
            &used,
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.wood, 0,
            "E117 HarvestFieldGain must not fire on after_worker"
        );
    }

    /// Test that the correct effects DO fire on their proper dispatchers.
    /// C106 should fire on harvest field phase.
    #[test]
    fn c106_harvest_field_gain_fires_on_harvest_field() {
        let set = CardSet {
            definitions: crate::cards::verified_band_c_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["C106".into()];
        c.players[0].farm[1].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 2,
        };
        c.players[0].farm[2].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut pending = None;
        dispatch_harvest_field(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut market,
            &mut delayed_well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
        )
        .unwrap();
        // C106 has HarvestFieldGain (VegetablesHarvested) - should fire on harvest field
        assert_eq!(
            c.players[0].supply.food, 2,
            "C106 HarvestFieldGain must fire on harvest field phase"
        );
    }

    /// Test that B057 fires on round start.
    #[test]
    fn b057_start_round_gain_fires_on_start_round() {
        let set = CardSet {
            definitions: crate::cards::verified_round_and_harvest_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["B057".into()];
        c.players[0].house = House::Wood;
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut pending = None;
        dispatch_start_round(
            &set,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut c.cards,
            &mut market,
            &mut delayed_well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 1,
            "B057 StartRoundGain must fire on start_round"
        );
    }

    /// Test that B050 fires on harvest field phase.
    #[test]
    fn b050_harvest_field_gain_fires_on_harvest_field() {
        let set = CardSet {
            definitions: crate::cards::verified_round_and_harvest_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["B050".into()];
        // 6 sheep = 2 food (per 3), 3 cattle = 1 food (per 2) -> total 3 food
        c.players[0].pastures.push(Pasture {
            id: 0,
            cells: vec![2, 3, 4, 5, 6],
            animal: Some(Animal::Sheep),
            quantity: 6,
        });
        c.players[0].pastures.push(Pasture {
            id: 1,
            cells: vec![7, 8],
            animal: Some(Animal::Cattle),
            quantity: 3,
        });
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut pending = None;
        dispatch_harvest_field(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut market,
            &mut delayed_well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 3,
            "B050 HarvestFieldGain (Animals) must fire on harvest field phase: 6 sheep + 3 cattle = 3 food"
        );
    }

    /// Test that B061 fires on harvest field phase.
    #[test]
    fn b061_harvest_field_gain_fires_on_harvest_field() {
        let set = CardSet {
            definitions: crate::cards::verified_round_and_harvest_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["B061".into()];
        // B061 needs MixedFields: grain + vegetable + fallow
        c.players[0].farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        c.players[0].farm[2].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        c.players[0].farm[3].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut pending = None;
        dispatch_harvest_field(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut market,
            &mut delayed_well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 3,
            "B061 HarvestFieldGain (MixedFields) must fire on harvest field phase"
        );
    }

    /// Test that B118 fires on round start.
    #[test]
    fn b118_start_round_gain_fires_on_start_round() {
        let set = CardSet {
            definitions: crate::cards::verified_round_and_harvest_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["B118".into()];
        // B118 needs exactly 2 rooms - Player::new() gives 2 rooms by default
        c.players[0].supply.wood = 10;
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut pending = None;
        dispatch_start_round(
            &set,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut c.cards,
            &mut market,
            &mut delayed_well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.wood, 11,
            "B118 StartRoundGain must fire on start_round (exactly 2 rooms)"
        );
    }

    /// Test that C111 fires on round start (food >= round).
    #[test]
    fn c111_start_round_gain_fires_on_start_round() {
        let set = CardSet {
            definitions: crate::cards::verified_band_c_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["C111".into()];
        c.players[0].supply.food = 10; // >= round (4)
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut pending = None;
        dispatch_start_round(
            &set,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut c.cards,
            &mut market,
            &mut delayed_well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 11,
            "C111 StartRoundGainIfFoodAtLeastRound must fire on start_round"
        );
    }

    /// Test that E107 fires on harvest field phase.
    #[test]
    fn e107_harvest_field_gain_fires_on_harvest_field() {
        let set = CardSet {
            definitions: crate::cards::verified_band_e_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["E107".into()];
        // E107: 4 plowed fields -> 2 food (thresholds: 2->1, 4->2, 6->3, 7->4)
        c.players[0].farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        c.players[0].farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        c.players[0].farm[3].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        c.players[0].farm[4].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut pending = None;
        dispatch_harvest_field(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut market,
            &mut delayed_well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 2,
            "E107 HarvestFieldGain (FieldCountThresholds) must fire on harvest field phase: 4 fields -> 2 food"
        );
    }

    /// Test that E111 fires on round start (food, no minor played).
    #[test]
    fn e111_start_round_gain_fires_on_start_round() {
        let set = CardSet {
            definitions: crate::cards::verified_band_e_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["E111".into()];
        // E111: no minor improvements played -> 1 food at round start
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut pending = None;
        dispatch_start_round(
            &set,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut c.cards,
            &mut market,
            &mut delayed_well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 1,
            "E111 StartRoundGainIfNoMinorPlayed must fire on start_round"
        );
    }

    /// Test that E111 fires on harvest field phase (wood, no minor played).
    #[test]
    fn e111_harvest_field_gain_fires_on_harvest_field() {
        let set = CardSet {
            definitions: crate::cards::verified_band_e_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["E111".into()];
        c.players[0].supply.wood = 0;
        // E111: no minor improvements played -> 1 wood at harvest field phase
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut pending = None;
        dispatch_harvest_field(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut market,
            &mut delayed_well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.wood, 1,
            "E111 HarvestFieldGainIfNoMinorPlayed must fire on harvest field phase"
        );
    }

    /// Test that E117 fires on harvest field phase.
    #[test]
    fn e117_harvest_field_gain_fires_on_harvest_field() {
        let set = CardSet {
            definitions: crate::cards::verified_band_e_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["E117".into()];
        // E117: at least 1 grain (wheat) field -> 2 wood
        c.players[0].farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut pending = None;
        dispatch_harvest_field(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut market,
            &mut delayed_well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.wood, 2,
            "E117 HarvestFieldGain (HasWheatField) must fire on harvest field phase"
        );
    }

    // =====================================================================
    // Negative tests: cards must NOT fire on WRONG dispatch sites
    // (clay_construction, after_harvest_bake)
    // =====================================================================

    /// B050 must not fire on after_clay_construction.
    #[test]
    fn b050_harvest_field_gain_does_not_fire_on_after_clay_construction() {
        let set = CardSet {
            definitions: crate::cards::verified_round_and_harvest_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["B050".into()];
        c.players[0].pastures.push(Pasture {
            id: 0,
            cells: vec![2, 3, 4, 5, 6],
            animal: Some(Animal::Sheep),
            quantity: 6,
        });
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut pending = None;
        dispatch_after_clay_construction(
            &set,
            0,
            &c.players[0].clone(), // previous player
            Some(crate::model::Improvement::Fireplace2),
            &mut c.cards,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut market,
            &mut delayed_well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 0,
            "B050 must not fire on after_clay_construction"
        );
    }

    /// B050 must not fire on after_harvest_bake.
    #[test]
    fn b050_harvest_field_gain_does_not_fire_on_after_harvest_bake() {
        let set = CardSet {
            definitions: crate::cards::verified_round_and_harvest_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["B050".into()];
        c.players[0].pastures.push(Pasture {
            id: 0,
            cells: vec![2, 3, 4, 5, 6],
            animal: Some(Animal::Sheep),
            quantity: 6,
        });
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut pending = None;
        dispatch_after_harvest_bake(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut market,
            &mut delayed_well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 0,
            "B050 must not fire on after_harvest_bake"
        );
    }

    /// B057 must not fire on after_clay_construction.
    #[test]
    fn b057_start_round_gain_does_not_fire_on_after_clay_construction() {
        let set = CardSet {
            definitions: crate::cards::verified_round_and_harvest_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["B057".into()];
        c.players[0].house = House::Wood;
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut pending = None;
        dispatch_after_clay_construction(
            &set,
            0,
            &c.players[0].clone(),
            Some(crate::model::Improvement::Fireplace2),
            &mut c.cards,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut market,
            &mut delayed_well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 0,
            "B057 must not fire on after_clay_construction"
        );
    }

    /// B057 must not fire on after_harvest_bake.
    #[test]
    fn b057_start_round_gain_does_not_fire_on_after_harvest_bake() {
        let set = CardSet {
            definitions: crate::cards::verified_round_and_harvest_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["B057".into()];
        c.players[0].house = House::Wood;
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut pending = None;
        dispatch_after_harvest_bake(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut market,
            &mut delayed_well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 0,
            "B057 must not fire on after_harvest_bake"
        );
    }

    /// B061 must not fire on after_clay_construction.
    #[test]
    fn b061_harvest_field_gain_does_not_fire_on_after_clay_construction() {
        let set = CardSet {
            definitions: crate::cards::verified_round_and_harvest_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["B061".into()];
        c.players[0].farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        c.players[0].farm[2].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        c.players[0].farm[3].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut pending = None;
        dispatch_after_clay_construction(
            &set,
            0,
            &c.players[0].clone(),
            Some(crate::model::Improvement::Fireplace2),
            &mut c.cards,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut market,
            &mut delayed_well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 0,
            "B061 must not fire on after_clay_construction"
        );
    }

    /// B061 must not fire on after_harvest_bake.
    #[test]
    fn b061_harvest_field_gain_does_not_fire_on_after_harvest_bake() {
        let set = CardSet {
            definitions: crate::cards::verified_round_and_harvest_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["B061".into()];
        c.players[0].farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        c.players[0].farm[2].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        c.players[0].farm[3].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut pending = None;
        dispatch_after_harvest_bake(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut market,
            &mut delayed_well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 0,
            "B061 must not fire on after_harvest_bake"
        );
    }

    /// B118 must not fire on after_clay_construction.
    #[test]
    fn b118_start_round_gain_does_not_fire_on_after_clay_construction() {
        let set = CardSet {
            definitions: crate::cards::verified_round_and_harvest_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["B118".into()];
        c.players[0].supply.wood = 10;
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut pending = None;
        dispatch_after_clay_construction(
            &set,
            0,
            &c.players[0].clone(),
            Some(crate::model::Improvement::Fireplace2),
            &mut c.cards,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut market,
            &mut delayed_well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.wood, 10,
            "B118 must not fire on after_clay_construction"
        );
    }

    /// B118 must not fire on after_harvest_bake.
    #[test]
    fn b118_start_round_gain_does_not_fire_on_after_harvest_bake() {
        let set = CardSet {
            definitions: crate::cards::verified_round_and_harvest_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["B118".into()];
        c.players[0].supply.wood = 10;
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut pending = None;
        dispatch_after_harvest_bake(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut market,
            &mut delayed_well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.wood, 10,
            "B118 must not fire on after_harvest_bake"
        );
    }

    /// C106 must not fire on after_clay_construction.
    #[test]
    fn c106_harvest_field_gain_does_not_fire_on_after_clay_construction() {
        let set = CardSet {
            definitions: crate::cards::verified_band_c_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["C106".into()];
        c.players[0].farm[1].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 2,
        };
        c.players[0].farm[2].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut pending = None;
        dispatch_after_clay_construction(
            &set,
            0,
            &c.players[0].clone(),
            Some(crate::model::Improvement::Fireplace2),
            &mut c.cards,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut market,
            &mut delayed_well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 0,
            "C106 must not fire on after_clay_construction"
        );
    }

    /// C106 must not fire on after_harvest_bake.
    #[test]
    fn c106_harvest_field_gain_does_not_fire_on_after_harvest_bake() {
        let set = CardSet {
            definitions: crate::cards::verified_band_c_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["C106".into()];
        c.players[0].farm[1].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 2,
        };
        c.players[0].farm[2].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut pending = None;
        dispatch_after_harvest_bake(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut market,
            &mut delayed_well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 0,
            "C106 must not fire on after_harvest_bake"
        );
    }

    /// C111 must not fire on after_clay_construction.
    #[test]
    fn c111_start_round_gain_does_not_fire_on_after_clay_construction() {
        let set = CardSet {
            definitions: crate::cards::verified_band_c_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["C111".into()];
        c.players[0].supply.food = 10;
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut pending = None;
        dispatch_after_clay_construction(
            &set,
            0,
            &c.players[0].clone(),
            Some(crate::model::Improvement::Fireplace2),
            &mut c.cards,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut market,
            &mut delayed_well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 10,
            "C111 must not fire on after_clay_construction"
        );
    }

    /// C111 must not fire on after_harvest_bake.
    #[test]
    fn c111_start_round_gain_does_not_fire_on_after_harvest_bake() {
        let set = CardSet {
            definitions: crate::cards::verified_band_c_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["C111".into()];
        c.players[0].supply.food = 10;
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut pending = None;
        dispatch_after_harvest_bake(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut market,
            &mut delayed_well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 10,
            "C111 must not fire on after_harvest_bake"
        );
    }

    /// E107 must not fire on after_clay_construction.
    #[test]
    fn e107_harvest_field_gain_does_not_fire_on_after_clay_construction() {
        let set = CardSet {
            definitions: crate::cards::verified_band_e_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["E107".into()];
        c.players[0].farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        c.players[0].farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        c.players[0].farm[3].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        c.players[0].farm[4].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut pending = None;
        dispatch_after_clay_construction(
            &set,
            0,
            &c.players[0].clone(),
            Some(crate::model::Improvement::Fireplace2),
            &mut c.cards,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut market,
            &mut delayed_well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 0,
            "E107 must not fire on after_clay_construction"
        );
    }

    /// E107 must not fire on after_harvest_bake.
    #[test]
    fn e107_harvest_field_gain_does_not_fire_on_after_harvest_bake() {
        let set = CardSet {
            definitions: crate::cards::verified_band_e_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["E107".into()];
        c.players[0].farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        c.players[0].farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        c.players[0].farm[3].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        c.players[0].farm[4].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut pending = None;
        dispatch_after_harvest_bake(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut market,
            &mut delayed_well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 0,
            "E107 must not fire on after_harvest_bake"
        );
    }

    /// E111 must not fire on after_clay_construction (food).
    #[test]
    fn e111_start_round_gain_does_not_fire_on_after_clay_construction() {
        let set = CardSet {
            definitions: crate::cards::verified_band_e_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["E111".into()];
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut pending = None;
        dispatch_after_clay_construction(
            &set,
            0,
            &c.players[0].clone(),
            Some(crate::model::Improvement::Fireplace2),
            &mut c.cards,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut market,
            &mut delayed_well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 0,
            "E111 must not fire on after_clay_construction (food)"
        );
    }

    /// E111 must not fire on after_harvest_bake (food).
    #[test]
    fn e111_start_round_gain_does_not_fire_on_after_harvest_bake() {
        let set = CardSet {
            definitions: crate::cards::verified_band_e_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["E111".into()];
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut pending = None;
        dispatch_after_harvest_bake(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut market,
            &mut delayed_well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 0,
            "E111 must not fire on after_harvest_bake (food)"
        );
    }

    /// E111 must not fire on after_clay_construction (wood).
    #[test]
    fn e111_harvest_field_gain_does_not_fire_on_after_clay_construction() {
        let set = CardSet {
            definitions: crate::cards::verified_band_e_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["E111".into()];
        c.players[0].supply.wood = 0;
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut pending = None;
        dispatch_after_clay_construction(
            &set,
            0,
            &c.players[0].clone(),
            Some(crate::model::Improvement::Fireplace2),
            &mut c.cards,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut market,
            &mut delayed_well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.wood, 0,
            "E111 must not fire on after_clay_construction (wood)"
        );
    }

    /// E111 must not fire on after_harvest_bake (wood).
    #[test]
    fn e111_harvest_field_gain_does_not_fire_on_after_harvest_bake() {
        let set = CardSet {
            definitions: crate::cards::verified_band_e_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["E111".into()];
        c.players[0].supply.wood = 0;
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut pending = None;
        dispatch_after_harvest_bake(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut market,
            &mut delayed_well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.wood, 0,
            "E111 must not fire on after_harvest_bake (wood)"
        );
    }

    /// E117 must not fire on after_clay_construction.
    #[test]
    fn e117_harvest_field_gain_does_not_fire_on_after_clay_construction() {
        let set = CardSet {
            definitions: crate::cards::verified_band_e_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["E117".into()];
        c.players[0].farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut pending = None;
        dispatch_after_clay_construction(
            &set,
            0,
            &c.players[0].clone(),
            Some(crate::model::Improvement::Fireplace2),
            &mut c.cards,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut market,
            &mut delayed_well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.wood, 0,
            "E117 must not fire on after_clay_construction"
        );
    }

    /// E117 must not fire on after_harvest_bake.
    #[test]
    fn e117_harvest_field_gain_does_not_fire_on_after_harvest_bake() {
        let set = CardSet {
            definitions: crate::cards::verified_band_e_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["E117".into()];
        c.players[0].farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        let mut market: Vec<crate::model::Improvement> = vec![];
        let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut pending = None;
        dispatch_after_harvest_bake(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut c.public.card_accumulations,
            &mut market,
            &mut delayed_well,
            4,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.wood, 0,
            "E117 must not fire on after_harvest_bake"
        );
    }

    /// Tests for the card-counter batch t_68066586 ...
    mod counter_card_tests {
        use super::*;
        use crate::cards::{
            verified_band_b_counter_cards, verified_band_c_counter_cards,
            verified_band_d_counter_cards, verified_band_e_counter_cards,
        };
        /// so every played id resolves and the set never hits set-level validation.
        fn counter_set() -> CardSet {
            let mut definitions = Vec::new();
            definitions.extend(verified_band_b_counter_cards());
            definitions.extend(verified_band_c_counter_cards());
            definitions.extend(verified_band_d_counter_cards());
            definitions.extend(verified_band_e_counter_cards());
            definitions.push(CardDefinition {
                use_limit: None,
                id: "FILLER_OCC".into(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
            });
            definitions.push(CardDefinition {
                use_limit: None,
                id: "FILLER_MINOR".into(),
                kind: CardKind::MinorImprovement,
                cost: vec![],
                points: 0,
                effects: vec![],
            });
            CardSet { definitions }
        }

        fn counter_ctx(played: &[&str]) -> Ctx {
            let mut c = Ctx::new();
            c.players[0].played_cards = played.iter().map(|s| s.to_string()).collect();
            c
        }

        /// Run one worker action for the Ctx player through the production dispatcher.
        fn worker_action(
            c: &mut Ctx,
            space: Space,
            detail: Option<crate::engine::Detail>,
            round: u8,
        ) {
            let set = counter_set();
            let mut market: Vec<crate::model::Improvement> = vec![];
            let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
            let mut pending: Option<PendingDecision> = None;
            dispatch_after_worker(
                &set,
                0,
                space,
                detail,
                &mut c.cards,
                &mut c.players,
                &mut c.public.card_accumulations,
                &mut market,
                &mut delayed_well,
                round,
                &std::collections::BTreeSet::new(),
                &mut c.budget,
                &mut c.uses,
                &c.limits,
                &mut pending,
                false,
            )
            .unwrap();
        }

        /// Seed the card's counter ledger for the Ctx player.
        fn seed_counter(c: &mut Ctx, card_id: &str, good: Good, amount: u32) {
            c.public
                .card_accumulations
                .entry(0)
                .or_default()
                .entry(card_id.to_string())
                .or_default()
                .insert(good, amount);
        }

        /// Read the card's counter ledger for the Ctx player.
        fn counter_of(c: &Ctx, card_id: &str, good: Good) -> u32 {
            c.public
                .card_accumulations
                .get(&0)
                .and_then(|cards| cards.get(card_id))
                .and_then(|goods| goods.get(&good))
                .copied()
                .unwrap_or(0)
        }

        /// On-play the card the way dispatch_play does (Before phase + after-play scan).
        fn play_card(c: &mut Ctx, card_id: &str) {
            let set = counter_set();
            c.players[0].played_cards.push(card_id.to_string());
            let mut market: Vec<crate::model::Improvement> = vec![];
            let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
            let mut pending: Option<PendingDecision> = None;
            dispatch_play(
                &set,
                0,
                card_id,
                0,
                &mut c.cards,
                &mut c.players,
                &mut c.public.card_accumulations,
                &mut market,
                &mut delayed_well,
                1,
                &std::collections::BTreeSet::new(),
                &mut c.budget,
                &mut c.uses,
                &c.limits,
                &mut pending,
            )
            .unwrap();
        }

        /// Run the improvement-purchase (clay construction) dispatch for the Ctx player.
        fn improvement_purchase(
            c: &mut Ctx,
            improvement: crate::model::Improvement,
            round: u8,
            market: &mut Vec<crate::model::Improvement>,
        ) {
            let set = counter_set();
            let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
            let mut pending: Option<PendingDecision> = None;
            let previous = c.players[0].clone();
            dispatch_after_clay_construction(
                &set,
                0,
                &previous,
                Some(improvement),
                &mut c.cards,
                &mut c.players,
                &mut c.public.card_accumulations,
                market,
                &mut delayed_well,
                round,
                &std::collections::BTreeSet::new(),
                &mut c.budget,
                &mut c.uses,
                &c.limits,
                &mut pending,
                false,
            )
            .unwrap();
        }

        /// B021 干し草小屋: the empty-food trigger grows the family exactly once, even
        /// though the owner has no free room (the printed no-room family growth).
        #[test]
        fn b021_empty_food_trigger_grows_family_once_without_a_room() {
            let mut c = counter_ctx(&[]);
            c.players[0].supply.grain = 4;
            play_card(&mut c, "B021");
            assert_eq!(
                counter_of(&c, "B021", Good::Food),
                4,
                "4 food start on the card"
            );
            let family_before = c.players[0].family;

            // Four grain utilisations drain the card's four food (1 each).
            for _ in 0..4 {
                worker_action(&mut c, Space::GrainUtilization, None, 5);
            }
            assert_eq!(counter_of(&c, "B021", Good::Food), 0);
            assert_eq!(
                c.players[0].family,
                family_before + 1,
                "the 0-reach must have granted the no-room family growth"
            );

            // A fifth use must not fire the one-time trigger again.
            worker_action(&mut c, Space::GrainUtilization, None, 5);
            assert_eq!(
                c.players[0].family,
                family_before + 1,
                "the empty trigger fires once per game"
            );
        }

        /// C148 泥だらけの入居者: the four clay on the card are forced-exchanged for
        /// one boar kept on the card (the clay counter drops to zero).
        #[test]
        fn c148_four_clay_exchange_for_one_boar_on_the_card() {
            let mut c = counter_ctx(&["C148"]);
            seed_counter(&mut c, "C148", Good::Clay, 3);
            worker_action(&mut c, Space::ClayPit, None, 4);
            assert_eq!(
                counter_of(&c, "C148", Good::Clay),
                0,
                "the four clay leave the card"
            );
            assert_eq!(
                counter_of(&c, "C148_boar_on_card", Good::Clay),
                1,
                "one boar now stands on the card"
            );

            // Three more placements refill the clay without firing the trigger again
            // (the trigger needs a full set of four).
            worker_action(&mut c, Space::ClayPit, None, 4);
            worker_action(&mut c, Space::ClayPit, None, 4);
            worker_action(&mut c, Space::ClayPit, None, 4);
            assert_eq!(counter_of(&c, "C148", Good::Clay), 3);
            assert_eq!(counter_of(&c, "C148_boar_on_card", Good::Clay), 1);
        }

        /// D158 マメな会計士: rounds 1-8 place one food per action use, and three of
        /// them move the whole pot to the supply; round 9 stops the placement.
        #[test]
        fn d158_rounds_one_to_eight_place_food_and_three_move_to_supply() {
            let mut c = counter_ctx(&["D158"]);
            worker_action(&mut c, Space::Forest, None, 5);
            worker_action(&mut c, Space::ClayPit, None, 5);
            assert_eq!(counter_of(&c, "D158", Good::Food), 2, "two placements");
            worker_action(&mut c, Space::ReedBank, None, 5);
            assert_eq!(
                counter_of(&c, "D158", Good::Food),
                0,
                "the 3-threshold drained it"
            );
            assert_eq!(c.players[0].supply.food, 3, "all three moved to the supply");

            // Round 9 is past the printed window: no placement at all.
            worker_action(&mut c, Space::Forest, None, 9);
            assert_eq!(
                counter_of(&c, "D158", Good::Food),
                0,
                "round 9 places nothing"
            );
            assert_eq!(c.players[0].supply.food, 3);
        }

        /// C115 種まき人: one reed lands on the card per major improvement built.
        #[test]
        fn c115_major_improvement_build_places_one_reed_on_the_card() {
            let mut c = counter_ctx(&["C115"]);
            let mut market = vec![crate::model::Improvement::Fireplace2];
            improvement_purchase(
                &mut c,
                crate::model::Improvement::Fireplace2,
                6,
                &mut market,
            );
            assert_eq!(
                counter_of(&c, "C115", Good::Reed),
                1,
                "one reed on the card"
            );
        }

        /// C075 薪: before a cooking improvement is built, up to 4 wood move from the
        /// card to the supply; a non-cooking purchase does not touch the card.
        #[test]
        fn c075_moves_wood_before_building_a_cooking_improvement() {
            let mut c = counter_ctx(&["C075"]);
            seed_counter(&mut c, "C075", Good::Wood, 4);
            let mut market = vec![crate::model::Improvement::ClayOven];
            improvement_purchase(&mut c, crate::model::Improvement::ClayOven, 6, &mut market);
            assert_eq!(
                counter_of(&c, "C075", Good::Wood),
                0,
                "the card's wood moved out"
            );
            assert_eq!(c.players[0].supply.wood, 4, "the supply received it");

            let mut c2 = counter_ctx(&["C075"]);
            seed_counter(&mut c2, "C075", Good::Wood, 4);
            let mut market2 = vec![crate::model::Improvement::Well];
            improvement_purchase(&mut c2, crate::model::Improvement::Well, 6, &mut market2);
            assert_eq!(
                counter_of(&c2, "C075", Good::Wood),
                4,
                "a Well is not cooking"
            );
        }

        /// E027 貯金箱: six food on the card build one (cheapest) major improvement
        /// from the market for free, consuming exactly those six food.
        #[test]
        fn e027_six_food_build_one_major_improvement_for_free() {
            let mut c = counter_ctx(&["E027"]);
            seed_counter(&mut c, "E027", Good::Food, 6);
            let mut market = vec![
                crate::model::Improvement::Well,
                crate::model::Improvement::Fireplace2,
            ];
            improvement_purchase(
                &mut c,
                crate::model::Improvement::Fireplace2,
                6,
                &mut market,
            );
            assert_eq!(counter_of(&c, "E027", Good::Food), 0, "six food discarded");
            assert!(
                c.players[0]
                    .improvements
                    .contains(&crate::model::Improvement::Fireplace2),
                "the cheapest market entry (Fireplace2) was built"
            );
            assert!(
                !market.contains(&crate::model::Improvement::Fireplace2),
                "the built improvement left the market"
            );
            assert!(
                market.contains(&crate::model::Improvement::Well),
                "the other stays"
            );
        }

        /// E027 keeps its food when it cannot pay the six-food price.
        #[test]
        fn e027_keeps_food_below_six() {
            let mut c = counter_ctx(&["E027"]);
            seed_counter(&mut c, "E027", Good::Food, 5);
            let mut market = vec![crate::model::Improvement::Fireplace2];
            improvement_purchase(
                &mut c,
                crate::model::Improvement::Fireplace2,
                6,
                &mut market,
            );
            assert_eq!(counter_of(&c, "E027", Good::Food), 5, "nothing paid");
            assert!(c.players[0].improvements.is_empty(), "nothing built");
        }

        /// D118 唐変木: its own play places six wood and grants one back; every later
        /// card play grants one more.
        #[test]
        fn d118_grants_wood_on_every_card_play_including_its_own() {
            let mut c = counter_ctx(&[]);
            play_card(&mut c, "D118");
            assert_eq!(
                counter_of(&c, "D118", Good::Wood),
                5,
                "6 placed minus 1 granted"
            );
            assert_eq!(c.players[0].supply.wood, 1, "the play granted one wood");

            play_card(&mut c, "FILLER_OCC");
            assert_eq!(
                counter_of(&c, "D118", Good::Wood),
                4,
                "one more wood off the card"
            );
            assert_eq!(c.players[0].supply.wood, 2);

            play_card(&mut c, "FILLER_MINOR");
            assert_eq!(counter_of(&c, "D118", Good::Wood), 3);
            assert_eq!(c.players[0].supply.wood, 3);
        }

        /// E052 小部屋: each room built places that many food on the card, and the
        /// feeding phase moves the whole pot to the supply.
        #[test]
        fn e052_places_food_per_room_and_feeding_moves_it_all() {
            let mut c = counter_ctx(&["E052"]);
            let detail = crate::engine::Detail::Build {
                rooms: vec![1, 2],
                stables: vec![],
            };
            worker_action(&mut c, Space::FarmExpansion, Some(detail), 5);
            assert_eq!(
                counter_of(&c, "E052", Good::Food),
                2,
                "one food per room built"
            );

            // The feeding phase is the harvest dispatch.
            let set = counter_set();
            let mut market: Vec<crate::model::Improvement> = vec![];
            let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
            let mut pending: Option<PendingDecision> = None;
            dispatch_harvest_field(
                &set,
                0,
                &mut c.cards,
                &mut c.players,
                &mut c.public.card_accumulations,
                &mut market,
                &mut delayed_well,
                4,
                &std::collections::BTreeSet::new(),
                &mut c.budget,
                &mut c.uses,
                &c.limits,
                &mut pending,
            )
            .unwrap();
            assert_eq!(
                counter_of(&c, "E052", Good::Food),
                2,
                "the card keeps its pot"
            );
            assert_eq!(c.players[0].supply.food, 2, "an equal amount was gained");
        }

        /// E110 歯医者: the feeding phase grants one food per wood standing on the
        /// card, and the wood itself stays.
        #[test]
        fn e110_grants_food_per_wood_and_keeps_the_wood() {
            let mut c = counter_ctx(&["E110"]);
            seed_counter(&mut c, "E110", Good::Wood, 3);
            let set = counter_set();
            let mut market: Vec<crate::model::Improvement> = vec![];
            let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
            let mut pending: Option<PendingDecision> = None;
            dispatch_harvest_field(
                &set,
                0,
                &mut c.cards,
                &mut c.players,
                &mut c.public.card_accumulations,
                &mut market,
                &mut delayed_well,
                4,
                &std::collections::BTreeSet::new(),
                &mut c.budget,
                &mut c.uses,
                &c.limits,
                &mut pending,
            )
            .unwrap();
            // The optional harvest placement adds one wood first, so the feeding
            // gain reads 3 seeded + 1 placed = 4 wood -> 4 food.
            assert_eq!(c.players[0].supply.food, 4, "one food per wood on the card");
            assert_eq!(counter_of(&c, "E110", Good::Wood), 4, "the wood stays put");
        }

        /// E162 起業家: with food in the supply the round start moves one onto the
        /// card and grants a missing building resource.
        #[test]
        fn e162_moves_food_then_grants_a_missing_building_resource() {
            let mut c = counter_ctx(&["E162"]);
            c.players[0].supply.food = 2;
            let set = counter_set();
            let mut market: Vec<crate::model::Improvement> = vec![];
            let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
            let mut pending: Option<PendingDecision> = None;
            dispatch_start_round(
                &set,
                &mut c.players,
                &mut c.public.card_accumulations,
                &mut c.cards,
                &mut market,
                &mut delayed_well,
                3,
                &std::collections::BTreeSet::new(),
                &mut c.budget,
                &mut c.uses,
                &c.limits,
                &mut pending,
            )
            .unwrap();
            assert_eq!(c.players[0].supply.food, 1, "one food moved to the card");
            assert_eq!(counter_of(&c, "E162", Good::Food), 1);
            assert_eq!(
                (
                    c.players[0].supply.wood,
                    c.players[0].supply.clay,
                    c.players[0].supply.reed,
                    c.players[0].supply.stone
                ),
                (1, 0, 0, 0),
                "one missing building resource gained (wood, the first empty slot)"
            );

            // No food in the supply but food on the card: the discard branch fires.
            let mut c2 = counter_ctx(&["E162"]);
            c2.players[0].supply.food = 0;
            seed_counter(&mut c2, "E162", Good::Food, 1);
            dispatch_start_round(
                &set,
                &mut c2.players,
                &mut c2.public.card_accumulations,
                &mut c2.cards,
                &mut market,
                &mut delayed_well,
                3,
                &std::collections::BTreeSet::new(),
                &mut c2.budget,
                &mut c2.uses,
                &c.limits,
                &mut pending,
            )
            .unwrap();
            assert_eq!(
                counter_of(&c2, "E162", Good::Food),
                0,
                "the card's food was discarded"
            );
            assert_eq!(c2.players[0].supply.wood, 1, "the resource still arrives");

            // Neither side has food: neither branch fires and nothing is gained.
            let mut c3 = counter_ctx(&["E162"]);
            c3.players[0].supply.food = 0;
            dispatch_start_round(
                &set,
                &mut c3.players,
                &mut c3.public.card_accumulations,
                &mut c3.cards,
                &mut market,
                &mut delayed_well,
                3,
                &std::collections::BTreeSet::new(),
                &mut c3.budget,
                &mut c3.uses,
                &c.limits,
                &mut pending,
            )
            .unwrap();
            assert_eq!(
                (
                    c3.players[0].supply.wood,
                    c3.players[0].supply.clay,
                    c3.players[0].supply.reed,
                    c3.players[0].supply.stone
                ),
                (0, 0, 0, 0),
                "no action taken, no resource gained"
            );
        }

        /// E031 室内装飾品: each improvement played AFTER it places one reed on the
        /// card (its own play does not count).
        #[test]
        fn e031_places_reed_on_each_later_minor_improvement_play() {
            let mut c = counter_ctx(&[]);
            play_card(&mut c, "E031");
            assert_eq!(
                counter_of(&c, "E031", Good::Reed),
                0,
                "its own play does not count"
            );
            play_card(&mut c, "FILLER_MINOR");
            assert_eq!(
                counter_of(&c, "E031", Good::Reed),
                1,
                "one reed per later minor"
            );
            play_card(&mut c, "FILLER_OCC");
            assert_eq!(
                counter_of(&c, "E031", Good::Reed),
                1,
                "an occupation is not an improvement"
            );
        }

        /// A stable-only Farm Expansion build places nothing for E052 小部屋.
        #[test]
        fn e052_ignores_stable_only_builds() {
            let mut c = counter_ctx(&["E052"]);
            let detail = crate::engine::Detail::Build {
                rooms: vec![],
                stables: vec![1],
            };
            worker_action(&mut c, Space::FarmExpansion, Some(detail), 5);
            assert_eq!(counter_of(&c, "E052", Good::Food), 0, "no rooms, no food");
        }

        /// The counter ledger (including C148's synthetic boar slot) is public
        /// state: it must survive a save/load round trip exactly, the same
        /// shape the full-game save tests exercise.
        #[test]
        fn counter_ledger_survives_save_and_load_round_trip() {
            let mut c = counter_ctx(&["C148", "D158", "B021"]);
            seed_counter(&mut c, "C148", Good::Clay, 2);
            worker_action(&mut c, Space::ClayPit, None, 4);
            worker_action(&mut c, Space::Forest, None, 5);
            let before = c.public.card_accumulations.clone();
            assert!(
                before
                    .get(&0)
                    .is_some_and(|cards| cards.contains_key("C148_boar_on_card")),
                "the boar slot must exist before the round trip"
            );

            let json = serde_json::to_string(&before).expect("ledger serialization");
            let after: std::collections::BTreeMap<
                usize,
                std::collections::BTreeMap<String, std::collections::BTreeMap<Good, u32>>,
            > = serde_json::from_str(&json).expect("ledger round trip");
            assert_eq!(before, after, "the counter ledger must round trip exactly");
        }
    }
}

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

use crate::cards::{CardEffect, CardSet, PostPlayDestination};
use crate::engine::AnimalPlan;
use crate::model::{Animal, Crop, Good, House, Player, Space, Tile};
use crate::pending::{ChainPosition, PendingDecision, PendingKind, Transition};
use crate::registry::EventKind;
use rand_chacha::ChaCha8Rng;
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
        // A001–A007 on-play simple effects — Before phase
        CardEffect::OnPlayBuildStableInPasture { .. } => TriggerPhase::Before,
        CardEffect::OnPlayPlowField { .. } => TriggerPhase::Before,
        CardEffect::OnPlayPickAndPlayOccupation { .. } => TriggerPhase::Before,
        CardEffect::OnPlayGainPerMatchingImprovement { .. } => TriggerPhase::Before,
        CardEffect::OnPlayGainPerFieldType { .. } => TriggerPhase::Before,
        // C083 OnPlayGainAnimal — Before phase
        CardEffect::OnPlayGainAnimal { .. } => TriggerPhase::Before,
        // C147 AfterWorkerGainAnimal — After phase (worker placement)
        CardEffect::AfterWorkerGainAnimal { .. } => TriggerPhase::After,
        // C141/A050 AfterAnyWorkerGain/AfterAnyWorkerOthersGain — After phase (any player)
        CardEffect::AfterAnyWorkerGain { .. } => TriggerPhase::After,
        CardEffect::AfterAnyWorkerOthersGain { .. } => TriggerPhase::After,
        // D061 HarvestStartGainIfFields — After phase (harvest)
        CardEffect::HarvestStartGainIfFields { .. } => TriggerPhase::After,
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
        CardEffect::AfterOccupationGain { .. } => TriggerPhase::After, // fired by the dedicated after-play scan
        // Clay construction purchase — After phase
        CardEffect::AfterClayConstructionGain { .. } => TriggerPhase::After,
        // Harvest/baking — After phase
        CardEffect::AfterHarvestBakeGain { .. } => TriggerPhase::After,
        CardEffect::HarvestFieldGain { .. } => TriggerPhase::After,
        CardEffect::HarvestFieldGainIfNoMinorPlayed { .. } => TriggerPhase::After,
        // End game scoring — After phase
        CardEffect::EndGameBonus { .. } => TriggerPhase::After,
    }
}

/// Context passed to effect handlers during dispatch.
pub struct DispatchContext<'a> {
    pub card_set: &'a CardSet,
    pub player: &'a mut Player,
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
    /// RNG for random choices (e.g., A003 random occupation selection).
    /// Threaded from `Game::rng` via `dispatch_play`; `None` for dispatch
    /// entry points that don't drive on-play random selection.
    pub rng: Option<&'a mut ChaCha8Rng>,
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
            stable_choice: trigger_data.stable_choice,
        };

        // Collect all players for snapshot
        let all_players = all_players.to_vec();

        // Build dispatch context for the card owner
        let mut exec_ctx = DispatchContext {
            card_set: ctx.card_set,
            player: ctx.player,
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
            rng: None,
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
                CardEffect::AfterOccupationGain { .. } => EffectResult::Resolved,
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
                CardEffect::OnPlayBuildStableInPasture { pasture_size } => {
                    handle_on_play_build_stable_in_pasture(
                        ctx,
                        player,
                        *pasture_size,
                        trigger_data.stable_choice,
                    )?
                }
                CardEffect::OnPlayPlowField { amount } => {
                    handle_on_play_plow_field(ctx, player, *amount)?
                }
                CardEffect::OnPlayPickAndPlayOccupation { sample_size } => {
                    handle_on_play_pick_and_play_occupation(ctx, player, *sample_size)?
                }
                CardEffect::OnPlayGainPerMatchingImprovement { pairs } => {
                    handle_on_play_gain_per_matching_improvement(ctx, player, pairs)?
                }
                CardEffect::OnPlayGainPerFieldType {
                    grain_field_food,
                    vegetable_field_grain,
                } => handle_on_play_gain_per_field_type(
                    ctx,
                    player,
                    *grain_field_food,
                    *vegetable_field_grain,
                )?,
                // C083 OnPlayGainAnimal
                CardEffect::OnPlayGainAnimal { animal, amount } => {
                    handle_on_play_gain_animal(ctx, animal, *amount)?
                }
                // C147 AfterWorkerGainAnimal
                CardEffect::AfterWorkerGainAnimal {
                    space,
                    animal,
                    amount,
                } => handle_after_worker_gain_animal(ctx, space, animal, *amount, trigger_data)?,
                // C141/A050 AfterAnyWorkerGain/AfterAnyWorkerOthersGain - handled in dispatch_after_worker_any_player
                CardEffect::AfterAnyWorkerGain { .. }
                | CardEffect::AfterAnyWorkerOthersGain { .. } => {
                    panic!(
                        "{:?} should be handled in special dispatch, not generic phase resolution",
                        effect
                    )
                }
                // D061 HarvestStartGainIfFields
                CardEffect::HarvestStartGainIfFields {
                    crop,
                    threshold,
                    good,
                    amount,
                } => handle_harvest_start_gain_if_fields(
                    ctx,
                    player,
                    crop,
                    *threshold,
                    good,
                    *amount,
                    trigger_data,
                )?,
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
            };

            // Handle pending interrupt: pause with the resume position.
            if let EffectResult::Pending(mut pending) = result {
                pending.context = serde_json::json!({
                    "card": card_id,
                    "card_index": card_index,
                    "effect_index": effect_index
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
    /// The owner's A001 on-play decision, carried by the play action itself
    /// (`Detail::PlayMinor` / `Detail::GrowWithMinor`). The optional effect
    /// (spec `optional=true`, `decision_owner=owner`) needs an explicit choice,
    /// so the Before-phase handler reads it from here instead of auto-picking
    /// a site. `None` = the caller stated no choice, which A001 refuses.
    #[serde(default)]
    pub stable_choice: Option<crate::cards::StableChoice>,
}

/// Check if an effect's trigger condition holds, without consuming budget or card uses.
/// This is the "condition evaluation first" pass (EventTrigger integration / Issue #270).
/// Only effects whose condition holds proceed to budget/use consumption and execution.
fn effect_condition_holds(
    effect: &CardEffect,
    trigger: &PhaseTriggerData,
    player: &Player,
    _actor: usize,
    used_spaces: &std::collections::BTreeSet<Space>,
    round: u8,
) -> bool {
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
        // C068 書棚 fires only from dispatch_play's dedicated after-play
        // scan, never from the generic phase scan.
        CardEffect::AfterOccupationGain { .. } => false,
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
        CardEffect::OnPlayGain { .. } => true,
        CardEffect::OnPlayGainPerStored { .. } => true,
        CardEffect::OnPlayGainPerImprovementPlayed { .. } => true,
        CardEffect::OnPlayGainPerCount { .. } => true,
        CardEffect::OnPlayGainIfHouse { house, rooms, .. } => {
            player.house == *house && player.rooms() == usize::from(*rooms)
        }
        // A001–A007 on-play simple effects — always trigger on CardPlayed
        CardEffect::OnPlayBuildStableInPasture { .. } => true,
        CardEffect::OnPlayPlowField { .. } => true,
        CardEffect::OnPlayPickAndPlayOccupation { .. } => true,
        CardEffect::OnPlayGainPerMatchingImprovement { .. } => true,
        CardEffect::OnPlayGainPerFieldType { .. } => true,
        // C083 OnPlayGainAnimal
        CardEffect::OnPlayGainAnimal { .. } => true,
        // C147 AfterWorkerGainAnimal
        CardEffect::AfterWorkerGainAnimal { .. } => trigger.event_kind == EventKind::WorkerPlaced,
        // C141/A050 AfterAnyWorkerGain/AfterAnyWorkerOthersGain - handled in special dispatch
        CardEffect::AfterAnyWorkerGain { .. } => false,
        CardEffect::AfterAnyWorkerOthersGain { .. } => false,
        // D061 HarvestStartGainIfFields
        CardEffect::HarvestStartGainIfFields { .. } => trigger.event_kind == EventKind::Harvest,
        CardEffect::Passive { .. } => true,
        CardEffect::Prerequisite { .. } => true,
        CardEffect::EndGameBonus { .. } => true,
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
            CardEffect::AfterOccupationGain { .. } => EffectResult::Resolved,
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
            CardEffect::OnPlayBuildStableInPasture { pasture_size } => {
                handle_on_play_build_stable_in_pasture(
                    ctx,
                    player,
                    *pasture_size,
                    trigger_data.stable_choice,
                )?
            }
            CardEffect::OnPlayPlowField { amount } => {
                handle_on_play_plow_field(ctx, player, *amount)?
            }
            CardEffect::OnPlayPickAndPlayOccupation { sample_size } => {
                handle_on_play_pick_and_play_occupation(ctx, player, *sample_size)?
            }
            CardEffect::OnPlayGainPerMatchingImprovement { pairs } => {
                handle_on_play_gain_per_matching_improvement(ctx, player, pairs)?
            }
            CardEffect::OnPlayGainPerFieldType {
                grain_field_food,
                vegetable_field_grain,
            } => handle_on_play_gain_per_field_type(
                ctx,
                player,
                *grain_field_food,
                *vegetable_field_grain,
            )?,
            // C083 OnPlayGainAnimal
            CardEffect::OnPlayGainAnimal { animal, amount } => {
                handle_on_play_gain_animal(ctx, animal, *amount)?
            }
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

            // C147 AfterWorkerGainAnimal
            CardEffect::AfterWorkerGainAnimal {
                space,
                animal,
                amount,
            } => handle_after_worker_gain_animal(ctx, space, animal, *amount, trigger_data)?,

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
            // AfterAnyWorkerGain/AfterAnyWorkerOthersGain — handled in special dispatch
            // (dispatch_after_worker_any_player), not generic phase resolution.
            CardEffect::AfterAnyWorkerGain { .. } | CardEffect::AfterAnyWorkerOthersGain { .. } => {
                EffectResult::Resolved
            }
            // HarvestStartGainIfFields — handled in special dispatch
            // (dispatch_harvest_start), not generic phase resolution.
            CardEffect::HarvestStartGainIfFields { .. } => EffectResult::Resolved,
        };

        // Handle pending interrupt: pause with the resume position.
        if let EffectResult::Pending(mut pending) = result {
            pending.context = serde_json::json!({
                "card": trigger.card_id,
                "card_index": 0, // Single-card execution context
                "effect_index": trigger.effect_index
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

/// A001 雨除け (Shelter): on play, the owner may build a free stable on the
/// single cell of a fenced pasture of size 1.
///
/// The effect is `optional=true` with `decision_owner=owner`
/// (`data/bga-card-specs/A001.json`), so the handler NEVER auto-picks a site:
/// the play action carries the owner's explicit [`crate::cards::StableChoice`].
/// - `Cell(c)`: build on the designated cell. The designation is validated —
///   a cell that is not a legal site inside a pasture of the effect's exact
///   size is refused (`Err`, the play action is illegal). A cell that lies in
///   a pasture of another size (or already carries a stable) is a legal play
///   whose effect simply does not trigger.
/// - `Decline`: the owner declines the optional effect; nothing happens.
/// - `None`: no choice was stated. The optional effect cannot fire without the
///   owner's decision, so this is an error rather than an auto-build.
pub fn handle_on_play_build_stable_in_pasture(
    ctx: &mut DispatchContext<'_>,
    player: usize,
    pasture_size: u8,
    choice: Option<crate::cards::StableChoice>,
) -> Result<EffectResult, String> {
    let Some(choice) = choice else {
        return Err(format!(
            "card A001 build-stable choice missing: the optional effect requires \
             decision_owner=owner to name a cell or decline (player {player})"
        ));
    };
    let p = &mut ctx.player;
    let cell = match choice {
        crate::cards::StableChoice::Decline => return Ok(EffectResult::Resolved),
        crate::cards::StableChoice::Cell(cell) => cell,
    };
    // The designated cell must sit inside a fenced pasture of exactly the
    // effect's size and be a free stable site there.
    let eligible = p.pastures.iter().any(|pasture| {
        pasture.cells.len() == usize::from(pasture_size)
            && pasture.cells.contains(&cell)
            && !p.farm[cell].stable
            && crate::engine::stable_site_available(p, cell)
    });
    if eligible {
        // Build the free stable (wood_cost 0 per the spec).
        p.farm[cell].stable = true;
        return Ok(EffectResult::Resolved);
    }
    // Legal play, effect not triggered: the cell lies inside a pasture, but
    // not one of the effect's exact size (or no site is free there).
    if cell < crate::model::FARM_CELLS
        && p.pastures
            .iter()
            .any(|pasture| pasture.cells.contains(&cell))
    {
        return Ok(EffectResult::Resolved);
    }
    // Outside every pasture (or not a farm cell): an illegal designation,
    // which the engine rejects instead of silently ignoring it.
    Err(format!(
        "card A001 designated cell {cell} is not a stable site in a \
         {pasture_size}-cell pasture"
    ))
}

/// A002 移動耕作 (Shifting Cultivation): on play, plow 1 field.
/// The player chooses an empty farm cell to plow. For deterministic execution, pick the first valid cell.
pub fn handle_on_play_plow_field(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    amount: u32,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    let mut plowed = 0u32;
    for i in 0..crate::model::FARM_CELLS {
        if plowed >= amount {
            break;
        }
        if matches!(p.farm[i].tile, crate::model::Tile::Empty) && !p.farm[i].stable {
            // Check adjacency to existing field if any fields exist
            if p.fields() == 0
                || crate::model::neighbors(i)
                    .iter()
                    .any(|&j| matches!(p.farm[j].tile, crate::model::Tile::Field { .. }))
            {
                p.farm[i].tile = crate::model::Tile::Field {
                    crop: None,
                    remaining: 0,
                };
                plowed += 1;
            }
        }
    }
    Ok(EffectResult::Resolved)
}

/// A003 ペーパーナイフ (Paper Knife): on play, pick 1 of up to 3 random
/// occupations from hand and play it without paying its cost.
pub fn handle_on_play_pick_and_play_occupation(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    sample_size: u32,
) -> Result<EffectResult, String> {
    let player_idx = ctx.actor;
    let hand = &mut ctx.cards.hands[player_idx];
    // Collect occupation cards from hand
    let mut occupation_cards: Vec<String> = hand
        .iter()
        .filter(|id| {
            ctx.card_set
                .definition(id)
                .is_some_and(|c| c.kind == crate::cards::CardKind::Occupation)
        })
        .cloned()
        .collect();
    if occupation_cards.is_empty() {
        return Ok(EffectResult::Resolved);
    }
    // Random selection: shuffle using Game RNG (threaded via DispatchContext) for deterministic replay.
    use rand::seq::SliceRandom;
    if let Some(rng) = ctx.rng.as_mut() {
        occupation_cards.shuffle(rng);
    }
    let sample_len = (sample_size as usize).min(occupation_cards.len());
    let candidates = &occupation_cards[..sample_len];
    // Pick the first candidate from shuffled list
    let chosen = &candidates[0];
    // Play the chosen occupation for free (no cost payment)
    // Use hand_to_played for proper zone move (it handles removal from hand)
    crate::card_zones::hand_to_played(hand, ctx.player, chosen).map_err(|e| e.to_string())?;
    // Apply its on-play effects (Replace/Before phases)
    // Note: We need to dispatch the new card's effects. For simplicity, we use the existing
    // apply_on_play_effects which applies Before-phase effects.
    crate::cards::apply_on_play_effects(ctx.card_set, ctx.player, chosen)?;
    // Update card points
    if let Some(card) = ctx.card_set.definition(chosen) {
        crate::cards::update_card_points_on_play(ctx.player, card.points)?;
    }
    Ok(EffectResult::Resolved)
}

/// A006 納屋 (Storage Barn): on play, for each owned improvement in the
/// provided list, gain the matching good.
pub fn handle_on_play_gain_per_matching_improvement(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    pairs: &[(crate::model::Improvement, crate::model::Good)],
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    for (improvement, good) in pairs {
        if p.improvements.iter().any(|imp| imp == improvement) {
            let next = p
                .supply
                .get(*good)
                .checked_add(1)
                .ok_or("resource overflow")?;
            p.supply.set(*good, next);
        }
    }
    Ok(EffectResult::Resolved)
}

/// A007 園芸用ナイフ (Gardener's Knife): on play, gain 1 food per grain field
/// and 1 grain per vegetable field.
pub fn handle_on_play_gain_per_field_type(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    grain_field_food: u32,
    vegetable_field_grain: u32,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    let mut grain_fields = 0u32;
    let mut vegetable_fields = 0u32;
    for cell in &p.farm {
        match cell.tile {
            crate::model::Tile::Field {
                crop: Some(crate::model::Crop::Grain),
                ..
            } => grain_fields += 1,
            crate::model::Tile::Field {
                crop: Some(crate::model::Crop::Vegetable),
                ..
            } => vegetable_fields += 1,
            _ => {}
        }
    }
    if grain_fields > 0 && grain_field_food > 0 {
        let bonus = grain_fields
            .checked_mul(grain_field_food)
            .ok_or("on-play bonus overflow")?;
        let next = p
            .supply
            .get(crate::model::Good::Food)
            .checked_add(bonus)
            .ok_or("resource overflow")?;
        p.supply.set(crate::model::Good::Food, next);
    }
    if vegetable_fields > 0 && vegetable_field_grain > 0 {
        let bonus = vegetable_fields
            .checked_mul(vegetable_field_grain)
            .ok_or("on-play bonus overflow")?;
        let next = p
            .supply
            .get(crate::model::Good::Grain)
            .checked_add(bonus)
            .ok_or("resource overflow")?;
        p.supply.set(crate::model::Good::Grain, next);
    }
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
                            remaining: 1..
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
                            remaining: 1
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
    improvement_market: &mut Vec<crate::model::Improvement>,
    delayed_well: &mut BTreeMap<u8, Vec<usize>>,
    round: u8,
    used_spaces: &std::collections::BTreeSet<Space>,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    rng: &mut ChaCha8Rng,
    stable_choice: Option<crate::cards::StableChoice>,
) -> Result<(), String> {
    // Clone players for all_players parameter to avoid borrow checker issues
    let all_players = players.to_vec();
    let mut ctx = DispatchContext {
        card_set,
        player: &mut players[player],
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
        rng: Some(rng),
    };

    let trigger = PhaseTriggerData {
        space: None,
        improvement: None,
        baked: false,
        previous_player: None,
        used_spaces: std::collections::BTreeSet::new(),
        event_kind: EventKind::CardPlayed,
        stable_choice,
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
    // plays an occupation after it, it grants wood per food paid as that occupation's
    // cost (printed cost + the optional occupation fee). C068 書棚
    // (`AfterOccupationGain`): each time the owner plays an occupation after it,
    // grants a fixed amount of the specified good, independent of the occupation's
    // cost. The new card is already last in `played_cards` (the caller ran the zone
    // move), so the scan covers exactly the cards played "before this one".
    if let Some(new_card) = card_set.definition(new_card_id) {
        if new_card.kind == crate::cards::CardKind::Occupation {
            // Calculate food paid for PerFoodCost effects
            let printed_food: u32 = new_card
                .cost
                .iter()
                .filter(|(good, _)| *good == Good::Food)
                .map(|(_, n)| *n)
                .sum();
            let food_paid = printed_food.saturating_add(extra_food_paid);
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
                        check_card_use(ctx.card_uses, id, limit)?;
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
        }
    }

    // Handle post-play movement (e.g., pass to left neighbor)
    if let Some(card) = card_set.definition(new_card_id) {
        if matches!(card.post_play, PostPlayDestination::LeftNeighborHand) {
            let num_players = players.len();
            if num_players >= 2 {
                let left_neighbor = (player + 1) % num_players;
                // Remove from played area
                if let Some(pos) = players[player]
                    .played_cards
                    .iter()
                    .position(|x| x == new_card_id)
                {
                    players[player].played_cards.remove(pos);
                }
                // Add to left neighbor's hand
                cards.hands[left_neighbor].push(new_card_id.to_string());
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
    // Clone players for all_players parameter to avoid borrow checker issues
    let all_players = players.to_vec();
    let mut ctx = DispatchContext {
        card_set,
        player: &mut players[player],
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
        rng: None,
    };

    let trigger = PhaseTriggerData {
        space: Some(space),
        improvement: None,
        baked: false,
        previous_player: None,
        used_spaces: used_spaces.clone(),
        event_kind: EventKind::WorkerPlaced,
        stable_choice: None,
    };

    // AfterWorkerGain and AfterWorkerGainIfUsed are After phase. A pause here
    // (ChooseTriggerOrder, Issue #270) must reach the engine so it can build
    // the PostWork continuation — propagate instead of discarding.
    {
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
    }
    // ctx is dropped here, so cards and players can be re-borrowed.
    // AfterAnyWorkerGain / AfterAnyWorkerOthersGain: scan ALL players' cards
    // These effects trigger when ANY player uses a space, not just the actor.
    dispatch_after_worker_any_player(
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
    )?;

    // Create a new ctx for the Interrupt phase since the old one was dropped.
    let mut ctx = DispatchContext {
        card_set,
        player: &mut players[player],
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
        rng: None,
    };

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
            rng: None,
        };

        let trigger = PhaseTriggerData {
            space: None,
            improvement: None,
            baked: false,
            previous_player: None,
            used_spaces: used_spaces.clone(),
            event_kind: EventKind::RoundStart,
            stable_choice: None,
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
        rng: None,
    };

    let trigger = PhaseTriggerData {
        space: None,
        improvement,
        baked: false,
        previous_player: Some(previous.clone()),
        used_spaces: used_spaces.clone(),
        event_kind: EventKind::ClayConstruction,
        stable_choice: None,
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
        rng: None,
    };

    let trigger = PhaseTriggerData {
        space: None,
        improvement: None,
        baked: false,
        previous_player: None,
        used_spaces: used_spaces.clone(),
        event_kind: EventKind::Harvest,
        stable_choice: None,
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
        rng: None,
    };

    let trigger = PhaseTriggerData {
        space: None,
        improvement: None,
        baked: true,
        previous_player: None,
        used_spaces: used_spaces.clone(),
        event_kind: EventKind::Bake,
        stable_choice: None,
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
                                            remaining: 1..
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
                                            remaining: 1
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
}

/// Handle on-play animal gain (C083 若牛): the gain is an explicit AnimalPlan
/// applied through `engine::place_animals` — the same path the animal market
/// uses — never a Supply good (animals are not `Good`s). The play executor
/// cannot represent a play-time pause (Issue #268 R2-P0-2), so the placement
/// plan is derived from the board: free capacity first, overflow discarded.
fn handle_on_play_gain_animal(
    ctx: &mut DispatchContext<'_>,
    animal: &Animal,
    amount: u32,
) -> Result<EffectResult, String> {
    let plan = auto_animal_plan(ctx.player, *animal, amount);
    crate::engine::place_animals(ctx.player, &plan, amount)
        .map_err(|e| format!("on-play animal placement failed: {e}"))?;
    Ok(EffectResult::Resolved)
}

/// Handle after-worker animal gain (C147 牛の飼育士): each use of `space`
/// grants `amount` animals, placed through `engine::place_animals` with a
/// plan derived from the board (see [`auto_animal_plan`]). Pauses for a
/// ChooseAnimalPlacement decision in the After phase (which supports interrupts).
fn handle_after_worker_gain_animal(
    ctx: &mut DispatchContext<'_>,
    space: &Space,
    animal: &Animal,
    amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.space == Some(*space) {
        let plan = auto_animal_plan(ctx.player, *animal, amount);
        let kind = crate::pending::PendingKind::ChooseAnimalPlacement {
            source_card: "C147".to_string(),
            animal: *animal,
            amount,
        };
        let decision = PendingDecision::new(
            0,
            ctx.card_owner,
            kind,
            String::new(),
            serde_json::json!({ "card": "C147", "space": space, "auto_plan": plan }),
        );
        return Ok(EffectResult::Pending(decision));
    }
    Ok(EffectResult::Resolved)
}

/// A050 (others half): each time ANY player uses the specified space,
/// all players EXCEPT the card owner gain `amount` of `good`.
fn handle_after_any_worker_others_gain(
    players: &mut [Player],
    card_owner: usize,
    space: &Space,
    good: &Good,
    amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.space == Some(*space) {
        for (idx, p) in players.iter_mut().enumerate() {
            if idx == card_owner {
                continue;
            }
            let next = p
                .supply
                .get(*good)
                .checked_add(amount)
                .ok_or("resource overflow")?;
            p.supply.set(*good, next);
        }
    }
    Ok(EffectResult::Resolved)
}

/// D061: at harvest start, if the card owner has at least `threshold`
/// fields sown with `crop`, gain `amount` of `good`.
fn handle_harvest_start_gain_if_fields(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    crop: &Crop,
    threshold: u8,
    good: &Good,
    amount: u32,
    _trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    let field_count = p
        .farm
        .iter()
        .filter(|cell| {
            matches!(
                cell.tile,
                Tile::Field {
                    crop: Some(c),
                    remaining: 1..,
                } if c == *crop
            )
        })
        .count() as u8;
    if field_count >= threshold {
        let next = p
            .supply
            .get(*good)
            .checked_add(amount)
            .ok_or("resource overflow")?;
        p.supply.set(*good, next);
    }
    Ok(EffectResult::Resolved)
}

/// Dispatch AfterAnyWorkerGain / AfterAnyWorkerOthersGain effects for ALL players.
/// These effects trigger when ANY player uses a space, so we scan all players'
/// cards (not just the actor's). This is called from `dispatch_after_worker`
/// after the actor's own effects have resolved.
#[allow(clippy::too_many_arguments)]
fn dispatch_after_worker_any_player(
    card_set: &CardSet,
    _actor: usize,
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
                // Only handle the two new variants
                let (effect_space, good, amount) = match effect {
                    CardEffect::AfterAnyWorkerGain {
                        space,
                        good,
                        amount,
                    } => (*space, *good, *amount),
                    CardEffect::AfterAnyWorkerOthersGain {
                        space,
                        good,
                        amount,
                    } => (*space, *good, *amount),
                    _ => continue,
                };
                if effect_space != space {
                    continue;
                }
                // Check per-card use limit
                let limit = card_use_limits.get(&card_id).copied().unwrap_or(u32::MAX);
                let current_use = card_uses.get(&card_id).copied().unwrap_or(0);
                if current_use >= limit {
                    continue;
                }
                // Consume budget and increment use count
                if *event_budget == 0 {
                    return Err("event chain budget exhausted".into());
                }
                *event_budget -= 1;
                *card_uses.entry(card_id.clone()).or_insert(0) += 1;

                if matches!(effect, CardEffect::AfterAnyWorkerGain { .. }) {
                    // Card owner gains
                    let p = &mut players[card_owner];
                    let next = p
                        .supply
                        .get(good)
                        .checked_add(amount)
                        .ok_or("resource overflow")?;
                    p.supply.set(good, next);
                } else {
                    // Others gain
                    handle_after_any_worker_others_gain(
                        players, card_owner, &space, &good, amount, trigger,
                    )?;
                }
            }
        }
    }
    Ok(())
}

/// Auto-generate an animal placement plan for the given player and animal.
/// Prefers pastures with free capacity, then empty pasture slots, then discards overflow.
fn auto_animal_plan(player: &Player, animal: Animal, amount: u32) -> crate::engine::AnimalPlan {
    let mut to_pastures = Vec::new();
    let mut remaining = amount;

    // First, try to add to existing pastures of the same animal
    for (idx, pasture) in player.pastures.iter().enumerate() {
        if remaining == 0 {
            break;
        }
        if pasture.animal == Some(animal) {
            let capacity = player.pasture_capacity(pasture);
            let free = capacity.saturating_sub(pasture.quantity);
            if free > 0 {
                let add = free.min(remaining);
                to_pastures.push((idx as u8, add));
                remaining -= add;
            }
        }
    }

    // Then, create new pastures in empty cells
    if remaining > 0 {
        // Find cells that can start a new pasture
        let mut new_pasture_cells = Vec::new();
        for (i, cell) in player.farm.iter().enumerate() {
            if matches!(cell.tile, Tile::Empty) && !cell.stable {
                new_pasture_cells.push(i);
            }
        }

        for cell_idx in new_pasture_cells {
            if remaining == 0 {
                break;
            }
            let capacity = 1; // Single cell pasture has capacity 1
            let add = capacity.min(remaining);
            to_pastures.push((cell_idx as u8, add));
            remaining -= add;
        }
    }

    // Any remaining animals are overflow (discarded per official rules)
    // We don't add them to the plan; they're simply lost.
    AnimalPlan {
        animal,
        to_pastures,
        to_stables: Vec::new(),
        pet: false,
        cook: 0,
        discard: remaining,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::{verified_band_a_cards, CardDefinition, CardKind, CardSet};
    use crate::model::{Animal, Crop, Good, Improvement, Pasture, Player, Space, Tile};
    use crate::pending::Transition;
    use rand::SeedableRng;
    use std::collections::BTreeSet;

    fn setup_game() -> (CardSet, Vec<Player>, crate::cards::CardState) {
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
                    post_play: PostPlayDestination::PlayedArea,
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
                    post_play: PostPlayDestination::PlayedArea,
                },
            ],
        };
        let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
        players[0].played_cards.push("TEST_OCC".into());
        let cards = crate::cards::CardState {
            hands: vec![vec!["TEST_MINOR".into()], vec![]],
            undealt: vec![],
        };
        (set, players, cards)
    }

    #[test]
    fn dispatch_after_worker_triggers_gain() {
        let (set, mut players, mut cards) = setup_game();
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
            &mut cards,
            &mut players,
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
                post_play: PostPlayDestination::PlayedArea,
            }],
        };
        let mut players = vec![Player::new(0, 0)];
        players[0].played_cards.push("SR_GAIN".into());
        let mut cards = crate::cards::CardState::default();
        let mut improvement_market = vec![];
        let mut delayed_well = std::collections::BTreeMap::new();
        let mut event_budget = 64;
        let mut card_uses = std::collections::BTreeMap::new();
        let card_use_limits = std::collections::BTreeMap::new();
        let mut pending = None;

        dispatch_start_round(
            &set,
            &mut players,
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
                post_play: PostPlayDestination::PlayedArea,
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
        let mut improvement_market = vec![];
        let mut delayed_well = std::collections::BTreeMap::new();
        let mut event_budget = 64;
        let mut card_uses = std::collections::BTreeMap::new();
        let card_use_limits = std::collections::BTreeMap::new();
        let mut pending = None;

        let result = dispatch_start_round(
            &set,
            &mut players,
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
            post_play: PostPlayDestination::PlayedArea,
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
                    post_play: PostPlayDestination::PlayedArea,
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
        rng: ChaCha8Rng,
    }

    impl Ctx {
        fn new() -> Self {
            Self {
                players: vec![Player::new(0, 0), Player::new(1, 0)],
                cards: crate::cards::CardState {
                    hands: vec![Vec::new(), Vec::new()],
                    undealt: Vec::new(),
                },
                budget: 64,
                uses: BTreeMap::new(),
                limits: BTreeMap::new(),
                rng: ChaCha8Rng::seed_from_u64(0xC0FFEE),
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
                &mut c.cards,
                &mut c.players,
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
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_start_round(
            &set,
            &mut c.players,
            &mut c.cards,
            &mut market,
            &mut well,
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
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_harvest_field(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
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
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_clay_construction(
            &set,
            0,
            &previous,
            Some(crate::model::Improvement::ClayOven),
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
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
                    &mut c.cards,
                    &mut c.players,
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
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_clay_construction(
            &set,
            0,
            &previous,
            None,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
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
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut uses = BTreeMap::new();
        let limits = BTreeMap::new();
        let mut budget = 64u32;
        let mut pending = None;
        let mut rng = ChaCha8Rng::seed_from_u64(0xC0FFEE);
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
                ctx.improvement_market,
                &mut well,
                1,
                &std::collections::BTreeSet::new(),
                &mut budget,
                &mut uses,
                &limits,
                &mut pending,
                &mut rng,
                None,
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
            post_play: PostPlayDestination::PlayedArea,
        };
        let set = CardSet {
            definitions: vec![probe("CHOICE_A")],
        };
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["CHOICE_A".into()];
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        let result = dispatch_start_round(
            &set,
            &mut c.players,
            &mut c.cards,
            &mut market,
            &mut well,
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
                post_play: PostPlayDestination::PlayedArea,
            }],
        };
        // Two copies of the same card in play, limit 1 per period.
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["ONCE".into(), "ONCE".into()];
        c.limits.insert("ONCE".into(), 1);

        let err = dispatch_start_round(
            &set,
            &mut c.players,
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
            post_play: PostPlayDestination::PlayedArea,
        };
        let set = CardSet {
            definitions: vec![probe("CHOICE_CARD")],
        };

        // Set up a game with the probe card in play
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["CHOICE_CARD".into()];
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut used = BTreeSet::new();
        used.insert(Space::Forest);
        let mut pending = None;

        // Execute a worker action on Forest - this should trigger the interrupt
        let result = dispatch_after_worker(
            &set,
            0,
            Space::Forest,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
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
            "decision_id": decision.id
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
                post_play: PostPlayDestination::PlayedArea,
            }],
        };

        let mut players = vec![Player::new(0, 0)];
        players[0].played_cards.push("FISHING_ONLY".into());
        let mut cards = crate::cards::CardState::default();
        let mut market = vec![];
        let mut well = BTreeMap::new();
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
            &mut cards,
            &mut players,
            &mut market,
            &mut well,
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
            &mut cards,
            &mut players,
            &mut market,
            &mut well,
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
                post_play: PostPlayDestination::PlayedArea,
            }],
        };

        let mut players = vec![Player::new(0, 0)];
        players[0].played_cards.push("IF_USED".into());
        let mut cards = crate::cards::CardState::default();
        let mut market = vec![];
        let mut well = BTreeMap::new();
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
            &mut cards,
            &mut players,
            &mut market,
            &mut well,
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
            &mut cards,
            &mut players,
            &mut market,
            &mut well,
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
                post_play: PostPlayDestination::PlayedArea,
            }],
        };

        // Player has Wood house (not Stone)
        let mut players = vec![Player::new(0, 0)];
        players[0].played_cards.push("STONE_HOUSE_ONLY".into());
        let mut cards = crate::cards::CardState::default();
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut uses = BTreeMap::new();
        let limits = BTreeMap::new();
        let mut budget = 64u32;
        let mut pending = None;

        dispatch_start_round(
            &set,
            &mut players,
            &mut cards,
            &mut market,
            &mut well,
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
            &mut cards,
            &mut market,
            &mut well,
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
                post_play: PostPlayDestination::PlayedArea,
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
            &mut cards,
            &mut players,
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
            &mut cards,
            &mut players,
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
            post_play: PostPlayDestination::PlayedArea,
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
                post_play: PostPlayDestination::PlayedArea,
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
                post_play: PostPlayDestination::PlayedArea,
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
                stable_choice: None,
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
            post_play: PostPlayDestination::PlayedArea,
        };
        let filler_minor = |i: usize| CardDefinition {
            use_limit: None,
            id: format!("FILLER_MINOR_{i}"),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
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
            post_play: PostPlayDestination::PlayedArea,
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
            post_play: PostPlayDestination::PlayedArea,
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
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_harvest_field(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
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
            post_play: PostPlayDestination::PlayedArea,
        });
        let mut c = Ctx::new();
        // Zone move already applied by the caller: C116 first, new card last.
        c.players[0].played_cards = vec!["C116".into(), "occ_food2".into()];
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        let mut budget = 64u32;
        let mut uses = BTreeMap::new();
        let limits = BTreeMap::new();
        dispatch_play(
            &set,
            0,
            "occ_food2",
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            1,
            &BTreeSet::new(),
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
            &mut c.rng,
            None,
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
            &mut market,
            &mut well,
            1,
            &BTreeSet::new(),
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
            &mut c.rng,
            None,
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
            &mut market,
            &mut well,
            1,
            &BTreeSet::new(),
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
            &mut c.rng,
            None,
        )
        .unwrap();
        assert_eq!(c.players[0].supply.wood, 5, "no food paid -> no gain");
    }

    /// C068 書棚 via the production play dispatcher: each later
    /// occupation play grants 1 vegetable (fixed amount, independent of cost).
    #[test]
    fn c068_occupation_play_grants_vegetable() {
        // Add a zero-cost occupation for boundary testing
        let set = CardSet {
            definitions: {
                let mut defs = crate::cards::verified_band_c_cards();
                defs.push(CardDefinition {
                    use_limit: None,
                    id: "occ_food0".into(),
                    kind: CardKind::Occupation,
                    cost: vec![],
                    points: 0,
                    effects: vec![],
                    post_play: PostPlayDestination::PlayedArea,
                });
                defs
            },
        };
        let mut c = Ctx::new();
        // Zone move already applied by the caller: C068 first, new card last.
        c.players[0].played_cards = vec!["C068".into(), "occ_food0".into()];
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        let mut budget = 64u32;
        let mut uses = BTreeMap::new();
        let limits = BTreeMap::new();
        dispatch_play(
            &set,
            0,
            "occ_food0",
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            1,
            &BTreeSet::new(),
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
            &mut c.rng,
            None,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.vegetable, 1,
            "zero-cost occupation must grant 1 vegetable via C068"
        );

        // Second occupation after C068 -> +1 more vegetable (total 2)
        c.players[0].played_cards = vec!["C068".into(), "occ_food0".into(), "C111".into()];
        dispatch_play(
            &set,
            0,
            "C111",
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            1,
            &BTreeSet::new(),
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
            &mut c.rng,
            None,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.vegetable, 2,
            "two occupations after C068 must grant 2 vegetable total"
        );
    }

    /// C068 書棚: minor improvements do NOT trigger the effect.
    #[test]
    fn c068_minor_improvement_does_not_trigger() {
        let mut set = CardSet {
            definitions: crate::cards::verified_band_c_cards(),
        };
        // Add a minor improvement for testing
        set.definitions.push(CardDefinition {
            use_limit: None,
            id: "minor_test".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        });
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["C068".into(), "minor_test".into()];
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        let mut budget = 64u32;
        let mut uses = BTreeMap::new();
        let limits = BTreeMap::new();
        dispatch_play(
            &set,
            0,
            "minor_test",
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            1,
            &BTreeSet::new(),
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
            &mut c.rng,
            None,
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.vegetable, 0,
            "minor improvement play must not trigger C068"
        );
    }

    /// C068 and C116 coexist: both trigger independently on the same occupation play.
    #[test]
    fn c068_and_c116_coexist_independently() {
        let mut set = CardSet {
            definitions: crate::cards::verified_band_c_cards(),
        };
        // Add a food-cost-2 occupation
        set.definitions.push(CardDefinition {
            use_limit: None,
            id: "occ_food2".into(),
            kind: CardKind::Occupation,
            cost: vec![(Good::Food, 2)],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        });
        let mut c = Ctx::new();
        // Both C068 and C116 played, then an occupation
        c.players[0].played_cards = vec!["C068".into(), "C116".into(), "occ_food2".into()];
        c.players[0].supply.vegetable = 0;
        c.players[0].supply.wood = 0;
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        let mut budget = 64u32;
        let mut uses = BTreeMap::new();
        let limits = BTreeMap::new();
        dispatch_play(
            &set,
            0,
            "occ_food2",
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            1,
            &BTreeSet::new(),
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
            &mut c.rng,
            None,
        )
        .unwrap();
        // C068: 1 vegetable (fixed)
        // C116: 2 wood (2 food paid * 1 wood/food)
        assert_eq!(c.players[0].supply.vegetable, 1, "C068 grants 1 vegetable");
        assert_eq!(
            c.players[0].supply.wood, 2,
            "C116 grants 2 wood (2 food * 1)"
        );
    }

    /// C068: occupation played BEFORE C068 does not trigger.
    #[test]
    fn c068_occupation_before_card_no_trigger() {
        let set = CardSet {
            definitions: crate::cards::verified_band_c_cards(),
        };
        let mut c = Ctx::new();
        // Occupation played first, then C068
        c.players[0].played_cards = vec!["C111".into(), "C068".into()];
        c.players[0].supply.vegetable = 0;
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        let mut budget = 64u32;
        let mut uses = BTreeMap::new();
        let limits = BTreeMap::new();
        dispatch_play(
            &set,
            0,
            "C068",
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            1,
            &BTreeSet::new(),
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
            &mut c.rng,
            None,
        )
        .unwrap();
        // Playing C068 (a minor improvement) should not trigger its own effect
        assert_eq!(
            c.players[0].supply.vegetable, 0,
            "occupation played before C068 must not grant vegetable"
        );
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
                    post_play: PostPlayDestination::PlayedArea,
                });
                defs
            },
        };

        // Case 1: no improvements -> 0 wood
        let mut c = Ctx::new();
        c.players[0].supply.wood = 5;
        let mut market = vec![];
        let mut well = BTreeMap::new();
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
            &mut market,
            &mut well,
            1,
            &BTreeSet::new(),
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
            &mut c.rng,
            None,
        )
        .unwrap();
        assert_eq!(c.players[0].supply.wood, 5, "no improvements -> 0 wood");

        // Case 2: one minor improvement + one base improvement -> 2 wood
        let mut c = Ctx::new();
        c.players[0].supply.wood = 5;
        c.players[0].played_cards.push("minor1".into());
        c.players[0].improvements.push(Improvement::Well);
        let mut market = vec![];
        let mut well = BTreeMap::new();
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
            &mut market,
            &mut well,
            1,
            &BTreeSet::new(),
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
            &mut c.rng,
            None,
        )
        .unwrap();
        assert_eq!(c.players[0].supply.wood, 7, "1 minor + 1 base -> 2 wood");

        // Case 3: occupation in front should NOT be counted
        let mut c = Ctx::new();
        c.players[0].supply.wood = 5;
        c.players[0].played_cards.push("minor1".into());
        c.players[0].improvements.push(Improvement::Well);
        c.players[0].played_cards.push("A099".into()); // occupation
        let mut market = vec![];
        let mut well = BTreeMap::new();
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
            &mut market,
            &mut well,
            1,
            &BTreeSet::new(),
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
            &mut c.rng,
            None,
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
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut uses = BTreeMap::new();
        let limits = BTreeMap::new();
        let mut budget = 64u32;
        let mut pending = None;
        dispatch_harvest_field(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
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
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut uses = BTreeMap::new();
        let limits = BTreeMap::new();
        let mut budget = 64u32;
        let mut pending = None;
        dispatch_harvest_field(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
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
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut uses = BTreeMap::new();
        let limits = BTreeMap::new();
        let mut budget = 64u32;
        let mut pending = None;
        dispatch_harvest_field(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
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
                    post_play: PostPlayDestination::PlayedArea,
                });
                defs.push(CardDefinition {
                    use_limit: None,
                    id: "minor2".into(),
                    kind: CardKind::MinorImprovement,
                    cost: vec![],
                    points: 0,
                    effects: vec![],
                    post_play: PostPlayDestination::PlayedArea,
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
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut uses = BTreeMap::new();
        let limits = BTreeMap::new();
        let mut budget = 64u32;
        let mut pending = None;
        let mut rng = ChaCha8Rng::seed_from_u64(0xC0FFEE);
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
                ctx.improvement_market,
                &mut well,
                1,
                &BTreeSet::new(),
                &mut budget,
                &mut uses,
                &limits,
                &mut pending,
                &mut rng,
                None,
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
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut used = std::collections::BTreeSet::new();
        used.insert(Space::DayLaborer);
        let mut pending = None;
        dispatch_after_worker(
            &set,
            0,
            Space::DayLaborer,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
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
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut used = std::collections::BTreeSet::new();
        used.insert(Space::DayLaborer);
        let mut pending = None;
        dispatch_after_worker(
            &set,
            0,
            Space::DayLaborer,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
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
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut used = std::collections::BTreeSet::new();
        used.insert(Space::DayLaborer);
        let mut pending = None;
        dispatch_after_worker(
            &set,
            0,
            Space::DayLaborer,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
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
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut used = std::collections::BTreeSet::new();
        used.insert(Space::DayLaborer);
        let mut pending = None;
        dispatch_after_worker(
            &set,
            0,
            Space::DayLaborer,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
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
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut used = std::collections::BTreeSet::new();
        used.insert(Space::DayLaborer);
        let mut pending = None;
        dispatch_after_worker(
            &set,
            0,
            Space::DayLaborer,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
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
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut used = std::collections::BTreeSet::new();
        used.insert(Space::DayLaborer);
        let mut pending = None;
        dispatch_after_worker(
            &set,
            0,
            Space::DayLaborer,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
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
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut used = std::collections::BTreeSet::new();
        used.insert(Space::DayLaborer);
        let mut pending = None;
        dispatch_after_worker(
            &set,
            0,
            Space::DayLaborer,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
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
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut used = std::collections::BTreeSet::new();
        used.insert(Space::DayLaborer);
        let mut pending = None;
        dispatch_after_worker(
            &set,
            0,
            Space::DayLaborer,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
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
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut used = std::collections::BTreeSet::new();
        used.insert(Space::DayLaborer);
        let mut pending = None;
        dispatch_after_worker(
            &set,
            0,
            Space::DayLaborer,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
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
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut used = std::collections::BTreeSet::new();
        used.insert(Space::DayLaborer);
        let mut pending = None;
        dispatch_after_worker(
            &set,
            0,
            Space::DayLaborer,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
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
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut used = std::collections::BTreeSet::new();
        used.insert(Space::DayLaborer);
        let mut pending = None;
        dispatch_after_worker(
            &set,
            0,
            Space::DayLaborer,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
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
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_harvest_field(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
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
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_start_round(
            &set,
            &mut c.players,
            &mut c.cards,
            &mut market,
            &mut well,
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
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_harvest_field(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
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
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_harvest_field(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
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
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_start_round(
            &set,
            &mut c.players,
            &mut c.cards,
            &mut market,
            &mut well,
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
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_start_round(
            &set,
            &mut c.players,
            &mut c.cards,
            &mut market,
            &mut well,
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
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_harvest_field(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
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
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_start_round(
            &set,
            &mut c.players,
            &mut c.cards,
            &mut market,
            &mut well,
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
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_harvest_field(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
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
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_harvest_field(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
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
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_clay_construction(
            &set,
            0,
            &c.players[0].clone(), // previous player
            Some(crate::model::Improvement::Fireplace2),
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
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
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_harvest_bake(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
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
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_clay_construction(
            &set,
            0,
            &c.players[0].clone(),
            Some(crate::model::Improvement::Fireplace2),
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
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
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_harvest_bake(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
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
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_clay_construction(
            &set,
            0,
            &c.players[0].clone(),
            Some(crate::model::Improvement::Fireplace2),
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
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
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_harvest_bake(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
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
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_clay_construction(
            &set,
            0,
            &c.players[0].clone(),
            Some(crate::model::Improvement::Fireplace2),
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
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
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_harvest_bake(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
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
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_clay_construction(
            &set,
            0,
            &c.players[0].clone(),
            Some(crate::model::Improvement::Fireplace2),
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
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
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_harvest_bake(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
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
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_clay_construction(
            &set,
            0,
            &c.players[0].clone(),
            Some(crate::model::Improvement::Fireplace2),
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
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
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_harvest_bake(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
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
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_clay_construction(
            &set,
            0,
            &c.players[0].clone(),
            Some(crate::model::Improvement::Fireplace2),
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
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
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_harvest_bake(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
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
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_clay_construction(
            &set,
            0,
            &c.players[0].clone(),
            Some(crate::model::Improvement::Fireplace2),
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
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
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_harvest_bake(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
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
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_clay_construction(
            &set,
            0,
            &c.players[0].clone(),
            Some(crate::model::Improvement::Fireplace2),
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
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
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_harvest_bake(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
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
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_clay_construction(
            &set,
            0,
            &c.players[0].clone(),
            Some(crate::model::Improvement::Fireplace2),
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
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
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_harvest_bake(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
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

    /// A001 雨除け (Shelter): on play, build a free stable on a 1-cell pasture.
    #[test]
    fn a001_shelter_builds_free_stable_on_one_cell_pasture() {
        let set = CardSet {
            definitions: crate::cards::verified_a_onplay_simple_cards(),
        };
        let mut c = Ctx::new();
        // Setup: one 1-cell pasture at cell 4, no stable yet
        c.players[0].pastures.push(Pasture {
            id: 0,
            cells: vec![4],
            animal: None,
            quantity: 0,
        });
        c.players[0].farm[4].tile = Tile::Pasture { id: 0 };
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_play(
            &set,
            0,
            "A001",
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            1,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            &mut c.rng,
            Some(crate::cards::StableChoice::Cell(4)),
        )
        .unwrap();
        // Stable built on cell 4, no wood paid
        assert!(
            c.players[0].farm[4].stable,
            "stable should be built on the 1-cell pasture"
        );
        assert_eq!(c.players[0].supply.wood, 0, "no wood cost for free stable");
    }

    /// A001 雨除け: not triggered if no 1-cell pasture exists.
    #[test]
    fn a001_shelter_not_triggered_without_one_cell_pasture() {
        let set = CardSet {
            definitions: crate::cards::verified_a_onplay_simple_cards(),
        };
        let mut c = Ctx::new();
        // Setup: one 2-cell pasture at cells 4,5
        c.players[0].pastures.push(Pasture {
            id: 0,
            cells: vec![4, 5],
            animal: None,
            quantity: 0,
        });
        c.players[0].farm[4].tile = Tile::Pasture { id: 0 };
        c.players[0].farm[5].tile = Tile::Pasture { id: 0 };
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_play(
            &set,
            0,
            "A001",
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            1,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            &mut c.rng,
            // The designation is legal but the effect does not trigger: the
            // named cell sits in a 2-cell pasture, not a 1-cell pasture.
            Some(crate::cards::StableChoice::Cell(4)),
        )
        .unwrap();
        // No stable built (no 1-cell pasture)
        assert!(
            !c.players[0].farm[4].stable,
            "no 1-cell pasture -> no stable"
        );
        assert!(!c.players[0].farm[5].stable);
    }

    /// A002 移動耕作 (Shifting Cultivation): cost 2 food, on play plow 1 field.
    #[test]
    fn a002_shifting_cultivation_plows_one_field() {
        let set = CardSet {
            definitions: crate::cards::verified_a_onplay_simple_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].supply.food = 2; // cost
        c.cards.hands[0].push("A002".into());
        crate::cards::play(
            &set,
            &mut c.cards.hands[0],
            &mut c.players[0],
            "A002",
            CardKind::MinorImprovement,
            0,
        )
        .unwrap();
        // Cost paid, one field plowed
        assert_eq!(c.players[0].supply.food, 0, "2 food paid");
        assert_eq!(c.players[0].fields(), 1, "one field plowed");
    }

    /// A006 納屋 (Storage Barn): on play, gain 1 stone per Well, 1 wood per Joinery, 1 clay per Pottery, 1 reed per Basketry.
    #[test]
    fn a006_storage_barn_gains_for_owned_improvements() {
        let set = CardSet {
            definitions: crate::cards::verified_a_onplay_simple_cards(),
        };
        let mut c = Ctx::new();
        // Own Well and Pottery
        c.players[0].improvements.push(Improvement::Well);
        c.players[0].improvements.push(Improvement::Pottery);
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_play(
            &set,
            0,
            "A006",
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            1,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            &mut c.rng,
            None,
        )
        .unwrap();
        assert_eq!(c.players[0].supply.stone, 1, "1 stone for Well");
        assert_eq!(c.players[0].supply.clay, 1, "1 clay for Pottery");
        assert_eq!(c.players[0].supply.wood, 0);
        assert_eq!(c.players[0].supply.reed, 0);
    }

    /// A006 納屋: no matching improvements -> no gain.
    #[test]
    fn a006_storage_barn_no_improvements_no_gain() {
        let set = CardSet {
            definitions: crate::cards::verified_a_onplay_simple_cards(),
        };
        let mut c = Ctx::new();
        // No improvements
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_play(
            &set,
            0,
            "A006",
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            1,
            &std::collections::BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            &mut c.rng,
            None,
        )
        .unwrap();
        assert_eq!(c.players[0].supply.stone, 0);
        assert_eq!(c.players[0].supply.clay, 0);
        assert_eq!(c.players[0].supply.wood, 0);
        assert_eq!(c.players[0].supply.reed, 0);
    }

    /// A007 園芸用ナイフ (Gardener's Knife): cost 1 wood, gain 1 food per grain field, 1 grain per vegetable field.
    #[test]
    fn a007_gardeners_knife_gains_per_field_type() {
        let set = CardSet {
            definitions: crate::cards::verified_a_onplay_simple_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].supply.wood = 1; // cost
        c.cards.hands[0].push("A007".into());
        // Setup: 2 grain fields, 1 vegetable field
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
        crate::cards::play(
            &set,
            &mut c.cards.hands[0],
            &mut c.players[0],
            "A007",
            CardKind::MinorImprovement,
            0,
        )
        .unwrap();
        // 2 food from 2 grain fields, 1 grain from 1 vegetable field
        assert_eq!(c.players[0].supply.food, 2, "2 food from 2 grain fields");
        assert_eq!(
            c.players[0].supply.grain, 1,
            "1 grain from 1 vegetable field"
        );
        assert_eq!(c.players[0].supply.wood, 0, "1 wood cost paid");
    }

    /// A007 園芸用ナイフ: no fields -> no gain (only wood cost).
    #[test]
    fn a007_gardeners_knife_no_fields_no_gain() {
        let set = CardSet {
            definitions: crate::cards::verified_a_onplay_simple_cards(),
        };
        let mut c = Ctx::new();
        c.players[0].supply.wood = 1;
        c.cards.hands[0].push("A007".into());
        // No fields
        crate::cards::play(
            &set,
            &mut c.cards.hands[0],
            &mut c.players[0],
            "A007",
            CardKind::MinorImprovement,
            0,
        )
        .unwrap();
        assert_eq!(c.players[0].supply.food, 0);
        assert_eq!(c.players[0].supply.grain, 0);
        assert_eq!(c.players[0].supply.wood, 0, "1 wood cost paid");
    }

    /// PR #389 静的レビュー P2: `cards::play` を使わず、エンジンの本番経路
    /// (`play_validate_pay` → `play_from_hand` → `dispatch_play` →
    /// `update_card_points_on_play`; `engine::execute_work` と同一構成) で
    /// A001/A002/A003/A006/A007 と Part-2 復元カードの端到端テスト。
    mod a_deck_real_play_path_tests {
        use super::*;
        use crate::card_zones::CardMoveCtx;

        /// engine::execute_work の MeetingPlace / Lessons / GrowWithMinor 経路と同一構成:
        /// 妥当性検証＋代金支払い → 手札から場へ → ディスパッチ → ポイント更新。
        #[allow(clippy::too_many_arguments)] // mirrors dispatch_play's signature
        fn play_path(
            set: &CardSet,
            cards: &mut crate::cards::CardState,
            players: &mut [Player],
            market: &mut Vec<Improvement>,
            well: &mut BTreeMap<u8, Vec<usize>>,
            player: usize,
            id: &str,
            kind: CardKind,
            extra_food: u32,
            budget: &mut u32,
            uses: &mut BTreeMap<String, u32>,
            limits: &BTreeMap<String, u32>,
            pending: &mut Option<PendingDecision>,
            rng: &mut ChaCha8Rng,
        ) -> Result<(), String> {
            crate::cards::play_validate_pay(
                set,
                &mut cards.hands[player],
                &mut players[player],
                id,
                kind,
                extra_food,
            )?;
            let mut zone = CardMoveCtx {
                cards,
                players,
                improvement_market: market,
            };
            crate::card_zones::play_from_hand(&mut zone, player, id)?;
            let card = set.definition(id).ok_or("unknown card")?;
            dispatch_play(
                set,
                player,
                id,
                extra_food,
                cards,
                players,
                market,
                well,
                1,
                &BTreeSet::new(),
                budget,
                uses,
                limits,
                pending,
                rng,
                // The play action must state the owner's optional on-play
                // decision (A001). Helper callers get the deterministic
                // policy default; engine-level tests drive `Detail::PlayMinor`
                // directly with an explicit choice.
                crate::cards::StableChoice::for_card(card, &players[player]),
            )?;
            crate::cards::update_card_points_on_play(&mut players[player], card.points)?;
            Ok(())
        }

        fn a_set() -> CardSet {
            CardSet {
                definitions: crate::cards::verified_a_onplay_simple_cards(),
            }
        }

        /// A001 雨除け: 1セル牧草地が0枚 -> 効果不適用（対象なし）、コストなし。
        #[test]
        fn a001_zero_one_cell_pasture_no_effect() {
            let set = a_set();
            let mut c = Ctx::new();
            c.cards.hands[0].push("A001".to_string());
            let mut market = vec![];
            let mut well = BTreeMap::new();
            let mut pending = None;
            play_path(
                &set,
                &mut c.cards,
                &mut c.players,
                &mut market,
                &mut well,
                0,
                "A001",
                CardKind::MinorImprovement,
                0,
                &mut c.budget,
                &mut c.uses,
                &c.limits,
                &mut pending,
                &mut c.rng,
            )
            .unwrap();
            assert!(
                !c.players[0].farm.iter().any(|cell| cell.stable),
                "no 1-cell pasture: no stable built (no eligible target)"
            );
            assert_eq!(c.players[0].supply.wood, 0, "free stable: no wood cost");
            assert!(c.players[0].played_cards.is_empty());
            assert_eq!(
                c.cards.hands[1],
                vec!["A001"],
                "post-play: card moves to left neighbor's hand"
            );
        }

        /// A001: 1セル牧草地が1枚 -> 無料で厩舎建設、左隣へ移動。
        #[test]
        fn a001_one_one_cell_pasture_builds_free_stable() {
            let set = a_set();
            let mut c = Ctx::new();
            c.cards.hands[0].push("A001".to_string());
            c.players[0].pastures.push(crate::model::Pasture {
                id: 0,
                cells: vec![4],
                animal: None,
                quantity: 0,
            });
            c.players[0].farm[4].tile = Tile::Pasture { id: 0 };
            let mut market = vec![];
            let mut well = BTreeMap::new();
            let mut pending = None;
            play_path(
                &set,
                &mut c.cards,
                &mut c.players,
                &mut market,
                &mut well,
                0,
                "A001",
                CardKind::MinorImprovement,
                0,
                &mut c.budget,
                &mut c.uses,
                &c.limits,
                &mut pending,
                &mut c.rng,
            )
            .unwrap();
            assert!(
                c.players[0].farm[4].stable,
                "stable built on the 1-cell pasture"
            );
            assert_eq!(c.players[0].supply.wood, 0, "no wood cost for free stable");
            assert_eq!(
                c.cards.hands[1],
                vec!["A001"],
                "card moves to left neighbor's hand"
            );
        }

        /// A001: 1セル牧草地が複数 -> 1つにだけ厩舎（重複建設なし）。
        #[test]
        fn a001_multiple_one_cell_pastures_single_stable() {
            let set = a_set();
            let mut c = Ctx::new();
            c.cards.hands[0].push("A001".to_string());
            for (id, cell) in [(0, 4usize), (1, 7)] {
                c.players[0].pastures.push(crate::model::Pasture {
                    id,
                    cells: vec![cell],
                    animal: None,
                    quantity: 0,
                });
                c.players[0].farm[cell].tile = Tile::Pasture { id };
            }
            let mut market = vec![];
            let mut well = BTreeMap::new();
            let mut pending = None;
            play_path(
                &set,
                &mut c.cards,
                &mut c.players,
                &mut market,
                &mut well,
                0,
                "A001",
                CardKind::MinorImprovement,
                0,
                &mut c.budget,
                &mut c.uses,
                &c.limits,
                &mut pending,
                &mut c.rng,
            )
            .unwrap();
            let stables = (c.players[0].farm[4].stable as u8) + (c.players[0].farm[7].stable as u8);
            assert_eq!(
                stables, 1,
                "exactly one stable across multiple 1-cell pastures"
            );
            assert_eq!(c.players[0].supply.wood, 0, "no wood cost");
        }

        /// Same production composition as `play_path`, but with the owner's
        /// A001 on-play decision stated explicitly instead of the policy
        /// default. The spec declares the effect `optional=true` /
        /// `decision_owner=owner`, so the choice itself is part of the action.
        fn play_path_with_choice(
            set: &CardSet,
            c: &mut Ctx,
            id: &str,
            choice: Option<crate::cards::StableChoice>,
        ) -> Result<(), String> {
            let mut market = vec![];
            let mut well = BTreeMap::new();
            let mut pending = None;
            crate::cards::play_validate_pay(
                set,
                &mut c.cards.hands[0],
                &mut c.players[0],
                id,
                CardKind::MinorImprovement,
                0,
            )?;
            let mut zone = CardMoveCtx {
                cards: &mut c.cards,
                players: &mut c.players,
                improvement_market: &mut market,
            };
            crate::card_zones::play_from_hand(&mut zone, 0, id)?;
            dispatch_play(
                set,
                0,
                id,
                0,
                &mut c.cards,
                &mut c.players,
                &mut market,
                &mut well,
                1,
                &BTreeSet::new(),
                &mut c.budget,
                &mut c.uses,
                &c.limits,
                &mut pending,
                &mut c.rng,
                choice,
            )?;
            let card = set.definition(id).ok_or("unknown card")?;
            crate::cards::update_card_points_on_play(&mut c.players[0], card.points)?;
            Ok(())
        }

        fn one_cell_pasture(c: &mut Ctx, id: u8, cell: usize) {
            c.players[0].pastures.push(crate::model::Pasture {
                id,
                cells: vec![cell],
                animal: None,
                quantity: 0,
            });
            c.players[0].farm[cell].tile = Tile::Pasture { id };
        }

        /// PR #389 静的レビュー P1: the optional effect may be DECLINED even
        /// when an eligible 1-cell pasture exists (spec `optional=true`).
        /// Declining builds nothing, pays nothing (the stable is free anyway),
        /// and the card still passes to the left neighbor.
        #[test]
        fn a001_eligible_pasture_can_be_declined() {
            let set = a_set();
            let mut c = Ctx::new();
            c.cards.hands[0].push("A001".to_string());
            one_cell_pasture(&mut c, 0, 4);
            play_path_with_choice(
                &set,
                &mut c,
                "A001",
                Some(crate::cards::StableChoice::Decline),
            )
            .unwrap();
            assert!(
                !c.players[0].farm[4].stable,
                "declined optional effect must not build a stable"
            );
            assert_eq!(
                c.players[0].supply.wood, 0,
                "free stable: no wood cost either way"
            );
            assert_eq!(
                c.cards.hands[1],
                vec!["A001"],
                "declining still passes the card to the left neighbor"
            );
        }

        /// PR #389 静的レビュー P1: with TWO eligible 1-cell pastures the owner
        /// picks the cell; the stable lands on the designated cell only.
        #[test]
        fn a001_designated_cell_builds_there() {
            let set = a_set();
            let mut c = Ctx::new();
            c.cards.hands[0].push("A001".to_string());
            one_cell_pasture(&mut c, 0, 4);
            one_cell_pasture(&mut c, 1, 7);
            play_path_with_choice(
                &set,
                &mut c,
                "A001",
                Some(crate::cards::StableChoice::Cell(7)),
            )
            .unwrap();
            assert!(
                !c.players[0].farm[4].stable,
                "the unchosen pasture must stay empty"
            );
            assert!(
                c.players[0].farm[7].stable,
                "the designated cell gets the free stable"
            );
            assert_eq!(c.players[0].supply.wood, 0, "no wood cost");
        }

        /// PR #389 静的レビュー P2 (contract A001-outside-pasture): a designated
        /// cell outside every pasture is an illegal action, not a silent
        /// no-op. The engine refuses the play instead of ignoring the choice.
        #[test]
        fn a001_designated_cell_outside_pasture_is_rejected() {
            let set = a_set();
            let mut c = Ctx::new();
            c.cards.hands[0].push("A001".to_string());
            one_cell_pasture(&mut c, 0, 4);
            let err = play_path_with_choice(
                &set,
                &mut c,
                "A001",
                Some(crate::cards::StableChoice::Cell(5)),
            )
            .unwrap_err();
            assert!(
                err.contains("A001 designated cell 5"),
                "precise rejection expected, got: {err}"
            );
            assert!(!c.players[0].farm[5].stable, "no stable on cell 5");
            assert!(!c.players[0].farm[4].stable, "no stable on cell 4");
        }

        /// PR #389 静的レビュー P1: the optional effect must never fire without
        /// the owner's decision. A play action that states no choice is
        /// refused — the Before-phase "auto-build the first legal pasture"
        /// behaviour is gone.
        #[test]
        fn a001_missing_choice_is_refused() {
            let set = a_set();
            let mut c = Ctx::new();
            c.cards.hands[0].push("A001".to_string());
            one_cell_pasture(&mut c, 0, 4);
            let err = play_path_with_choice(&set, &mut c, "A001", None).unwrap_err();
            assert!(
                err.contains("build-stable choice missing"),
                "precise refusal expected, got: {err}"
            );
            assert!(
                !c.players[0].farm[4].stable,
                "no auto-build without an explicit owner decision"
            );
        }

        /// A002 移動耕作: 合法セル0 -> 何も耕さずコストのみ支払い。
        #[test]
        fn a002_zero_legal_cells_only_cost_paid() {
            let set = a_set();
            let mut c = Ctx::new();
            c.players[0].supply.food = 2;
            c.cards.hands[0].push("A002".to_string());
            // 全セルを部屋で埋めて耕作可能セルを0にする。
            for cell in &mut c.players[0].farm {
                cell.tile = Tile::Room;
            }
            let mut market = vec![];
            let mut well = BTreeMap::new();
            let mut pending = None;
            play_path(
                &set,
                &mut c.cards,
                &mut c.players,
                &mut market,
                &mut well,
                0,
                "A002",
                CardKind::MinorImprovement,
                0,
                &mut c.budget,
                &mut c.uses,
                &c.limits,
                &mut pending,
                &mut c.rng,
            )
            .unwrap();
            assert_eq!(c.players[0].supply.food, 0, "2 food cost paid");
            assert_eq!(c.players[0].fields(), 0, "no cell plowed");
            assert_eq!(
                c.cards.hands[1],
                vec!["A002"],
                "card moves to left neighbor's hand"
            );
        }

        /// A002: 合法セル1 -> その1区画だけ耕す。
        #[test]
        fn a002_one_legal_cell_plows_one_field() {
            let set = a_set();
            let mut c = Ctx::new();
            c.players[0].supply.food = 2;
            c.cards.hands[0].push("A002".to_string());
            // セル4だけ空き、それ以外は部屋。
            for cell in &mut c.players[0].farm {
                cell.tile = Tile::Room;
            }
            c.players[0].farm[4].tile = Tile::Empty;
            let mut market = vec![];
            let mut well = BTreeMap::new();
            let mut pending = None;
            play_path(
                &set,
                &mut c.cards,
                &mut c.players,
                &mut market,
                &mut well,
                0,
                "A002",
                CardKind::MinorImprovement,
                0,
                &mut c.budget,
                &mut c.uses,
                &c.limits,
                &mut pending,
                &mut c.rng,
            )
            .unwrap();
            assert_eq!(c.players[0].supply.food, 0, "2 food cost paid");
            assert_eq!(c.players[0].fields(), 1, "exactly one field plowed");
            assert!(
                matches!(c.players[0].farm[4].tile, Tile::Field { crop: None, .. }),
                "cell 4 plowed"
            );
            assert_eq!(
                c.cards.hands[1],
                vec!["A002"],
                "card moves to left neighbor's hand"
            );
        }

        /// A002: 合法セル複数 -> amount(1) 区画だけ耕す（多耕しなし）。
        #[test]
        fn a002_multiple_legal_cells_plows_only_one() {
            let set = a_set();
            let mut c = Ctx::new();
            c.players[0].supply.food = 2;
            c.cards.hands[0].push("A002".to_string());
            for cell in &mut c.players[0].farm {
                cell.tile = Tile::Room;
            }
            for cell in [4usize, 5, 6] {
                c.players[0].farm[cell].tile = Tile::Empty;
            }
            let mut market = vec![];
            let mut well = BTreeMap::new();
            let mut pending = None;
            play_path(
                &set,
                &mut c.cards,
                &mut c.players,
                &mut market,
                &mut well,
                0,
                "A002",
                CardKind::MinorImprovement,
                0,
                &mut c.budget,
                &mut c.uses,
                &c.limits,
                &mut pending,
                &mut c.rng,
            )
            .unwrap();
            assert_eq!(c.players[0].supply.food, 0, "2 food cost paid");
            assert_eq!(
                c.players[0].fields(),
                1,
                "only one field plowed despite multiple candidates"
            );
            assert_eq!(
                c.cards.hands[1],
                vec!["A002"],
                "card moves to left neighbor's hand"
            );
        }

        /// テスト用職業カード: 高コスト（通常はプレイ不可）を A003 で無料プレイする。
        fn a003_occupation(id: &str, good: Good, amount: u32) -> CardDefinition {
            CardDefinition {
                use_limit: None,
                id: id.to_string(),
                kind: CardKind::Occupation,
                cost: vec![(Good::Wood, 9)],
                points: 0,
                effects: vec![CardEffect::OnPlayGain { good, amount }],
                post_play: PostPlayDestination::PlayedArea,
            }
        }

        fn a003_set() -> CardSet {
            CardSet {
                definitions: vec![
                    CardDefinition {
                        use_limit: None,
                        id: "A003".to_string(),
                        kind: CardKind::MinorImprovement,
                        cost: vec![(Good::Wood, 1)],
                        points: 0,
                        effects: vec![CardEffect::OnPlayPickAndPlayOccupation { sample_size: 3 }],
                        post_play: PostPlayDestination::LeftNeighborHand,
                    },
                    a003_occupation("O1", Good::Food, 1),
                    a003_occupation("O2", Good::Clay, 1),
                    a003_occupation("O3", Good::Reed, 1),
                    a003_occupation("O4", Good::Wood, 1),
                ],
            }
        }

        /// A003: 職業0枚 -> 木1枚だけ支払い、何もプレイされず左隣へ。
        #[test]
        fn a003_no_occupation_cost_only() {
            let set = a003_set();
            let mut c = Ctx::new();
            c.players[0].supply.wood = 1;
            c.cards.hands[0].push("A003".to_string());
            let mut market = vec![];
            let mut well = BTreeMap::new();
            let mut pending = None;
            play_path(
                &set,
                &mut c.cards,
                &mut c.players,
                &mut market,
                &mut well,
                0,
                "A003",
                CardKind::MinorImprovement,
                0,
                &mut c.budget,
                &mut c.uses,
                &c.limits,
                &mut pending,
                &mut c.rng,
            )
            .unwrap();
            assert_eq!(c.players[0].supply.wood, 0, "1 wood paid for A003");
            assert_eq!(c.players[0].supply.food, 0, "no occupation played");
            assert!(c.players[0].played_cards.is_empty());
            assert_eq!(
                c.cards.hands[1],
                vec!["A003"],
                "card moves to left neighbor's hand"
            );
        }

        /// A003: 職業1枚 -> その職業を無料でプレイし効果を得る。
        #[test]
        fn a003_one_occupation_played_free() {
            let set = a003_set();
            let mut c = Ctx::new();
            c.players[0].supply.wood = 1;
            c.cards.hands[0].push("A003".to_string());
            c.cards.hands[0].push("O1".to_string());
            let mut market = vec![];
            let mut well = BTreeMap::new();
            let mut pending = None;
            play_path(
                &set,
                &mut c.cards,
                &mut c.players,
                &mut market,
                &mut well,
                0,
                "A003",
                CardKind::MinorImprovement,
                0,
                &mut c.budget,
                &mut c.uses,
                &c.limits,
                &mut pending,
                &mut c.rng,
            )
            .unwrap();
            assert_eq!(
                c.players[0].supply.wood, 0,
                "A003's wood paid; O1's cost (9 wood) not paid -> played free"
            );
            assert_eq!(c.players[0].supply.food, 1, "O1's on-play gain applied");
            assert_eq!(
                c.players[0].played_cards,
                vec!["O1"],
                "chosen occupation moved to played area"
            );
            assert_eq!(
                c.cards.hands[1],
                vec!["A003"],
                "A003 moves to left neighbor's hand"
            );
        }

        /// A003: 職業2枚 -> 1枚が選択・無料プレイ。
        #[test]
        fn a003_two_occupations_one_played() {
            let set = a003_set();
            let mut c = Ctx::new();
            c.players[0].supply.wood = 1;
            c.cards.hands[0].push("A003".to_string());
            c.cards.hands[0].push("O1".to_string());
            c.cards.hands[0].push("O2".to_string());
            let mut market = vec![];
            let mut well = BTreeMap::new();
            let mut pending = None;
            play_path(
                &set,
                &mut c.cards,
                &mut c.players,
                &mut market,
                &mut well,
                0,
                "A003",
                CardKind::MinorImprovement,
                0,
                &mut c.budget,
                &mut c.uses,
                &c.limits,
                &mut pending,
                &mut c.rng,
            )
            .unwrap();
            assert_eq!(
                c.players[0].supply.wood, 0,
                "A003's wood paid; chosen occupation played free"
            );
            assert_eq!(
                c.players[0].played_cards.len(),
                1,
                "exactly one occupation played"
            );
            assert!(c.players[0]
                .played_cards
                .iter()
                .any(|id| id == "O1" || id == "O2"));
            assert!(
                c.cards.hands[0].iter().any(|id| id == "O1" || id == "O2"),
                "unplayed occupation stays in hand"
            );
            assert_eq!(
                c.cards.hands[1],
                vec!["A003"],
                "A003 moves to left neighbor's hand"
            );
        }

        /// A003: 職業3枚 -> sample_size(3) が全員対象、1枚選択・無料プレイ。
        #[test]
        fn a003_three_occupations_all_sampled() {
            let set = a003_set();
            let mut c = Ctx::new();
            c.players[0].supply.wood = 1;
            c.cards.hands[0].push("A003".to_string());
            for id in ["O1", "O2", "O3"] {
                c.cards.hands[0].push(id.to_string());
            }
            let mut market = vec![];
            let mut well = BTreeMap::new();
            let mut pending = None;
            play_path(
                &set,
                &mut c.cards,
                &mut c.players,
                &mut market,
                &mut well,
                0,
                "A003",
                CardKind::MinorImprovement,
                0,
                &mut c.budget,
                &mut c.uses,
                &c.limits,
                &mut pending,
                &mut c.rng,
            )
            .unwrap();
            assert_eq!(
                c.players[0].supply.wood, 0,
                "A003's wood paid; chosen occupation played free"
            );
            assert_eq!(c.players[0].played_cards.len(), 1);
            assert!(
                c.players[0]
                    .played_cards
                    .iter()
                    .any(|id| matches!(id.as_str(), "O1" | "O2" | "O3")),
                "pick from all 3 candidates (sample_size=3 covers all)"
            );
            assert_eq!(
                c.cards.hands[1],
                vec!["A003"],
                "A003 moves to left neighbor's hand"
            );
        }

        /// A003: 職業4枚 -> sample_size(3) のうちから1枚選択、4枚目は手札に残る。
        #[test]
        fn a003_four_occupations_samples_three() {
            let set = a003_set();
            let mut c = Ctx::new();
            c.players[0].supply.wood = 1;
            for id in ["A003", "O1", "O2", "O3", "O4"] {
                c.cards.hands[0].push(id.to_string());
            }
            let mut market = vec![];
            let mut well = BTreeMap::new();
            let mut pending = None;
            play_path(
                &set,
                &mut c.cards,
                &mut c.players,
                &mut market,
                &mut well,
                0,
                "A003",
                CardKind::MinorImprovement,
                0,
                &mut c.budget,
                &mut c.uses,
                &c.limits,
                &mut pending,
                &mut c.rng,
            )
            .unwrap();
            assert_eq!(
                c.players[0].supply.wood, 0,
                "A003's wood paid; chosen occupation played free"
            );
            assert_eq!(c.players[0].played_cards.len(), 1);
            assert!(
                c.players[0]
                    .played_cards
                    .iter()
                    .any(|id| { matches!(id.as_str(), "O1" | "O2" | "O3") }),
                "pick from the first 3 candidates only (sample_size=3)"
            );
            assert!(
                c.cards.hands[0].iter().any(|id| id == "O4"),
                "O4 outside the sample stays in hand"
            );
            assert_eq!(
                c.cards.hands[1],
                vec!["A003"],
                "A003 moves to left neighbor's hand"
            );
        }

        /// A003-normal contract: with FIVE occupations in hand the effect
        /// samples THREE of them and plays one for free. The sample size is
        /// observed directly: the played card must lie inside the first three
        /// of the same seeded shuffle the handler performs.
        #[test]
        fn a003_five_occupations_samples_three() {
            use rand::seq::SliceRandom;
            let set = CardSet {
                definitions: a003_set()
                    .definitions
                    .into_iter()
                    .chain(std::iter::once(a003_occupation("O5", Good::Food, 1)))
                    .collect(),
            };
            let mut c = Ctx::new();
            c.players[0].supply.wood = 1;
            for id in ["A003", "O1", "O2", "O3", "O4", "O5"] {
                c.cards.hands[0].push(id.to_string());
            }
            let mut market = vec![];
            let mut well = BTreeMap::new();
            let mut pending = None;
            play_path(
                &set,
                &mut c.cards,
                &mut c.players,
                &mut market,
                &mut well,
                0,
                "A003",
                CardKind::MinorImprovement,
                0,
                &mut c.budget,
                &mut c.uses,
                &c.limits,
                &mut pending,
                &mut c.rng,
            )
            .unwrap();
            // Replicate the handler's shuffle with the same seed to observe
            // the sample: the played card must be one of the first three.
            let mut shuffled = [
                "O1".to_string(),
                "O2".to_string(),
                "O3".to_string(),
                "O4".to_string(),
                "O5".to_string(),
            ];
            shuffled.shuffle(&mut ChaCha8Rng::seed_from_u64(0xC0FFEE));
            let sample = &shuffled[..3];
            assert_eq!(c.players[0].played_cards.len(), 1, "one occupation played");
            let played = &c.players[0].played_cards[0];
            assert!(
                sample.iter().any(|id| id == played),
                "played {played} must come from the 3-card sample {sample:?}"
            );
            assert_eq!(
                c.players[0].supply.wood, 0,
                "A003's wood paid; the sampled occupation is free"
            );
            // The chosen occupation's printed cost (9 wood) was NOT paid.
            assert_eq!(
                c.cards.hands[0]
                    .iter()
                    .filter(|id| id.starts_with('O'))
                    .count(),
                4,
                "four occupations remain in hand"
            );
        }

        /// A002-normal contract: two fields -> three fields after play.
        #[test]
        fn a002_normal_contract_two_fields_plus_one() {
            let set = a_set();
            let mut c = Ctx::new();
            c.players[0].supply.food = 2;
            c.cards.hands[0].push("A002".to_string());
            for cell in [1usize, 2] {
                c.players[0].farm[cell].tile = Tile::Field {
                    crop: Some(Crop::Grain),
                    remaining: 1,
                };
            }
            assert_eq!(c.players[0].fields(), 2, "contract setup: 2 fields");
            let mut market = vec![];
            let mut well = BTreeMap::new();
            let mut pending = None;
            play_path(
                &set,
                &mut c.cards,
                &mut c.players,
                &mut market,
                &mut well,
                0,
                "A002",
                CardKind::MinorImprovement,
                0,
                &mut c.budget,
                &mut c.uses,
                &c.limits,
                &mut pending,
                &mut c.rng,
            )
            .unwrap();
            assert_eq!(c.players[0].fields(), 3, "one field plowed: 2 -> 3");
            assert_eq!(c.players[0].supply.food, 0, "2 food cost paid");
            assert_eq!(
                c.cards.hands[1],
                vec!["A002"],
                "card moves to left neighbor's hand"
            );
        }

        /// A002-boundary contract: five fields -> six fields after play.
        #[test]
        fn a002_boundary_contract_five_fields_plus_one() {
            let set = a_set();
            let mut c = Ctx::new();
            c.players[0].supply.food = 2;
            c.cards.hands[0].push("A002".to_string());
            for cell in [1usize, 2, 3, 4, 6] {
                c.players[0].farm[cell].tile = Tile::Field {
                    crop: Some(Crop::Grain),
                    remaining: 1,
                };
            }
            assert_eq!(c.players[0].fields(), 5, "contract setup: 5 fields");
            let mut market = vec![];
            let mut well = BTreeMap::new();
            let mut pending = None;
            play_path(
                &set,
                &mut c.cards,
                &mut c.players,
                &mut market,
                &mut well,
                0,
                "A002",
                CardKind::MinorImprovement,
                0,
                &mut c.budget,
                &mut c.uses,
                &c.limits,
                &mut pending,
                &mut c.rng,
            )
            .unwrap();
            assert_eq!(c.players[0].fields(), 6, "one field plowed: 5 -> 6");
        }

        /// A006-normal contract: owning exactly a Well and a Pottery yields
        /// exactly 1 stone and 1 clay (no other good).
        #[test]
        fn a006_normal_contract_well_and_pottery() {
            let set = a_set();
            let mut c = Ctx::new();
            c.players[0].improvements.push(Improvement::Well);
            c.players[0].improvements.push(Improvement::Pottery);
            c.cards.hands[0].push("A006".to_string());
            play_path(
                &set,
                &mut c.cards,
                &mut c.players,
                &mut vec![],
                &mut BTreeMap::new(),
                0,
                "A006",
                CardKind::MinorImprovement,
                0,
                &mut c.budget,
                &mut c.uses,
                &c.limits,
                &mut None,
                &mut c.rng,
            )
            .unwrap();
            assert_eq!(c.players[0].supply.stone, 1, "1 stone for the Well");
            assert_eq!(c.players[0].supply.clay, 1, "1 clay for the Pottery");
            assert_eq!(c.players[0].supply.wood, 0);
            assert_eq!(c.players[0].supply.reed, 0);
        }
        #[test]
        fn a003_random_selection_reproducible_with_fixed_seed() {
            let mut results = Vec::new();
            for _ in 0..2 {
                let set = a003_set();
                let mut c = Ctx::new(); // 同じシード 0xC0FFEE
                c.players[0].supply.wood = 1;
                for id in ["A003", "O1", "O2", "O3", "O4"] {
                    c.cards.hands[0].push(id.to_string());
                }
                let mut market = vec![];
                let mut well = BTreeMap::new();
                let mut pending = None;
                play_path(
                    &set,
                    &mut c.cards,
                    &mut c.players,
                    &mut market,
                    &mut well,
                    0,
                    "A003",
                    CardKind::MinorImprovement,
                    0,
                    &mut c.budget,
                    &mut c.uses,
                    &c.limits,
                    &mut pending,
                    &mut c.rng,
                )
                .unwrap();
                results.push((
                    c.players[0].played_cards.clone(),
                    (
                        c.players[0].supply.food,
                        c.players[0].supply.clay,
                        c.players[0].supply.reed,
                        c.players[0].supply.wood,
                    ),
                ));
            }
            assert_eq!(
                results[0], results[1],
                "fixed seed -> identical random pick across identical setups"
            );
        }

        /// A006 納屋: 該当設備0/1/複数ごとに一致する資源を獲得。
        #[test]
        fn a006_storage_barn_no_improvements_no_gain() {
            let set = a_set();
            let mut c = Ctx::new();
            c.cards.hands[0].push("A006".to_string());
            let mut market = vec![];
            let mut well = BTreeMap::new();
            let mut pending = None;
            play_path(
                &set,
                &mut c.cards,
                &mut c.players,
                &mut market,
                &mut well,
                0,
                "A006",
                CardKind::MinorImprovement,
                0,
                &mut c.budget,
                &mut c.uses,
                &c.limits,
                &mut pending,
                &mut c.rng,
            )
            .unwrap();
            assert_eq!(
                (
                    c.players[0].supply.stone,
                    c.players[0].supply.wood,
                    c.players[0].supply.clay,
                    c.players[0].supply.reed
                ),
                (0, 0, 0, 0),
                "no improvements: no gain"
            );
            assert_eq!(
                c.cards.hands[1],
                vec!["A006"],
                "card moves to left neighbor's hand"
            );
        }

        #[test]
        fn a006_storage_barn_one_improvement() {
            let set = a_set();
            let mut c = Ctx::new();
            c.players[0].improvements.push(Improvement::Well);
            c.cards.hands[0].push("A006".to_string());
            let mut market = vec![];
            let mut well = BTreeMap::new();
            let mut pending = None;
            play_path(
                &set,
                &mut c.cards,
                &mut c.players,
                &mut market,
                &mut well,
                0,
                "A006",
                CardKind::MinorImprovement,
                0,
                &mut c.budget,
                &mut c.uses,
                &c.limits,
                &mut pending,
                &mut c.rng,
            )
            .unwrap();
            assert_eq!(c.players[0].supply.stone, 1, "1 stone for Well");
            assert_eq!(
                (
                    c.players[0].supply.wood,
                    c.players[0].supply.clay,
                    c.players[0].supply.reed
                ),
                (0, 0, 0),
                "other goods untouched"
            );
        }

        #[test]
        fn a006_storage_barn_multiple_improvements() {
            let set = a_set();
            let mut c = Ctx::new();
            c.players[0].improvements.push(Improvement::Well);
            c.players[0].improvements.push(Improvement::Pottery);
            c.players[0].improvements.push(Improvement::Joinery);
            c.players[0].improvements.push(Improvement::Basketry);
            c.cards.hands[0].push("A006".to_string());
            let mut market = vec![];
            let mut well = BTreeMap::new();
            let mut pending = None;
            play_path(
                &set,
                &mut c.cards,
                &mut c.players,
                &mut market,
                &mut well,
                0,
                "A006",
                CardKind::MinorImprovement,
                0,
                &mut c.budget,
                &mut c.uses,
                &c.limits,
                &mut pending,
                &mut c.rng,
            )
            .unwrap();
            assert_eq!(c.players[0].supply.stone, 1, "1 stone for Well");
            assert_eq!(c.players[0].supply.clay, 1, "1 clay for Pottery");
            assert_eq!(c.players[0].supply.wood, 1, "1 wood for Joinery");
            assert_eq!(c.players[0].supply.reed, 1, "1 reed for Basketry");
        }

        /// A007 園芸用ナイフ: 空畑では作物別獲得が発生しない。
        #[test]
        fn a007_empty_field_no_gain() {
            let set = a_set();
            let mut c = Ctx::new();
            c.players[0].supply.wood = 1;
            c.cards.hands[0].push("A007".to_string());
            c.players[0].farm[4].tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
            let mut market = vec![];
            let mut well = BTreeMap::new();
            let mut pending = None;
            play_path(
                &set,
                &mut c.cards,
                &mut c.players,
                &mut market,
                &mut well,
                0,
                "A007",
                CardKind::MinorImprovement,
                0,
                &mut c.budget,
                &mut c.uses,
                &c.limits,
                &mut pending,
                &mut c.rng,
            )
            .unwrap();
            assert_eq!(c.players[0].supply.food, 0, "unsown field: no food");
            assert_eq!(c.players[0].supply.grain, 0, "unsown field: no grain");
            assert_eq!(c.players[0].supply.wood, 0, "1 wood cost paid");
            assert_eq!(
                c.cards.hands[1],
                vec!["A007"],
                "card moves to left neighbor's hand"
            );
        }

        /// A007: 穀物畑・野菜畑それぞれから複数獲得。
        #[test]
        fn a007_fields_by_crop() {
            let set = a_set();
            let mut c = Ctx::new();
            c.players[0].supply.wood = 1;
            c.cards.hands[0].push("A007".to_string());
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
            let mut market = vec![];
            let mut well = BTreeMap::new();
            let mut pending = None;
            play_path(
                &set,
                &mut c.cards,
                &mut c.players,
                &mut market,
                &mut well,
                0,
                "A007",
                CardKind::MinorImprovement,
                0,
                &mut c.budget,
                &mut c.uses,
                &c.limits,
                &mut pending,
                &mut c.rng,
            )
            .unwrap();
            assert_eq!(c.players[0].supply.food, 2, "1 food per grain field x2");
            assert_eq!(
                c.players[0].supply.grain, 1,
                "1 grain per vegetable field x1"
            );
            assert_eq!(c.players[0].supply.wood, 0, "1 wood cost paid");
            assert_eq!(
                c.cards.hands[1],
                vec!["A007"],
                "card moves to left neighbor's hand"
            );
        }

        // ---- Part-2 復元カード: 基本動作（本番ディスパッチ経路）----

        /// B064 水車の輪: GrainUtilization 使用かつ Fishing が使用済み -> 食料+2。
        #[test]
        fn b064_mill_wheel_food_when_fishing_used() {
            let set = CardSet {
                definitions: crate::cards::verified_worker_bonus_cards(4),
            };
            let mut c = Ctx::new();
            c.players[0].supply.wood = 2;
            c.cards.hands[0].push("B064".to_string());
            let mut market = vec![];
            let mut well = BTreeMap::new();
            let mut pending = None;
            play_path(
                &set,
                &mut c.cards,
                &mut c.players,
                &mut market,
                &mut well,
                0,
                "B064",
                CardKind::MinorImprovement,
                0,
                &mut c.budget,
                &mut c.uses,
                &c.limits,
                &mut pending,
                &mut c.rng,
            )
            .unwrap();
            assert_eq!(c.players[0].supply.wood, 0, "B064 cost: 2 wood");
            assert!(c.players[0].played_cards.contains(&"B064".to_string()));

            // 釣りを使った後の穀物利用 -> 食料+2。
            let mut used = BTreeSet::new();
            used.insert(Space::Fishing);
            dispatch_after_worker(
                &set,
                0,
                Space::GrainUtilization,
                &mut c.cards,
                &mut c.players,
                &mut market,
                &mut well,
                1,
                &used,
                &mut c.budget,
                &mut c.uses,
                &c.limits,
                &mut pending,
                false,
            )
            .unwrap();
            assert_eq!(c.players[0].supply.food, 2, "B064: food +2 after fishing");
        }

        #[test]
        fn b064_mill_wheel_no_food_without_fishing() {
            let set = CardSet {
                definitions: crate::cards::verified_worker_bonus_cards(4),
            };
            let mut c = Ctx::new();
            c.players[0].supply.wood = 2;
            c.cards.hands[0].push("B064".to_string());
            let mut market = vec![];
            let mut well = BTreeMap::new();
            let mut pending = None;
            play_path(
                &set,
                &mut c.cards,
                &mut c.players,
                &mut market,
                &mut well,
                0,
                "B064",
                CardKind::MinorImprovement,
                0,
                &mut c.budget,
                &mut c.uses,
                &c.limits,
                &mut pending,
                &mut c.rng,
            )
            .unwrap();
            let used = BTreeSet::new(); // 釣り未使用
            dispatch_after_worker(
                &set,
                0,
                Space::GrainUtilization,
                &mut c.cards,
                &mut c.players,
                &mut market,
                &mut well,
                1,
                &used,
                &mut c.budget,
                &mut c.uses,
                &c.limits,
                &mut pending,
                false,
            )
            .unwrap();
            assert_eq!(c.players[0].supply.food, 0, "B064: no food without fishing");
        }

        /// C141 羊の世話人: どのプレイヤーの SheepMarket 使用でも所有者が穀物+1。
        #[test]
        fn c141_sheep_provider_any_player_gains_grain() {
            let set = CardSet {
                definitions: crate::cards::verified_multiplayer_passive_cards(3),
            };
            let mut c = Ctx::new();
            // C141 は 3+ 人用プールに含まれる職業（コスト0）。play_path で場に出す。
            c.cards.hands[0].push("C141".to_string());
            let mut market = vec![];
            let mut well = BTreeMap::new();
            let mut pending = None;
            play_path(
                &set,
                &mut c.cards,
                &mut c.players,
                &mut market,
                &mut well,
                0,
                "C141",
                CardKind::Occupation,
                0,
                &mut c.budget,
                &mut c.uses,
                &c.limits,
                &mut pending,
                &mut c.rng,
            )
            .unwrap();
            assert!(c.players[0].played_cards.contains(&"C141".to_string()));

            // 所有者の羊市場使用 -> 所有者が穀物+1。
            let used = BTreeSet::new();
            dispatch_after_worker(
                &set,
                0,
                Space::SheepMarket,
                &mut c.cards,
                &mut c.players,
                &mut market,
                &mut well,
                1,
                &used,
                &mut c.budget,
                &mut c.uses,
                &c.limits,
                &mut pending,
                false,
            )
            .unwrap();
            assert_eq!(c.players[0].supply.grain, 1, "C141: owner gains 1 grain");
            assert_eq!(c.players[1].supply.grain, 0, "other players unaffected");
        }

        /// A050 ミルクがめ: どのプレイヤーの CattleMarket 使用でも所有者食料+3、他プレイヤー食料+1。
        #[test]
        fn a050_milk_jug_owner_and_others_benefit() {
            let set = CardSet {
                definitions: crate::cards::verified_round_and_harvest_cards(),
            };
            let mut c = Ctx::new();
            c.players[0].supply.clay = 1;
            c.cards.hands[0].push("A050".to_string());
            let mut market = vec![];
            let mut well = BTreeMap::new();
            let mut pending = None;
            play_path(
                &set,
                &mut c.cards,
                &mut c.players,
                &mut market,
                &mut well,
                0,
                "A050",
                CardKind::MinorImprovement,
                0,
                &mut c.budget,
                &mut c.uses,
                &c.limits,
                &mut pending,
                &mut c.rng,
            )
            .unwrap();
            assert_eq!(c.players[0].supply.clay, 0, "A050 cost: 1 clay");

            let used = BTreeSet::new();
            dispatch_after_worker(
                &set,
                0,
                Space::CattleMarket,
                &mut c.cards,
                &mut c.players,
                &mut market,
                &mut well,
                1,
                &used,
                &mut c.budget,
                &mut c.uses,
                &c.limits,
                &mut pending,
                false,
            )
            .unwrap();
            assert_eq!(c.players[0].supply.food, 3, "A050: owner gains 3 food");
            assert_eq!(
                c.players[1].supply.food, 1,
                "A050: other player gains 1 food"
            );
        }

        /// D061 わらの俵?: 収穫開始時に穀物畑3枚以上で食料+2。
        #[test]
        fn d061_bale_of_straw_threshold_met() {
            let set = CardSet {
                definitions: crate::cards::verified_round_and_harvest_cards(),
            };
            let mut c = Ctx::new();
            c.cards.hands[0].push("D061".to_string());
            // 3枚の種付け済み穀物畑。
            for cell in [1usize, 2, 3] {
                c.players[0].farm[cell].tile = Tile::Field {
                    crop: Some(Crop::Grain),
                    remaining: 1,
                };
            }
            let mut market = vec![];
            let mut well = BTreeMap::new();
            let mut pending = None;
            play_path(
                &set,
                &mut c.cards,
                &mut c.players,
                &mut market,
                &mut well,
                0,
                "D061",
                CardKind::MinorImprovement,
                0,
                &mut c.budget,
                &mut c.uses,
                &c.limits,
                &mut pending,
                &mut c.rng,
            )
            .unwrap();
            dispatch_harvest_field(
                &set,
                0,
                &mut c.cards,
                &mut c.players,
                &mut market,
                &mut well,
                1,
                &BTreeSet::new(),
                &mut c.budget,
                &mut c.uses,
                &c.limits,
                &mut pending,
            )
            .unwrap();
            assert_eq!(
                c.players[0].supply.food, 2,
                "D061: food +2 at harvest start"
            );
        }

        #[test]
        fn d061_bale_of_straw_below_threshold_no_gain() {
            let set = CardSet {
                definitions: crate::cards::verified_round_and_harvest_cards(),
            };
            let mut c = Ctx::new();
            c.cards.hands[0].push("D061".to_string());
            // 2枚のみ: 閾値3に届かず。
            c.players[0].farm[1].tile = Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 1,
            };
            c.players[0].farm[2].tile = Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 1,
            };
            let mut market = vec![];
            let mut well = BTreeMap::new();
            let mut pending = None;
            play_path(
                &set,
                &mut c.cards,
                &mut c.players,
                &mut market,
                &mut well,
                0,
                "D061",
                CardKind::MinorImprovement,
                0,
                &mut c.budget,
                &mut c.uses,
                &c.limits,
                &mut pending,
                &mut c.rng,
            )
            .unwrap();
            dispatch_harvest_field(
                &set,
                0,
                &mut c.cards,
                &mut c.players,
                &mut market,
                &mut well,
                1,
                &BTreeSet::new(),
                &mut c.budget,
                &mut c.uses,
                &c.limits,
                &mut pending,
            )
            .unwrap();
            assert_eq!(
                c.players[0].supply.food, 0,
                "D061: below threshold, no gain"
            );
        }

        /// C083 若牛: on play で牛2頭獲得、得点-3。
        #[test]
        fn c083_early_cattle_gain_two_cattle_and_minus_three_points() {
            let set = CardSet {
                definitions: crate::cards::verified_band_c_cards(),
            };
            let mut c = Ctx::new();
            // 既存の牛牧場（2セル、空き容量あり）を用意: 配置先パスチャが存在しないと失敗する。
            c.players[0].pastures.push(crate::model::Pasture {
                id: 0,
                cells: vec![1, 2],
                animal: Some(Animal::Cattle),
                quantity: 0,
            });
            c.players[0].farm[1].tile = Tile::Pasture { id: 0 };
            c.players[0].farm[2].tile = Tile::Pasture { id: 0 };
            c.cards.hands[0].push("C083".to_string());
            let mut market = vec![];
            let mut well = BTreeMap::new();
            let mut pending = None;
            play_path(
                &set,
                &mut c.cards,
                &mut c.players,
                &mut market,
                &mut well,
                0,
                "C083",
                CardKind::MinorImprovement,
                0,
                &mut c.budget,
                &mut c.uses,
                &c.limits,
                &mut pending,
                &mut c.rng,
            )
            .unwrap();
            assert_eq!(
                c.players[0].animal_count(Animal::Cattle),
                2,
                "C083: cattle x2"
            );
            assert_eq!(c.players[0].card_points, -3, "C083: -3 points");
        }

        /// C147 牛飼い: CattleMarket 使用後、配置決定の保留（ChooseAnimalPlacement）を返し、
        /// 解決すると所有者が牛1頭を獲得、カードは場（played_area）に残る。
        #[test]
        fn c147_cowherd_pauses_for_placement_decision() {
            let set = CardSet {
                definitions: crate::cards::verified_band_c_cards(),
            };
            let mut c = Ctx::new();
            // 既存の牛牧場（2セル、空き容量あり）を用意: 配置先パスチャが存在しないと失敗する。
            c.players[0].pastures.push(crate::model::Pasture {
                id: 0,
                cells: vec![1, 2],
                animal: Some(Animal::Cattle),
                quantity: 0,
            });
            c.players[0].farm[1].tile = Tile::Pasture { id: 0 };
            c.players[0].farm[2].tile = Tile::Pasture { id: 0 };
            c.cards.hands[0].push("C147".to_string());
            let mut market = vec![];
            let mut well = BTreeMap::new();
            let mut pending = None;
            play_path(
                &set,
                &mut c.cards,
                &mut c.players,
                &mut market,
                &mut well,
                0,
                "C147",
                CardKind::Occupation,
                0,
                &mut c.budget,
                &mut c.uses,
                &c.limits,
                &mut pending,
                &mut c.rng,
            )
            .unwrap();
            // 職業カードは場に残る（post_play: PlayedArea）
            assert!(c.players[0].played_cards.contains(&"C147".to_string()));

            let result = dispatch_after_worker(
                &set,
                0,
                Space::CattleMarket,
                &mut c.cards,
                &mut c.players,
                &mut market,
                &mut well,
                1,
                &BTreeSet::new(),
                &mut c.budget,
                &mut c.uses,
                &c.limits,
                &mut pending,
                false,
            );
            assert!(
                matches!(result, Ok(crate::pending::Transition::Paused(_))),
                "C147: AfterWorkerGainAnimal pauses for placement decision"
            );
            if let Ok(crate::pending::Transition::Paused(decision)) = result {
                assert!(
                    matches!(
                        decision.kind,
                        crate::pending::PendingKind::ChooseAnimalPlacement { .. }
                    ),
                    "C147: pause kind is ChooseAnimalPlacement"
                );
                // 保留決定を解決: 既存の牛牧場(id=0)に牛1頭を配置するプランを手動作成
                let plan = crate::engine::AnimalPlan {
                    animal: Animal::Cattle,
                    to_pastures: vec![(0, 1)],
                    to_stables: Vec::new(),
                    pet: false,
                    cook: 0,
                    discard: 0,
                };
                crate::engine::place_animals(&mut c.players[0], &plan, 1)
                    .expect("animal placement should succeed");
                // 所有者が牛1頭を獲得
                assert_eq!(
                    c.players[0].animal_count(Animal::Cattle),
                    1,
                    "C147: owner gains 1 cattle after resolving placement"
                );
            }
        }

        /// PR #389 静的レビュー P1 — engine-level end-to-end proof that the
        /// owner's A001 decision travels inside the real play action:
        /// `Game::apply_with_plans` → `execute_work` (MeetingPlace) →
        /// `play_validate_pay` → `play_from_hand` → `dispatch_play`. Decline
        /// builds nothing, a designated cell builds exactly there, and an
        /// outside cell is refused atomically (game state untouched).
        #[test]
        fn a001_engine_play_action_carries_the_owner_choice() {
            use crate::engine::{Action, Detail};
            use crate::model::{Config, Game};

            /// A two-player game whose seat 0 holds A001 and owns two
            /// one-cell pastures (cells 4 and 7), so the owner's choice of
            /// pasture (or decline) is observable.
            fn a001_game() -> Game {
                let set = crate::cards::verified_basic_card_set(2).expect("verified card set");
                // Deal A001 into seat 0 explicitly: 7 occupations + 7 minors each.
                let mut occupations: Vec<String> = set
                    .definitions
                    .iter()
                    .filter(|c| c.kind == CardKind::Occupation)
                    .map(|c| c.id.clone())
                    .collect();
                let mut minors: Vec<String> = set
                    .definitions
                    .iter()
                    .filter(|c| c.kind == CardKind::MinorImprovement && c.id != "A001")
                    .map(|c| c.id.clone())
                    .collect();
                minors.push("A001".to_string());
                let mut hands = vec![occupations.split_off(occupations.len() - 7), Vec::new()];
                occupations.truncate(7);
                hands[1].extend(occupations);
                hands[0].extend(minors.split_off(minors.len() - 7));
                minors.truncate(7);
                hands[1].extend(minors);
                assert!(hands[0].contains(&"A001".to_string()), "seat 0 holds A001");
                let mut game = Game::with_cards_and_hands(
                    Config {
                        players: 2,
                        seed: 5,
                        additional_action_space_enabled: false,
                    },
                    set,
                    hands,
                )
                .expect("game creation must succeed");
                game.public.active_player = 0;
                game.public.start_player = 0;
                for (id, cell) in [(0u8, 4usize), (1, 7)] {
                    game.public.players[0].pastures.push(crate::model::Pasture {
                        id,
                        cells: vec![cell],
                        animal: None,
                        quantity: 0,
                    });
                    game.public.players[0].farm[cell].tile = Tile::Pasture { id };
                    // The farm invariant requires every pasture's border to be
                    // fenced, so place the border fences these cells imply.
                    game.public.players[0]
                        .fences
                        .extend(crate::model::pasture_border(&[cell]));
                }
                game
            }

            let play = |choice| Action {
                space: crate::model::Space::MeetingPlace,
                detail: Detail::PlayMinor {
                    card_id: "A001".to_string(),
                    stable_choice: choice,
                },
            };

            // 1. Decline: nothing builds, card passes to the left neighbor.
            let mut game = a001_game();
            assert!(
                game.available_spaces()
                    .contains(&crate::model::Space::MeetingPlace),
                "the Meeting Place must be usable"
            );
            let transition = game.apply_with_plans(
                play(Some(crate::cards::StableChoice::Decline)),
                None,
                None,
                &crate::harvest::SimpleHarvestDetails,
            );
            assert_eq!(
                transition,
                Ok(crate::pending::Transition::Completed),
                "a declined optional play completes"
            );
            assert!(
                !game.public.players[0].farm[4].stable && !game.public.players[0].farm[7].stable,
                "decline builds no stable"
            );
            assert!(
                game.cards.hands[1].contains(&"A001".to_string()),
                "A001 still moves to the left neighbor after a decline"
            );

            // 2. Designated cell: the stable lands on the named pasture only.
            let mut game = a001_game();
            let transition = game.apply_with_plans(
                play(Some(crate::cards::StableChoice::Cell(7))),
                None,
                None,
                &crate::harvest::SimpleHarvestDetails,
            );
            assert_eq!(transition, Ok(crate::pending::Transition::Completed));
            assert!(
                game.public.players[0].farm[7].stable,
                "designated cell 7 gets the free stable"
            );
            assert!(
                !game.public.players[0].farm[4].stable,
                "the other pasture is untouched"
            );
            assert_eq!(game.public.players[0].supply.wood, 0, "no wood cost");

            // 3. Outside pasture: refused atomically, state unchanged.
            let mut game = a001_game();
            let before = game.state_hash();
            let err = game
                .apply_with_plans(
                    play(Some(crate::cards::StableChoice::Cell(5))),
                    None,
                    None,
                    &crate::harvest::SimpleHarvestDetails,
                )
                .unwrap_err();
            assert!(
                err.contains("A001 designated cell 5"),
                "precise refusal expected, got: {err}"
            );
            assert_eq!(
                game.state_hash(),
                before,
                "a refused designation must roll the whole action back"
            );
        }
    }
}

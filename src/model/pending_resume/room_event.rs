//! Room-event-aware pending decision resolution and replay.
//! Extracted from `src/model/pending_resume.rs` with no behavior changes.

use super::super::*;

impl Game {
    fn validate_archway_c080_answers(&self, purchase: &PendingDecision) -> Result<(), String> {
        let PendingKind::SpendResource {
            source_card,
            options,
            optional: true,
        } = &purchase.kind
        else {
            return Err("invalid Archway C080 quote".into());
        };
        if source_card != "C080" {
            return Err("invalid Archway C080 source".into());
        }
        for option_index in std::iter::once(None).chain((0..options.len()).map(Some)) {
            let answer = PendingResolution::SpendResource { option_index };
            purchase.validate_resolution(&answer)?;
            let mut test = self.clone();
            let before = test.clone();
            test.apply_pending_with_field_gains(purchase, &answer, &before)?;
            crate::returning_home::finish_archway_c080_child(&mut test, purchase)?;
        }
        Ok(())
    }

    fn stamp_archway_c080_child(
        &mut self,
        mut child: PendingDecision,
        manual_harvest: bool,
        cont: Box<crate::returning_home::ReturningHomeContinuation>,
    ) -> Result<Transition, String> {
        self.validate_archway_c080_answers(&child)?;
        child.id = self.next_decision_id;
        self.next_decision_id = child.id.checked_add(1).ok_or("decision ID overflow")?;
        child.state_hash_before = self.state_hash();
        child.context["archway_c080_child"] = serde_json::Value::Bool(true);
        child.context["archway_manual"] = serde_json::Value::Bool(manual_harvest);
        child.continuation = crate::pending::Continuation::ReturningHome(cont);
        self.pending = Some(child.clone());
        Ok(Transition::Paused(Box::new(child)))
    }

    pub(super) fn resume_pending_with_room_event(
        &mut self,
        resolution: PendingResolution,
        room_source: RoomEventSource<'_>,
    ) -> Result<Transition, String> {
        // A144 係争物取り扱い人: snapshot farm counts before the resume runs
        // so milestone claims settle on the final state below (see
        // `crate::a144_milestone`).
        let a144_before = crate::a144_milestone::snapshot(self);
        // Validate BEFORE touching the stored decision.
        let Some(pending) = self.pending.as_ref() else {
            return Err("no pending decision".into());
        };
        // Verify state hash integrity
        if pending.state_hash_before != self.state_hash() {
            return Err(
                "state hash mismatch: game state changed since decision was created".into(),
            );
        }
        // Validate resolution matches pending kind
        pending.validate_resolution(&resolution)?;
        if pending.context.get("archway_b128_resume").is_some()
            || (matches!(
                &pending.continuation,
                crate::pending::Continuation::ReturningHome(_)
            ) && matches!(&pending.kind,
                    PendingKind::Renovate { source_card, .. }
                    | PendingKind::RenovationPayment { source_card, .. }
                    if source_card == "B128"))
        {
            crate::returning_home::validate_archway_b128_quote(self, pending)?;
        }
        // Site validation for ChooseTriggerOrder (Dispatcher 2-axis rebuild):
        // Ensure ChooseTriggerOrder.site, PhaseTriggerData.site, and execution
        // context site all match. A mismatch indicates a corrupted/incompatible save.
        if let crate::pending::PendingKind::ChooseTriggerOrder {
            site: pending_site, ..
        } = &pending.kind
        {
            // Get site from trigger_data in context
            let trigger_data_site = pending
                .context
                .get("trigger_data")
                .cloned()
                .and_then(|v| {
                    serde_json::from_value::<crate::card_events::PhaseTriggerData>(v).ok()
                })
                .map(|td| td.site)
                .unwrap_or(crate::registry::EventKind::WorkerPlaced);
            // Get execution context site from continuation (PostWork) or context
            let execution_site = if let crate::pending::Continuation::PostWork { resume, .. } =
                &pending.continuation
            {
                match resume.step {
                    crate::pending::ChainStep::AfterHarvestBake => crate::registry::EventKind::Bake,
                    crate::pending::ChainStep::AfterBakeBread => {
                        crate::registry::EventKind::AfterBakeBread
                    }
                    crate::pending::ChainStep::AfterClayConstruction => {
                        crate::registry::EventKind::ClayConstruction
                    }
                    crate::pending::ChainStep::AfterWorker
                    | crate::pending::ChainStep::FinishPlacement => {
                        crate::registry::EventKind::WorkerPlaced
                    }
                    crate::pending::ChainStep::AfterCardPlay
                    | crate::pending::ChainStep::AfterMinorFromHand => {
                        crate::registry::EventKind::CardPlayed
                    }
                }
            } else if matches!(
                &pending.continuation,
                crate::pending::Continuation::FreeRenovation { .. }
            ) {
                crate::registry::EventKind::ClayConstruction
            } else {
                // Non-post-work continuations: try to get from context phase
                pending
                    .context
                    .get("phase")
                    .and_then(|v| v.as_str())
                    .and_then(|s| match s {
                        "After" => Some(crate::registry::EventKind::WorkerPlaced), // Default for non-post-work
                        _ => None,
                    })
                    .unwrap_or(crate::registry::EventKind::WorkerPlaced)
            };
            if *pending_site != trigger_data_site || *pending_site != execution_site {
                return Err(format!(
                            "site mismatch on resume: ChooseTriggerOrder.site={:?}, trigger_data.site={:?}, execution_site={:?}",
                            pending_site, trigger_data_site, execution_site
                        ));
            }
        }
        // R2-P1-1 (+ Round 2 P1-1): a paused work action's space must still be
        // revealed/available at resume time. Check it BEFORE taking the
        // decision so a stale or tampered save is refused atomically — nothing
        // is applied and the decision stays resolvable — instead of smuggling
        // a non-revealed space into `used`. `available_spaces_for_resume` is
        // the same filter the original apply used, minus the `pending`
        // short-circuit. A second-segment resume (explicit `space_applied`
        // state, stamped only by the engine itself) re-joins its own already-
        // used space: the consistency it claims (`used` membership) is
        // enforced instead of re-running the availability filter, which by
        // definition excludes the action's own used space.
        if let crate::pending::Continuation::PostWork {
            player,
            completion,
            resume,
            ..
        } = &pending.continuation
        {
            let space = self
                .canonical_typed_action(&completion.action)?
                .map_or(completion.action.space, |action| action.space);
            let available = self.available_spaces_for_resume();
            let space_available = if space.is_card_action_space() {
                self.card_space_enterable_for_resume(space, *player)
            } else {
                available.contains(&space)
            };
            if resume.space_applied {
                if !self.public.used.contains(&space) {
                    return Err(format!(
                        "resume claims space {space:?} already applied, but it is not marked used"
                    ));
                }
            } else if !space_available && !self.passive_shared_space_allowed(*player, space) {
                // A025/A026 shared entry: the target space is already in
                // `used` (another player occupies it), so the availability
                // filter cannot see it; the same passive gate the original
                // apply used keeps the resume legal.
                return Err(format!(
                    "resume cannot use space {space:?}: not available at resume time"
                ));
            }
        } else if let crate::pending::Continuation::BeforeWork {
            player, completion, ..
        } = &pending.continuation
        {
            let space = self
                .canonical_typed_action(&completion.action)?
                .map_or(completion.action.space, |action| action.space);
            let available = self.available_spaces_for_resume();
            if !available.contains(&space) && !self.passive_shared_space_allowed(*player, space) {
                return Err(format!(
                    "resume cannot use space {space:?}: not available at resume time"
                ));
            }
        }
        // P1-2 FIX: Atomicity - snapshot the ENTIRE game (including the still-
        // stored pending decision) before any fallible operation, so any Err
        // in the resume chain restores pending, state, and log completely.
        let state_snapshot = self.clone();
        let pending = self.pending.take().expect("checked above");
        let continuation = pending.continuation.clone();

        // Apply the resolution WITHOUT logging it: the pending_resolution event
        // must chain from the paused state to the FINAL state (after the
        // continuation), so it is appended at the end of this method.
        let apply_result = self
            .apply_pending_with_field_gains(&pending, &resolution, &state_snapshot)
            .and_then(|()| {
                // A confirmed farm change earns the milestone before any remaining effects.
                crate::a144_milestone::settle(self, &a144_before);
                let room_event =
                    self.settle_a149_room_event(&state_snapshot, &pending, room_source)?;
                // Finish the saved suffix in the same rollback boundary as the
                // child's answer, before advancing the original work chain.
                if let Some(tail) = pending.context.get("ordered_effects") {
                    // A nested Paper Knife draw must finish before the
                    // siblings of the granted purchase. Preserve their
                    // original cursor through all of its decisions.
                    if let Some(child) = self.pending.as_mut() {
                        if crate::paper_knife::is_child(child) {
                            child.context["ordered_effects"] = tail.clone();
                        } else if child.context.get("c025_parent_resume").is_some()
                            || child.context.get("c025_before_bake").is_some()
                            || child.context.get("c025_must_bake").is_some()
                        {
                            // Preserve outer AfterWorker suffix separately so an
                            // inner AfterBakeBread ChooseTriggerOrder cannot clobber it.
                            child.context["c025_outer_ordered_effects"] = tail.clone();
                        } else {
                            return Err(
                                "cannot resume an ordered suffix over another decision".into()
                            );
                        }
                    } else {
                        if !matches!(
                            pending.continuation,
                            crate::pending::Continuation::PostWork { .. }
                                | crate::pending::Continuation::FreeRenovation { .. }
                        ) {
                            return Err("ordered suffix requires a post-work decision".into());
                        }
                        let order: OrderedEffects =
                            serde_json::from_value(tail.clone()).map_err(|e| e.to_string())?;
                        self.run_ordered_effects(&pending, order)?;
                    }
                }
                crate::a144_milestone::settle(self, &a144_before);
                if pending.context.get("c025_before_bake").is_some() && self.pending.is_none() {
                    self.advance_c025_before_bake(&pending, &resolution)?;
                }
                for key in ["c025_parent_resume", "c025_outer_ordered_effects"] {
                    if let (Some(val), Some(child)) =
                        (pending.context.get(key), self.pending.as_mut())
                    {
                        if child.context.get(key).is_none() {
                            child.context[key] = val.clone();
                        }
                    }
                }
                if self.pending.is_none() && pending.context.get("c025_parent_resume").is_none() {
                    if let Some(outer_tail) = pending.context.get("c025_outer_ordered_effects") {
                        if !matches!(
                            pending.continuation,
                            crate::pending::Continuation::PostWork { .. }
                        ) {
                            return Err(
                                "C025 outer ordered suffix requires a post-work decision".into()
                            );
                        }
                        let order: OrderedEffects = serde_json::from_value(outer_tail.clone())
                            .map_err(|e| e.to_string())?;
                        if !order.effects.is_empty() {
                            self.run_ordered_effects(&pending, order)?;
                        }
                    }
                }
                let refresh_c025_hash = self.pending.as_ref().is_some_and(|child| {
                    child.context.get("c025_parent_resume").is_some()
                        || child.context.get("c025_outer_ordered_effects").is_some()
                        || child.context.get("c025_before_bake").is_some()
                        || child.context.get("c025_must_bake").is_some()
                });
                if refresh_c025_hash {
                    let hash = self.state_hash();
                    if let Some(child) = self.pending.as_mut() {
                        child.state_hash_before = hash;
                    }
                }
                Ok(room_event)
            });
        let room_event = match apply_result {
            Ok(event) => event,
            Err(error) => {
                *self = state_snapshot;
                return Err(error);
            }
        };
        // Set by the PostWork/FreeRenovation arms once the queued on-play
        // choices have been transferred or opened, so the tail transfer
        // below never hands the same queue to the decision just opened.
        let mut queued_handed_off = false;
        let mut transition = match continuation {
            // A resolution may queue a follow-up decision (Night-School
            // harvest plans; D159's volunteer queue). With no work
            // continuation to finish, a queued child still suspends the
            // caller, so report Paused rather than Completed.
            crate::pending::Continuation::None => {
                self.pending().map_or(Transition::Completed, |next| {
                    Transition::Paused(Box::new(next.clone()))
                })
            }
            crate::pending::Continuation::RoundBoundary(cont) => {
                let transition = crate::round_boundary::resume_round_boundary(self, *cont)
                    .and_then(|transition| {
                        if matches!(transition, Transition::Completed)
                            && crate::round_boundary::opening_offer(&pending).is_some()
                        {
                            self.finish_round_opening()
                        } else {
                            Ok(transition)
                        }
                    });
                match transition {
                    Err(err) => {
                        *self = state_snapshot;
                        return Err(err);
                    }
                    Ok(t) => t,
                }
            }
            crate::pending::Continuation::HarvestWindow(cont) => {
                let result = if matches!(
                    resolution,
                    PendingResolution::HarvestBonusAndRefreshPlans { .. }
                ) {
                    let night_school = pending.context["night_school_field_choices"] == true;
                    let step = if night_school {
                        self.continue_night_school_field_bonuses(*cont)
                    } else {
                        self.begin_harvest_replan(pending.player, *cont)
                    };
                    step.map(|mut transition| {
                        if night_school {
                            if let Some(next) = self.pending.as_mut() {
                                next.context["night_school_field_choices"] =
                                    serde_json::Value::Bool(true);
                                transition = Transition::Paused(Box::new(next.clone()));
                            }
                        }
                        transition
                    })
                } else {
                    self.resume_harvest_window(*cont)
                };
                match result {
                    Err(err) => {
                        *self = state_snapshot;
                        return Err(err);
                    }
                    Ok(t) => t,
                }
            }
            crate::pending::Continuation::FreeRenovation {
                player,
                previous,
                resume_interrupt,
            } => {
                // Same queued on-play choice contract as the PostWork arm
                // below (the ordered-suffix precedent supports exactly
                // these two continuations): hand the queue to a nested
                // child or open it for the recorded owner before the
                // renovation chain advances.
                let queued = match self.validated_queued_on_play_choices(&pending) {
                    Ok(entries) => entries,
                    Err(error) => {
                        *self = state_snapshot;
                        return Err(error);
                    }
                };
                let stamp = crate::pending::Continuation::FreeRenovation {
                    player,
                    previous: previous.clone(),
                    resume_interrupt,
                };
                let owner_choice_suppressed =
                    crate::card_events::RenovationOwnerChoiceSuppression::from_decision(&pending);
                let next = if !queued.is_empty() {
                    queued_handed_off = true;
                    if self.pending.is_some() {
                        self.transfer_queued_on_play_choices(queued, stamp)
                    } else {
                        self.open_queued_on_play_choice(queued, stamp)
                    }
                } else if let Some(child) = self.pending() {
                    Ok(Transition::Paused(Box::new(child.clone())))
                } else if owner_choice_suppressed.owner_choice_only || resume_interrupt {
                    // Continue after the answered owner choice. An
                    // Interrupt-pass choice uses owner-choice-only mode so
                    // the actor's scan is not run a second time.
                    self.advance_free_renovation(
                        player,
                        &previous,
                        crate::card_effect_meta::TriggerPhase::Interrupt,
                        owner_choice_suppressed,
                    )
                } else {
                    Ok(Transition::Completed)
                };
                match next {
                    Ok(transition) => {
                        if let Some(parent) = pending.context.get("e087_end_parent") {
                            match transition {
                                Transition::Paused(_) => {
                                    let child = self.pending.as_mut().expect("renovation paused");
                                    child.context["e087_end_parent"] = parent.clone();
                                    Transition::Paused(Box::new(child.clone()))
                                }
                                Transition::Completed => {
                                    let e026_queue: Vec<usize> = parent
                                        .get("e026_queue")
                                        .cloned()
                                        .and_then(|value| serde_json::from_value(value).ok())
                                        .unwrap_or_default();
                                    let result = serde_json::from_value::<Vec<String>>(
                                        parent["remaining"].clone(),
                                    )
                                    .map_err(|error| error.to_string())
                                    .and_then(|remaining| {
                                        self.resume_after_work_phase_rooms(
                                            parent["manual"].as_bool().unwrap_or(false),
                                            remaining,
                                            e026_queue,
                                        )
                                    });
                                    if let Err(error) = result {
                                        *self = state_snapshot;
                                        return Err(error);
                                    }
                                    self.pending().map_or(Transition::Completed, |next| {
                                        Transition::Paused(Box::new(next.clone()))
                                    })
                                }
                            }
                        } else if let Some(parent) =
                            pending.context.get("b088_returning_home_parent")
                        {
                            match transition {
                                Transition::Paused(_) => {
                                    let child = self.pending.as_mut().expect("renovation paused");
                                    child.context["b088_returning_home_parent"] = parent.clone();
                                    Transition::Paused(Box::new(child.clone()))
                                }
                                Transition::Completed => {
                                    let cont: crate::returning_home::ReturningHomeContinuation =
                                        match serde_json::from_value(parent["cont"].clone()) {
                                            Ok(cont) => cont,
                                            Err(error) => {
                                                *self = state_snapshot;
                                                return Err(format!(
                                                    "invalid B088 returning-home parent: {error}"
                                                ));
                                            }
                                        };
                                    let manual_harvest =
                                        parent["manual_harvest"].as_bool().unwrap_or(false);
                                    match self.finish_b088_returning_home_after_renovation(
                                        player,
                                        cont,
                                        manual_harvest,
                                    ) {
                                        Ok(next) => next,
                                        Err(error) => {
                                            *self = state_snapshot;
                                            return Err(error);
                                        }
                                    }
                                }
                            }
                        } else {
                            transition
                        }
                    }
                    Err(error) => {
                        *self = state_snapshot;
                        return Err(error);
                    }
                }
            }
            crate::pending::Continuation::HarvestReplan(state) => {
                match self.continue_harvest_replan(pending.player, *state, &resolution) {
                    Err(err) => {
                        *self = state_snapshot;
                        return Err(err);
                    }
                    Ok(t) => t,
                }
            }
            crate::pending::Continuation::RoundSpace => {
                match self.finish_reserved_action(&state_snapshot, &pending, &resolution) {
                    Ok(t) => t,
                    Err(err) => {
                        *self = state_snapshot;
                        return Err(err);
                    }
                }
            }
            crate::pending::Continuation::BeforeWork {
                player,
                stage,
                next_owner,
                next_card_index,
                completion,
            } => {
                if matches!(&pending.kind, PendingKind::GrantedAction { source_card, .. }
                    if source_card == "C015")
                    && matches!(
                        &resolution,
                        PendingResolution::GrantedAction { detail: Some(_) }
                    )
                {
                    let amount = self
                        .public
                        .animal_accumulations
                        .get(&Space::PigMarket)
                        .copied()
                        .unwrap_or(0);
                    let id = self.next_decision_id;
                    let Some(next_id) = id.checked_add(1) else {
                        *self = state_snapshot;
                        return Err("decision ID overflow".into());
                    };
                    self.next_decision_id = next_id;
                    let child = PendingDecision {
                        id,
                        player,
                        kind: PendingKind::Custom {
                            source_card: "C015".into(),
                            payload: serde_json::json!({"type":"c015_market_placement","amount":amount}),
                        },
                        context: serde_json::json!({}),
                        state_hash_before: self.state_hash(),
                        continuation: crate::pending::Continuation::BeforeWork {
                            player,
                            stage,
                            next_owner,
                            next_card_index,
                            completion,
                        },
                    };
                    self.pending = Some(child.clone());
                    Transition::Paused(Box::new(child))
                } else {
                    let mut completion = *completion;
                    let mut stage = stage;
                    if matches!(&pending.kind, PendingKind::Custom { source_card, payload }
                        if source_card == "C056" && payload["type"] == "c056_stable_cost_choice")
                    {
                        let PendingResolution::Custom { payload } = &resolution else {
                            *self = state_snapshot;
                            return Err("C056 choice requires a stable payment answer".into());
                        };
                        let Some(use_clay) = payload["use_clay"].as_bool() else {
                            *self = state_snapshot;
                            return Err("C056 stable payment answer missing use_clay".into());
                        };
                        let inner = completion.action.detail.clone();
                        completion.action.detail = crate::engine::Detail::WithConstructionPayment {
                            detail: Box::new(inner),
                            payment: crate::engine::ConstructionPayment::C056StablePayment {
                                use_clay,
                            },
                        };
                    }
                    if pending.is_a097_replacement_offer() {
                        completion.a097_bake_cancelled = matches!(
                            &resolution,
                            PendingResolution::A097ReplaceBakeBreadWithFreeOccupation {
                                detail: Some(_)
                            }
                        );
                        if !completion.a097_bake_cancelled {
                            stage = crate::pending::BeforeWorkStage::ActorBake;
                        }
                    }
                    if pending.is_c015_market_placement() {
                        let PendingResolution::Custom { payload } = &resolution else {
                            *self = state_snapshot;
                            return Err("missing C015 market allocation".into());
                        };
                        let plan = match serde_json::from_value::<crate::engine::AnimalPlan>(
                            payload.clone(),
                        ) {
                            Ok(plan) => plan,
                            Err(error) => {
                                *self = state_snapshot;
                                return Err(error.to_string());
                            }
                        };
                        completion.action.detail = crate::engine::Detail::Animals(plan);
                    }
                    // D066's native exchange pauses before the actual bake. Only the
                    // disposable Web harvest projection stops after that worker;
                    // normal resolution and replay must still complete the round.
                    let d066_preview = matches!(
                        &pending.kind,
                        PendingKind::BeforeWorkerExchange {
                            source_card,
                            pay_good: Good::Clay,
                            pay_amount: 1,
                            gain_good: Good::Grain,
                            gain_amount: 1,
                            ..
                        } if source_card == "D066"
                    ) && matches!(
                        room_source,
                        RoomEventSource::PostWorkBeforeHarvest(space)
                            if completion.action.space == space
                    );
                    // E130's discounted improvement offer precedes the Web
                    // final-worker harvest the same way (BeforeWork continuation).
                    let e130_preview = matches!(
                        &pending.kind,
                        PendingKind::DiscountedImprovementAction { source_card, .. }
                            if source_card == "E130"
                    );
                    // A132 Publican's before-sow offer precedes the Web
                    // final-worker harvest the same way (BeforeWork continuation).
                    let a132_preview = pending.a132_publican_offer().is_some();
                    // C112 purchases a seed before the final worker's action.
                    // Its disposable Web projection must stop before feeding,
                    // just like the other typed BeforeWork exchange paths.
                    let c112_preview = matches!(
                        &pending.kind,
                        PendingKind::BeforeWorkerExchange {
                            source_card,
                            pay_good: Good::Food,
                            pay_amount: 1,
                            gain_good: Good::Grain,
                            gain_amount: 1,
                            ..
                        } if source_card == "C112"
                    );
                    match self.resume_before_work(
                        player, stage, next_owner, next_card_index, completion,
                        match room_source {
                            RoomEventSource::PostWorkBeforeHarvest(space)
                                if matches!(&pending.kind, PendingKind::GrantedAction { source_card, .. }
                                    if source_card == "C015") || pending.is_c015_market_placement() || d066_preview || e130_preview || a132_preview || c112_preview =>
                            { Some(space) }
                            _ => None,
                        },
                    ) {
                        Err(err) => {
                            *self = state_snapshot;
                            return Err(err);
                        }
                        Ok(t) => t,
                    }
                }
            }
            crate::pending::Continuation::PostWork {
                player,
                resume,
                completion,
            } => {
                let parent = pending.context.get("straw_hat_parent");
                if let Some(parent) = parent {
                    let space = completion.action.space;
                    if !resume.space_applied
                        || !matches!(self.public.round, 3 | 6)
                        || !self
                            .public
                            .players
                            .get(player)
                            .is_some_and(|p| p.played_cards.iter().any(|id| id == "E010"))
                        || self.public.space_occupant_owner.get(&space) != Some(&player)
                    {
                        *self = state_snapshot;
                        return Err("invalid Straw Hat relocation".into());
                    }
                    // A child created by the answer itself can bypass the
                    // dispatcher below (ordered effects, another grant).
                    if let Some(child) = self.pending.as_mut() {
                        child.context["straw_hat_parent"] = parent.clone();
                    }
                }
                // The `work` event for the paused action was already recorded at
                // pause time (with `after` = the paused hash), so only the
                // resolution event is appended here; it spans the whole resume.
                // A second pause during the resume returns Ok(Transition::Paused)
                // (commit_second_pause), which must propagate unchanged.
                // PR #3688 P1: typed queued on-play choices behind this
                // decision (see `QueuedOnPlayChoice`). Strictly parsed and
                // receipt-validated fail-closed; on any error the whole
                // resume rolls back to the pre-resolution snapshot.
                let queued = match self.validated_queued_on_play_choices(&pending) {
                    Ok(entries) => entries,
                    Err(error) => {
                        *self = state_snapshot;
                        return Err(error);
                    }
                };
                if !queued.is_empty() {
                    // Hand the queue to a nested child opened by this
                    // answer, or open its head for the recorded owner.
                    // The receiving decision carries this same PostWork
                    // suffix, so the work step resumes only after every
                    // queued choice has been answered exactly once, and
                    // the remaining queue stays on the opened decision.
                    let stamp = crate::pending::Continuation::PostWork {
                        player,
                        resume,
                        completion,
                    };
                    queued_handed_off = true;
                    let transition = if self.pending.is_some() {
                        self.transfer_queued_on_play_choices(queued, stamp)
                    } else {
                        self.open_queued_on_play_choice(queued, stamp)
                    };
                    match transition {
                        Ok(t) => t,
                        Err(error) => {
                            *self = state_snapshot;
                            return Err(error);
                        }
                    }
                } else if let Some(child) = self.pending.as_ref().filter(|decision| {
                    decision.context.get("ordered_effects").is_some()
                        || crate::paper_knife::is_child(decision)
                        // E167: the next affected player's queued choice
                        // suspends the work step the same way.
                        || decision.is_e167_dairy_offer()
                        // D096: the next improvement offer from a multi-room build.
                        || decision.is_d096_improvement_offer()
                        // A131: the next free-occupation-play offer of the
                        // same build's up-to-2 grant suspends it too.
                        || decision.is_a131_craft_offer()
                        // D095 site manager purchase offered by an occupation
                        // played through B003 Moonshine suspends the answer's
                        // post-work chain the same way.
                        || matches!(&decision.kind, PendingKind::SiteManagerPurchase { .. })
                        || (decision.context.get("site_manager_oven_purchase").is_some()
                            && crate::baking_capability::typed_bake_grant_is_genuine(self, decision))
                        // A granted or discounted minor oven (A095, E130) pauses
                        // for its printed on-play bake before the work step
                        // resumes, like every other second pause in this list.
                        || (decision.context["minor_oven_on_play"] == true
                            && crate::baking_capability::typed_bake_grant_is_genuine(self, decision))
                        || decision.context.get("c025_parent_resume").is_some()
                        || decision.context.get("c025_outer_ordered_effects").is_some()
                        || decision.context.get("c025_before_bake").is_some()
                        || decision.context.get("c025_must_bake").is_some()
                }) {
                    // Only a decision from this chosen group suspends the
                    // original work step. Record that resolution below.
                    Transition::Paused(Box::new(child.clone()))
                } else {
                    let mut completion = *completion;
                    let mut moved_child = None;
                    if matches!(&resolution,
                        PendingResolution::SiteManagerPurchase { baking, .. } if !baking.is_empty())
                    {
                        completion.site_manager_baked = true;
                    }
                    // B130 汎農: a confirmed follow-up pays, executes the
                    // sibling space, and rewrites `completion.action` onto
                    // it (inside the snapshot transaction), so the resume
                    // commits the moved person there exactly once.
                    if pending.is_full_peasant_offer() {
                        match self.apply_b130_full_peasant(
                            player,
                            &mut completion,
                            &resolution,
                            parent.is_some(),
                        ) {
                            Ok(child) => moved_child = child,
                            Err(error) => {
                                *self = state_snapshot;
                                return Err(error);
                            }
                        }
                    }
                    // B152 駆け出し画家: same commit rewrite onto the chosen
                    // empty target space (Small Theater / Lessons), so Day
                    // Laborer is vacated exactly once.
                    if pending.is_junior_artist_offer() {
                        match self.apply_b152_junior_artist(
                            player,
                            &mut completion,
                            &resolution,
                            parent.is_some(),
                        ) {
                            Ok(child) => moved_child = child,
                            Err(error) => {
                                *self = state_snapshot;
                                return Err(error);
                            }
                        }
                    }
                    // B150 大規模農家: a confirmed follow-up pays 1 food,
                    // executes the other space's action with the same person,
                    // and rewrites the completion onto it (the B130/B152
                    // commit rewrite), so the first space is vacated.
                    if pending.is_b150_move_offer() {
                        match self.apply_b150_move(player, &mut completion, &resolution) {
                            Ok(child) => moved_child = child,
                            Err(error) => {
                                *self = state_snapshot;
                                return Err(error);
                            }
                        }
                    }
                    // C022 籠椅子: a confirmed follow-up moves the first
                    // person placed this work phase onto the card (or arms
                    // the after-commit marker when the playing person is
                    // that first person), inside the same snapshot
                    // transaction, before the resume commits the placement.
                    if pending.is_c022_offer() {
                        let offered_from_space: Option<Space> = match &pending.kind {
                            crate::pending::PendingKind::Custom { payload, .. } => payload
                                .get("from_space")
                                .and_then(|value| serde_json::from_value(value.clone()).ok()),
                            _ => None,
                        };
                        if let Err(error) = self.apply_c022_basket_chair(
                            player,
                            &completion,
                            &resolution,
                            offered_from_space,
                        ) {
                            *self = state_snapshot;
                            return Err(error);
                        }
                    }
                    // C003 馬車旅行: a confirmed follow-up grants the immediate
                    // extra placement through the normal turn rotation, inside
                    // the same snapshot transaction.
                    if pending.is_c003_offer() {
                        if let Err(error) = self.apply_c003_carriage_trip(player, &resolution) {
                            *self = state_snapshot;
                            return Err(error);
                        }
                    }
                    let c025_parent: Option<(
                        crate::pending::PostWorkResume,
                        Option<serde_json::Value>,
                    )> = match pending.context.get("c025_parent_resume") {
                        Some(value) => match serde_json::from_value(value.clone()) {
                            Ok(parent) => Some((
                                parent,
                                pending.context.get("c025_outer_ordered_effects").cloned(),
                            )),
                            Err(err) => {
                                *self = state_snapshot;
                                return Err(format!("invalid C025 parent resume: {err}"));
                            }
                        },
                        None => None,
                    };
                    let resumed = if let Some((mut child, step)) = moved_child {
                        let index = |key: &str| child.context[key].as_u64().unwrap_or(0) as usize;
                        let phase = if child.context["phase"] == "After" {
                            crate::card_events::TriggerPhase::After
                        } else {
                            crate::card_events::TriggerPhase::Interrupt
                        };
                        child.continuation = crate::pending::Continuation::PostWork {
                            player,
                            resume: crate::pending::PostWorkResume {
                                step,
                                phase,
                                after: crate::pending::ChainPosition {
                                    card_index: index("card_index"),
                                    effect_index: index("effect_index"),
                                },
                                space_applied: true,
                                optional_tail_next: child
                                    .context
                                    .get("optional_tail_next")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0) as u8,
                                optional_tail_eligible: crate::pending::optional_tail_eligibility_from_context(
                                    &child.context,
                                ),
                            },
                            completion: Box::new(completion),
                        };
                        child.id = self.next_decision_id;
                        let Some(next_id) = child.id.checked_add(1) else {
                            *self = state_snapshot;
                            return Err("decision ID overflow".into());
                        };
                        self.next_decision_id = next_id;
                        child.state_hash_before = self.state_hash();
                        self.pending = Some(child.clone());
                        Ok(Transition::Paused(Box::new(child)))
                    } else {
                        self.resume_post_work(
                            player,
                            resume,
                            completion,
                            match room_source {
                                RoomEventSource::GrainSequenceBeforeHarvest => Some(Space::GrainSeeds),
                                RoomEventSource::PostWorkBeforeHarvest(space) => Some(space),
                                _ => None,
                            },
                            pending.is_stock_protector_offer()
                                && matches!(&resolution, PendingResolution::Custom { payload } if payload["confirmed"] == true),
                            c025_parent,
                            parent.is_some(),
                            crate::card_events::RenovationOwnerChoiceSuppression::from_decision(
                                &pending,
                            ),
                        )
                    };
                    match resumed.and_then(|transition| {
                        let Some(parent) = parent else {
                            return Ok(transition);
                        };
                        if let Some(child) = self.pending.as_mut() {
                            child.context["straw_hat_parent"] = parent.clone();
                            return Ok(Transition::Paused(Box::new(child.clone())));
                        }
                        let parent: crate::returning_home::StrawHatParent =
                            serde_json::from_value(parent.clone()).map_err(|e| e.to_string())?;
                        if parent.last_worker >= self.public.players.len()
                            || parent.home.stage
                                != crate::returning_home::ReturningHomeStage::ReturningHomeStart
                        {
                            return Err("invalid Straw Hat parent".into());
                        }
                        self.public.active_player = parent.last_worker;
                        let tail = crate::returning_home::resume_returning_home_continuation(
                            self,
                            *parent.home,
                        )?;
                        if matches!(tail, Transition::Completed) {
                            if parent.manual_harvest && HARVEST_ROUNDS.contains(&self.public.round) {
                                return self.open_night_school_harvest();
                            }
                            self.finish_night_school_round()?;
                            if let Some(next) = self.pending() {
                                return Ok(Transition::Paused(Box::new(next.clone())));
                            }
                        }
                        Ok(tail)
                    }) {
                        Err(err) => {
                            // Restore all state on error
                            *self = state_snapshot;
                            return Err(err);
                        }
                        Ok(t) => t,
                    }
                }
            }
            crate::pending::Continuation::AfterWorkPhaseRooms => {
                use crate::work_phase_end_triggers::E087RenovationChoice;
                let manual = match &resolution {
                    PendingResolution::WorkPhaseRoomsManual { .. } => true,
                    PendingResolution::E087Renovation { manual, .. } => *manual,
                    PendingResolution::WorkPhaseEndSow { manual, .. } => *manual,
                    PendingResolution::Custom { payload }
                        if crate::cards::per_card_generated::e087::is_order_offer(&pending) =>
                    {
                        payload["manual"].as_bool().unwrap_or(false)
                    }
                    _ => false,
                };
                let remaining = match crate::cards::per_card_generated::e087::remaining_after(
                    &pending,
                    &resolution,
                ) {
                    Ok(remaining) => remaining,
                    Err(error) => {
                        *self = state_snapshot;
                        return Err(error);
                    }
                };
                let e026_queue: Vec<usize> = match pending.context.get("e026_queue") {
                    Some(value) => match serde_json::from_value(value.clone()) {
                        Ok(queue) => queue,
                        Err(error) => {
                            *self = state_snapshot;
                            return Err(format!("invalid E026 end-of-work queue: {error}"));
                        }
                    },
                    None => Vec::new(),
                };
                let renovated = crate::cards::per_card_generated::e087::is_offer(&pending)
                    && match &resolution {
                        PendingResolution::E087Renovation { choice, .. } => {
                            *choice != E087RenovationChoice::Decline
                        }
                        PendingResolution::WorkPhaseEndOptionalAction { accepted } => *accepted,
                        _ => false,
                    };
                let renovation_paused = if renovated {
                    match self.advance_free_renovation(
                        pending.player,
                        &state_snapshot.public.players[pending.player],
                        crate::card_effect_meta::TriggerPhase::After,
                        crate::card_events::RenovationOwnerChoiceSuppression::default(),
                    ) {
                        Ok(Transition::Paused(_)) => true,
                        Ok(Transition::Completed) => false,
                        Err(error) => {
                            *self = state_snapshot;
                            return Err(error);
                        }
                    }
                } else {
                    false
                };
                if renovation_paused {
                    let child = self.pending.as_mut().expect("renovation paused");
                    child.context["e087_end_parent"] = serde_json::json!({
                        "manual":manual,
                        "remaining":remaining,
                        "e026_queue":e026_queue,
                    });
                    Transition::Paused(Box::new(child.clone()))
                } else {
                    if let Err(err) =
                        self.resume_after_work_phase_rooms(manual, remaining, e026_queue)
                    {
                        *self = state_snapshot;
                        return Err(err);
                    }
                    self.pending().map_or(Transition::Completed, |next| {
                        Transition::Paused(Box::new(next.clone()))
                    })
                }
            }
            crate::pending::Continuation::ReturningHome(cont) => {
                let archway = crate::returning_home::is_archway_offer(&pending);
                let archway_b091 = crate::returning_home::is_archway_b091_child(&pending);
                let archway_b128 = crate::returning_home::is_archway_b128_child(&pending);
                let archway_b063 = crate::returning_home::is_archway_b063_child(&pending);
                let archway_c080 = crate::returning_home::is_archway_c080_child(&pending);
                let night_school = crate::returning_home::is_night_school_offer(&pending);
                // C092 秋の母: the harvest-start paid family growth needs the
                // same post-answer harvest tail as the other pre-harvest offers.
                let c092_growth = crate::returning_home::is_c092_family_growth_offer(&pending);
                let farmland = crate::returning_home::is_paid_farmland_offer(&pending);
                let apiary = crate::returning_home::is_apiary_sow_offer(&pending);
                let curator = crate::returning_home::is_curator_offer(&pending);
                // D097 無心する学生 and C097 種子研究者 answer the same fee-0
                // free-occupation op, so one predicate covers both.
                let free_occ = crate::returning_home::is_fee_zero_free_occupation_offer(&pending);
                // D102 厩の見本作り: an accepted return-stable choice opens the
                // granted minor-only improvement decision under this same
                // RoundEnd continuation; declining (or no payable minor)
                // falls through to the ordinary RoundEnd resume below.
                let d102_return = crate::returning_home::is_d102_return_stable_offer(&pending);
                let d102_accepted = d102_return
                    && matches!(
                        &resolution,
                        PendingResolution::Custom { payload } if payload["action"] == "choose_option"
                    );
                let paper_maker = crate::returning_home::is_night_school_paper_maker(&pending);
                let follow_up = crate::returning_home::night_school_site_manager(&pending)
                    .is_some()
                    || crate::returning_home::night_school_fireplace(&pending).is_some()
                    || crate::returning_home::is_night_school_b088_fences(&pending);
                let answer = match &resolution {
                    PendingResolution::Custom { payload } => Some(payload),
                    _ => None,
                };
                let manual_harvest = pending.context["night_school_manual"] == true
                    || pending.context["archway_manual"] == true
                    || answer.is_some_and(|payload| payload["manual_harvest"] == true);
                let source = if night_school || free_occ {
                    answer
                        .filter(|payload| payload["action"] == "choose_option")
                        .and_then(|payload| payload["index"].as_u64())
                        .and_then(|index| usize::try_from(index).ok())
                        .and_then(|index| {
                            crate::returning_home::night_school_choices(&pending)?
                                .get(index)
                                .cloned()
                        })
                        .map(|choice| choice.card_id)
                } else if paper_maker {
                    pending.context["night_school_deferred_play"]
                        .as_str()
                        .filter(|card| {
                            self.public.players[pending.player]
                                .played_cards
                                .iter()
                                .any(|played| played == *card)
                        })
                        .map(str::to_owned)
                } else {
                    None
                };

                let result = (|| {
                    if crate::returning_home::is_straw_hat_offer(&pending) {
                        if let Some(child) = self.pending() {
                            return Ok(Transition::Paused(Box::new(child.clone())));
                        }
                    }
                    if archway && self.pending.is_some() {
                        let mut child = self.pending.take().ok_or("missing Archway child")?;
                        if crate::returning_home::is_archway_b128_child(&child) {
                            crate::returning_home::validate_archway_b128_quote(self, &child)?;
                            let mut answers =
                                vec![PendingResolution::Renovate { confirmed: false }];
                            match &child.kind {
                                PendingKind::Renovate { .. } => {
                                    answers.push(PendingResolution::Renovate { confirmed: true });
                                }
                                PendingKind::RenovationPayment { ordinary, .. } => {
                                    if *ordinary {
                                        answers
                                            .push(PendingResolution::Renovate { confirmed: true });
                                    }
                                    answers.push(PendingResolution::RenovateWithWood);
                                }
                                _ => return Err("invalid Archway B128 quote".into()),
                            }
                            for answer in answers {
                                child.validate_resolution(&answer)?;
                                let mut probe = self.clone();
                                let before = probe.clone();
                                probe.apply_pending_with_field_gains(&child, &answer, &before)?;
                                crate::returning_home::finish_archway_b128_child(
                                    &mut probe, &child,
                                )?;
                            }
                            child.id = self.next_decision_id;
                            self.next_decision_id =
                                child.id.checked_add(1).ok_or("decision ID overflow")?;
                            child.state_hash_before = self.state_hash();
                            child.context["archway_manual"] =
                                serde_json::Value::Bool(manual_harvest);
                            child.continuation =
                                crate::pending::Continuation::ReturningHome(cont.clone());
                            self.pending = Some(child.clone());
                            return Ok(Transition::Paused(Box::new(child)));
                        }
                        if crate::returning_home::is_archway_c080_child(&child) {
                            return self.stamp_archway_c080_child(
                                child,
                                manual_harvest,
                                cont.clone(),
                            );
                        }
                        if crate::returning_home::is_archway_b063_child(&child) {
                            // Advertise the choice only when BOTH optional
                            // branches reach the actual native Lessons action.
                            // Credit-only affordability remains a distinct
                            // unimplemented cancel-or-return-to-parent route.
                            for take in [false, true] {
                                let answer = PendingResolution::BeforeWorkerExchange { take };
                                child.validate_resolution(&answer)?;
                                let mut probe = self.clone();
                                let before = probe.clone();
                                probe.apply_pending_with_field_gains(&child, &answer, &before)?;
                                crate::returning_home::finish_archway_b063_child(
                                    &mut probe, &child,
                                )?;
                            }
                            child.id = self.next_decision_id;
                            self.next_decision_id =
                                child.id.checked_add(1).ok_or("decision ID overflow")?;
                            child.state_hash_before = self.state_hash();
                            child.context["archway_manual"] =
                                serde_json::Value::Bool(manual_harvest);
                            child.continuation =
                                crate::pending::Continuation::ReturningHome(cont.clone());
                            self.pending = Some(child.clone());
                            return Ok(Transition::Paused(Box::new(child)));
                        }
                        if !crate::returning_home::is_archway_b091_child(&child) {
                            return Err("unsupported Archway child".into());
                        }
                        child.id = self.next_decision_id;
                        self.next_decision_id =
                            child.id.checked_add(1).ok_or("decision ID overflow")?;
                        child.state_hash_before = self.state_hash();
                        child.context["archway_manual"] = serde_json::Value::Bool(manual_harvest);
                        child.continuation =
                            crate::pending::Continuation::ReturningHome(cont.clone());
                        let PendingKind::PlowFields { valid_sites, .. } = &child.kind else {
                            return Err("invalid Archway B091 quote".into());
                        };
                        // Each advertised answer must finish the unchanged native
                        // worker suffix. Unsupported grandchildren cannot leave a
                        // live orphan: reject the move in the parent transaction.
                        let can_finish = |resolution: PendingResolution| -> Result<(), String> {
                            child.validate_resolution(&resolution)?;
                            let mut probe = self.clone();
                            let before = probe.clone();
                            probe.apply_pending_with_field_gains(&child, &resolution, &before)?;
                            if let Some(purchase) =
                                crate::returning_home::finish_archway_b091_child(
                                    &mut probe, &child,
                                )?
                            {
                                probe.validate_archway_c080_answers(&purchase)?;
                            }
                            Ok(())
                        };
                        can_finish(PendingResolution::PlowFields {
                            site_indices: vec![],
                        })?;
                        let legal: Vec<usize> = valid_sites
                            .iter()
                            .enumerate()
                            .filter_map(|(index, site)| {
                                can_finish(PendingResolution::PlowFields {
                                    site_indices: vec![index],
                                })
                                .is_ok()
                                .then_some(*site)
                            })
                            .collect();
                        // If every acceptance needs another unsupported child,
                        // the printed voluntary effect can still be declined.
                        let PendingKind::PlowFields { valid_sites, .. } = &mut child.kind else {
                            unreachable!()
                        };
                        *valid_sites = legal;
                        self.pending = Some(child.clone());
                        return Ok(Transition::Paused(Box::new(child)));
                    }
                    if archway_b063 {
                        crate::returning_home::finish_archway_b063_child(self, &pending)?;
                    }
                    if archway_b128 {
                        crate::returning_home::finish_archway_b128_child(self, &pending)?;
                    }
                    if archway_b091 {
                        if let Some(child) =
                            crate::returning_home::finish_archway_b091_child(self, &pending)?
                        {
                            return self.stamp_archway_c080_child(
                                child,
                                manual_harvest,
                                cont.clone(),
                            );
                        }
                    }
                    if archway_c080 {
                        crate::returning_home::finish_archway_c080_child(self, &pending)?;
                    }
                    if night_school
                        || paper_maker
                        || (free_occ && source.as_deref() == Some("B088"))
                    {
                        let child = if let Some(mut child) = self.pending.take() {
                            if !child.is_b109_occupation_offer() {
                                return Err(
                                    "unexpected child of the Night-School Student decision".into(),
                                );
                            }
                            child.context["night_school_parent"] = serde_json::Value::Bool(true);
                            child.context["night_school_deferred_play"] = serde_json::json!(source);
                            if source.as_deref() == Some("B088")
                                && (self.public.card_uses_game.contains_key(
                                    crate::cards::per_card_generated::b088::RENOVATION_RECEIPT_KEY,
                                ) || child.context["b109_pre_play"] == true)
                            {
                                child.context["b088_previous_player"] = serde_json::to_value(
                                    &state_snapshot.public.players[pending.player],
                                )
                                .map_err(|e| e.to_string())?;
                            }
                            Some(child)
                        } else if (night_school || paper_maker) && source.as_deref() == Some("D095")
                        {
                            let options = self.site_manager_options(pending.player)?;
                            (!options.is_empty()).then(|| PendingDecision::new(
                                0,
                                pending.player,
                                PendingKind::Custom {
                                    source_card: "D095".into(),
                                    payload: serde_json::json!({"type":"night_school_site_manager"}),
                                },
                                String::new(),
                                serde_json::json!({"type":"night_school_site_manager","options":options}),
                            ))
                        } else if (night_school || paper_maker) && source.as_deref() == Some("A139")
                        {
                            let options = self.payable_fireplace_options(pending.player)?;
                            (!options.is_empty()).then(|| PendingDecision::new(
                                0,
                                pending.player,
                                PendingKind::Custom {
                                    source_card: "A139".into(),
                                    payload: serde_json::json!({"type":"night_school_fireplace"}),
                                },
                                String::new(),
                                serde_json::json!({"type":"night_school_fireplace","options":options}),
                            ))
                        } else if source.as_deref() == Some("B088") {
                            let renovated = self
                                .public
                                .card_uses_game
                                .remove(
                                    crate::cards::per_card_generated::b088::RENOVATION_RECEIPT_KEY,
                                )
                                .is_some();
                            if renovated {
                                let previous = if paper_maker {
                                    serde_json::from_value(
                                        pending
                                            .context
                                            .get("b088_previous_player")
                                            .cloned()
                                            .ok_or("missing pre-renovation snapshot for B088")?,
                                    )
                                    .map_err(|e| {
                                        format!("invalid pre-renovation snapshot for B088: {e}")
                                    })?
                                } else {
                                    state_snapshot.public.players[pending.player].clone()
                                };
                                let transition = self.advance_free_renovation(
                                    pending.player,
                                    &previous,
                                    crate::card_effect_meta::TriggerPhase::After,
                                    crate::card_events::RenovationOwnerChoiceSuppression::default(),
                                )?;
                                if matches!(transition, Transition::Paused(_)) {
                                    let child = self.pending.as_mut().expect("renovation paused");
                                    child.context["b088_returning_home_parent"] = serde_json::json!({
                                        "cont": cont,
                                        "manual_harvest": manual_harvest,
                                    });
                                    return Ok(Transition::Paused(Box::new(child.clone())));
                                }
                                return self.finish_b088_returning_home_after_renovation(
                                    pending.player,
                                    *cont,
                                    manual_harvest,
                                );
                            }
                            None
                        } else {
                            None
                        };
                        if let Some(mut child) = child {
                            child.id = self.next_decision_id;
                            self.next_decision_id =
                                child.id.checked_add(1).ok_or("decision ID overflow")?;
                            child.state_hash_before = self.state_hash();
                            child.context["night_school_manual"] =
                                serde_json::Value::Bool(manual_harvest);
                            child.continuation = crate::pending::Continuation::ReturningHome(cont);
                            self.pending = Some(child.clone());
                            return Ok(Transition::Paused(Box::new(child)));
                        }
                    }
                    // A029 ビールベンチ: a RoundEnd-stage returning-home pause
                    // was raised inside the round flow (next_worker_or_round /
                    // finish_harvest_resume), so a completed queue must finish
                    // that same round tail (round-end dispatch, A165 extra
                    // breeds, round advance) before the decision counts as
                    // resolved. A second pause in the remaining queue returns
                    // Paused here and re-enters this arm on its own resolution.
                    // D102 厩の見本作り: the stable has already been returned and
                    // the printed goods granted by `apply_returning_home_resolution`
                    // (which ran before this continuation arm). The printed
                    // Minor Improvement action is now offered as a
                    // minor-only child decision carrying THIS continuation,
                    // so the RoundEnd tail finishes only after the owner
                    // answers it. No payable minor means the grant has no
                    // candidate and the queue resumes normally (A095
                    // precedent). `declinable: true` because the printed
                    // action is an offer the owner may decline (e.g. no
                    // minor they wish to pay for); the options list never
                    // contains a market major.
                    if d102_accepted {
                        let options = crate::returning_home::d102_minor_improvement_options(
                            self,
                            pending.player,
                        );
                        if !options.is_empty() {
                            let id = self.next_decision_id;
                            self.next_decision_id =
                                id.checked_add(1).ok_or("decision ID overflow")?;
                            let mut child = PendingDecision::new(
                                id,
                                pending.player,
                                PendingKind::MajorOrMinorImprovementAction {
                                    source_card: "D102".to_owned(),
                                    options,
                                    trigger_space: Space::MajorImprovement,
                                    declinable: true,
                                },
                                self.state_hash(),
                                serde_json::json!({ "card": "D102", "space": Space::MajorImprovement }),
                            );
                            child.continuation =
                                crate::pending::Continuation::ReturningHome(cont.clone());
                            self.pending = Some(child.clone());
                            return Ok(Transition::Paused(Box::new(child)));
                        }
                    }
                    let round_end_resume =
                        cont.stage == crate::returning_home::ReturningHomeStage::RoundEnd;
                    let transition =
                        crate::returning_home::resume_returning_home_continuation(self, *cont)?;
                    if round_end_resume && matches!(transition, Transition::Completed) {
                        self.finish_round_end_after_pause()?;
                        if let Some(pending) = self.pending() {
                            return Ok(Transition::Paused(Box::new(pending.clone())));
                        }
                        return Ok(Transition::Completed);
                    }
                    let copy = crate::returning_home::is_copy_offer(&pending);
                    let straw_hat = crate::returning_home::is_straw_hat_offer(&pending);
                    if (copy
                        || archway
                        || archway_b091
                        || archway_b128
                        || archway_b063
                        || archway_c080
                        || straw_hat
                        || night_school
                        || farmland
                        || apiary
                        || curator
                        || free_occ
                        || paper_maker
                        || c092_growth
                        || follow_up)
                        && matches!(transition, Transition::Completed)
                    {
                        if copy
                            || archway
                            || archway_b091
                            || archway_b128
                            || archway_c080
                            || archway_b063
                        {
                            if let Some(next) = self.pause_at_night_school()? {
                                return Ok(next);
                            }
                        }
                        if manual_harvest && HARVEST_ROUNDS.contains(&self.public.round) {
                            return self.open_night_school_harvest();
                        }
                        if let Some(payload) = answer.filter(|payload| {
                            payload.get("feeding").is_some() || payload.get("breeding").is_some()
                        }) {
                            if !(night_school
                                || farmland
                                || apiary
                                || curator
                                || free_occ
                                || copy
                                || c092_growth
                                || archway
                                || straw_hat)
                                || payload["action"] != "decline"
                                || !HARVEST_ROUNDS.contains(&self.public.round)
                            {
                                return Err(
                                    "unexpected automatic Night-School Student harvest plans"
                                        .into(),
                                );
                            }
                            let feeding: Vec<crate::harvest::FeedingPlan> =
                                serde_json::from_value(payload["feeding"].clone())
                                    .map_err(|err| err.to_string())?;
                            let breeding: Vec<crate::breeding::BreedingPlan> =
                                serde_json::from_value(payload["breeding"].clone())
                                    .map_err(|err| err.to_string())?;
                            if feeding.len() != self.public.players.len()
                                || breeding.len() != feeding.len()
                            {
                                return Err(
                                    "Night-School Student harvest plan count mismatch".into()
                                );
                            }
                            for plan in &feeding {
                                plan.validate()?;
                            }
                            self.next_worker_or_round(Some(&feeding), Some(&breeding))?;
                        } else {
                            self.finish_night_school_round()?;
                        }
                        if let Some(pending) = self.pending() {
                            return Ok(Transition::Paused(Box::new(pending.clone())));
                        }
                    }
                    Ok(transition)
                })();
                match result {
                    Err(err) => {
                        *self = state_snapshot;
                        return Err(err);
                    }
                    Ok(transition) => transition,
                }
            }
        };
        // PR #3688 P1: when a PostWork resolution opens a NEW nested
        // decision while a queued on-play choice is still waiting, the
        // queue (with its firing receipts) transfers onto that child so
        // it survives the child's own resume. For the named suspend
        // groups (ordered/Paper Knife/E167/D096/A131/site-manager) the
        // queue was already transferred at the PostWork arm above; this
        // tail covers the remaining "resume returned a brand-new
        // decision" shapes (OrderedEffects child, direct E108, paper
        // knife, B130, ...). The child's own continuation stays
        // untouched, and the PostWork decision's resolution is recorded
        // together with this return.
        if !queued_handed_off
            && matches!(
                transition,
                Transition::Paused(ref child)
                    if matches!(
                        child.continuation,
                        crate::pending::Continuation::PostWork { .. }
                    ) && child
                        .context
                        .get(crate::pending::QUEUED_ON_PLAY_CHOICES_KEY)
                        .is_none()
            )
        {
            let still_pending = match self.validated_queued_on_play_choices(&pending) {
                Ok(entries) => entries,
                Err(error) => {
                    *self = state_snapshot;
                    return Err(error);
                }
            };
            if !still_pending.is_empty() {
                let result = (|| -> Result<Transition, String> {
                    let mut child = match transition {
                        Transition::Paused(child) => child,
                        Transition::Completed => unreachable!(),
                    };
                    let mut context = self.pending.as_ref().map(|d| d.context.clone());
                    match &mut context {
                        Some(ctx) => {
                            crate::pending::push_queued_on_play_choice(
                                ctx,
                                still_pending[0].clone(),
                            )?;
                            for rest in &still_pending[1..] {
                                crate::pending::push_queued_on_play_choice(ctx, rest.clone())?;
                            }
                        }
                        None => return Err("pending cleared during continuation".into()),
                    }
                    let ctx = context.expect("checked above");
                    let stored = self.pending.as_mut().expect("checked above");
                    stored.context = ctx;
                    child.context = stored.context.clone();
                    Ok(Transition::Paused(child))
                })();
                match result {
                    Ok(t) => {
                        transition = t;
                    }
                    Err(error) => {
                        *self = state_snapshot;
                        return Err(error);
                    }
                }
            }
        }
        // The resolution event spans the whole resume, so it is logged last:
        // before == the paused hash the event chain already reached, after ==
        // the final (resumed) state.
        crate::a144_milestone::settle(self, &a144_before);
        if let RoomEventSource::Replay { expected_after, .. } = room_source {
            if self.state_hash() != expected_after {
                *self = state_snapshot;
                return Err("replay poststate hash mismatch".into());
            }
        }
        let record_result =
            self.record_pending_resolution(&pending, &resolution, true, room_event.as_ref());
        if let Err(err) = record_result {
            // Restore all state on error
            *self = state_snapshot;
            return Err(err);
        }
        Ok(transition)
    }

    fn finish_b088_returning_home_after_renovation(
        &mut self,
        player: usize,
        cont: crate::returning_home::ReturningHomeContinuation,
        manual_harvest: bool,
    ) -> Result<Transition, String> {
        if crate::engine::can_fence(&self.public.players[player]) {
            let mut child = crate::cards::per_card_generated::b088::fence_offer(
                player,
                Space::Lessons,
                serde_json::json!({"night_school_b088": true}),
            );
            child.id = self.next_decision_id;
            self.next_decision_id = child.id.checked_add(1).ok_or("decision ID overflow")?;
            child.state_hash_before = self.state_hash();
            child.context["night_school_manual"] = serde_json::Value::Bool(manual_harvest);
            child.continuation = crate::pending::Continuation::ReturningHome(Box::new(cont));
            self.pending = Some(child.clone());
            return Ok(Transition::Paused(Box::new(child)));
        }
        let round_end_resume = cont.stage == crate::returning_home::ReturningHomeStage::RoundEnd;
        let transition = crate::returning_home::resume_returning_home_continuation(self, cont)?;
        if round_end_resume && matches!(transition, Transition::Completed) {
            self.finish_round_end_after_pause()?;
            return Ok(self.pending().map_or(Transition::Completed, |next| {
                Transition::Paused(Box::new(next.clone()))
            }));
        }
        if matches!(transition, Transition::Completed) {
            if manual_harvest && HARVEST_ROUNDS.contains(&self.public.round) {
                return self.open_night_school_harvest();
            }
            self.finish_night_school_round()?;
            if let Some(pending) = self.pending() {
                return Ok(Transition::Paused(Box::new(pending.clone())));
            }
        }
        Ok(transition)
    }

    /// Validate one queued on-play choice against the recording owner's
    /// played area (fail-closed): the receipt index must name the same
    /// card, and that card's effect at the receipt effect index must be
    /// the same `OnPlayChoiceAndBonusGain` carrying exactly these options.
    fn firing_receipt_ok(&self, choice: &crate::pending::QueuedOnPlayChoice) -> bool {
        let Some(owner) = self.public.players.get(choice.owner) else {
            return false;
        };
        let Some(played_id) = owner.played_cards.get(choice.card_index) else {
            return false;
        };
        if played_id != &choice.source_card {
            return false;
        }
        let Some(def) = self.card_set.definition(&choice.source_card) else {
            return false;
        };
        let Some(crate::cards::CardEffect::OnPlayChoiceAndBonusGain { options, .. }) =
            def.effects.get(choice.effect_index)
        else {
            return false;
        };
        let recorded: Vec<crate::pending::GainOption> = options
            .iter()
            .filter(|opt| opt.per_animal.is_none())
            .map(|opt| crate::pending::GainOption {
                good: opt.good,
                amount: opt.amount,
            })
            .collect();
        recorded == choice.options
    }

    /// Strictly collect the queued on-play choices of `pending` and
    /// re-validate every firing receipt (PR #3688 P1). Malformed JSON or
    /// a stale receipt fails closed with an error.
    fn validated_queued_on_play_choices(
        &self,
        pending: &PendingDecision,
    ) -> Result<Vec<crate::pending::QueuedOnPlayChoice>, String> {
        let entries = crate::pending::queued_on_play_choices(&pending.context)?;
        if entries.iter().all(|choice| self.firing_receipt_ok(choice)) {
            Ok(entries)
        } else {
            Err("queued on-play choice receipt mismatch".into())
        }
    }

    /// Hand the whole queue to the currently pending (nested) decision
    /// opened by the resolution being resumed, keeping the child's own
    /// continuation untouched. The PostWork/FreeRenovation suffix is
    /// carried by the child continuation itself (see `resume_room_event`),
    /// so the suffix runs only after the child's own finish.
    fn transfer_queued_on_play_choices(
        &mut self,
        queued: Vec<crate::pending::QueuedOnPlayChoice>,
        _suffix: crate::pending::Continuation,
    ) -> Result<Transition, String> {
        let Some(child) = self.pending.as_mut() else {
            return Err("no pending decision to receive queued on-play choices".into());
        };
        crate::pending::set_queued_on_play_choices(&mut child.context, queued)?;
        Ok(Transition::Paused(Box::new(child.clone())))
    }

    /// Open the head queued on-play choice as its own `ChooseGain`
    /// decision for the recorded owner, carrying the caller's suffix as
    /// its continuation; the remaining queue stays on the opened
    /// decision so no queued choice is lost between chain links.
    fn open_queued_on_play_choice(
        &mut self,
        queued: Vec<crate::pending::QueuedOnPlayChoice>,
        suffix: crate::pending::Continuation,
    ) -> Result<Transition, String> {
        let mut entries = queued.into_iter();
        let head = entries
            .next()
            .ok_or_else(|| "no queued on-play choice to open".to_string())?;
        let mut context = serde_json::json!({
            "card": head.source_card.clone(),
            "phase": "OnPlay",
            "card_index": head.card_index,
            "effect_index": head.effect_index,
        });
        crate::pending::set_queued_on_play_choices(&mut context, entries.collect())?;
        let mut dec = PendingDecision::new(
            self.next_decision_id,
            head.owner,
            PendingKind::ChooseGain {
                source_card: head.source_card.clone(),
                options: head.options.clone(),
            },
            String::new(),
            context,
        );
        self.next_decision_id += 1;
        dec.state_hash_before = self.state_hash();
        dec.continuation = suffix;
        self.pending = Some(dec.clone());
        Ok(Transition::Paused(Box::new(dec)))
    }
}

//! Room-event-aware pending decision resolution and replay.
//! Extracted from `src/model/pending_resume.rs` with no behavior changes.

use super::super::*;

impl Game {
    fn validate_continuation_space_availability(
        &self,
        continuation: &crate::pending::Continuation,
        allow_occupied: bool,
    ) -> Result<(), String> {
        let check_space =
            |player: usize, space: Space, space_applied: bool| -> Result<(), String> {
                let available = self.available_spaces_for_resume();
                let space_available = if space.is_card_action_space() {
                    self.card_space_enterable_for_resume(space, player)
                } else {
                    available.contains(&space)
                };
                let occupied_reentry_allowed = allow_occupied
                    && self.public.used.contains(&space)
                    && !matches!(space, Space::TravelingPlayers | Space::MeetingPlace);
                if space_applied {
                    if !self.public.used.contains(&space) {
                        return Err(format!(
                            "resume claims space {space:?} already applied, but it is not marked used"
                        ));
                    }
                } else if !space_available
                    && !occupied_reentry_allowed
                    && !self.passive_shared_space_allowed(player, space)
                {
                    return Err(format!(
                        "resume cannot use space {space:?}: not available at resume time"
                    ));
                }
                Ok(())
            };
        match continuation {
            crate::pending::Continuation::PostWork {
                player,
                completion,
                resume,
            } => {
                let space = self
                    .canonical_typed_action(&completion.action)?
                    .map_or(completion.action.space, |action| action.space);
                check_space(*player, space, resume.space_applied)
            }
            crate::pending::Continuation::BeforeWork {
                player, completion, ..
            }
            | crate::pending::Continuation::AfterActionExecution { player, completion } => {
                let space = self
                    .canonical_typed_action(&completion.action)?
                    .map_or(completion.action.space, |action| action.space);
                check_space(*player, space, false)
            }
            crate::pending::Continuation::Nested {
                inner,
                outer,
                allow_occupied: nested_allow,
            } => {
                self.validate_continuation_space_availability(
                    inner,
                    allow_occupied || *nested_allow,
                )?;
                self.validate_continuation_space_availability(outer, allow_occupied)
            }
            _ => Ok(()),
        }
    }

    fn resume_nested_continuation(
        &mut self,
        inner: crate::pending::Continuation,
        outer: crate::pending::Continuation,
        allow_occupied: bool,
        stop_before_harvest: Option<Space>,
    ) -> Result<Transition, String> {
        let inner_transition = match inner {
            crate::pending::Continuation::None => Transition::Completed,
            crate::pending::Continuation::PostWork {
                player,
                resume,
                completion,
            } => self.resume_post_work_impl(
                player,
                resume,
                *completion,
                None,
                false,
                Some((&outer, allow_occupied)),
            )?,
            crate::pending::Continuation::BeforeWork {
                player,
                stage,
                next_owner,
                next_card_index,
                completion,
            } => self.resume_before_work_impl(
                player,
                stage,
                next_owner,
                next_card_index,
                *completion,
                Some((&outer, allow_occupied)),
            )?,
            crate::pending::Continuation::AfterActionExecution { player, completion } => {
                self.resume_after_action_execution(
                    player,
                    *completion,
                    Some((&outer, allow_occupied)),
                )?
            }
            crate::pending::Continuation::Nested {
                inner: deep_inner,
                outer: deep_outer,
                allow_occupied: deep_allow,
            } => {
                let combined_outer = crate::pending::Continuation::Nested {
                    inner: deep_outer,
                    outer: Box::new(outer),
                    allow_occupied,
                };
                return self.resume_nested_continuation(
                    *deep_inner,
                    combined_outer,
                    allow_occupied || deep_allow,
                    stop_before_harvest,
                );
            }
            _ => return Err("unsupported nested continuation".into()),
        };
        if matches!(inner_transition, Transition::Paused(_)) {
            return Ok(inner_transition);
        }
        match outer {
            crate::pending::Continuation::None => Ok(self
                .pending()
                .map_or(Transition::Completed, |next| {
                    Transition::Paused(Box::new(next.clone()))
                })),
            crate::pending::Continuation::PostWork {
                player,
                resume,
                completion,
            } => self.resume_post_work(player, resume, *completion, stop_before_harvest, false),
            crate::pending::Continuation::BeforeWork {
                player,
                stage,
                next_owner,
                next_card_index,
                completion,
            } => self.resume_before_work(player, stage, next_owner, next_card_index, *completion),
            crate::pending::Continuation::AfterActionExecution { player, completion } => {
                self.resume_after_action_execution(player, *completion, None)
            }
            crate::pending::Continuation::Nested {
                inner: next_inner,
                outer: next_outer,
                allow_occupied: next_allow,
            } => self.resume_nested_continuation(
                *next_inner,
                *next_outer,
                next_allow,
                stop_before_harvest,
            ),
            _ => Err("unsupported outer continuation".into()),
        }
    }

    pub(super) fn resume_pending_with_room_event(
        &mut self,
        resolution: PendingResolution,
        room_source: RoomEventSource<'_>,
    ) -> Result<Transition, String> {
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
            let effective_continuation = {
                let mut cursor = &pending.continuation;
                while let crate::pending::Continuation::Nested { inner, .. } = cursor {
                    cursor = inner;
                }
                cursor
            };
            let execution_site = if let crate::pending::Continuation::PostWork { resume, .. } =
                effective_continuation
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
                effective_continuation,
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
        self.validate_continuation_space_availability(&pending.continuation, false)?;
        let stop_before_harvest = match room_source {
            RoomEventSource::GrainSequenceBeforeHarvest => Some(Space::GrainSeeds),
            RoomEventSource::PostWorkBeforeHarvest(space) => Some(space),
            _ => None,
        };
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
                let room_event =
                    self.settle_a149_room_event(&state_snapshot, &pending, room_source)?;
                // Finish the saved suffix in the same rollback boundary as the
                // child's answer, before advancing the original work chain.
                if let Some(tail) = pending.context.get("ordered_effects") {
                    // A nested Paper Knife draw must finish before the
                    // siblings of the granted purchase. Preserve their
                    // original cursor through all of its decisions.
                    if let Some(child) = self.pending.as_mut() {
                        if !crate::paper_knife::is_child(child) {
                            return Err(
                                "cannot resume an ordered suffix over another decision".into()
                            );
                        }
                        child.context["ordered_effects"] = tail.clone();
                    } else {
                        let effective = {
                            let mut cursor = &pending.continuation;
                            while let crate::pending::Continuation::Nested { inner, .. } = cursor {
                                cursor = inner;
                            }
                            cursor
                        };
                        if !matches!(
                            effective,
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
                Ok(room_event)
            });
        let room_event = match apply_result {
            Ok(event) => event,
            Err(error) => {
                *self = state_snapshot;
                return Err(error);
            }
        };
        let transition = match continuation {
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
                            && crate::round_boundary::acquirer_offer(&pending).is_some()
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
                let next = if let Some(child) = self.pending() {
                    Ok(Transition::Paused(Box::new(child.clone())))
                } else if resume_interrupt {
                    self.advance_free_renovation(
                        player,
                        &previous,
                        crate::card_effect_meta::TriggerPhase::Interrupt,
                    )
                } else {
                    Ok(Transition::Completed)
                };
                match next {
                    Ok(transition) => transition,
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
            } => match self.resume_before_work(
                player,
                stage,
                next_owner,
                next_card_index,
                *completion,
            ) {
                Err(err) => {
                    *self = state_snapshot;
                    return Err(err);
                }
                Ok(t) => t,
            },
            crate::pending::Continuation::PostWork {
                player,
                resume,
                completion,
            } => {
                // The `work` event for the paused action was already recorded at
                // pause time (with `after` = the paused hash), so only the
                // resolution event is appended here; it spans the whole resume.
                // A second pause during the resume returns Ok(Transition::Paused)
                // (commit_second_pause), which must propagate unchanged.
                if let Some(child) = self.pending.as_ref().filter(|decision| {
                    matches!(
                        decision.continuation,
                        crate::pending::Continuation::Nested { .. }
                    ) || decision.context.get("ordered_effects").is_some()
                        || crate::paper_knife::is_child(decision)
                        // E167: the next affected player's queued choice
                        // suspends the work step the same way.
                        || decision.is_e167_dairy_offer()
                        // D096: the next improvement offer from a multi-room build.
                        || decision.is_d096_improvement_offer()
                        // A131: the next free-occupation-play offer of the
                        // same build's up-to-2 grant suspends it too.
                        || decision.is_a131_craft_offer()
                        || (decision.context.get("site_manager_oven_purchase").is_some()
                            && crate::baking_capability::typed_bake_grant_is_genuine(self, decision))
                }) {
                    // Only a decision from this chosen group suspends the
                    // original work step. Record that resolution below.
                    Transition::Paused(Box::new(child.clone()))
                } else {
                    let mut completion = *completion;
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
                        if let Err(error) =
                            self.apply_b130_full_peasant(player, &mut completion, &resolution)
                        {
                            *self = state_snapshot;
                            return Err(error);
                        }
                    }
                    // B152 駆け出し画家: same commit rewrite onto the chosen
                    // empty target space (Small Theater / Lessons), so Day
                    // Laborer is vacated exactly once.
                    if pending.is_junior_artist_offer() {
                        if let Err(error) =
                            self.apply_b152_junior_artist(player, &mut completion, &resolution)
                        {
                            *self = state_snapshot;
                            return Err(error);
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
                    match self.resume_post_work(
                        player,
                        resume,
                        completion,
                        stop_before_harvest,
                        pending.is_stock_protector_offer()
                            && matches!(&resolution, PendingResolution::Custom { payload } if payload["confirmed"] == true),
                    ) {
                        Err(err) => {
                            // Restore all state on error
                            *self = state_snapshot;
                            return Err(err);
                        }
                        Ok(t) => t,
                    }
                }
            }
            crate::pending::Continuation::AfterActionExecution { player, completion } => {
                match self.resume_after_action_execution(player, *completion, None) {
                    Err(err) => {
                        *self = state_snapshot;
                        return Err(err);
                    }
                    Ok(t) => t,
                }
            }
            crate::pending::Continuation::Nested {
                inner,
                outer,
                allow_occupied,
            } => {
                if let Some(child) = self.pending.as_ref().filter(|decision| {
                    decision.context.get("ordered_effects").is_some()
                        || crate::paper_knife::is_child(decision)
                        || decision.is_e167_dairy_offer()
                        || decision.is_d096_improvement_offer()
                        || decision.is_a131_craft_offer()
                        || (decision.context.get("site_manager_oven_purchase").is_some()
                            && crate::baking_capability::typed_bake_grant_is_genuine(self, decision))
                }) {
                    let mut child = child.clone();
                    if matches!(child.continuation, crate::pending::Continuation::None) {
                        child.continuation = crate::pending::Continuation::Nested {
                            inner,
                            outer,
                            allow_occupied,
                        };
                        child.state_hash_before = self.state_hash();
                        self.pending = Some(child.clone());
                    }
                    Transition::Paused(Box::new(child))
                } else {
                    match self.resume_nested_continuation(
                        *inner,
                        *outer,
                        allow_occupied,
                        stop_before_harvest,
                    ) {
                        Err(err) => {
                            *self = state_snapshot;
                            return Err(err);
                        }
                        Ok(t) => t,
                    }
                }
            }
            crate::pending::Continuation::AfterWorkPhaseRooms => {
                let manual = matches!(resolution, PendingResolution::WorkPhaseRoomsManual { .. });
                if let Err(err) = self.resume_after_work_phase_rooms(manual) {
                    *self = state_snapshot;
                    return Err(err);
                }
                self.pending().map_or(Transition::Completed, |next| {
                    Transition::Paused(Box::new(next.clone()))
                })
            }
            crate::pending::Continuation::ReturningHome(cont) => {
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
                    || crate::returning_home::night_school_fireplace(&pending).is_some();
                let answer = match &resolution {
                    PendingResolution::Custom { payload } => Some(payload),
                    _ => None,
                };
                let manual_harvest = pending.context["night_school_manual"] == true
                    || answer.is_some_and(|payload| payload["manual_harvest"] == true);
                let source = if night_school {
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
                        .map(str::to_owned)
                } else {
                    None
                };

                let result = (|| {
                    if night_school || paper_maker {
                        let child = if let Some(mut child) = self.pending.take() {
                            if !child.is_b109_occupation_offer() {
                                return Err(
                                    "unexpected child of the Night-School Student decision".into(),
                                );
                            }
                            child.context["night_school_parent"] = serde_json::Value::Bool(true);
                            child.context["night_school_deferred_play"] = serde_json::json!(source);
                            Some(child)
                        } else if source.as_deref() == Some("D095") {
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
                        } else if source.as_deref() == Some("A139") {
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
                    let archway = crate::returning_home::is_archway_offer(&pending);
                    if (copy
                        || archway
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
                        if copy {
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
                                || archway)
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
        // The resolution event spans the whole resume, so it is logged last:
        // before == the paused hash the event chain already reached, after ==
        // the final (resumed) state.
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
}

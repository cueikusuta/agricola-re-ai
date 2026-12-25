//! Pending decision inspection, resolution, replay, and post-work resumption.
//! Split from `src/model.rs` with no behavior changes.

use super::*;

impl Game {
    /// Returns true if there is a pending decision awaiting resolution.
    pub fn has_pending(&self) -> bool {
        self.pending.is_some()
    }

    /// Get a reference to the pending decision.
    pub fn pending(&self) -> Option<&PendingDecision> {
        self.pending.as_ref()
    }

    /// Get a mutable reference to the pending decision.
    pub fn pending_mut(&mut self) -> Option<&mut PendingDecision> {
        self.pending.as_mut()
    }

    /// Resolve the pending decision.
    /// The state_hash_before must match the current game state hash,
    /// otherwise returns Err (prevents replay attacks on suspended games).
    pub fn resolve_pending(&mut self, decision: PendingResolution) -> Result<(), String> {
        // Validate BEFORE touching the stored decision. Taking it first (the
        // previous behaviour) meant any rejected selection destroyed the
        // decision, so an invalid click could silently drop a pause. Every
        // fallible check now runs against `&self.pending` and leaves both the
        // decision and the game state byte-for-byte unchanged on rejection.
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
        pending.validate_resolution(&decision)?;
        // P1-1 FIX: the standalone API must not accept a paused WORK action.
        // Resolving a PostWork decision here would apply the choice but never
        // run the continuation (the paused work chain), so the state would stay
        // mid-action while the recorded `pending_resolution` event claims the
        // decision is complete — a replay would then run the continuation and
        // diverge (poststate hash mismatch). Only `resolve_pending_and_resume`
        // can complete a PostWork decision, and it records `from_resume: true`.
        if !matches!(pending.continuation, crate::pending::Continuation::None) {
            return Err(
                "pending continuation requires resolve_pending_and_resume, not resolve_pending"
                    .into(),
            );
        }
        // Field rewards can touch other seats. Keep standalone decisions as
        // atomic as the normal resume path, including any invalid payment.
        let previous = self.clone();
        let pending = self.pending.take().expect("checked above");
        let result = self
            .apply_pending_with_field_gains(&pending, &decision, &previous)
            .and_then(|()| self.record_pending_resolution(&pending, &decision, false, None));
        if result.is_err() {
            *self = previous;
        }
        result
    }

    /// Resolve the pending decision AND run its continuation (if any).
    /// This is the primary way to complete a paused action: the resolution
    /// is applied, then the stored continuation (e.g., finishing a work
    /// action's card-effect chain) is executed.
    pub fn resolve_pending_and_resume(
        &mut self,
        resolution: PendingResolution,
    ) -> Result<Transition, String> {
        self.resume_pending_with_room_event(resolution, RoomEventSource::Live)
    }

    /// The harvest projection doesn't advance workers or stamp a continuation.
    /// It still settles the exact granted rooms before giving a feeding quote.
    pub(crate) fn preview_pending_room_event(
        &mut self,
        resolution: PendingResolution,
    ) -> Result<Transition, String> {
        self.resume_pending_with_room_event(resolution, RoomEventSource::Preview)
    }

    /// Preview an A073 answer without starting feeding on the discarded clone.
    pub(crate) fn preview_resume_a073_sow(
        &mut self,
        resolution: PendingResolution,
        space: Space,
    ) -> Result<Transition, String> {
        self.resume_pending_with_room_event(
            resolution,
            RoomEventSource::PostWorkBeforeHarvest(space),
        )
    }

    pub(crate) fn preview_resume_grain_sequence(
        &mut self,
        resolution: PendingResolution,
    ) -> Result<Transition, String> {
        self.resume_pending_with_room_event(resolution, RoomEventSource::GrainSequenceBeforeHarvest)
    }

    pub(crate) fn preview_resume_lesson_animal_purchase(
        &mut self,
        resolution: PendingResolution,
        space: Space,
    ) -> Result<Transition, String> {
        if !crate::space_use_extra_action_ops::is_lessons_space(space) {
            return Err("expected an A168 Lessons space".into());
        }
        self.resume_pending_with_room_event(
            resolution,
            RoomEventSource::PostWorkBeforeHarvest(space),
        )
    }

    /// Stop a disposable E144 projection before manual feeding.
    pub(crate) fn preview_resume_wares_salesman(
        &mut self,
        resolution: PendingResolution,
        space: Space,
    ) -> Result<Transition, String> {
        if !self
            .pending()
            .is_some_and(|pending| pending.wares_salesman_options().is_some())
        {
            return Err("expected a Wares Salesman choice".into());
        }
        self.resume_pending_with_room_event(
            resolution,
            RoomEventSource::PostWorkBeforeHarvest(space),
        )
    }

    /// Stop a disposable projection after A108's wood-space work, before the
    /// human submits feeding or breeding. The committed path uses live resume.
    pub(crate) fn preview_resume_mushroom_exchange(
        &mut self,
        resolution: PendingResolution,
        space: Space,
    ) -> Result<Transition, String> {
        if !matches!(space, Space::Forest | Space::Copse | Space::Grove) {
            return Err("expected an A108 wood accumulation space".into());
        }
        self.resume_pending_with_room_event(
            resolution,
            RoomEventSource::PostWorkBeforeHarvest(space),
        )
    }

    /// Finish the offered Shelter choice on a disposable final-worker projection.
    pub(crate) fn preview_resume_shelter(
        &mut self,
        resolution: PendingResolution,
    ) -> Result<Transition, String> {
        let pending = self.pending().ok_or("Shelter decision is not pending")?;
        let matching_choice = match &resolution {
            PendingResolution::BuildStable { .. } => {
                crate::on_play_real_actions::shelter_pending_sites(self, pending).is_some()
            }
            PendingResolution::ChooseGain { .. } => {
                crate::on_play_real_actions::shelter_preceding_cottar(self, pending)
            }
            _ => false,
        };
        if !matching_choice {
            return Err("expected the recorded Shelter choice".into());
        }
        let crate::pending::Continuation::PostWork { completion, .. } = &pending.continuation
        else {
            return Err("Shelter requires a worker continuation".into());
        };
        let space = completion.action.space;
        self.resume_pending_with_room_event(
            resolution,
            RoomEventSource::PostWorkBeforeHarvest(space),
        )
    }

    /// Resolve an A003 answer on a disposable clone without entering harvest.
    pub(crate) fn preview_resume_paper_knife(
        &mut self,
        resolution: PendingResolution,
        space: Space,
    ) -> Result<Transition, String> {
        if !crate::paper_knife::worker_play_space(Some(space))
            && !self.pending().is_some_and(|pending| {
                matches!(&pending.continuation, crate::pending::Continuation::PostWork { completion, .. }
                    if completion.action.space == space)
                    && (crate::paper_knife::web_sequence_offer(self, pending).is_some()
                        || crate::paper_knife::fishing_sibling_default(pending).is_some())
            })
        {
            return Err("expected a Paper Knife worker space or granted choice".into());
        }
        self.resume_pending_with_room_event(
            resolution,
            RoomEventSource::PostWorkBeforeHarvest(space),
        )
    }

    /// Leave staged Farmland work at the real pre-harvest boundary.
    pub(crate) fn preview_resume_farmland_plows(
        &mut self,
        resolution: PendingResolution,
    ) -> Result<Transition, String> {
        self.resume_pending_with_room_event(
            resolution,
            RoomEventSource::PostWorkBeforeHarvest(Space::Farmland),
        )
    }

    /// Only replay may choose the historical rules for an unannotated A149
    /// event. Live pending input can never supply the replay override.
    pub(crate) fn replay_pending_room_event(
        &mut self,
        resolution: PendingResolution,
        recorded: Option<&crate::room_renovation_events::RoomConstructionEvent>,
        expected_after: &str,
    ) -> Result<Transition, String> {
        self.resume_pending_with_room_event(
            resolution,
            RoomEventSource::Replay {
                recorded,
                expected_after,
            },
        )
    }

    fn resume_pending_with_room_event(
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
            crate::pending::Continuation::None
                if crate::returning_home::is_night_school_harvest(&pending) =>
            {
                self.pending().map_or(Transition::Completed, |next| {
                    Transition::Paused(Box::new(next.clone()))
                })
            }
            crate::pending::Continuation::None => Transition::Completed,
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
                    decision.context.get("ordered_effects").is_some()
                        || crate::paper_knife::is_child(decision)
                        // E167: the next affected player's queued choice
                        // suspends the work step the same way.
                        || decision.is_e167_dairy_offer()
                        // A131: the next free-occupation-play offer of the
                        // same build's up-to-2 grant suspends it too.
                        || decision.is_a131_craft_offer()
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
                    match self.resume_post_work(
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
            crate::pending::Continuation::ReturningHome(cont) => {
                let night_school = crate::returning_home::is_night_school_offer(&pending);
                let farmland = crate::returning_home::is_paid_farmland_offer(&pending);
                let d097_free = crate::returning_home::is_d097_free_occupation_offer(&pending);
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
                    if (copy || night_school || farmland || d097_free || paper_maker || follow_up)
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
                            if !(night_school || farmland || d097_free || copy)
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

    /// Execute the post-work continuation after a decision resolves.
    fn resume_post_work(
        &mut self,
        player: usize,
        resume: crate::pending::PostWorkResume,
        mut completion: crate::pending::WorkCompletion,
        stop_before_harvest: Option<Space>,
        keep_fencing_actor: bool,
    ) -> Result<Transition, String> {
        if let Some(action) = self.canonical_typed_action(&completion.action)? {
            completion.action = action;
        }
        // The paused space must still be legal at resume time: a stale save (or
        // a tampered one) must not smuggle a space that is no longer revealed /
        // available into `used`. `available_spaces()` re-applies the same
        // revealed/unused/mutual-exclusion filters the original apply used
        // (Issue #268 R2-P1-1). `self.pending` is already cleared by the caller.
        // Round 2 P1-1: a second-segment resume (explicit `space_applied`
        // state, stamped only by the engine itself) re-joins its own already-
        // used space; the consistency it claims is enforced instead of a
        // blanket "any used space is resumable" bypass, which would let a
        // stale save resume onto another player's used space.
        let space = completion.action.space;
        let available = self.available_spaces();
        let space_available = if space.is_card_action_space() {
            self.card_space_enterable_for_resume(space, player)
        } else {
            available.contains(&space)
        };
        if resume.space_applied {
            if !self.public.used.contains(&space) {
                return Err(format!(
                    "resume claims space {space:?} already applied, but it is not marked used"
                ));
            }
        } else if !space_available && !self.passive_shared_space_allowed(player, space) {
            // A025/A026 shared entry: same passive-gate exception as the
            // pre-resume re-check in `resolve_pending_and_resume` — the
            // target space is in `used` by definition when it is shared.
            return Err(format!(
                "resume cannot use space {space:?}: not available at resume time"
            ));
        }
        // Re-apply the work action to advance used/workers_placed and run
        // the harvest/breeding/round-end logic that was deferred.
        // The completion struct holds everything we need.
        let mut next = self.clone();
        // The space/worker bookkeeping happens exactly once per logical
        // action: here in the first segment. A second segment
        // (`space_applied == true`) must find it already in place — enforced
        // by the guard above — and must not re-apply it (Round 2 P0-2).
        if !resume.space_applied {
            // Use the same typed commit as the one-shot path. In particular,
            // payment/reward may already have resolved before this pause, but
            // registry occupancy and ordinary worker history commit here once.
            let typed_commit = next.commit_typed_card_action(
                player,
                &completion.action,
                &completion.previous_player,
            )?;
            if !typed_commit {
                if let crate::engine::Detail::UseCardActionSpace { card_id } =
                    &completion.action.detail
                {
                    next.commit_card_action_space_placement(player, card_id);
                } else {
                    // Same shared bookkeeping as the one-shot apply path (A025
                    // chronological-first record, occupant counts, used set).
                    next.consume_bassinet_share(player, completion.action.space);
                    next.commit_work_action(player, &completion.action)?;
                    next.record_work_phase_commit(
                        player,
                        completion.action.space,
                        &completion.previous_player,
                    );
                }
            }
        }
        let will_harvest = next.public.workers_placed == next.public.work_quota
            && HARVEST_ROUNDS.contains(&next.public.round);

        // P0-2: Re-run the remaining card-effect dispatchers from the pause point.
        // The dispatchers run in order: AfterHarvestBake -> AfterClayConstruction -> AfterWorker.
        // Each dispatcher runs After phase then Interrupt phase. The pause occurred in the
        // Interrupt phase of `resume.step`. We must:
        // 1. For the step where we paused: resume the Interrupt phase from `resume.after`.
        // 2. For subsequent steps: run them fully.
        //
        // We inline the dispatcher logic here with resume support to avoid duplicating
        // the full dispatcher signatures.

        let card_set = next.card_set.clone();
        let mut cards = next.cards.clone();
        let mut players = next.public.players.clone();
        let mut improvement_market = next.public.improvement_market.clone();
        let mut delayed_well = next.delayed_well.clone();
        let mut well_food_schedule = next.public.well_food_schedule.clone();
        let round = next.public.round;
        let used_spaces = next.public.used.clone();
        let mut event_budget = next.event_budget;
        let mut card_uses = next.public.card_uses.clone();
        let mut card_uses_game = next.public.card_uses_game.clone();
        let card_use_limits = next.card_use_limits.clone();
        let mut pending = next.pending.clone(); // Should be None after resolution

        // Determine which steps remain to run based on where we paused.
        let steps = [
            crate::pending::ChainStep::AfterCardPlay,
            crate::pending::ChainStep::AfterMinorFromHand,
            crate::pending::ChainStep::AfterHarvestBake,
            crate::pending::ChainStep::AfterBakeBread,
            crate::pending::ChainStep::AfterClayConstruction,
            crate::pending::ChainStep::AfterWorker,
            crate::pending::ChainStep::FinishPlacement,
        ];
        let start_index = steps.iter().position(|s| *s == resume.step).unwrap_or(0);

        for (i, &step) in steps.iter().enumerate().skip(start_index) {
            let is_paused_step = i == start_index;
            let after = if is_paused_step {
                Some(resume.after)
            } else {
                None
            };

            // Get the played_cards for this player before creating mutable context.
            let played_cards = players[player].played_cards.clone();
            // Clone players for all_players parameter to avoid borrow checker issues
            let all_players = players.clone();

            match step {
                crate::pending::ChainStep::FinishPlacement => {}
                crate::pending::ChainStep::AfterCardPlay => {
                    let prev_len = completion.previous_player.played_cards.len();
                    if prev_len < played_cards.len() {
                        let played_minor_improvement =
                            played_cards.iter().skip(prev_len).any(|card_id| {
                                card_set.definition(card_id).is_some_and(|card| {
                                    card.kind == crate::cards::CardKind::MinorImprovement
                                })
                            });
                        for (card_index, card_id) in played_cards.iter().enumerate() {
                            let Some(card) = card_set.definition(card_id) else {
                                continue;
                            };
                            for (effect_index, effect) in card.effects.iter().enumerate() {
                                let pos = crate::pending::ChainPosition {
                                    card_index,
                                    effect_index,
                                };
                                if after.is_some_and(|a| pos <= a) {
                                    continue;
                                }
                                if card_index < prev_len {
                                    if played_minor_improvement {
                                        if let crate::cards::CardEffect::AfterImprovementChooseGain {
                                            options,
                                        } = effect
                                        {
                                            let mut dec = crate::pending::PendingDecision::new(
                                                next.next_decision_id,
                                                player,
                                                crate::pending::PendingKind::ChooseGain {
                                                    source_card: card_id.clone(),
                                                    options: options
                                                        .iter()
                                                        .map(|&(good, amount)| {
                                                            crate::pending::GainOption {
                                                                good,
                                                                amount,
                                                            }
                                                        })
                                                        .collect(),
                                                },
                                                String::new(),
                                                serde_json::json!({
                                                    "card_index": card_index,
                                                    "effect_index": effect_index,
                                                    "phase": "Interrupt",
                                                }),
                                            );
                                            next.next_decision_id += 1;
                                            next.cards = cards;
                                            next.public.players = players;
                                            next.public.improvement_market = improvement_market;
                                            next.delayed_well = delayed_well;
                                            next.public.well_food_schedule = well_food_schedule;
                                            next.event_budget = event_budget;
                                            next.public.card_uses = card_uses;
                                            next.public.card_uses_game = card_uses_game;
                                            dec.state_hash_before = next.state_hash();
                                            dec.continuation = crate::pending::Continuation::PostWork {
                                                player,
                                                resume: crate::pending::PostWorkResume {
                                                    step: crate::pending::ChainStep::AfterCardPlay,
                                                    phase:
                                                        crate::card_events::TriggerPhase::Interrupt,
                                                    after: pos,
                                                    space_applied: resume.space_applied,
                                                },
                                                completion: Box::new(completion),
                                            };
                                            next.pending = Some(dec.clone());
                                            *self = next;
                                            return Ok(Transition::Paused(Box::new(dec)));
                                        }
                                    }
                                } else if let crate::cards::CardEffect::OnPlayRenovate {
                                    cost,
                                    optional: true,
                                    target_house,
                                } = effect
                                {
                                    if let Some(kind) = crate::engine::renovation_offer(
                                        &players[player],
                                        &next.card_set,
                                        card_id,
                                        *cost,
                                        *target_house,
                                    ) {
                                        let mut dec = crate::pending::PendingDecision::new(
                                            next.next_decision_id,
                                            player,
                                            kind,
                                            String::new(),
                                            serde_json::json!({
                                                "card_index": card_index,
                                                "effect_index": effect_index,
                                                "phase": "After",
                                            }),
                                        );
                                        next.next_decision_id += 1;
                                        next.cards = cards;
                                        next.public.players = players;
                                        next.public.improvement_market = improvement_market;
                                        next.delayed_well = delayed_well;
                                        next.public.well_food_schedule = well_food_schedule;
                                        next.event_budget = event_budget;
                                        next.public.card_uses = card_uses;
                                        next.public.card_uses_game = card_uses_game;
                                        dec.state_hash_before = next.state_hash();
                                        dec.continuation = crate::pending::Continuation::PostWork {
                                            player,
                                            resume: crate::pending::PostWorkResume {
                                                step: crate::pending::ChainStep::AfterCardPlay,
                                                phase: crate::card_events::TriggerPhase::After,
                                                after: pos,
                                                space_applied: true,
                                            },
                                            completion: Box::new(completion),
                                        };
                                        next.pending = Some(dec.clone());
                                        *self = next;
                                        return Ok(Transition::Paused(Box::new(dec)));
                                    }
                                }
                                if card_index >= prev_len {
                                    if let Some(mut dec) =
                                        crate::on_play_real_actions::post_play_offer(
                                            card,
                                            &players[player],
                                            completion.action.space,
                                            card_index,
                                            effect_index,
                                        )
                                    {
                                        dec.id = next.next_decision_id;
                                        next.next_decision_id =
                                            dec.id.checked_add(1).ok_or("decision ID overflow")?;
                                        next.cards = cards;
                                        next.public.players = players;
                                        next.public.improvement_market = improvement_market;
                                        next.delayed_well = delayed_well;
                                        next.public.well_food_schedule = well_food_schedule;
                                        next.event_budget = event_budget;
                                        next.public.card_uses = card_uses;
                                        next.public.card_uses_game = card_uses_game;
                                        return self.commit_second_pause(
                                            next,
                                            &dec,
                                            player,
                                            step,
                                            &completion,
                                        );
                                    }
                                }
                                if let crate::cards::CardEffect::OnPlayChooseAnimalDoubleIfRoundAtMost {
                                    max_round,
                                } = effect
                                {
                                    // E138: mandatory species choice when the
                                    // newly played card fires (round bound and
                                    // at least one kept animal); otherwise the
                                    // card simply stays played with no gain.
                                    if let Some(mut dec) =
                                        crate::card_events::build_choose_animal_double_decision(
                                            &players[player],
                                            player,
                                            card_id,
                                            round,
                                            *max_round,
                                        )
                                    {
                                        dec.id = next.next_decision_id;
                                        dec.context = serde_json::json!({
                                            "card_index": card_index,
                                            "effect_index": effect_index,
                                            "phase": "After",
                                        });
                                        next.next_decision_id += 1;
                                        next.cards = cards;
                                        next.public.players = players;
                                        next.public.improvement_market = improvement_market;
                                        next.delayed_well = delayed_well;
                                        next.public.well_food_schedule = well_food_schedule;
                                        next.event_budget = event_budget;
                                        next.public.card_uses = card_uses;
                                        next.public.card_uses_game = card_uses_game;
                                        dec.state_hash_before = next.state_hash();
                                        dec.continuation = crate::pending::Continuation::PostWork {
                                            player,
                                            resume: crate::pending::PostWorkResume {
                                                step: crate::pending::ChainStep::AfterCardPlay,
                                                phase: crate::card_events::TriggerPhase::After,
                                                after: pos,
                                                space_applied: true,
                                            },
                                            completion: Box::new(completion),
                                        };
                                        next.pending = Some(dec.clone());
                                        *self = next;
                                        return Ok(Transition::Paused(Box::new(dec)));
                                    }
                                }
                            }
                        }
                    }
                }
                crate::pending::ChainStep::AfterMinorFromHand => {
                    // No worker dispatcher has run yet. A prior card play
                    // decision (e.g. renovate then pass left) is now settled.
                    if let Some((_, mut dec)) = crate::field_sow_special_ops::after_minor_plow_offer(
                        &card_set,
                        &completion.previous_player,
                        &players[player],
                        completion.action.space,
                        &completion.action.detail,
                        after,
                    ) {
                        dec.id = next.next_decision_id;
                        next.next_decision_id =
                            dec.id.checked_add(1).ok_or("decision ID overflow")?;
                        return self.commit_second_pause(next, &dec, player, step, &completion);
                    }
                    if let Some(mut dec) =
                        crate::card_events::maybe_offer_after_improvement_printed_cost_for_action(
                            &completion.action.detail,
                            &mut players,
                            player,
                            &card_set,
                            &mut card_uses_game,
                            &mut event_budget,
                            round,
                        )?
                    {
                        dec.id = next.next_decision_id;
                        next.next_decision_id =
                            dec.id.checked_add(1).ok_or("decision ID overflow")?;
                        next.public.players = players;
                        next.cards = cards;
                        next.public.improvement_market = improvement_market;
                        next.delayed_well = delayed_well;
                        next.public.well_food_schedule = well_food_schedule;
                        next.event_budget = event_budget;
                        next.public.card_uses = card_uses;
                        next.public.card_uses_game = card_uses_game;
                        return self.commit_second_pause(next, &dec, player, step, &completion);
                    }
                }
                crate::pending::ChainStep::AfterHarvestBake
                | crate::pending::ChainStep::AfterBakeBread => {
                    // Only run if this action actually baked bread.
                    if completion.site_manager_baked
                        || is_bake_bread_detail(&completion.action.detail)
                    {
                        let mut ctx = crate::card_events::DispatchContext {
                            card_set: &card_set,
                            player: &mut players[player],
                            card_accumulations: &mut next.public.card_accumulations,
                            cards: &mut cards,
                            improvement_market: &mut improvement_market,
                            delayed_well: &mut delayed_well,
                            round,
                            // The real round start player: a first-person-of-round
                            // condition (e.g. A018) must keep its meaning through
                            // the resume scan too.
                            start_player: next.public.start_player,
                            used_spaces: &used_spaces,
                            well_food_schedule: Some(&mut well_food_schedule),
                            accumulations: None,
                            animal_accumulations: None,
                            event_budget: &mut event_budget,
                            card_uses: &mut card_uses,
                            card_uses_game: &mut card_uses_game,
                            card_use_limits: &card_use_limits,
                            pending: &mut pending,
                            actor: player,
                            card_owner: player,
                            beneficiary: player,
                            pause_permitted: true,
                            previous_accumulations: None,
                            previous_animal_accumulations: None,
                            worker_ordinal: 0,
                            animal_accumulations_mut: None,
                            space_extra_goods: None,
                            player_count: next.public.players.len(),
                        };
                        let trigger = crate::card_events::PhaseTriggerData {
                            space: None,
                            improvement: None,
                            baked: true,
                            previous_player: None,
                            used_spaces: used_spaces.clone(),
                            site: if step == crate::pending::ChainStep::AfterBakeBread {
                                crate::registry::EventKind::AfterBakeBread
                            } else {
                                crate::registry::EventKind::Bake
                            },
                            event_kind: if step == crate::pending::ChainStep::AfterBakeBread {
                                crate::registry::EventKind::AfterBakeBread
                            } else {
                                crate::registry::EventKind::Bake
                            },
                            revealed_round_cards: Vec::new(),
                            c066_take_food_instead: false,
                            sow_detail: None,
                            worker_gain: None,
                            all_accumulated_animals_accommodated: false,
                            worker_is_last: false,
                        };
                        // After phase. If THIS is the paused step and the pause
                        // was in the After phase (a resolved ChooseTriggerOrder,
                        // Issue #270), the effects before the resume position
                        // were already applied by the resolution — continue
                        // strictly after `resume.after`. Otherwise run fully.
                        let after_transition = if is_paused_step
                            && resume.phase == crate::card_events::TriggerPhase::After
                        {
                            crate::card_events::resolve_phase_from(
                                &mut ctx,
                                player,
                                crate::card_events::TriggerPhase::After,
                                &trigger,
                                &played_cards,
                                after,
                                &all_players,
                                true, // post-work chain: allow ChooseTriggerOrder pause
                            )?
                        } else if is_paused_step {
                            // Interrupt-phase pause (classic #268): the After
                            // phase already completed before the pause.
                            crate::pending::Transition::Completed
                        } else {
                            crate::card_events::resolve_phase(
                                &mut ctx,
                                player,
                                crate::card_events::TriggerPhase::After,
                                &trigger,
                                &all_players,
                                true, // post-work chain: allow ChooseTriggerOrder pause
                            )?
                        };
                        if let Transition::Paused(p) = after_transition {
                            // A second pause during resume: commit the partially-resumed
                            // state and return Transition::Paused instead of erroring out.
                            next.public.players = players;
                            next.cards = cards;
                            next.public.improvement_market = improvement_market;
                            next.delayed_well = delayed_well;
                            next.public.well_food_schedule = well_food_schedule;
                            next.event_budget = event_budget;
                            next.public.card_uses = card_uses;
                            next.public.card_uses_game = card_uses_game;
                            return self.commit_second_pause(
                                next,
                                p.as_ref(),
                                player,
                                step,
                                &completion,
                            );
                        }
                        // Interrupt phase (resume only for an Interrupt-phase pause).
                        let transition = if let Some(after) = after {
                            if resume.phase == crate::card_events::TriggerPhase::Interrupt {
                                crate::card_events::resolve_phase_from(
                                    &mut ctx,
                                    player,
                                    crate::card_events::TriggerPhase::Interrupt,
                                    &trigger,
                                    &played_cards,
                                    Some(after),
                                    &all_players,
                                    true, // post-work chain: allow ChooseTriggerOrder pause
                                )?
                            } else {
                                crate::card_events::resolve_phase(
                                    &mut ctx,
                                    player,
                                    crate::card_events::TriggerPhase::Interrupt,
                                    &trigger,
                                    &all_players,
                                    true, // post-work chain: allow ChooseTriggerOrder pause
                                )?
                            }
                        } else {
                            crate::card_events::resolve_phase(
                                &mut ctx,
                                player,
                                crate::card_events::TriggerPhase::Interrupt,
                                &trigger,
                                &all_players,
                                true, // post-work chain: allow ChooseTriggerOrder pause
                            )?
                        };
                        if let Transition::Paused(p) = transition {
                            // A second pause during resume: commit the partially-resumed
                            // state and return Transition::Paused instead of erroring out.
                            next.public.players = players;
                            next.cards = cards;
                            next.public.improvement_market = improvement_market;
                            next.delayed_well = delayed_well;
                            next.public.well_food_schedule = well_food_schedule;
                            next.event_budget = event_budget;
                            next.public.card_uses = card_uses;
                            next.public.card_uses_game = card_uses_game;
                            return self.commit_second_pause(
                                next,
                                p.as_ref(),
                                player,
                                step,
                                &completion,
                            );
                        }
                    }
                }
                crate::pending::ChainStep::AfterClayConstruction => {
                    if !is_paused_step {
                        crate::card_events::dispatch_other_player_renovation(
                            &card_set,
                            player,
                            &completion.previous_player,
                            &mut players,
                            &mut event_budget,
                            &mut card_uses,
                            &card_use_limits,
                        )?;
                    }
                    let bought = players[player]
                        .improvements
                        .iter()
                        .copied()
                        .find(|i| !completion.previous_player.improvements.contains(i));
                    let mut ctx = crate::card_events::DispatchContext {
                        card_set: &card_set,
                        player: &mut players[player],
                        card_accumulations: &mut next.public.card_accumulations,
                        cards: &mut cards,
                        improvement_market: &mut improvement_market,
                        delayed_well: &mut delayed_well,
                        well_food_schedule: Some(&mut well_food_schedule),
                        round,
                        start_player: next.public.start_player,
                        accumulations: None,
                        animal_accumulations: None,
                        used_spaces: &used_spaces,
                        event_budget: &mut event_budget,
                        card_uses: &mut card_uses,
                        card_uses_game: &mut card_uses_game,
                        card_use_limits: &card_use_limits,
                        pending: &mut pending,
                        actor: player,
                        card_owner: player,
                        beneficiary: player,
                        pause_permitted: true,
                        previous_accumulations: None,
                        previous_animal_accumulations: None,
                        worker_ordinal: 0,
                        animal_accumulations_mut: None,
                        space_extra_goods: None,
                        player_count: next.public.players.len(),
                    };
                    let trigger = crate::card_events::PhaseTriggerData {
                        space: None,
                        improvement: bought,
                        baked: false,
                        previous_player: Some(completion.previous_player.clone()),
                        used_spaces: used_spaces.clone(),
                        site: crate::registry::EventKind::ClayConstruction,
                        event_kind: crate::registry::EventKind::ClayConstruction,
                        revealed_round_cards: Vec::new(),
                        c066_take_food_instead: false,
                        sow_detail: None,
                        worker_gain: None,
                        all_accumulated_animals_accommodated: false,
                        worker_is_last: placement
                            .is_some_and(|p| p.ordinal == next.public.work_quota[player]),
                    };
                    // After phase. If THIS is the paused step and the pause was
                    // in the After phase (resolved ChooseTriggerOrder, Issue
                    // #270), continue strictly after `resume.after`; classic
                    // #268 Interrupt pauses skip the After phase entirely.
                    let after_transition = if is_paused_step
                        && resume.phase == crate::card_events::TriggerPhase::After
                    {
                        crate::card_events::resolve_phase_from(
                            &mut ctx,
                            player,
                            crate::card_events::TriggerPhase::After,
                            &trigger,
                            &played_cards,
                            after,
                            &all_players,
                            true, // post-work chain: allow ChooseTriggerOrder pause
                        )?
                    } else if is_paused_step {
                        crate::pending::Transition::Completed
                    } else {
                        crate::card_events::resolve_phase(
                            &mut ctx,
                            player,
                            crate::card_events::TriggerPhase::After,
                            &trigger,
                            &all_players,
                            true, // post-work chain: allow ChooseTriggerOrder pause
                        )?
                    };
                    if let Transition::Paused(p) = after_transition {
                        // A second pause during resume: commit the partially-resumed
                        // state and return Transition::Paused instead of erroring out.
                        next.public.players = players;
                        next.cards = cards;
                        next.public.improvement_market = improvement_market;
                        next.delayed_well = delayed_well;
                        next.public.well_food_schedule = well_food_schedule;
                        next.event_budget = event_budget;
                        next.public.card_uses = card_uses;
                        next.public.card_uses_game = card_uses_game;
                        return self.commit_second_pause(
                            next,
                            p.as_ref(),
                            player,
                            step,
                            &completion,
                        );
                    }
                    // Interrupt phase (resume only for an Interrupt-phase pause).
                    let transition = if let Some(after) = after {
                        if resume.phase == crate::card_events::TriggerPhase::Interrupt {
                            crate::card_events::resolve_phase_from(
                                &mut ctx,
                                player,
                                crate::card_events::TriggerPhase::Interrupt,
                                &trigger,
                                &played_cards,
                                Some(after),
                                &all_players,
                                true, // post-work chain: allow ChooseTriggerOrder pause
                            )?
                        } else {
                            crate::card_events::resolve_phase(
                                &mut ctx,
                                player,
                                crate::card_events::TriggerPhase::Interrupt,
                                &trigger,
                                &all_players,
                                true, // post-work chain: allow ChooseTriggerOrder pause
                            )?
                        }
                    } else {
                        crate::card_events::resolve_phase(
                            &mut ctx,
                            player,
                            crate::card_events::TriggerPhase::Interrupt,
                            &trigger,
                            &all_players,
                            true, // post-work chain: allow ChooseTriggerOrder pause
                        )?
                    };
                    if let Transition::Paused(p) = transition {
                        return Err(format!("unexpected pause during resume: {p:?}"));
                    }
                }
                crate::pending::ChainStep::AfterWorker => {
                    let placement = completion.placement.as_ref();
                    let mut ctx = crate::card_events::DispatchContext {
                        card_set: &card_set,
                        player: &mut players[player],
                        card_accumulations: &mut next.public.card_accumulations,
                        cards: &mut cards,
                        improvement_market: &mut improvement_market,
                        delayed_well: &mut delayed_well,
                        // A140 ショベル運搬人 reads the OTHER clay accumulation
                        // at resolution time; the paused state already reflects
                        well_food_schedule: Some(&mut well_food_schedule),
                        // the core action's take, so the current public map is
                        // exactly what the original dispatch saw.
                        accumulations: Some(&mut next.public.accumulations),
                        animal_accumulations: Some(&next.public.animal_accumulations),
                        round,
                        start_player: next.public.start_player,
                        used_spaces: &used_spaces,
                        event_budget: &mut event_budget,
                        card_uses: &mut card_uses,
                        card_uses_game: &mut card_uses_game,
                        card_use_limits: &card_use_limits,
                        pending: &mut pending,
                        actor: player,
                        card_owner: player,
                        beneficiary: player,
                        pause_permitted: true,
                        previous_accumulations: placement.map(|p| &p.accumulations),
                        previous_animal_accumulations: placement.map(|p| &p.animal_accumulations),
                        worker_ordinal: placement.map_or(0, |p| p.ordinal),
                        animal_accumulations_mut: None,
                        space_extra_goods: None,
                        player_count: next.public.players.len(),
                    };
                    let sow_detail = if matches!(
                        completion.action.space,
                        Space::GrainSeeds
                            | Space::VegetableSeeds
                            | Space::GrainUtilization
                            | Space::Cultivation
                            | Space::Farmland
                    ) {
                        Some(completion.action.detail.clone())
                    } else {
                        None
                    };
                    let trigger = crate::card_events::PhaseTriggerData {
                        space: Some(completion.action.space),
                        improvement: None,
                        baked: false,
                        // A068 counts fences built by THIS action, so the
                        // resumed post-worker trigger needs the same
                        // pre-action snapshot the original dispatch used.
                        previous_player: Some(completion.previous_player.clone()),
                        used_spaces: used_spaces.clone(),
                        site: crate::registry::EventKind::WorkerPlaced,
                        event_kind: crate::registry::EventKind::WorkerPlaced,
                        revealed_round_cards: next.public.revealed.clone(),
                        c066_take_food_instead: false,
                        sow_detail,
                        worker_gain: completion.action.day_laborer_gain(),
                        all_accumulated_animals_accommodated:
                            crate::engine::action_accommodated_all_accumulated_animals(
                                &completion.action,
                            ),
                    };
                    // After phase. If THIS is the paused step and the pause was
                    // in the After phase (resolved ChooseTriggerOrder, Issue
                    // #270), continue strictly after `resume.after`; classic
                    // #268 Interrupt pauses skip the After phase entirely.
                    let after_transition = if is_paused_step
                        && resume.phase == crate::card_events::TriggerPhase::After
                    {
                        crate::card_events::resolve_phase_from(
                            &mut ctx,
                            player,
                            crate::card_events::TriggerPhase::After,
                            &trigger,
                            &played_cards,
                            after,
                            &all_players,
                            true, // post-work chain: allow ChooseTriggerOrder pause
                        )?
                    } else if is_paused_step {
                        crate::pending::Transition::Completed
                    } else {
                        crate::card_events::resolve_phase(
                            &mut ctx,
                            player,
                            crate::card_events::TriggerPhase::After,
                            &trigger,
                            &all_players,
                            true, // post-work chain: allow ChooseTriggerOrder pause
                        )?
                    };
                    if let Transition::Paused(p) = after_transition {
                        // A second pause during resume: commit the partially-resumed
                        // state and return Transition::Paused instead of erroring out.
                        next.public.players = players;
                        next.cards = cards;
                        next.public.improvement_market = improvement_market;
                        next.delayed_well = delayed_well;
                        next.public.well_food_schedule = well_food_schedule;
                        next.event_budget = event_budget;
                        next.public.card_uses = card_uses;
                        next.public.card_uses_game = card_uses_game;
                        return self.commit_second_pause(
                            next,
                            p.as_ref(),
                            player,
                            step,
                            &completion,
                        );
                    }
                    // Interrupt phase (resume only for an Interrupt-phase pause).
                    let transition = if let Some(after) = after {
                        if resume.phase == crate::card_events::TriggerPhase::Interrupt {
                            crate::card_events::resolve_phase_from(
                                &mut ctx,
                                player,
                                crate::card_events::TriggerPhase::Interrupt,
                                &trigger,
                                &played_cards,
                                Some(after),
                                &all_players,
                                true, // post-work chain: allow ChooseTriggerOrder pause
                            )?
                        } else {
                            crate::card_events::resolve_phase(
                                &mut ctx,
                                player,
                                crate::card_events::TriggerPhase::Interrupt,
                                &trigger,
                                &all_players,
                                true, // post-work chain: allow ChooseTriggerOrder pause
                            )?
                        }
                    } else {
                        crate::card_events::resolve_phase(
                            &mut ctx,
                            player,
                            crate::card_events::TriggerPhase::Interrupt,
                            &trigger,
                            &all_players,
                            true, // post-work chain: allow ChooseTriggerOrder pause
                        )?
                    };
                    if let Transition::Paused(p) = transition {
                        return Err(format!("unexpected pause during resume: {p:?}"));
                    }
                }
            }
        }

        // Write back the mutated state from the dispatcher run.
        next.public.players = players;
        next.cards = cards;
        next.public.improvement_market = improvement_market;
        next.delayed_well = delayed_well;
        next.public.well_food_schedule = well_food_schedule;
        next.event_budget = event_budget;
        next.public.card_uses = card_uses;
        next.public.card_uses_game = card_uses_game;
        next.pending = pending; // Should remain None
        crate::card_events::settle_family_growth(
            &mut next,
            player,
            self.public.players[player].family,
        )?;

        if resume.step != crate::pending::ChainStep::FinishPlacement && next.pending.is_none() {
            if let Some(mut offer) = crate::card_events::cord_maker_offer(
                &next.card_set,
                &next.public.players,
                space,
                completion.placement.as_ref().map(|p| &p.accumulations),
            ) {
                offer.id = next.next_decision_id;
                next.next_decision_id = offer.id.checked_add(1).ok_or("decision ID overflow")?;
                return self.commit_second_pause(
                    next,
                    &offer,
                    player,
                    crate::pending::ChainStep::FinishPlacement,
                    &completion,
                );
            }
            if let Some(mut offer) = crate::card_events::wares_salesman_work_offer(
                &next.card_set,
                &next.public.players,
                player,
                &completion.previous_player,
                &completion.action,
            ) {
                offer.id = next.next_decision_id;
                next.next_decision_id = offer.id.checked_add(1).ok_or("decision ID overflow")?;
                return self.commit_second_pause(
                    next,
                    &offer,
                    player,
                    crate::pending::ChainStep::FinishPlacement,
                    &completion,
                );
            }
        }

        if let Some(expected_space) = stop_before_harvest {
            if !will_harvest || space != expected_space {
                return Err("expected the specified final worker before harvest".into());
            }
            *self = next;
            return Ok(Transition::Completed);
        }

        if resume.step != crate::pending::ChainStep::FinishPlacement
            && !will_harvest
            && next.pending.is_none()
        {
            if let Some(mut offer) = next.stock_protector_offer(player, space, true) {
                offer.id = next.next_decision_id;
                next.next_decision_id = offer.id.checked_add(1).ok_or("decision ID overflow")?;
                return self.commit_second_pause(
                    next,
                    &offer,
                    player,
                    crate::pending::ChainStep::FinishPlacement,
                    &completion,
                );
            }
        }
        if keep_fencing_actor {
            if will_harvest || next.pending.is_some() {
                return Err("cannot continue this fencing turn".into());
            }
            next.public.active_player = player;
            next.free_actions_this_turn = 0;
            next.card_uses_turn.clear();
            if next.legal_spaces().is_empty() {
                return Err("there is no legal placement for your remaining person".into());
            }
            crate::validation::check_stock_protector_followup(&next, self, resume.space_applied)?;
            next.public.round_placement_history.retained_work_turn_for = Some(player);
            *self = next;
            return Ok(Transition::Completed);
        }
        if let Some(transition) = next.pause_at_night_school()? {
            crate::validation::check_full(&next)?;
            if completion.harvest_plans.is_some() || completion.breeding_plans.is_some() {
                return Err("harvest plans precede the Night-School Student decision".into());
            }
            *self = next;
            return Ok(transition);
        }
        // Feeding/breeding plans from the original action (or generated now)
        let policy = crate::harvest::SimpleHarvestDetails;
        let harvest_plans = if will_harvest {
            let plans = if let Some(value) = completion.harvest_plans {
                value
            } else {
                let mut preview = next.clone();
                preview.prepare_pre_harvest()?;
                preview.harvest_fields()?;
                (0..preview.public.players.len())
                    .map(|id| policy.plan_feeding(&preview.observation(id).expect("valid player")))
                    .collect::<Vec<_>>()
            };
            if plans.len() != next.public.players.len() {
                return Err("feeding plan count mismatch".into());
            }
            for plan in &plans {
                plan.validate()?;
            }
            Some(plans)
        } else {
            None
        };
        let breeding_plans = if will_harvest {
            let mut preview = next.clone();
            let feeding = harvest_plans.as_deref().expect("feeding plans");
            preview.prepare_pre_harvest()?;
            preview.apply_before_harvest_plans(feeding)?;
            preview.harvest_fields_with_plan(feeding)?;
            preview.feed_after_fields(feeding)?;
            let plans = if let Some(value) = completion.breeding_plans {
                value
            } else {
                (0..preview.public.players.len())
                    .map(|id| policy.plan_breeding(&preview.observation(id).expect("valid player")))
                    .collect::<Vec<_>>()
            };
            if plans.len() != preview.public.players.len() {
                return Err("breeding plan count mismatch".into());
            }
            for (player, plan) in preview.public.players.iter().zip(&plans) {
                plan.apply(&mut player.clone())?;
            }
            Some(plans)
        } else {
            None
        };
        next.next_worker_or_round(harvest_plans.as_deref(), breeding_plans.as_deref())?;
        // Round 2 P0-2: the integrity gate runs on EVERY resume segment — no
        // skips. The delta expectations depend on the segment: the first
        // segment applies the space/worker bookkeeping (one worker, one used
        // space); a second segment resumes an already-applied action (no
        // worker/space delta). Every other mid-round law is unchanged for both
        // segments (validation.rs).
        if resume.space_applied {
            crate::validation::check_incremental_resume_completion_or_full(&next, self)?;
        } else {
            crate::validation::check_incremental_or_full(&next, self)?;
        }
        // The `work` event for this paused action is recorded by
        // `resolve_pending_and_resume` (with the paused hash as `after`), not
        // here: only that frame still holds the paused hash and it must be
        // logged before the `pending_resolution` event to keep the chain valid.
        let transition = next
            .pending
            .as_ref()
            .map(|p| Transition::Paused(Box::new(p.clone())))
            .unwrap_or(Transition::Completed);
        *self = next;
        Ok(transition)
    }

    /// Commit a second pause during `resume_post_work` (Round 2 P0-1/P2):
    /// freeze the partially-resumed state, build the continuation carrying
    /// the explicit `space_applied: true` resume state (the action's
    /// space/worker bookkeeping was applied by the first segment of this
    /// same logical move), stamp the decision, store it on `self`, and return
    /// `Transition::Paused`. The chain position comes from the pause context;
    /// a missing position is a hard error rather than a silent restart from
    /// the chain head (which would re-apply effects).
    fn commit_second_pause(
        &mut self,
        mut next: Game,
        p: &crate::pending::PendingDecision,
        player: usize,
        step: crate::pending::ChainStep,
        completion: &crate::pending::WorkCompletion,
    ) -> Result<Transition, String> {
        let after_pos = p
            .context
            .get("card_index")
            .and_then(|v| v.as_u64())
            .zip(p.context.get("effect_index").and_then(|v| v.as_u64()))
            .map(|(ci, ei)| crate::pending::ChainPosition {
                card_index: ci as usize,
                effect_index: ei as usize,
            })
            .ok_or_else(|| "second pause without chain position in context".to_string())?;
        let phase = p
            .context
            .get("phase")
            .and_then(|v| v.as_str())
            .map(|s| match s {
                "After" => crate::card_events::TriggerPhase::After,
                _ => crate::card_events::TriggerPhase::Interrupt,
            })
            .unwrap_or(crate::card_events::TriggerPhase::Interrupt);
        crate::card_events::settle_family_growth(
            &mut next,
            player,
            self.public.players[player].family,
        )?;
        let logged_before = next.state_hash();
        let new_resume = crate::pending::PostWorkResume {
            step,
            phase,
            after: after_pos,
            space_applied: true,
        };
        let continuation = crate::pending::Continuation::PostWork {
            player,
            resume: new_resume,
            completion: Box::new(completion.clone()),
        };
        let new_pending = crate::pending::PendingDecision {
            id: p.id,
            // A cross-player choice can belong to another seat. The worker
            // stays in Continuation::PostWork and still finishes this action.
            player: if p.wares_salesman_options().is_some() || p.is_cord_maker_offer() {
                p.player
            } else {
                player
            },
            kind: p.kind.clone(),
            state_hash_before: logged_before,
            context: p.context.clone(),
            continuation,
        };
        next.pending = Some(new_pending.clone());
        *self = next;
        Ok(Transition::Paused(Box::new(new_pending)))
    }

    /// Internal: apply a validated pending resolution to the game state.
    ///
    /// Recording is deliberately NOT done here: `pending_resolution` events are
    /// appended by [`Self::record_pending_resolution`], which the two public
    /// resolvers call at the point where the event's `before`/`after` hashes
    /// form a valid replay chain. For a resumed work action that means AFTER the
    /// continuation, so the logged order is
    /// `work.before -> work.after == paused -> pending_resolution.after`.
    fn apply_bake_bread_optional_exchange(
        player: &mut Player,
        give: Good,
        give_amount: u32,
        receive: Good,
        receive_amount: u32,
        bonus_points: i32,
        confirmed: bool,
    ) -> Result<(), String> {
        if !confirmed {
            return Ok(());
        }
        // Payment, resource gain and bonus points commit atomically. A failed
        // payment or overflow leaves the decision and the player unchanged.
        let mut next = player.clone();
        next.supply.pay(give, give_amount)?;
        let received = next
            .supply
            .get(receive)
            .checked_add(receive_amount)
            .ok_or("resource overflow")?;
        next.supply.set(receive, received);
        next.bonus_points = next
            .bonus_points
            .checked_add(bonus_points)
            .ok_or("bonus points overflow")?;
        *player = next;
        Ok(())
    }

    fn run_ordered_effects(
        &mut self,
        pending: &PendingDecision,
        mut order: OrderedEffects,
    ) -> Result<(), String> {
        if order.effects.is_empty() {
            return Ok(());
        }
        let card_owner = order.card_owner;
        let player_count = self.public.players.len();
        let placement = match &pending.continuation {
            crate::pending::Continuation::PostWork { completion, .. }
            | crate::pending::Continuation::BeforeWork { completion, .. } => {
                completion.placement.as_ref()
            }
            crate::pending::Continuation::None
            | crate::pending::Continuation::RoundSpace
            | crate::pending::Continuation::RoundBoundary(_)
            | crate::pending::Continuation::HarvestWindow(_)
            | crate::pending::Continuation::HarvestReplan(_)
            | crate::pending::Continuation::FreeRenovation { .. }
            | crate::pending::Continuation::ReturningHome(_) => None,
        };
        // Build dispatch context for the card owner
        let mut ctx = crate::card_events::DispatchContext {
            card_set: &self.card_set,
            player: self
                .public
                .players
                .get_mut(card_owner)
                .ok_or("invalid trigger owner")?,
            card_accumulations: &mut self.public.card_accumulations,
            cards: &mut self.cards,
            improvement_market: &mut self.public.improvement_market,
            delayed_well: &mut self.delayed_well,
            round: self.public.round,
            start_player: self.public.start_player,
            used_spaces: &self.public.used,
            // A140 ショベル運搬人 reads the OTHER clay accumulation
            well_food_schedule: Some(&mut self.public.well_food_schedule),
            // at resolution time; the paused state was committed after
            // the core action's take, so the current public map holds
            // exactly the amounts the original scan saw.
            accumulations: Some(&mut self.public.accumulations),
            animal_accumulations: Some(&self.public.animal_accumulations),
            event_budget: &mut self.event_budget,
            card_uses: &mut self.public.card_uses,
            card_uses_game: &mut self.public.card_uses_game,
            card_use_limits: &self.card_use_limits,
            pending: &mut self.pending,
            actor: pending.player,
            card_owner,
            beneficiary: card_owner,
            pause_permitted: matches!(
                &pending.continuation,
                crate::pending::Continuation::FreeRenovation { .. }
            ),
            previous_accumulations: placement.map(|p| &p.accumulations),
            previous_animal_accumulations: placement.map(|p| &p.animal_accumulations),
            worker_ordinal: placement.map_or(0, |p| p.ordinal),
            animal_accumulations_mut: None,
            space_extra_goods: None,
            player_count: self.config.players,
        };

        let previous_family = ctx.player.family;
        let result = crate::card_events::execute_ordered_effects(
            &mut ctx,
            card_owner,
            order.phase,
            &order.trigger_data,
            player_count,
            order.effects.iter(),
        )?;
        crate::card_events::settle_family_growth(self, card_owner, previous_family)?;
        let Some((consumed, mut child)) = result else {
            return Ok(());
        };
        if !matches!(
            pending.continuation,
            crate::pending::Continuation::PostWork { .. }
                | crate::pending::Continuation::FreeRenovation { .. }
        ) || !matches!(child.continuation, crate::pending::Continuation::None)
            || child.player != pending.player
            || (matches!(
                &pending.continuation,
                crate::pending::Continuation::FreeRenovation { .. }
            ) && !matches!(&child.kind, PendingKind::AfterRenovationBuildStable { .. }))
        {
            return Err("unexpected ordered effect continuation".into());
        }
        // Keep the handler's payload and the parent's resume point. The
        // child concerns one effect; its card position is NOT the position
        // from which regular post-work scanning should restart.
        order.effects.drain(..consumed);
        child.context["ordered_effects"] =
            serde_json::to_value(order).map_err(|e| e.to_string())?;
        child.id = self.next_decision_id;
        self.next_decision_id = child.id.checked_add(1).ok_or("decision ID overflow")?;
        child.continuation = pending.continuation.clone();
        child.state_hash_before = self.state_hash();
        self.pending = Some(child);
        Ok(())
    }

    fn apply_pending_with_field_gains(
        &mut self,
        pending: &PendingDecision,
        resolution: &PendingResolution,
        previous: &Game,
    ) -> Result<(), String> {
        use crate::field_sow_occ_ops::{settle_field_gains, FieldGainSource};
        self.apply_pending_resolution(pending, resolution)?;
        self.dispatch_room_build_rewards(pending.player, &previous.public.players[pending.player])?;
        let mut chosen = Vec::new();
        let source = match (&pending.kind, resolution) {
            (
                PendingKind::PlowFields { valid_sites, .. },
                PendingResolution::PlowFields { site_indices },
            ) => {
                chosen.extend(site_indices.iter().map(|&i| valid_sites[i]));
                FieldGainSource::CardPlow
            }
            (
                PendingKind::RoundSpace { .. },
                PendingResolution::RoundSpace {
                    detail: Some(crate::engine::Detail::Plow { .. }),
                    ..
                },
            ) => FieldGainSource::RoundSpacePlow,
            (
                PendingKind::RoundSpace { .. },
                PendingResolution::RoundSpace {
                    detail: Some(detail),
                    ..
                },
            ) => {
                if let Some(cells) = detail.chosen_field_order() {
                    chosen.extend_from_slice(cells);
                }
                FieldGainSource::CardPlow
            }
            (PendingKind::Custom { .. }, PendingResolution::Custom { payload })
                if crate::returning_home::is_paid_farmland_offer(pending) =>
            {
                // A real Farmland use: keep the owner's order for two fields.
                if let Ok(detail) =
                    serde_json::from_value::<crate::engine::Detail>(payload["detail"].clone())
                {
                    chosen.extend_from_slice(detail.chosen_field_order().unwrap_or_default());
                }
                FieldGainSource::PlowAction
            }
            (PendingKind::RoundSpace { .. } | PendingKind::Custom { .. }, _) => {
                FieldGainSource::CardPlow
            }
            _ => return Ok(()),
        };
        settle_field_gains(
            self,
            &previous.public.players[pending.player],
            source,
            &chosen,
        )
    }

    /// E167 酪農家 (Dairy Crier): apply one affected player's independent
    /// choice (`decision_owner: affected_player`), then either queue the
    /// next affected player in turn order or — when the queue empties —
    /// grant the owner's printed extra animal. The queued child decision
    /// carries the same continuation as its parent, so
    /// `resolve_pending_and_resume` pauses again (`Transition::Paused`)
    /// instead of completing the owner's work action early.
    fn apply_e167_dairy_choice(
        &mut self,
        pending: &PendingDecision,
        payload: &serde_json::Value,
    ) -> Result<(), String> {
        let owner = pending
            .context
            .get("owner")
            .and_then(serde_json::Value::as_u64)
            .and_then(|v| usize::try_from(v).ok())
            .filter(|&seat| seat < self.public.players.len())
            .ok_or("E167 decision names an invalid owner")?;
        let (extra_animal, extra_amount) = self
            .card_set
            .definition("E167")
            .and_then(|card| {
                card.effects.iter().find_map(|effect| match effect {
                    crate::cards::CardEffect::OnPlayEachPlayerChooseGain {
                        owner_extra_animal,
                        owner_extra_amount,
                        ..
                    } => Some((*owner_extra_animal, *owner_extra_amount)),
                    _ => None,
                })
            })
            .ok_or("stale E167 Dairy Crier decision")?;
        // Validate the pick against the offers stamped into the decision
        // BEFORE granting anything: an unoffered choice is a hard error
        // and leaves both the state and this decision untouched.
        let PendingKind::Custom {
            payload: offers, ..
        } = &pending.kind
        else {
            return Err("E167 decision must carry its offers".into());
        };
        let good_options: Vec<(Good, u32)> = offers
            .get("good_options")
            .and_then(serde_json::Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| {
                        let good: Good = serde_json::from_value(item["good"].clone()).ok()?;
                        let amount = item["amount"].as_u64()?;
                        u32::try_from(amount).ok().map(|amount| (good, amount))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let animal_option: Option<(Animal, u32)> = offers
            .get("animal_option")
            .filter(|value| !value.is_null())
            .and_then(|item| {
                let animal: Animal = serde_json::from_value(item["animal"].clone()).ok()?;
                let amount = item["amount"].as_u64()?;
                u32::try_from(amount).ok().map(|amount| (animal, amount))
            });
        enum Pick {
            Good(Good, u32),
            Animal(Animal, u32),
        }
        let pick = if payload.get("animal").is_some() {
            let animal: Animal = serde_json::from_value(payload["animal"].clone())
                .map_err(|_| "E167 choice names an unknown animal")?;
            let amount = payload["amount"]
                .as_u64()
                .and_then(|n| u32::try_from(n).ok())
                .ok_or("E167 choice carries no valid amount")?;
            match animal_option {
                Some((offered, offered_amount))
                    if offered == animal && offered_amount == amount =>
                {
                    Pick::Animal(animal, amount)
                }
                _ => return Err("E167 animal choice was not offered".into()),
            }
        } else if payload.get("good").is_some() {
            let good: Good = serde_json::from_value(payload["good"].clone())
                .map_err(|_| "E167 choice names an unknown good")?;
            let amount = payload["amount"]
                .as_u64()
                .and_then(|n| u32::try_from(n).ok())
                .ok_or("E167 choice carries no valid amount")?;
            if good_options.contains(&(good, amount)) {
                Pick::Good(good, amount)
            } else {
                return Err("E167 good choice was not offered".into());
            }
        } else {
            return Err("E167 choice must name an offered good or animal".into());
        };
        // The choosing player receives their own pick: animals are housed
        // through the canonical placement plan (overflow discarded, as
        // for every other card-granted animal), goods credit the supply.
        match pick {
            Pick::Animal(animal, amount) => {
                let player = &mut self.public.players[pending.player];
                let plan = crate::card_events::auto_animal_plan(player, animal, amount);
                crate::engine::place_animals(player, &plan, amount, &self.card_set.definitions)
                    .map_err(|e| format!("E167 animal placement failed: {e}"))?;
                crate::card_events::award_animal_acquisition_bonuses(&self.card_set, player)?;
            }
            Pick::Good(good, amount) => {
                let player = &mut self.public.players[pending.player];
                let next = player
                    .supply
                    .get(good)
                    .checked_add(amount)
                    .ok_or("resource overflow")?;
                player.supply.set(good, next);
            }
        }
        let remaining: Vec<usize> = pending
            .context
            .get("remaining_players")
            .and_then(serde_json::Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|v| v.as_u64().and_then(|n| usize::try_from(n).ok()))
                    .filter(|&seat| seat < self.public.players.len())
                    .collect()
            })
            .unwrap_or_default();
        if let Some((&next_player, rest)) = remaining.split_first() {
            let mut context = pending.context.clone();
            context["remaining_players"] = serde_json::json!(rest);
            let mut child = PendingDecision::new(
                self.next_decision_id,
                next_player,
                pending.kind.clone(),
                String::new(),
                context,
            );
            self.next_decision_id = self
                .next_decision_id
                .checked_add(1)
                .ok_or("decision ID overflow")?;
            child.continuation = pending.continuation.clone();
            child.state_hash_before = self.state_hash();
            self.pending = Some(child);
        } else {
            // Queue empty: the owner additionally gains the printed animal.
            let player = &mut self.public.players[owner];
            let plan = crate::card_events::auto_animal_plan(player, extra_animal, extra_amount);
            crate::engine::place_animals(player, &plan, extra_amount, &self.card_set.definitions)
                .map_err(|e| format!("E167 cattle placement failed: {e}"))?;
            crate::card_events::award_animal_acquisition_bonuses(&self.card_set, player)?;
        }
        Ok(())
    }

    /// A131 工芸指南 (Craft Teacher): build the NEXT free-occupation-play
    /// offer of one build's up-to-2 grant. The offer only re-opens while a
    /// hand occupation is actually playable at fee 0 (the same gate the
    /// original offer used; the used-spaces snapshot is the round-global
    /// `public.used` set, which is still the dispatcher's pre-commit
    /// snapshot while the work step is suspended); with nothing playable
    /// the remaining plays lapse. Mirrors the E167 queue: the child keeps
    /// the parent's continuation, so the work step resumes after the grant
    /// is exhausted.
    fn a131_craft_follow_up(
        &mut self,
        player_idx: usize,
        source_card: &str,
        plays_remaining: u32,
    ) -> Option<PendingDecision> {
        let owner = self.public.players.get(player_idx)?;
        if !owner.played_cards.iter().any(|id| id == source_card) {
            return None;
        }
        let context = crate::cards::CardPlayContext::with_worker_spaces(
            self.public.round,
            Some(&self.public.used),
        )
        .with_card_counters(self.public.card_accumulations.get(&player_idx));
        let has_playable = self.cards.hands.get(player_idx).is_some_and(|hand| {
            hand.iter().any(|held| {
                self.card_set.definition(held).is_some_and(|card| {
                    card.kind == crate::cards::CardKind::Occupation
                        && crate::cards::can_play_in_context(
                            &self.card_set,
                            card,
                            owner,
                            context,
                            0,
                        )
                })
            })
        });
        if !has_playable {
            return None;
        }
        let child = PendingDecision::new(
            self.next_decision_id,
            player_idx,
            PendingKind::AfterCraftImprovementPlayOccupation {
                source_card: source_card.to_owned(),
                plays_remaining,
            },
            String::new(),
            serde_json::json!({ "card": source_card, "follow_up": true }),
        );
        self.next_decision_id = self
            .next_decision_id
            .checked_add(1)
            .ok_or("decision ID overflow")
            .ok()?;
        Some(child)
    }

    fn apply_pending_resolution(
        &mut self,
        pending: &PendingDecision,
        resolution: &PendingResolution,
    ) -> Result<(), String> {
        match (&pending.kind, resolution) {
            (
                PendingKind::BeforeWorkerExchange {
                    pay_good,
                    pay_amount,
                    gain_good,
                    gain_amount,
                    ..
                },
                PendingResolution::BeforeWorkerExchange { take },
            ) => {
                if !*take {
                    return Ok(());
                }
                let player = &mut self.public.players[pending.player];
                player.supply.pay(*pay_good, *pay_amount)?;
                let next_val = player
                    .supply
                    .get(*gain_good)
                    .checked_add(*gain_amount)
                    .ok_or("resource overflow")?;
                player.supply.set(*gain_good, next_val);
                if *gain_good == Good::Grain {
                    crate::card_events::settle_game_grain_receipt(
                        self,
                        pending.player,
                        *gain_amount,
                        crate::trigger_phase::GainSource::CardEffect,
                    )?;
                }
                Ok(())
            }
            (
                PendingKind::RoundSpace { round, entries },
                PendingResolution::RoundSpace { entry, detail },
            ) => {
                if *round != self.public.round || pending.player >= self.public.players.len() {
                    return Err("stale round-space decision".into());
                }
                let offered = entries.get(*entry).ok_or("invalid reservation index")?;
                let player = &mut self.public.players[pending.player];
                let scheduled = player
                    .round_space_deliveries
                    .get_mut(round)
                    .ok_or("reservation missing")?;
                let before_work_phase = pending.context["before_work_phase"] == true;
                let actual: Vec<_> = scheduled
                    .iter()
                    .filter(|item| {
                        item.action.is_some() && (item.card_id == "E152") == before_work_phase
                    })
                    .cloned()
                    .collect();
                if actual != *entries {
                    return Err("reservation list changed since decision".into());
                }
                let index = scheduled
                    .iter()
                    .position(|item| item == offered)
                    .ok_or("reservation missing")?;
                let delivery = scheduled.remove(index);
                if scheduled.is_empty() {
                    player.round_space_deliveries.remove(round);
                }
                self.execute_round_space_delivery(pending.player, delivery, detail.as_ref())
            }
            (
                PendingKind::BeforeBakeBreadOptionalExchange {
                    give,
                    give_amount,
                    receive,
                    receive_amount,
                    bonus_points,
                    ..
                },
                PendingResolution::BeforeBakeBreadOptionalExchange { confirmed },
            )
            | (
                PendingKind::AfterBakeBreadOptionalExchange {
                    give,
                    give_amount,
                    receive,
                    receive_amount,
                    bonus_points,
                    ..
                },
                PendingResolution::AfterBakeBreadOptionalExchange { confirmed },
            ) => {
                let recipient = &mut self.public.players[pending.player];
                Self::apply_bake_bread_optional_exchange(
                    recipient,
                    *give,
                    *give_amount,
                    *receive,
                    *receive_amount,
                    *bonus_points,
                    *confirmed,
                )?;
                if *confirmed && *receive == Good::Grain {
                    crate::card_events::settle_game_grain_receipt(
                        self,
                        pending.player,
                        *receive_amount,
                        crate::trigger_phase::GainSource::CardEffect,
                    )?;
                }
                Ok(())
            }
            (
                PendingKind::ChooseGain { source_card, .. },
                PendingResolution::ChooseGain { chosen },
            ) if source_card == "A142" => {
                use crate::other_player_interrupt_t3_ops::{a142_on_reed_bank_taken, A142Choice};
                let crate::pending::Continuation::PostWork { completion, .. } =
                    &pending.continuation
                else {
                    return Err("missing Cord Maker placement".into());
                };
                let reed = completion
                    .placement
                    .as_ref()
                    .and_then(|p| p.accumulations.get(&Space::ReedBank))
                    .copied()
                    .unwrap_or(0);
                let choice = match chosen.good {
                    Good::Grain => A142Choice::GainGrain,
                    Good::Vegetable => A142Choice::BuyVegetableForTwoFood,
                    _ => return Err("invalid Cord Maker choice".into()),
                };
                a142_on_reed_bank_taken(
                    &mut self.public.players[pending.player],
                    completion.action.space,
                    reed,
                    choice,
                )?;
                if choice == A142Choice::GainGrain {
                    crate::card_events::settle_game_grain_receipt(
                        self,
                        pending.player,
                        1,
                        crate::trigger_phase::GainSource::CardEffect,
                    )?;
                }
                Ok(())
            }
            (PendingKind::ChooseGain { .. }, PendingResolution::ChooseGain { chosen }) => {
                let player = &mut self.public.players[pending.player];
                if pending.wares_salesman_options().is_some() {
                    let mut supply = player.supply.clone();
                    for good in [chosen.good, Good::Reed] {
                        let next = supply.get(good).checked_add(1).ok_or("resource overflow")?;
                        supply.set(good, next);
                    }
                    player.supply = supply;
                    return Ok(());
                }
                let next = player
                    .supply
                    .get(chosen.good)
                    .checked_add(chosen.amount)
                    .ok_or("resource overflow")?;
                player.supply.set(chosen.good, next);
                if chosen.good == Good::Grain {
                    crate::card_events::settle_game_grain_receipt(
                        self,
                        pending.player,
                        chosen.amount,
                        crate::trigger_phase::GainSource::CardEffect,
                    )?;
                }
                Ok(())
            }
            // E146 転売人 (Reseller): accepting gains every offered printed-
            // cost component from the general supply; declining changes
            // nothing (the once-per-game use was consumed when the offer was
            // created). The goods come from the general supply, so a
            // confirmed gain can never fail for lack of payment.
            (
                PendingKind::AfterImprovementPrintedCostGain { gains, .. },
                PendingResolution::AfterImprovementPrintedCostGain { confirmed },
            ) => {
                if *confirmed {
                    let player = &mut self.public.players[pending.player];
                    let mut grain = 0;
                    for (good, amount) in gains {
                        player.supply.gain(*good, *amount);
                        if *good == Good::Grain {
                            grain += *amount;
                        }
                    }
                    crate::card_events::settle_game_grain_receipt(
                        self,
                        pending.player,
                        grain,
                        crate::trigger_phase::GainSource::CardEffect,
                    )?;
                }
                Ok(())
            }
            (PendingKind::ChoosePayment { .. }, PendingResolution::ChoosePayment { chosen }) => {
                let player = &mut self.public.players[pending.player];
                // Atomic payment: a multi-good cost is paid against a copy and
                // only committed once every good succeeded, so a shortage on
                // the second good cannot leave the first one deducted.
                let mut paid = player.supply.clone();
                for (good, amount) in &chosen.cost {
                    paid.pay(*good, *amount)?;
                }
                player.supply = paid;
                Ok(())
            }
            (
                PendingKind::DelayedWellRelief { recipients, .. },
                PendingResolution::DelayedWellRelief { confirmed },
            ) => {
                if *confirmed {
                    for id in recipients {
                        self.public.players[*id].supply.food += 1;
                    }
                }
                Ok(())
            }
            (
                PendingKind::ChooseTriggerOrder {
                    phase,
                    site: _site,
                    triggers,
                },
                PendingResolution::ChooseTriggerOrder { chosen_order },
            ) => {
                let triggerable: Vec<crate::card_events::TriggerableEffect> =
                    serde_json::from_value(
                        pending
                            .context
                            .get("triggerable_effects")
                            .cloned()
                            .ok_or("missing triggerable_effects in context")?,
                    )
                    .map_err(|e| e.to_string())?;
                if triggerable.len() != triggers.len() {
                    return Err("triggerable effects count mismatch".into());
                }

                // Get the card owner from context
                let card_owner = pending
                    .context
                    .get("card_owner")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(pending.player as u64) as usize;

                // Rebuild the phase trigger data captured at pause time, so
                // condition re-checks at resolution see the exact same context
                // (space/bake/clay-construction/used spaces) as the original
                // scan. Without this the Fishing-only effects would re-check
                // against an empty trigger (space=None) and be skipped
                // silently, applying nothing (Issue #270 R4 verification).
                let trigger_data: crate::card_events::PhaseTriggerData = pending
                    .context
                    .get("trigger_data")
                    .cloned()
                    .and_then(|v| serde_json::from_value(v).ok())
                    .ok_or("missing trigger_data in ChooseTriggerOrder context")?;

                // validate_resolution checked the full permutation above.
                let effects = chosen_order
                    .iter()
                    .map(|&i| triggerable[i].clone())
                    .collect();
                self.run_ordered_effects(
                    pending,
                    OrderedEffects {
                        card_owner,
                        phase: *phase,
                        trigger_data,
                        effects,
                    },
                )
            }
            (PendingKind::Custom { source_card, .. }, PendingResolution::Custom { payload })
                if source_card == "A003" =>
            {
                crate::paper_knife::answer(self, pending, payload)
            }
            (PendingKind::Custom { .. }, PendingResolution::Custom { payload }) => {
                if pending.is_e167_dairy_offer() {
                    return self.apply_e167_dairy_choice(pending, payload);
                }
                if pending.is_stock_protector_offer() {
                    let crate::pending::Continuation::PostWork {
                        player,
                        completion,
                        resume,
                    } = &pending.continuation
                    else {
                        return Err("B094 requires a real fencing work action".into());
                    };
                    if *player != pending.player
                        || completion.action.space != Space::Fencing
                        || resume.step != crate::pending::ChainStep::FinishPlacement
                        || self
                            .stock_protector_offer(*player, Space::Fencing, resume.space_applied)
                            .is_none()
                        || payload
                            .get("confirmed")
                            .and_then(serde_json::Value::as_bool)
                            .is_none()
                    {
                        return Err("invalid fencing follow-up".into());
                    }
                    return Ok(());
                }

                if let Some((cost, options)) = pending.b166_purchase() {
                    let choice = payload
                        .get("option")
                        .ok_or("choose a cattle destination or decline")?;
                    if choice.is_null() {
                        return Ok(());
                    }
                    let choice = choice
                        .as_u64()
                        .and_then(|i| usize::try_from(i).ok())
                        .and_then(|i| options.get(i))
                        .ok_or("invalid cattle destination")?;
                    let player = &mut self.public.players[pending.player];
                    let mut settled = player.clone();
                    settled.supply.pay(Good::Food, cost)?;
                    if choice.cook == 1 {
                        let gain = crate::future_delivery_ops::cook_value_for_player(
                            &settled,
                            Animal::Cattle,
                        )
                        .ok_or("cannot cook the purchased cattle")?;
                        settled
                            .supply
                            .food
                            .checked_add(gain)
                            .ok_or("food count overflow")?;
                    }
                    crate::engine::place_animals(
                        &mut settled,
                        choice,
                        1,
                        &self.card_set.definitions,
                    )?;
                    if choice.cook == 0 {
                        crate::card_events::award_animal_acquisition_bonuses(
                            &self.card_set,
                            &mut settled,
                        )?;
                    }
                    *player = settled;
                    return Ok(());
                }

                if let Some(options) = crate::returning_home::night_school_fireplace(pending) {
                    if payload
                        .get("option")
                        .is_some_and(serde_json::Value::is_null)
                    {
                        return Ok(());
                    }
                    let index = payload["option"]
                        .as_u64()
                        .and_then(|value| usize::try_from(value).ok())
                        .ok_or("invalid Hollow Warden option")?;
                    return self.buy_offered_major_improvement(
                        pending.player,
                        &options,
                        index,
                        false,
                    );
                }
                if let Some(options) = crate::returning_home::night_school_site_manager(pending) {
                    if payload
                        .get("option")
                        .is_some_and(serde_json::Value::is_null)
                    {
                        return Ok(());
                    }
                    let index = payload["option"]
                        .as_u64()
                        .and_then(|value| usize::try_from(value).ok())
                        .ok_or("invalid Site Manager option")?;
                    let baking: Vec<crate::engine::BakeAllocation> =
                        serde_json::from_value(payload["baking"].clone())
                            .map_err(|error| error.to_string())?;
                    return self.resolve_site_manager_purchase(
                        pending.player,
                        &options,
                        index,
                        &baking,
                    );
                }
                if crate::returning_home::is_night_school_harvest(pending) {
                    let feeding: Vec<crate::harvest::FeedingPlan> =
                        serde_json::from_value(payload["feeding"].clone())
                            .map_err(|e| e.to_string())?;
                    let breeding: Vec<crate::breeding::BreedingPlan> =
                        serde_json::from_value(payload["breeding"].clone())
                            .map_err(|e| e.to_string())?;
                    if feeding.len() != self.public.players.len() || breeding.len() != feeding.len()
                    {
                        return Err("Night-School Student harvest plan count mismatch".into());
                    }
                    for plan in &feeding {
                        plan.validate()?;
                    }
                    return self.next_worker_or_round(Some(&feeding), Some(&breeding));
                }

                if let Some(options) = pending.asset_value_options() {
                    let player = &mut self.public.players[pending.player];
                    if !crate::harvest::asset_value_is_played(&self.card_set, player)
                        || player.c108_next_harvest_skip.armed
                        || !matches!(&pending.continuation, crate::pending::Continuation::HarvestWindow(cont)
                            if cont.round == self.public.round)
                    {
                        return Err("stale B082 purchase".into());
                    }
                    let purchase = payload
                        .get("purchase")
                        .ok_or("choose a resource or decline")?;
                    if purchase.is_null() {
                        return Ok(());
                    }
                    let good: Good =
                        serde_json::from_value(purchase.clone()).map_err(|err| err.to_string())?;
                    if !options
                        .as_array()
                        .is_some_and(|items| items.iter().any(|item| &item["good"] == purchase))
                    {
                        return Err("B082 resource not offered".into());
                    }
                    let choice = crate::harvest::asset_value_choices(&player.supply)
                        .into_iter()
                        .find(|choice| choice.good() == good)
                        .ok_or("B082 resource is not affordable")?;
                    crate::harvest_and_trigger_ops::apply_asset_value_purchase(
                        &mut player.supply,
                        choice,
                    )?;
                    return Ok(());
                }
                if pending.context.get("type").and_then(|v| v.as_str())
                    == Some(crate::returning_home::RETURNING_HOME_DECISION_TYPE)
                {
                    return crate::returning_home::apply_returning_home_resolution(
                        self, pending, payload,
                    );
                }
                // C142 てき屋 (Market Crier): atomic owner yes/no on the
                // grain+vegetable bundle; other players' grain rides on the
                // same decision. Declined => nothing at all. The state-hash
                // check on resolve_pending/replay keeps this from ever
                // granting twice.
                if pending.context.get("type").and_then(|v| v.as_str())
                    == Some("after_worker_optional_bundle_gain")
                {
                    let confirmed = match payload.get("confirmed").and_then(|v| v.as_bool()) {
                        Some(choice) => choice,
                        None if pending.context.get("ordered_effects").is_some() => {
                            return Err("expected a boolean bundle decision".into())
                        }
                        None => false, // preserve legacy stand-alone decisions
                    };
                    if confirmed {
                        let owner = pending
                            .context
                            .get("owner")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(pending.player as u64)
                            as usize;
                        let owner_goods: Vec<(Good, u32)> = serde_json::from_value(
                            pending
                                .context
                                .get("owner_goods")
                                .cloned()
                                .unwrap_or(serde_json::Value::Null),
                        )
                        .map_err(|e| format!("invalid owner_goods in pending context: {e}"))?;
                        let others_good: Good = serde_json::from_value(
                            pending
                                .context
                                .get("others_good")
                                .cloned()
                                .unwrap_or(serde_json::Value::Null),
                        )
                        .map_err(|e| format!("invalid others_good in pending context: {e}"))?;
                        let others_amount = pending
                            .context
                            .get("others_amount")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0) as u32;
                        let owner_player = &mut self.public.players[owner];
                        let mut owner_grain = 0;
                        for (good, amount) in &owner_goods {
                            owner_player.supply.gain(*good, *amount);
                            if *good == Good::Grain {
                                owner_grain += *amount;
                            }
                        }
                        crate::card_events::settle_game_grain_receipt(
                            self,
                            owner,
                            owner_grain,
                            crate::trigger_phase::GainSource::CardEffect,
                        )?;
                        for idx in 0..self.public.players.len() {
                            if idx == owner {
                                continue;
                            }
                            self.public.players[idx]
                                .supply
                                .gain(others_good, others_amount);
                            if others_good == Good::Grain {
                                crate::card_events::settle_game_grain_receipt(
                                    self,
                                    idx,
                                    others_amount,
                                    crate::trigger_phase::GainSource::CardEffect,
                                )?;
                            }
                        }
                    }
                    Ok(())
                } else
                // Check if this is an A118 harvest field optional exchange
                if pending.context.get("type").and_then(|v| v.as_str())
                    == Some("harvest_field_optional_exchange")
                {
                    let confirmed = payload
                        .get("confirmed")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    if confirmed {
                        let cost_str = pending.context.get("cost").and_then(|v| v.as_str());
                        let cost_amount = pending
                            .context
                            .get("cost_amount")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0) as u32;
                        let gain_str = pending.context.get("gain").and_then(|v| v.as_str());
                        let gain_amount = pending
                            .context
                            .get("gain_amount")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0) as u32;

                        // Parse Good from the Debug name the payload
                        // carries. An unknown name is a hard error, not a
                        // silent drop (PR #385 review P3): the payload is
                        // engine-written, so failure means tampering or an
                        // untaught variant.
                        let cost_good = cost_str.map(good_from_debug_name).transpose()?;
                        let gain_good = gain_str.map(good_from_debug_name).transpose()?;

                        if let (Some(cost_good), Some(gain_good)) = (cost_good, gain_good) {
                            let player = &mut self.public.players[pending.player];
                            // Pay cost
                            player.supply.pay(cost_good, cost_amount)?;
                            // Gain resource
                            let next = player
                                .supply
                                .get(gain_good)
                                .checked_add(gain_amount)
                                .ok_or("resource overflow")?;
                            player.supply.set(gain_good, next);
                            if gain_good == Good::Grain {
                                crate::card_events::settle_game_grain_receipt(
                                    self,
                                    pending.player,
                                    gain_amount,
                                    crate::trigger_phase::GainSource::HarvestField,
                                )?;
                            }
                        }
                    }
                    Ok(())
                } else if pending.context.get("type").and_then(|v| v.as_str())
                    == Some("after_bake_bread_optional_exchange")
                {
                    let confirmed = payload
                        .get("confirmed")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    if confirmed {
                        let cost_good: Good = serde_json::from_value(
                            pending
                                .context
                                .get("cost_good")
                                .cloned()
                                .unwrap_or(serde_json::Value::Null),
                        )
                        .map_err(|e| format!("invalid cost_good in pending context: {e}"))?;
                        let cost_amount = pending
                            .context
                            .get("cost_amount")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0) as u32;
                        let gain_good: Good = serde_json::from_value(
                            pending
                                .context
                                .get("gain_good")
                                .cloned()
                                .unwrap_or(serde_json::Value::Null),
                        )
                        .map_err(|e| format!("invalid gain_good in pending context: {e}"))?;
                        let gain_amount = pending
                            .context
                            .get("gain_amount")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0) as u32;
                        let bonus_points = pending
                            .context
                            .get("bonus_points")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0) as u32;
                        let pts_i32 = i32::try_from(bonus_points)
                            .map_err(|_| "bonus points overflow".to_owned())?;
                        let player = &mut self.public.players[pending.player];
                        player.supply.pay(cost_good, cost_amount)?;
                        let next = player
                            .supply
                            .get(gain_good)
                            .checked_add(gain_amount)
                            .ok_or("resource overflow")?;
                        player.supply.set(gain_good, next);
                        player.bonus_points = player
                            .bonus_points
                            .checked_add(pts_i32)
                            .ok_or("bonus points overflow")?;
                        if gain_good == Good::Grain {
                            crate::card_events::settle_game_grain_receipt(
                                self,
                                pending.player,
                                gain_amount,
                                crate::trigger_phase::GainSource::CardEffect,
                            )?;
                        }
                    }
                    Ok(())
                } else if matches!(
                    &pending.kind,
                    crate::pending::PendingKind::Custom { payload, .. }
                        if payload.get("type").and_then(|v| v.as_str())
                            == Some("optional_family_growth_penalty")
                ) {
                    let crate::pending::PendingKind::Custom {
                        payload: pending_payload,
                        ..
                    } = &pending.kind
                    else {
                        unreachable!()
                    };
                    let delta = pending_payload
                        .get("bonus_point_delta")
                        .and_then(|v| v.as_i64())
                        .unwrap_or(-2) as i32;
                    let confirmed = payload
                        .get("confirmed")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    if confirmed {
                        let p = &mut self.public.players[pending.player];
                        if p.family < 5 && usize::from(p.family) < p.rooms() {
                            let before = p.family;
                            p.family += 1;
                            p.newborns += 1;
                            p.bonus_points += delta;
                            // The first placement commit records its newborn
                            // delta. A later pause must record the birth here
                            // because placement will not be committed again.
                            // placement.newborn@1: attribute it to the
                            // already-committed placement through the single
                            // update funnel, not by a second direct path.
                            if let crate::pending::Continuation::PostWork {
                                resume:
                                    crate::pending::PostWorkResume {
                                        space_applied: true,
                                        ..
                                    },
                                completion,
                                ..
                            } = &pending.continuation
                            {
                                self.public.returning_home.attribute_newborns_to_placement(
                                    pending.player,
                                    completion.action.space,
                                    1,
                                );
                            }
                            crate::card_events::settle_own_family_growth(
                                self,
                                pending.player,
                                before,
                            )?;
                        }
                    }
                    Ok(())
                } else if matches!(
                    &pending.kind,
                    crate::pending::PendingKind::Custom { payload, .. }
                        if payload.get("type").and_then(|v| v.as_str())
                            == Some("after_worker_optional")
                ) {
                    // B017/B060/B063 optional after-worker effects: the
                    // resolution payload confirms or declines the owner's
                    // choice (data/bga-card-tests B017-declined,
                    // B060-decline, B063-decline). The shared resolver in
                    // card_events applies payment + effect on confirmation;
                    // a decline changes nothing.
                    let confirmed = payload
                        .get("confirmed")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    let beneficiary = pending.player;
                    // B147 緑衣の狩人: the shared resolver pays and places the
                    // gained animal; the animal-acquisition bonus scan (A153
                    // 豚持ち / B154 羊持ち) needs the card set, so it runs
                    // here after a confirmed pay — the same award the
                    // `optional_buy_animal` path applies below.
                    let pay_gain_animal = matches!(
                        &pending.kind,
                        crate::pending::PendingKind::Custom { payload, .. }
                            if payload.get("action").and_then(|v| v.as_str())
                                == Some("optional_pay_good_gain_animal")
                    );
                    let player_count = self.public.players.len();
                    crate::card_events::apply_after_worker_optional_decision_with_board(
                        pending,
                        &mut self.public.players[beneficiary],
                        &mut self.delayed_well,
                        &mut self.public.well_food_schedule,
                        Some(&mut self.public.accumulations),
                        Some(&mut self.public.animal_accumulations),
                        Some(&mut self.public.space_extra_goods),
                        Some(&mut self.cards),
                        Some(&self.card_set),
                        Some(&mut self.immediate_extra_worker_player),
                        player_count,
                        self.public.round,
                        confirmed,
                        payload,
                    )?;
                    if pay_gain_animal && confirmed {
                        crate::card_events::award_animal_acquisition_bonuses(
                            &self.card_set,
                            &mut self.public.players[beneficiary],
                        )?;
                    }
                    Ok(())
                } else if matches!(
                    &pending.kind,
                    crate::pending::PendingKind::Custom {
                        source_card,
                        payload: p,
                    } if source_card == "E166"
                        && p.get("type").and_then(|v| v.as_str()) == Some("e166_roastmaster")
                ) {
                    // E166 肉焼き名人: accept atomically pays one of the food
                    // just collected, moves it onto the paired accumulation,
                    // and acquires one cattle. A decline leaves all three
                    // ledgers untouched. Placement is supplied by the client
                    // as a normal AnimalPlan, with a deterministic legal plan
                    // as the headless fallback.
                    let confirmed = payload
                        .get("confirmed")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    if !confirmed {
                        return Ok(());
                    }
                    if pending.player >= self.public.players.len()
                        || !self.public.players[pending.player]
                            .played_cards
                            .iter()
                            .any(|id| id == "E166")
                    {
                        return Err("stale E166 Roastmaster decision".into());
                    }
                    let crate::pending::PendingKind::Custom {
                        payload: kind_payload,
                        ..
                    } = &pending.kind
                    else {
                        unreachable!()
                    };
                    let used_space: Space = serde_json::from_value(
                        kind_payload
                            .get("space")
                            .cloned()
                            .unwrap_or(serde_json::Value::Null),
                    )
                    .map_err(|e| format!("invalid E166 used space: {e}"))?;
                    let other_space: Space = serde_json::from_value(
                        kind_payload
                            .get("other_space")
                            .cloned()
                            .unwrap_or(serde_json::Value::Null),
                    )
                    .map_err(|e| format!("invalid E166 destination space: {e}"))?;
                    let valid_pair = matches!(
                        (used_space, other_space),
                        (Space::Fishing, Space::TravelingPlayers)
                            | (Space::TravelingPlayers, Space::Fishing)
                    );
                    if !valid_pair {
                        return Err("invalid E166 paired action spaces".into());
                    }
                    let cost_good: Good = serde_json::from_value(
                        kind_payload
                            .get("cost_good")
                            .cloned()
                            .unwrap_or(serde_json::Value::Null),
                    )
                    .map_err(|e| format!("invalid E166 cost good: {e}"))?;
                    let cost_amount = kind_payload
                        .get("cost_amount")
                        .and_then(|v| v.as_u64())
                        .ok_or("E166 decision missing food cost")?
                        as u32;
                    let animal: Animal = serde_json::from_value(
                        kind_payload
                            .get("animal")
                            .cloned()
                            .unwrap_or(serde_json::Value::Null),
                    )
                    .map_err(|e| format!("invalid E166 cattle species: {e}"))?;
                    let animal_amount = kind_payload
                        .get("animal_amount")
                        .and_then(|v| v.as_u64())
                        .ok_or("E166 decision missing cattle amount")?
                        as u32;
                    if cost_good != Good::Food
                        || cost_amount != 1
                        || animal != Animal::Cattle
                        || animal_amount != 1
                    {
                        return Err("invalid E166 Roastmaster exchange".into());
                    }
                    let current = self
                        .public
                        .accumulations
                        .get(&other_space)
                        .copied()
                        .unwrap_or(0);
                    let destination_after =
                        current.checked_add(1).ok_or("E166 accumulation overflow")?;
                    let mut updated = self.public.players[pending.player].clone();
                    updated.supply.pay(cost_good, cost_amount)?;
                    let plan = payload
                        .get("plan")
                        .cloned()
                        .map(serde_json::from_value::<crate::engine::AnimalPlan>)
                        .transpose()
                        .map_err(|e| format!("invalid E166 cattle placement plan: {e}"))?
                        .unwrap_or_else(|| {
                            crate::card_events::auto_animal_plan(&updated, animal, animal_amount)
                        });
                    crate::engine::place_animals(
                        &mut updated,
                        &plan,
                        animal_amount,
                        &self.card_set.definitions,
                    )
                    .map_err(|e| format!("E166 cattle placement failed: {e}"))?;
                    crate::card_events::award_animal_acquisition_bonuses(
                        &self.card_set,
                        &mut updated,
                    )?;
                    self.public.players[pending.player] = updated;
                    self.public
                        .accumulations
                        .insert(other_space, destination_after);
                    Ok(())
                } else if matches!(
                    &pending.kind,
                    crate::pending::PendingKind::Custom { payload: p, .. }
                        if p.get("type").and_then(|v| v.as_str())
                            == Some("after_worker_optional_animal_exchange")
                ) {
                    // A164 柴刈り (Wood Worker): confirmed => pay the wood,
                    // return it to the used accumulation space (spec
                    // `return_to: accumulation_space`), and place the gained
                    // animal through the derived plan with the card set (the
                    // acquisition-bonus scan needs it, so this branch is
                    // resolved here instead of in the shared B017 resolver).
                    // Declined => nothing at all.
                    let confirmed = payload
                        .get("confirmed")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    if !confirmed {
                        return Ok(());
                    }
                    let crate::pending::PendingKind::Custom {
                        payload: kind_payload,
                        ..
                    } = &pending.kind
                    else {
                        unreachable!()
                    };
                    let cost_good: Good = serde_json::from_value(
                        kind_payload
                            .get("cost_good")
                            .cloned()
                            .unwrap_or(serde_json::Value::Null),
                    )
                    .map_err(|e| format!("invalid cost_good in pending kind: {e}"))?;
                    let cost_amount = kind_payload
                        .get("cost_amount")
                        .and_then(|v| v.as_u64())
                        .ok_or("after-worker animal exchange missing cost_amount")?
                        as u32;
                    let space: Space = serde_json::from_value(
                        kind_payload
                            .get("space")
                            .cloned()
                            .unwrap_or(serde_json::Value::Null),
                    )
                    .map_err(|e| format!("invalid space in pending kind: {e}"))?;
                    let space_return_amount = kind_payload
                        .get("space_return_amount")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(u64::from(cost_amount))
                        as u32;
                    let animal: Animal = serde_json::from_value(
                        kind_payload
                            .get("animal")
                            .cloned()
                            .unwrap_or(serde_json::Value::Null),
                    )
                    .map_err(|e| format!("invalid animal in pending kind: {e}"))?;
                    let animal_amount = kind_payload
                        .get("animal_amount")
                        .and_then(|v| v.as_u64())
                        .ok_or(
                        "after-worker animal exchange missing animal_amount",
                    )? as u32;
                    {
                        let player = &mut self.public.players[pending.player];
                        player.supply.pay(cost_good, cost_amount)?;
                    }
                    if space_return_amount > 0 {
                        *self.public.accumulations.entry(space).or_insert(0) += space_return_amount;
                    }
                    let player = &mut self.public.players[pending.player];
                    let plan = crate::card_events::auto_animal_plan(player, animal, animal_amount);
                    crate::engine::place_animals(
                        player,
                        &plan,
                        animal_amount,
                        &self.card_set.definitions,
                    )
                    .map_err(|e| format!("animal placement failed: {e}"))?;
                    crate::card_events::award_animal_acquisition_bonuses(&self.card_set, player)?;
                    Ok(())
                } else if matches!(
                    &pending.kind,
                    crate::pending::PendingKind::Custom { payload: p, .. }
                        if matches!(
                            p.get("type").and_then(|v| v.as_str()),
                            Some("buy_building_resource")
                                | Some("optional_buy_animal" | "optional_family_growth_after_room")
                        )
                ) {
                    let crate::pending::PendingKind::Custom {
                        payload: pending_payload,
                        ..
                    } = &pending.kind
                    else {
                        unreachable!()
                    };
                    if pending_payload.get("type").and_then(|v| v.as_str())
                        == Some("buy_building_resource")
                    {
                        let Some(good_str) = payload.get("good").and_then(|v| v.as_str()) else {
                            return Ok(());
                        };
                        if good_str == "none" {
                            return Ok(());
                        }
                        let good = match good_str {
                            "wood" => Good::Wood,
                            "clay" => Good::Clay,
                            "reed" => Good::Reed,
                            "stone" => Good::Stone,
                            _ => {
                                return Err(format!(
                                    "unsupported building resource for buy_building_resource: {good_str}"
                                ));
                            }
                        };
                        let cost = if good == Good::Stone {
                            pending_payload
                                .get("stone_food_cost")
                                .and_then(|v| v.as_u64())
                                .unwrap_or(2) as u32
                        } else {
                            pending_payload
                                .get("wood_clay_reed_food_cost")
                                .and_then(|v| v.as_u64())
                                .unwrap_or(1) as u32
                        };
                        let player = &mut self.public.players[pending.player];
                        player.supply.pay(Good::Food, cost)?;
                        player.supply.set(good, player.supply.get(good) + 1);
                        Ok(())
                    } else if pending_payload.get("type").and_then(|v| v.as_str())
                        == Some("optional_buy_animal")
                    {
                        let Some(animal_str) = payload.get("animal").and_then(|v| v.as_str())
                        else {
                            return Ok(());
                        };
                        if animal_str == "none" {
                            return Ok(());
                        }
                        let animal = match animal_str {
                            "sheep" => Animal::Sheep,
                            "boar" => Animal::Boar,
                            "cattle" => Animal::Cattle,
                            _ => {
                                return Err(format!(
                                    "unsupported animal for optional_buy_animal: {animal_str}"
                                ));
                            }
                        };
                        let mode = pending_payload
                            .get("mode")
                            .and_then(|v| v.as_str())
                            .unwrap_or("table");
                        let food_cost = if mode == "same" {
                            let expected = pending_payload
                                .get("animal")
                                .and_then(|v| v.as_str())
                                .unwrap_or("");
                            if expected != animal_str {
                                return Err(format!(
                                    "optional_buy_animal expected {expected}, got {animal_str}"
                                ));
                            }
                            pending_payload
                                .get("food_cost")
                                .and_then(|v| v.as_u64())
                                .unwrap_or(1) as u32
                        } else {
                            let key = match animal {
                                Animal::Sheep => "sheep_food",
                                Animal::Boar => "boar_food",
                                Animal::Cattle => "cattle_food",
                            };
                            pending_payload
                                .get(key)
                                .and_then(|v| v.as_u64())
                                .unwrap_or(0) as u32
                        };
                        let plan: crate::engine::AnimalPlan =
                            if let Some(plan_val) = payload.get("plan") {
                                serde_json::from_value(plan_val.clone())
                                    .map_err(|e| format!("invalid animal plan: {e}"))?
                            } else {
                                crate::engine::AnimalPlan {
                                    animal,
                                    to_pastures: vec![],
                                    to_stables: vec![],
                                    pet: true,
                                    cook: 0,
                                    discard: 0,
                                    to_cards: vec![],
                                }
                            };
                        if plan.animal != animal {
                            return Err("animal plan species mismatch".into());
                        }
                        let player = &mut self.public.players[pending.player];
                        if food_cost > 0 {
                            player.supply.pay(Good::Food, food_cost)?;
                        }
                        crate::engine::place_animals(player, &plan, 1, &self.card_set.definitions)
                            .map_err(|e| format!("animal placement failed: {e}"))?;
                        crate::card_events::award_animal_acquisition_bonuses(
                            &self.card_set,
                            player,
                        )?;
                        Ok(())
                    } else {
                        let confirmed = payload
                            .get("confirmed")
                            .and_then(|v| v.as_bool())
                            .unwrap_or(false);
                        if !confirmed {
                            return Ok(());
                        }
                        let wood_cost = pending_payload
                            .get("wood_cost")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(1) as u32;
                        let grain_cost = pending_payload
                            .get("grain_cost")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(1) as u32;
                        let player = &mut self.public.players[pending.player];
                        if player.family >= 5 || usize::from(player.family) >= player.rooms() {
                            return Err(
                                "room-requiring family growth requires an empty room and family < 5"
                                    .into(),
                            );
                        }
                        player.supply.pay(Good::Wood, wood_cost)?;
                        player.supply.pay(Good::Grain, grain_cost)?;
                        let before = player.family;
                        player.family += 1;
                        crate::card_events::settle_own_family_growth(self, pending.player, before)?;
                        Ok(())
                    }
                } else if pending.context.get("type").and_then(|v| v.as_str())
                    == Some("after_worker_optional_take_other_accumulation")
                {
                    // A137 川辺の羊飼い (Riverside Shepherd): the owner confirmed
                    // the optional take from the paired accumulation space. One
                    // item moves from that space (goods ledger for the Reed
                    // Bank, animal-market ledger for the Sheep Market) to the
                    // owner; a decline changes nothing. The state-hash check on
                    // resolve_pending/replay keeps this from moving twice.
                    let confirmed = payload
                        .get("confirmed")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    if !confirmed {
                        return Ok(());
                    }
                    let other_space: Space = pending
                        .context
                        .get("other_space")
                        .cloned()
                        .and_then(|v| serde_json::from_value(v).ok())
                        .ok_or("A137 decision missing other_space")?;
                    let animal_side = pending
                        .context
                        .get("animal_side")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    if animal_side {
                        // Reed Bank use: 1 sheep standing on the Sheep Market.
                        let standing = self
                            .public
                            .animal_accumulations
                            .get(&other_space)
                            .copied()
                            .unwrap_or(0);
                        match standing {
                            0 => return Err("A137 cannot take sheep from an empty space".into()),
                            1 => {
                                let _ = self.public.animal_accumulations.remove(&other_space);
                            }
                            _ => {
                                self.public
                                    .animal_accumulations
                                    .insert(other_space, standing - 1);
                            }
                        }
                        let player = &mut self.public.players[pending.player];
                        let plan = crate::card_events::auto_animal_plan(player, Animal::Sheep, 1);
                        crate::engine::place_animals(player, &plan, 1, &self.card_set.definitions)
                            .map_err(|e| format!("A137 sheep placement failed: {e}"))?;
                        crate::card_events::award_animal_acquisition_bonuses(
                            &self.card_set,
                            player,
                        )?;
                    } else {
                        // Sheep Market use: 1 reed standing on the Reed Bank.
                        let standing = self
                            .public
                            .accumulations
                            .get(&other_space)
                            .copied()
                            .unwrap_or(0);
                        match standing {
                            0 => return Err("A137 cannot take reed from an empty space".into()),
                            1 => {
                                let _ = self.public.accumulations.remove(&other_space);
                            }
                            _ => {
                                self.public.accumulations.insert(other_space, standing - 1);
                            }
                        }
                        let player = &mut self.public.players[pending.player];
                        let next = player
                            .supply
                            .get(Good::Reed)
                            .checked_add(1)
                            .ok_or("resource overflow")?;
                        player.supply.set(Good::Reed, next);
                    }
                    Ok(())
                } else if pending.context.get("type").and_then(|v| v.as_str())
                    == Some("after_worker_optional_take_building_resource")
                {
                    // A082 労働証明書 (Work Certificate): the owner confirmed
                    // the optional take of 1 building resource from one
                    // qualifying accumulation space. The choice comes from the
                    // resolution payload ({space, good}); without one the
                    // deterministic default recorded at offer time applies
                    // (fullest pile, canonical-order tie-break). The state
                    // hash keeps the state pinned to the paused position, so
                    // the re-checked count is the offered one; the state-hash
                    // check on resolve_pending/replay keeps this from moving
                    // twice. A decline changes nothing.
                    let confirmed = payload
                        .get("confirmed")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    if !confirmed {
                        return Ok(());
                    }
                    let space: Space = payload
                        .get("space")
                        .cloned()
                        .and_then(|v| serde_json::from_value(v).ok())
                        .or_else(|| {
                            pending
                                .context
                                .get("default_space")
                                .cloned()
                                .and_then(|v| serde_json::from_value(v).ok())
                        })
                        .ok_or("A082 decision missing take space")?;
                    let good: Good = payload
                        .get("good")
                        .cloned()
                        .and_then(|v| serde_json::from_value(v).ok())
                        .or_else(|| {
                            pending
                                .context
                                .get("default_good")
                                .cloned()
                                .and_then(|v| serde_json::from_value(v).ok())
                        })
                        .ok_or("A082 decision missing take good")?;
                    if !crate::cards::building_resource_accumulation_spaces().contains(&space)
                        || space
                            .accumulation()
                            .is_none_or(|(native, _)| native != good)
                    {
                        // The space's accumulated building resource is what
                        // counts; a non-native good is not a legal A082 take.
                        return Err(
                            "A082 can only take a building resource from its accumulation space"
                                .into(),
                        );
                    }
                    let min = pending
                        .context
                        .get("min_building_resources")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(4) as u32;
                    let standing = self.public.accumulations.get(&space).copied().unwrap_or(0);
                    if standing < min || standing == 0 {
                        return Err(format!(
                            "A082 requires at least {min} building resources on {space:?} (has {standing})"
                        ));
                    }
                    match standing {
                        1 => {
                            let _ = self.public.accumulations.remove(&space);
                        }
                        _ => {
                            self.public.accumulations.insert(space, standing - 1);
                        }
                    }
                    let player = &mut self.public.players[pending.player];
                    let next = player
                        .supply
                        .get(good)
                        .checked_add(1)
                        .ok_or("resource overflow")?;
                    player.supply.set(good, next);
                    Ok(())
                } else {
                    if pending.context.get("type").and_then(|v| v.as_str())
                        == Some(crate::round_boundary::ROUND_BOUNDARY_OFFER_CONTEXT_TYPE)
                    {
                        let offer: crate::round_boundary::RoundBoundaryOffer = pending
                            .context
                            .get("offer")
                            .cloned()
                            .and_then(|v| serde_json::from_value(v).ok())
                            .ok_or("missing offer in round_boundary_offer context")?;
                        let resolution: crate::round_boundary::RoundBoundaryResolution =
                            serde_json::from_value(payload.clone())
                                .map_err(|e| format!("invalid round_boundary resolution: {e}"))?;
                        if let Some(offer) = crate::round_boundary::acquirer_offer(pending) {
                            return crate::round_boundary::resolve_acquirer(
                                self, &offer, resolution,
                            );
                        }
                        use crate::round_boundary::{
                            RoundBoundaryOfferKind, RoundBoundaryResolution,
                        };
                        let grain = match (&offer.kind, &resolution) {
                            (
                                RoundBoundaryOfferKind::OptionalPayForGain { gain, .. },
                                RoundBoundaryResolution::AcceptPayForGain,
                            ) => gain.grain,
                            (
                                RoundBoundaryOfferKind::OptionalExchange { receive, .. },
                                RoundBoundaryResolution::AcceptExchange,
                            ) => receive.grain,
                            _ => 0,
                        };
                        let beneficiary = pending.player;
                        crate::round_boundary::apply_offer_resolution(
                            &mut self.public.players[beneficiary],
                            &offer,
                            &resolution,
                        )?;
                        crate::card_events::settle_game_grain_receipt(
                            self,
                            beneficiary,
                            grain,
                            crate::trigger_phase::GainSource::CardEffect,
                        )?;
                        return Ok(());
                    }
                    // Extensible: other custom effects handle their own payload
                    Ok(())
                }
            }
            (
                PendingKind::BuildStable {
                    source_card,
                    valid_sites,
                    wood_cost,
                    ..
                },
                PendingResolution::BuildStable { site_index },
            ) => {
                if source_card == "A001" {
                    let sites = crate::on_play_real_actions::shelter_pending_sites(self, pending)
                        .ok_or("Shelter requires its normal on-play continuation")?;
                    return crate::on_play_real_actions::finish_shelter(
                        self,
                        pending.player,
                        sites,
                        *site_index,
                    );
                }
                // `None` declines the optional effect (spec A015 is
                // `optional: true`): nothing is built and nothing is paid.
                let Some(&position) = site_index.as_ref() else {
                    return Ok(());
                };
                // The resolution addresses the offered candidate list; the
                // engine maps the position back to the farm site it was
                // built from (same convention as the A023 candidate list).
                let site = valid_sites[position];
                let player = &mut self.public.players[pending.player];
                // Re-check supply at commit time (E148 reservations isolate
                // their stables from this build path).
                if player.available_stables() == 0 {
                    return Err("no unbuilt stables available".into());
                }
                if !matches!(
                    player.farm[site].tile,
                    crate::model::Tile::Empty | crate::model::Tile::Pasture { .. }
                ) {
                    return Err("site not empty for stable".into());
                }
                crate::engine::build_free_stable(player, site, *wood_cost)?;
                // A015 and D089 can build a stable after the WorkerPlaced scan
                // passed A043 or A074. The continuation resumes strictly after
                // its cursor, so settle the newly earned delivery here;
                // the same ledger guard prevents a repeat if either follows.
                if let crate::pending::Continuation::PostWork {
                    player: actor,
                    completion,
                    ..
                } = &pending.continuation
                {
                    if *actor == pending.player {
                        for card_id in &completion.previous_player.played_cards {
                            let Some(card) = self.card_set.definition(card_id) else {
                                continue;
                            };
                            for effect in &card.effects {
                                player.award_stable_build_round_good(
                                    &completion.previous_player,
                                    self.public.round,
                                    card_id,
                                    effect,
                                );
                            }
                        }
                    }
                }
                Ok(())
            }
            (
                PendingKind::PlowFields {
                    source_card,
                    valid_sites,
                    trigger_space,
                    cost,
                    ..
                },
                PendingResolution::PlowFields { site_indices },
            ) => {
                // An empty choice declines the optional effect (nothing paid,
                // nothing plowed); otherwise the positions address the offered
                // candidate list.
                if site_indices.is_empty() {
                    return Ok(());
                }
                let player = &mut self.public.players[pending.player];
                for &idx in site_indices {
                    let site = valid_sites[idx];
                    if !matches!(player.farm[site].tile, crate::model::Tile::Empty) {
                        return Err("site not empty for plow".into());
                    }
                    if player.farm[site].stable {
                        return Err("cannot plow where stable exists".into());
                    }
                }
                if source_card == "B019" {
                    let legal = crate::sow_hooks::valid_plow_sites_for_player(player);
                    if *trigger_space != Space::Farmland
                        || site_indices.len() != 1
                        || cost.is_some()
                        || !player.played_cards.iter().any(|id| id == "B019")
                        || !legal.contains(&valid_sites[site_indices[0]])
                    {
                        return Err("invalid B019 extra field".into());
                    }
                    crate::card_events::consume_b019_field_tile(
                        &mut self.public.card_accumulations,
                        pending.player,
                    )?;
                }
                if let Some((good, cost_amt)) = cost {
                    player.supply.pay(*good, *cost_amt)?;
                }
                for &idx in site_indices {
                    let site = valid_sites[idx];
                    player.farm[site].tile = crate::model::Tile::Field {
                        crop: None,
                        remaining: 0,
                    };
                }
                Ok(())
            }
            (
                PendingKind::ImprovementAction {
                    available_improvements,
                    available_minors,
                    must_spend_stone,
                    ..
                },
                PendingResolution::ImprovementAction { improvement_index },
            ) => {
                if *improvement_index < available_improvements.len() {
                    self.buy_offered_major_improvement(
                        pending.player,
                        available_improvements,
                        *improvement_index,
                        *must_spend_stone,
                    )
                } else {
                    let minor_index = *improvement_index - available_improvements.len();
                    let option = available_minors
                        .get(minor_index)
                        .ok_or("invalid improvement index")?;
                    if *must_spend_stone && option.cost.get(&Good::Stone).copied().unwrap_or(0) == 0
                    {
                        return Err("chosen improvement must cost at least 1 stone".into());
                    }
                    let card_id = &option.card_id;
                    let card = self
                        .card_set
                        .definition(card_id)
                        .ok_or("unknown minor improvement in decision")?;
                    if card.kind != crate::cards::CardKind::MinorImprovement {
                        return Err("chosen card is not a minor improvement".into());
                    }
                    let live_cost = crate::cards::payable_costs(
                        card,
                        &self.public.players[pending.player],
                        0,
                        Some(self.public.round),
                    )
                    .ok_or("minor improvement cost overflow")?;
                    if *must_spend_stone && live_cost.get(&Good::Stone).copied().unwrap_or(0) == 0 {
                        return Err("chosen improvement must cost at least 1 stone".into());
                    }
                    if live_cost != option.cost {
                        return Err("minor improvement cost changed".into());
                    }
                    crate::cards::play_validate_pay(
                        &self.card_set,
                        &mut self.cards.hands[pending.player],
                        &mut self.public.players[pending.player],
                        card_id,
                        crate::cards::CardKind::MinorImprovement,
                        self.public.round,
                        0,
                    )?;
                    let mut ctx = crate::card_zones::CardMoveCtx {
                        cards: &mut self.cards,
                        players: &mut self.public.players,
                        improvement_market: &mut self.public.improvement_market,
                    };
                    crate::card_zones::play_from_hand(&mut ctx, pending.player, card_id)
                        .map_err(|e| e.to_string())?;
                    self.load_played_card_stacks(pending.player, card_id);
                    crate::card_events::dispatch_play_with_accumulations_and_space(
                        &self.card_set,
                        pending.player,
                        card_id,
                        0,
                        &mut self.cards,
                        &mut self.public.players,
                        &mut self.public.card_accumulations,
                        &mut self.public.improvement_market,
                        &mut self.delayed_well,
                        self.public.round,
                        owned_card_play_spaces(
                            &self.public.used_by_player,
                            &self.public.space_occupancy_ledger,
                            pending.player,
                            card_id,
                            None,
                        ),
                        &mut self.event_budget,
                        &mut self.public.card_uses,
                        &self.card_use_limits,
                        &mut self.pending,
                        true,
                        None,
                        &self.public.accumulations,
                        &mut self.public.card_stacks,
                        &mut self.public.card_uses_game,
                    )?;
                    let num_players = self.public.players.len();
                    let card_set = self.card_set.clone();
                    let mut ctx = crate::card_zones::CardMoveCtx {
                        cards: &mut self.cards,
                        players: &mut self.public.players,
                        improvement_market: &mut self.public.improvement_market,
                    };
                    crate::card_zones::handle_post_play_destination(
                        &mut ctx,
                        &card_set,
                        pending.player,
                        card_id,
                        num_players,
                    )
                    .map_err(|e| e.to_string())
                }
            }
            (
                PendingKind::AfterTurnBuildWorkshop { options, .. },
                PendingResolution::AfterTurnBuildWorkshop { option },
            ) => {
                // B027 工具箱: `None` declines the printed 「〜できる」; a
                // chosen position builds that workshop like any other
                // purchase. The canonical `buy_major_improvement` applies
                // the normal cost and the Well schedule side effect, and
                // E144 Wares Salesman fires for converter improvements (the
                // A095 granted-action purchase precedent).
                let Some(position) = option else {
                    return Ok(());
                };
                let candidate = options.get(*position).ok_or("invalid workshop index")?;
                let item = *Improvement::ALL
                    .iter()
                    .find(|improvement| improvement.id() == candidate.id())
                    .ok_or("unknown workshop in decision")?;
                let round = self.public.round;
                let player = &mut self.public.players[pending.player];
                crate::engine::buy_major_improvement(
                    player,
                    &mut self.public.improvement_market,
                    &mut self.delayed_well,
                    &mut self.public.well_food_schedule,
                    round,
                    item,
                    &self.card_set.definitions,
                )?;
                crate::card_events::trigger_wares_salesman_for_building_resources(
                    &mut self.public.players,
                    &self.card_set,
                    crate::card_events::building_resources_converted_to_food_by_improvement(item),
                    None,
                );
                Ok(())
            }
            // D027 再教育: `None` declines the printed 「〜できる」; a chosen
            // position runs the pure exchange through
            // `apply_retraining_major_swap` — the owned source returns to the
            // market and the target leaves it, with no cost and no build
            // hooks (`docs/rule-decisions.md` 2026-12-22 D080: the swap is
            // 「建設」ではなく交換).
            (
                PendingKind::AfterTurnRetrainingSwapOffer { options, .. },
                PendingResolution::AfterTurnRetrainingSwapOffer { option },
            ) => {
                let Some(position) = option else {
                    return Ok(());
                };
                let swap = options
                    .get(*position)
                    .ok_or("invalid retraining swap index")?;
                let player = &mut self.public.players[pending.player];
                crate::anytime_free_action_ops::apply_retraining_major_swap(
                    &mut player.improvements,
                    &mut self.public.improvement_market,
                    *swap,
                )?;
                Ok(())
            }
            // A048 削り馬: resolves the optional (5..=6) or mandatory (7+)
            // 1 wood -> 3 food exchange through the shared helper.
            (
                PendingKind::AfterWoodDepositThresholdExchange { wood_deposited, .. },
                PendingResolution::AfterWoodDepositThresholdExchange { exchange },
            ) => {
                let player = &mut self.public.players[pending.player];
                let _ =
                    crate::threshold_and_cache_ops::apply_a048_shaving_horse_after_wood_deposit(
                        *wood_deposited,
                        *exchange,
                        &mut player.supply,
                    )?;
                Ok(())
            }
            (
                PendingKind::MajorOrMinorImprovementAction { options, .. },
                PendingResolution::MajorOrMinorImprovementAction { option },
            ) => {
                // A095 釣り師: the granted "Major or Minor Improvement" action
                // plays exactly one improvement and nothing else. `None`
                // declines (only a declinable decision may offer that; the
                // pattern `validate_resolution` already refused it otherwise).
                let Some(position) = option else {
                    return Ok(());
                };
                let candidate = options
                    .get(*position)
                    .ok_or("invalid major-or-minor improvement index")?;
                match candidate {
                    crate::pending::MajorOrMinorOption::Major { improvement_id, .. } => {
                        // Re-resolve the offered market entry from its stable
                        // ID, never from the stored index: the market shrinks
                        // as improvements are bought, so a stale index could
                        // otherwise name a different improvement. The engine's
                        // canonical purchase applies the same cost/discount
                        // rules as the Major Improvement space (and its Well
                        // schedule side effect); instant baking stays 0 —
                        // the granted action does not bake.
                        let item = *Improvement::ALL
                            .iter()
                            .find(|improvement| improvement.id() == improvement_id.as_str())
                            .ok_or("unknown major improvement in decision")?;
                        let round = self.public.round;
                        let player = &mut self.public.players[pending.player];
                        crate::engine::buy_major_improvement(
                            player,
                            &mut self.public.improvement_market,
                            &mut self.delayed_well,
                            &mut self.public.well_food_schedule,
                            round,
                            item,
                            &self.card_set.definitions,
                        )?;
                        // The granted "Major or Minor Improvement" action
                        // builds the major like any other purchase: E144
                        // Wares Salesman fires for converter improvements.
                        crate::card_events::trigger_wares_salesman_for_building_resources(
                            &mut self.public.players,
                            &self.card_set,
                            crate::card_events::building_resources_converted_to_food_by_improvement(
                                item,
                            ),
                            None,
                        );
                        Ok(())
                    }
                    crate::pending::MajorOrMinorOption::Minor { card_id, .. } => {
                        let granted_paper_knife = card_id == "A003"
                            && matches!(&pending.continuation,
                                crate::pending::Continuation::PostWork { player, .. }
                                if *player == pending.player);
                        // A minor improvement is a hand card, played through
                        // the same chain as every other "Major or Minor
                        // Improvement" action: validate + pay, move hand ->
                        // played, then dispatch its own Replace/Before phases
                        // as an improvement action (so A109's after-improvement
                        // trigger and the printed pass-left destination both
                        // apply). The pending slot is empty here by
                        // construction, so the dispatcher cannot re-enter it.
                        // Issue #2121: we use dispatch_play_with_accumulations
                        // to thread the REAL public.card_accumulations through,
                        // not a throwaway local map.
                        crate::cards::play_validate_pay(
                            &self.card_set,
                            &mut self.cards.hands[pending.player],
                            &mut self.public.players[pending.player],
                            card_id,
                            crate::cards::CardKind::MinorImprovement,
                            self.public.round,
                            0,
                        )?;
                        let mut ctx = crate::card_zones::CardMoveCtx {
                            cards: &mut self.cards,
                            players: &mut self.public.players,
                            improvement_market: &mut self.public.improvement_market,
                        };
                        crate::card_zones::play_from_hand(&mut ctx, pending.player, card_id)
                            .map_err(|e| e.to_string())?;
                        self.load_played_card_stacks(pending.player, card_id);
                        // This placement is in flight while Angler grants
                        // its improvement action; the ledger is not committed yet.
                        let in_flight = match &pending.continuation {
                            crate::pending::Continuation::PostWork {
                                player, completion, ..
                            } if *player == pending.player
                                && completion.action.space == Space::Fishing =>
                            {
                                Some(Space::Fishing)
                            }
                            _ => None,
                        };
                        // Thread the REAL `public.card_accumulations`: the base
                        // `dispatch_play` builds a throwaway map, so an on-play
                        // card counter (`OnPlayPlaceOnCard`) would be written to
                        // a map that is dropped here. Every other card-play path
                        // in the engine threads the public map (issue #2121).
                        let owned_spaces = owned_card_play_spaces(
                            &self.public.used_by_player,
                            &self.public.space_occupancy_ledger,
                            pending.player,
                            card_id,
                            in_flight,
                        );
                        let placements = if granted_paper_knife {
                            owned_spaces.with_granted_paper_knife()
                        } else {
                            owned_spaces
                        };
                        crate::card_events::dispatch_play_with_accumulations_and_space(
                            &self.card_set,
                            pending.player,
                            card_id,
                            0,
                            &mut self.cards,
                            &mut self.public.players,
                            &mut self.public.card_accumulations,
                            &mut self.public.improvement_market,
                            &mut self.delayed_well,
                            self.public.round,
                            placements,
                            &mut self.event_budget,
                            &mut self.public.card_uses,
                            &self.card_use_limits,
                            &mut self.pending,
                            true, // a Major-or-Minor Improvement action
                            None, // no played_on_space: granted action from pause
                            &self.public.accumulations,
                            &mut self.public.card_stacks,
                            &mut self.public.card_uses_game,
                        )?;
                        if granted_paper_knife {
                            return crate::paper_knife::enable_granted(self, pending);
                        }
                        let num_players = self.public.players.len();
                        let card_set = self.card_set.clone();
                        let mut ctx = crate::card_zones::CardMoveCtx {
                            cards: &mut self.cards,
                            players: &mut self.public.players,
                            improvement_market: &mut self.public.improvement_market,
                        };
                        crate::card_zones::handle_post_play_destination(
                            &mut ctx,
                            &card_set,
                            pending.player,
                            card_id,
                            num_players,
                        )
                        .map_err(|e| e.to_string())
                    }
                }
            }
            (
                PendingKind::SowOneField { options, .. },
                PendingResolution::SowOneField { option },
            ) => {
                // A115 森林官: the granted sow plants exactly one field through
                // the canonical engine sow (empty-field check, B068
                // vegetable-only gate, B115 extra handling, sow yield), so the
                // granted action and the ordinary sow space can never
                // disagree. The after-sow trigger then fires exactly as it
                // does for the sow spaces; the payload records
                // `action_space: None` (no sow space was used) and
                // `is_unconditional: false` (a restricted one-field sow), so
                // unrestricted-only cards (A079/C073/D017/B054) do not fire
                // while E050's granted-sow variant does.
                let planting = options.get(*option).ok_or("invalid sow option index")?;
                {
                    let player = &mut self.public.players[pending.player];
                    crate::engine::sow(player, std::slice::from_ref(planting))?;
                }
                let player = &mut self.public.players[pending.player];
                let payload = crate::sow_hooks::SowPayload::from_plantings(
                    player,
                    None,
                    false,
                    std::slice::from_ref(planting),
                    &[],
                );
                self.dispatch_after_sow_with_payload(pending.player, payload)?;
                Ok(())
            }
            (
                PendingKind::SiteManagerPurchase { options },
                PendingResolution::SiteManagerPurchase {
                    option_index,
                    baking,
                },
            ) => self.resolve_site_manager_purchase(pending.player, options, *option_index, baking),
            (PendingKind::BakeBread { .. }, PendingResolution::BakeBread { confirmed }) => {
                if *confirmed {
                    // Execute the granted Bake Bread action with the engine's
                    // canonical baking (oven capacity/rate table), so the
                    // granted action and the space action can never disagree.
                    crate::engine::bake_bread_max(&mut self.public.players[pending.player])
                        .map(|_| ())
                } else {
                    Ok(())
                }
            }
            (
                PendingKind::GrantedAction { action, .. },
                PendingResolution::GrantedAction { detail },
            ) => self.execute_granted_action(pending.player, *action, detail.as_ref()),
            (
                PendingKind::BuildRooms {
                    valid_sites,
                    reed_discount_per_room,
                    ..
                },
                choice @ (PendingResolution::BuildRooms { sites }
                | PendingResolution::BuildRoomsWithWood { sites, .. }),
            ) => {
                let wood_sites = match choice {
                    PendingResolution::BuildRoomsWithWood { wood_sites, .. } => {
                        crate::engine::check_wood_sites(sites, wood_sites)?;
                        wood_sites.as_slice()
                    }
                    _ => &[][..],
                };
                let mut projected = self.public.players[pending.player].clone();
                if sites.len() >= 2 && projected.played_cards.iter().any(|id| id == "A014") {
                    if !sites.iter().all(|site| valid_sites.contains(site)) {
                        return Err("chosen room site was not offered by the A149 action".into());
                    }
                    crate::engine::build_room_bundle(
                        &mut projected,
                        sites,
                        wood_sites,
                        *reed_discount_per_room,
                        Some(&self.card_set),
                        Some(self.public.round),
                        false,
                    )
                    .map_err(|e| format!("A149 room build failed: {e}"))?;
                } else {
                    for (idx, &site) in sites.iter().enumerate() {
                        if !valid_sites.contains(&site) {
                            return Err(
                                "chosen room site was not offered by the A149 action".into()
                            );
                        }
                        if wood_sites.contains(&site) {
                            crate::engine::build_room_with_payment(
                                &mut projected,
                                site,
                                *reed_discount_per_room,
                                Some(&self.card_set),
                            )?;
                            continue;
                        }
                        if !crate::engine::can_build_room_with_reed_discount(
                            &projected,
                            *reed_discount_per_room,
                        ) {
                            return Err("room is not affordable during the A149 action".into());
                        }
                        crate::engine::build_room_with_reed_discount_for_batch(
                            &mut projected,
                            site,
                            *reed_discount_per_room,
                            sites.len() - idx,
                        )
                        .map_err(|e| format!("A149 room build failed: {e}"))?;
                    }
                }
                if !sites.is_empty() {
                    crate::card_events::award_pending_room_build_gains(
                        &self.card_set,
                        &self.public.players[pending.player],
                        &mut projected,
                    )?;
                }
                // Issue #2165: the granted Build Rooms path never reaches
                // the clay-construction scan, so the other seats' per-room
                // rewards (`AfterOtherPlayerRoomBuildGain`) are awarded
                // here against the pre-action snapshot, once per room.
                let previous = self.public.players[pending.player].clone();
                self.public.players[pending.player] = projected;
                if !sites.is_empty() {
                    crate::card_events::dispatch_other_player_room_build_gains(
                        &self.card_set,
                        pending.player,
                        &previous,
                        &mut self.public.players,
                        &mut self.event_budget,
                        &mut self.public.card_uses,
                        &self.card_use_limits,
                    )?;
                }
                Ok(())
            }
            (
                PendingKind::ChooseAnimalPlacement { .. },
                PendingResolution::ChooseAnimalPlacement { plan },
            ) => {
                let player = &mut self.public.players[pending.player];
                crate::engine::place_animals(
                    player,
                    plan,
                    plan.to_pastures.iter().map(|x| x.1).sum::<u32>()
                        + plan.to_stables.len() as u32
                        + u32::from(plan.pet)
                        + plan.cook
                        + plan.discard
                        + plan.to_cards.iter().map(|x| x.quantity).sum::<u32>(),
                    &self.card_set.definitions,
                )
                .map_err(|e| format!("animal placement failed: {e}"))?;
                // A153/B154: pending-resolution placement completed — the spec
                // trigger `after_animal_acquisition` evaluates after every
                // acquisition route.
                crate::card_events::award_animal_acquisition_bonuses(&self.card_set, player)?;
                Ok(())
            }
            (
                PendingKind::AfterRenovationBuildStable { .. },
                PendingResolution::AfterRenovationBuildStable { cell },
            ) => {
                // B016 解体ハンマー: build the chosen stable at wood cost 0
                // (site legality is re-checked so a stale decision can never
                // place a stable illegally), or decline and change nothing.
                let player = &mut self.public.players[pending.player];
                match cell {
                    None => Ok(()),
                    Some(cell) => crate::engine::build_stable_with_wood(player, *cell, 0)
                        .map_err(|e| format!("renovation stable failed: {e}")),
                }
            }
            (
                PendingKind::Renovate {
                    source_card,
                    cost,
                    target_house,
                }
                | PendingKind::RenovationPayment {
                    source_card,
                    cost,
                    target_house,
                    ..
                },
                choice @ (PendingResolution::Renovate { .. } | PendingResolution::RenovateWithWood),
            ) => {
                if source_card == "D002"
                    && self
                        .card_set
                        .definition(source_card)
                        .is_some_and(crate::on_play_real_actions::is_dwelling_plan)
                {
                    return crate::on_play_real_actions::finish_dwelling_plan(
                        self,
                        pending.player,
                        choice,
                    );
                }
                crate::engine::settle_renovation_decision(
                    &mut self.public.players[pending.player],
                    &self.card_set,
                    *cost,
                    *target_house,
                    choice,
                )
                .map_err(|e| format!("card renovation failed: {e}"))
            }
            (PendingKind::FurrowsSow { .. }, PendingResolution::FurrowsSow { planting }) => {
                if !crate::on_play_real_actions::is_furrows_pending(self, pending, pending.player) {
                    return Err("Furrows requires a normal play by the active player".into());
                }
                crate::on_play_real_actions::finish_furrows(self, pending.player, planting.as_ref())
            }
            (
                PendingKind::HarvestDecisionWindow(payload),
                PendingResolution::HarvestBonusAndRefreshPlans { choice },
            )
            | (
                PendingKind::HarvestDecisionWindow(payload),
                PendingResolution::HarvestDecisionWindow { choice, .. },
            ) if payload.offer.follow_up
                == Some(
                    crate::harvest_window_and_adjacency::HarvestFollowUpAction::BonusPointExchange,
                ) =>
            {
                self.apply_harvest_bonus_offer(pending, payload, *choice)
            }
            (
                PendingKind::FinalHarvestBonus { card_id, maximum },
                PendingResolution::FinalHarvestBonus { count },
            ) => {
                use crate::harvest_window_and_adjacency::HarvestSubStage;
                let player = &mut self.public.players[pending.player];
                if self.public.round != 14
                    || self.public.finished
                    || !matches!(&pending.continuation,
                        crate::pending::Continuation::HarvestWindow(window)
                        if window.round == 14 && window.paused_stage == HarvestSubStage::EndOfHarvest)
                    || !player.played_cards.contains(card_id)
                {
                    return Err("final bonus exchange requires its real final harvest offer".into());
                }
                let rule = crate::harvest::final_bonus_exchange_rule(&self.card_set, card_id)
                    .ok_or("final bonus exchange requires a valid played card")?;
                if *maximum
                    != crate::bonus_scoring_ops::max_affordable_harvest_exchanges(player, rule)
                {
                    return Err("final bonus exchange no longer matches its offer".into());
                }
                crate::bonus_scoring_ops::apply_harvest_bonus_exchange(player, rule, *count)?;
                Ok(())
            }
            (PendingKind::HarvestFeedingPlans, PendingResolution::HarvestFeedingPlans { .. })
            | (PendingKind::HarvestBreedingPlans, PendingResolution::HarvestBreedingPlans { .. })
                if matches!(
                    pending.continuation,
                    crate::pending::Continuation::HarvestReplan(_)
                ) =>
            {
                Ok(())
            }
            (
                PendingKind::ChooseAnimalDouble { options, .. },
                PendingResolution::ChooseAnimalDouble {
                    animal,
                    animal_plan,
                },
            ) => {
                // E138: gain a number of the chosen species equal to its
                // pre-effect count (captured in the offered options).
                let amount = options
                    .iter()
                    .find(|(a, _)| a == animal)
                    .map(|(_, count)| *count)
                    .ok_or("choose_animal_double animal not offered")?;
                let player = &mut self.public.players[pending.player];
                let plan = animal_plan.clone().unwrap_or_else(|| {
                    crate::card_events::auto_animal_plan(player, *animal, amount)
                });
                crate::engine::place_animals(player, &plan, amount, &self.card_set.definitions)
                    .map_err(|e| format!("choose_animal_double placement failed: {e}"))?;
                crate::card_events::award_animal_acquisition_bonuses(&self.card_set, player)?;
                Ok(())
            }
            (
                PendingKind::HarvestDecisionWindow(payload),
                PendingResolution::HarvestDecisionWindow { choice, .. },
            ) if payload.offer.stage
                == crate::harvest_window_and_adjacency::HarvestSubStage::BreedingPhase
                && payload.offer.follow_up.as_ref()
                    == Some(
                        &crate::harvest_window_and_adjacency::HarvestFollowUpAction::Custom(
                            "breeding_buy".to_string(),
                        ),
                    ) =>
            {
                self.apply_harvest_breeding_buy_offer(pending, payload, *choice)
            }
            (
                PendingKind::HarvestDecisionWindow(payload),
                PendingResolution::HarvestDecisionWindow { choice, sites, .. },
            ) if payload.offer.stage
                == crate::harvest_window_and_adjacency::HarvestSubStage::EndOfHarvest
                && payload.offer.follow_up.as_ref()
                    == Some(
                        &crate::harvest_window_and_adjacency::HarvestFollowUpAction::Custom(
                            "d132_unused_space_exemption".to_string(),
                        ),
                    ) =>
            {
                self.apply_d132_unused_space_exemption(pending, payload, *choice, sites)
            }
            (
                PendingKind::HarvestDecisionWindow(payload),
                PendingResolution::HarvestDecisionWindow {
                    choice,
                    chosen_follow_up,
                    sites,
                },
            ) => {
                let player_count = self.public.players.len();
                let round = self.public.round;
                crate::harvest_window_and_adjacency::apply_harvest_window_resolution(
                    &mut self.public.players[pending.player],
                    &payload.offer,
                    &payload.follow_up_choices,
                    *choice,
                    chosen_follow_up.as_ref(),
                    sites,
                    round,
                    player_count,
                )
                .map(|_| ())
            }
            (
                PendingKind::ReturnStables {
                    valid_sites,
                    max,
                    gain_per_stable,
                    ..
                },
                PendingResolution::ReturnStables { site_indices },
            ) => {
                if site_indices.is_empty() {
                    return Ok(());
                }
                if site_indices.len() > *max as usize {
                    return Err("cannot return more stables than the card limit".into());
                }
                let mut cells = Vec::with_capacity(site_indices.len());
                for &idx in site_indices {
                    let Some(&cell) = valid_sites.get(idx) else {
                        return Err("invalid site index for return stables".into());
                    };
                    cells.push(cell);
                }
                let player = &mut self.public.players[pending.player];
                player.return_stables_to_supply(&cells, *gain_per_stable)?;
                Ok(())
            }
            (
                PendingKind::SpendResource {
                    options, optional, ..
                },
                PendingResolution::SpendResource { option_index },
            ) => {
                let Some(idx) = option_index else {
                    if *optional {
                        return Ok(());
                    }
                    return Err("cannot decline mandatory spend_resource decision".into());
                };
                let option = options
                    .get(*idx)
                    .ok_or_else(|| "invalid spend_resource option index".to_string())?;
                let player = &mut self.public.players[pending.player];
                crate::card_events::apply_resolved_spend_option(player, option, &self.card_set)
            }
            (
                PendingKind::AfterWorkerPlaceStoneBuildFences {
                    source_card,
                    trigger_space,
                },
                PendingResolution::AfterWorkerPlaceStoneBuildFences { detail },
            ) => {
                let detail = match detail {
                    Some(detail) => detail,
                    None => {
                        // Declined: the printed "may" changes nothing.
                        return Ok(());
                    }
                };
                let player_idx = pending.player;
                let owner = self
                    .public
                    .players
                    .get(player_idx)
                    .ok_or("E015 decision names an invalid player")?;
                // Tamper/stale re-checks: the owner's own card must still be
                // in play and the trigger must be one of the printed wood
                // accumulation spaces (the definition's `spaces` list).
                if !owner.played_cards.iter().any(|id| id == source_card) {
                    return Err("E015 nail basket owner no longer holds the card".into());
                }
                if !matches!(trigger_space, Space::Forest | Space::Copse | Space::Grove) {
                    return Err("E015 nail basket trigger is not a wood accumulation space".into());
                }
                // Split the accepted answer into the canonical fencing
                // inputs (the decision only ever carries fencing details —
                // `validate_resolution` already refused anything else).
                let (regions, occupancy, substitution) = match detail {
                    crate::engine::Detail::Fence { pastures } => (pastures.clone(), None, None),
                    crate::engine::Detail::FenceDetailed {
                        pastures,
                        occupancy,
                    } => (pastures.clone(), Some(occupancy.clone()), None),
                    crate::engine::Detail::WithCostSubstitution { detail, plan } => {
                        match detail.as_ref() {
                            crate::engine::Detail::Fence { pastures } => {
                                (pastures.clone(), None, Some(plan.clone()))
                            }
                            crate::engine::Detail::FenceDetailed {
                                pastures,
                                occupancy,
                            } => (
                                pastures.clone(),
                                Some(occupancy.clone()),
                                Some(plan.clone()),
                            ),
                            _ => return Err("E015 resolution must be a Build Fences detail".into()),
                        }
                    }
                    _ => return Err("E015 resolution must be a Build Fences detail".into()),
                };
                // The `Game::apply_e015_nail_basket` equivalent body, run
                // through the pending-resolution path so normal play and
                // tests share ONE implementation. Every step executes
                // against a clone and commits only when all steps
                // succeeded: a rejected fence plan never keeps the stone
                // payment, and a failed payment never half-builds a
                // pasture. The stone lands in `space_extra_goods`
                // (Issue #794), collected by the next visitor of the
                // trigger space; the fencing goes through the same
                // canonical builder as the Build Fences work action.
                let mut next_public = self.public.clone();
                crate::accum_hetero_ops::place_good_on_space(
                    &mut next_public,
                    self.config.players,
                    *trigger_space,
                    Good::Stone,
                    1,
                    crate::accum_hetero_ops::ItemSource::PlayerSupply(player_idx),
                )?;
                crate::engine::build_pastures_with_plan_on_space(
                    &mut next_public.players[player_idx],
                    &regions,
                    occupancy.as_deref(),
                    substitution.as_ref(),
                    Some(Space::Fencing),
                )?;
                self.public = next_public;
                Ok(())
            }
            (
                PendingKind::ReserveStablesOnActionSpaces {
                    candidate_spaces,
                    max_stables,
                    ..
                },
                PendingResolution::ReserveStablesOnActionSpaces { spaces },
            ) => {
                let player = &mut self.public.players[pending.player];
                let allowed = (*max_stables).min(player.available_stables());
                if spaces.len() > allowed {
                    return Err("not enough available stables for E148 reservation".into());
                }
                let mut chosen = BTreeSet::new();
                for &space in spaces {
                    if !candidate_spaces.contains(&space) {
                        return Err("E148 reserved space not in candidate_spaces".into());
                    }
                    if !chosen.insert(space) || player.e148_reserved_spaces.contains(&space) {
                        return Err("duplicate E148 reserved space".into());
                    }
                }
                player.e148_reserved_spaces.extend(chosen);
                Ok(())
            }
            (
                PendingKind::PlaceTriggeredReservedStable { valid_sites, .. },
                PendingResolution::PlaceTriggeredReservedStable { site_index },
            ) => {
                let site = *valid_sites
                    .get(*site_index)
                    .ok_or("E148 site_index out of range")?;
                let player = &mut self.public.players[pending.player];
                crate::engine::build_free_stable(player, site, 0)
                    .map_err(|e| format!("E148 triggered stable build failed: {e}"))
            }
            (
                PendingKind::AfterWorkerPlaceWoodPlayOccupation {
                    source_card,
                    trigger_space,
                },
                PendingResolution::AfterWorkerPlaceWoodPlayOccupation { detail },
            ) if source_card == "E131" => {
                let Some(detail) = detail else {
                    // E131 is optional: declining changes nothing.
                    return Ok(());
                };
                let player_idx = pending.player;
                let owner = self
                    .public
                    .players
                    .get(player_idx)
                    .ok_or("E131 decision names an invalid player")?;
                if !owner.played_cards.iter().any(|id| id == source_card) {
                    return Err("E131 owner no longer holds the card".into());
                }
                if !crate::space_use_extra_action_ops::is_e131_trigger_space(
                    *trigger_space,
                    self.public.players.len(),
                ) {
                    return Err("E131 trigger is not its player-count space".into());
                }
                // The continuation freezes the actual placement ordinal. This
                // remains valid whether the first resume segment has committed
                // the worker already (`space_applied`) or will commit it next.
                let is_last = match &pending.continuation {
                    crate::pending::Continuation::PostWork {
                        player,
                        completion,
                        ..
                    } if *player == player_idx => {
                        completion.action.space == *trigger_space
                            && completion.placement.as_ref().is_some_and(|placement| {
                                self.public.work_quota.get(player_idx).is_some_and(|quota| {
                                    placement.ordinal == *quota
                                })
                            })
                    }
                    _ => false,
                };
                if !is_last {
                    return Err("E131 trigger is not the owner's last placement".into());
                }
                let (card_id, chosen_option) = match detail {
                    crate::engine::Detail::PlayOccupation { card_id } => (card_id.clone(), None),
                    crate::engine::Detail::PlayOccupationChoice { card_id, option } => {
                        (card_id.clone(), Some(*option))
                    }
                    _ => return Err("E131 resolution must be an occupation-play detail".into()),
                };

                // E131's food 1 is additive: the canonical helper pays the
                // selected occupation's printed/special costs plus this fee.
                // As with B028/D028/A131, a nested decision is refused and the
                // complete snapshot is restored rather than half-applying it.
                let original = self.clone();
                let result = (|| -> Result<(), String> {
                    self.play_occupation_with_fee(
                        player_idx,
                        &card_id,
                        chosen_option,
                        crate::space_use_extra_action_ops::E131_OCCUPATION_FOOD_COST,
                        None,
                        None,
                    )?;
                    if self.pending.is_some() {
                        return Err(
                            "nested decision from the E131 occupation play is not supported".into(),
                        );
                    }
                    Ok(())
                })();
                if result.is_err() {
                    *self = original;
                }
                result
            }
            (
                PendingKind::AfterWorkerPlaceWoodPlayOccupation {
                    source_card,
                    trigger_space,
                },
                PendingResolution::AfterWorkerPlaceWoodPlayOccupation { detail },
            ) if source_card == "D028" => {
                let Some(detail) = detail else {
                    // D028 is optional: declining changes nothing.
                    return Ok(());
                };
                let player_idx = pending.player;
                let owner = self
                    .public
                    .players
                    .get(player_idx)
                    .ok_or("D028 decision names an invalid player")?;
                if !owner.played_cards.iter().any(|id| id == source_card) {
                    return Err("D028 owner no longer holds the card".into());
                }
                if !crate::space_use_extra_action_ops::is_lessons_space(*trigger_space) {
                    return Err("D028 trigger is not a Lessons space".into());
                }
                let (card_id, chosen_option) = match detail {
                    crate::engine::Detail::PlayOccupation { card_id } => (card_id.clone(), None),
                    crate::engine::Detail::PlayOccupationChoice { card_id, option } => {
                        (card_id.clone(), Some(*option))
                    }
                    _ => return Err("D028 resolution must be an occupation-play detail".into()),
                };

                // Pay food 2 as the replacement occupation cost through the
                // canonical play pipeline. No wood is returned to a space and
                // the chosen occupation's printed base cost is not added.
                let original = self.clone();
                let result = (|| -> Result<(), String> {
                    self.play_occupation_with_replacement_food_cost(
                        player_idx,
                        &card_id,
                        chosen_option,
                        crate::space_use_extra_action_ops::D028_OCCUPATION_FOOD_COST,
                        None,
                    )?;
                    if self.pending.is_some() {
                        return Err(
                            "nested decision from the D028 occupation play is not supported".into(),
                        );
                    }
                    Ok(())
                })();
                if result.is_err() {
                    *self = original;
                    return result;
                }
                Ok(())
            }
            (
                PendingKind::AfterWorkerPlaceWoodPlayOccupation {
                    source_card,
                    trigger_space,
                },
                PendingResolution::AfterWorkerPlaceWoodPlayOccupation { detail },
            ) => {
                let Some(detail) = detail else {
                    // Declined: the printed "may" changes nothing.
                    return Ok(());
                };
                let player_idx = pending.player;
                let owner = self
                    .public
                    .players
                    .get(player_idx)
                    .ok_or("B028 decision names an invalid player")?;
                // Tamper/stale re-checks: the owner's own card must still be
                // in play and the trigger must be the printed Forest
                // accumulation space (the definition's `spaces` list).
                if !owner.played_cards.iter().any(|id| id == source_card) {
                    return Err("B028 forestry-studies owner no longer holds the card".into());
                }
                if *trigger_space != Space::Forest {
                    return Err(
                        "B028 forestry-studies trigger is not the Forest accumulation space".into(),
                    );
                }
                // Split the accepted answer into the canonical occupation
                // inputs (`validate_resolution` already refused anything
                // else).
                let (card_id, chosen_option) = match detail {
                    crate::engine::Detail::PlayOccupation { card_id } => (card_id.clone(), None),
                    crate::engine::Detail::PlayOccupationChoice { card_id, option } => {
                        (card_id.clone(), Some(*option))
                    }
                    _ => return Err("B028 resolution must be an occupation-play detail".into()),
                };
                // The `apply_d019` equivalent body: every step executes
                // against a snapshot and commits only when all steps
                // succeeded — a rejected occupation play never keeps the
                // wood return, and a failed wood payment never plays the
                // occupation. The wood returns onto the trigger space via
                // `place_good_on_space` — the Forest's native good re-enters
                // the accumulation counter (extra-goods storage otherwise,
                // Issue #794) — for the next visitor of the trigger space;
                // the occupation goes through the canonical play
                // helper at fee 0 (the printed 「職業コストなし」).
                let original = self.clone();
                let result = (|| -> Result<(), String> {
                    // place_good_on_space pays the 2 wood from the player's
                    // supply itself (ItemSource::PlayerSupply); no explicit
                    // pay here or the wood would be deducted twice.
                    crate::accum_hetero_ops::place_good_on_space(
                        &mut self.public,
                        self.config.players,
                        *trigger_space,
                        Good::Wood,
                        2,
                        crate::accum_hetero_ops::ItemSource::PlayerSupply(player_idx),
                    )?;
                    self.play_occupation_with_fee(
                        player_idx,
                        &card_id,
                        chosen_option,
                        0,
                        None,
                        None,
                    )?;
                    // Night-School Student precedent: a nested decision the
                    // B028 play chain raised is not supported here; the
                    // caller's snapshot rollback makes the refusal atomic.
                    if self.pending.is_some() {
                        return Err(
                            "nested decision from the B028 occupation play is not supported".into(),
                        );
                    }
                    Ok(())
                })();
                if result.is_err() {
                    *self = original;
                    return result;
                }
                Ok(())
            }
            (
                PendingKind::AfterCraftImprovementPlayOccupation {
                    source_card,
                    plays_remaining,
                },
                PendingResolution::AfterCraftImprovementPlayOccupation { detail },
            ) => {
                let Some(detail) = detail else {
                    // Declined: the printed 「〜出せる」 changes nothing.
                    return Ok(());
                };
                let player_idx = pending.player;
                let owner = self
                    .public
                    .players
                    .get(player_idx)
                    .ok_or("A131 decision names an invalid player")?;
                // Tamper/stale re-check: the owner's own card must still be
                // in play.
                if !owner.played_cards.iter().any(|id| id == source_card) {
                    return Err("A131 craft-teacher owner no longer holds the card".into());
                }
                // Split the accepted answer into the canonical occupation
                // inputs (`validate_resolution` already refused anything
                // else).
                let (card_id, chosen_option) = match detail {
                    crate::engine::Detail::PlayOccupation { card_id } => (card_id.clone(), None),
                    crate::engine::Detail::PlayOccupationChoice { card_id, option } => {
                        (card_id.clone(), Some(*option))
                    }
                    _ => return Err("A131 resolution must be an occupation-play detail".into()),
                };
                // The printed 「職業コストなし」: the chosen occupation goes
                // through the canonical occupation-play helper at fee 0.
                // Every step executes against a snapshot and commits only
                // when all steps succeeded, so a rejected play never keeps a
                // half-applied grant (the B028 precedent).
                let original = self.clone();
                let result = (|| -> Result<(), String> {
                    self.play_occupation_with_fee(
                        player_idx,
                        &card_id,
                        chosen_option,
                        0,
                        None,
                        None,
                    )?;
                    // Night-School Student precedent: a nested decision the
                    // played occupation raised (e.g. a B109 offer) is not
                    // supported here; the caller's snapshot rollback makes
                    // the refusal atomic.
                    if self.pending.is_some() {
                        return Err(
                            "nested decision from the A131 occupation play is not supported".into(),
                        );
                    }
                    Ok(())
                })();
                if result.is_err() {
                    *self = original;
                    return result;
                }
                // Queue the next free play while this build still owes one
                // and a playable hand occupation remains (the E167 queue
                // pattern: the child carries the parent's continuation, so
                // the owner's work step stays suspended until the grant is
                // exhausted or declined). The offer only re-opens while the
                // plays are actually usable; with nothing playable the
                // remaining plays lapse (the printed 「〜出せる」 caps the
                // plays, it never mandates them).
                if *plays_remaining > 1 {
                    if let Some(mut child) = self.a131_craft_follow_up(
                        player_idx,
                        source_card,
                        plays_remaining.saturating_sub(1),
                    ) {
                        child.continuation = pending.continuation.clone();
                        child.state_hash_before = self.state_hash();
                        self.pending = Some(child);
                    }
                }
                Ok(())
            }
            (
                PendingKind::C152PuppeteerInterrupt {
                    source_card,
                    actor_seat,
                },
                PendingResolution::C152PuppeteerInterrupt { detail },
            ) => {
                let Some(detail) = detail else {
                    // Declined: the printed "may" changes nothing.
                    return Ok(());
                };
                let player_idx = pending.player;
                let owner = self
                    .public
                    .players
                    .get(player_idx)
                    .ok_or_else(|| format!("C152 owner {player_idx} is not a valid player"))?;
                if !owner.played_cards.iter().any(|id| id == source_card) {
                    return Err("C152 owner no longer holds the card".into());
                }
                // Affordability: the owner pays 1 food to the acting player.
                if owner.supply.get(crate::model::Good::Food) < 1 {
                    return Err("C152 owner cannot afford 1 food".into());
                }
                // Split the accepted answer into the canonical occupation-play
                // inputs (`validate_resolution` already refused anything else).
                let (card_id, chosen_option) = match detail {
                    crate::engine::Detail::PlayOccupation { card_id } => (card_id, None),
                    crate::engine::Detail::PlayOccupationChoice { card_id, option } => {
                        (card_id, Some(*option))
                    }
                    _ => return Err("C152 resolution must be an occupation-play detail".into()),
                };
                // Every step executes against a snapshot and commits only when
                // all steps succeed: a rejected occupation play never keeps the
                // food transfer, and a failed payment never plays the occupation
                // (the B028/A131 precedent).
                let original = self.clone();
                let result = (|| -> Result<(), String> {
                    {
                        let owner = &mut self.public.players[player_idx];
                        owner.supply.pay(crate::model::Good::Food, 1)?;
                    }
                    {
                        let actor = &mut self.public.players[*actor_seat];
                        actor.supply.gain(crate::model::Good::Food, 1);
                    }
                    self.play_occupation_with_fee(
                        player_idx,
                        card_id.as_str(),
                        chosen_option,
                        0,
                        None,
                        None,
                    )?;
                    // Night-School Student precedent: a nested decision the
                    // C152 occupation play raised is not supported here; the
                    // snapshot rollback makes the refusal atomic.
                    if self.pending.is_some() {
                        return Err(
                            "nested decision from the C152 occupation play is not supported".into(),
                        );
                    }
                    Ok(())
                })();
                if result.is_err() {
                    *self = original;
                    return result;
                }
                Ok(())
            }
            (
                PendingKind::BeforeWorkPhaseWorkerPlacement { options, .. },
                PendingResolution::BeforeWorkPhaseWorkerPlacement { space },
            ) => {
                // C125 夜間労働者 (Nightworker): `None` declines the optional
                // (printed "may") placement and changes nothing. An accepted
                // placement re-checks the offered option here and applies the
                // take-and-place in the engine helper.
                match space {
                    None => Ok(()),
                    Some(space) => {
                        if !options.contains(space) {
                            Err("space is not an offered night placement".into())
                        } else {
                            self.apply_before_work_phase_worker_placement(pending.player, *space)
                        }
                    }
                }
            }
            (
                PendingKind::AfterWorkerBuildFencesReplacement {
                    source_card,
                    trigger_space,
                },
                PendingResolution::AfterWorkerBuildFencesReplacement { detail },
            ) => {
                let detail = match detail {
                    Some(detail) => detail,
                    None => {
                        // Declined: the printed "may" changes nothing.
                        return Ok(());
                    }
                };
                let player_idx = pending.player;
                let owner = self
                    .public
                    .players
                    .get(player_idx)
                    .ok_or("B026 decision names an invalid player")?;
                // Tamper/stale re-checks: the owner's own card must still be
                // in play and the trigger must be the printed Grain
                // Utilization space (the definition's `space`).
                if !owner.played_cards.iter().any(|id| id == source_card) {
                    return Err("B026 agrarian fences owner no longer holds the card".into());
                }
                if *trigger_space != Space::GrainUtilization {
                    return Err("B026 trigger is not Grain Utilization".into());
                }
                // Split the accepted answer into the canonical fencing
                // inputs (the decision only ever carries fencing details —
                // `validate_resolution` already refused anything else).
                let (regions, occupancy, substitution) = match detail {
                    crate::engine::Detail::Fence { pastures } => (pastures.clone(), None, None),
                    crate::engine::Detail::FenceDetailed {
                        pastures,
                        occupancy,
                    } => (pastures.clone(), Some(occupancy.clone()), None),
                    crate::engine::Detail::WithCostSubstitution { detail, plan } => {
                        match detail.as_ref() {
                            crate::engine::Detail::Fence { pastures } => {
                                (pastures.clone(), None, Some(plan.clone()))
                            }
                            crate::engine::Detail::FenceDetailed {
                                pastures,
                                occupancy,
                            } => (
                                pastures.clone(),
                                Some(occupancy.clone()),
                                Some(plan.clone()),
                            ),
                            _ => return Err("B026 resolution must be a Build Fences detail".into()),
                        }
                    }
                    _ => return Err("B026 resolution must be a Build Fences detail".into()),
                };
                // The granted Build Fences action runs through the same
                // canonical builder as the ordinary Build Fences work action
                // (E015 precedent), so the replacement can never disagree
                // with it on geometry, occupancy or wood payment. Every step
                // executes against a clone and commits only on success.
                let mut next_public = self.public.clone();
                crate::engine::build_pastures_with_plan_on_space(
                    &mut next_public.players[player_idx],
                    &regions,
                    occupancy.as_deref(),
                    substitution.as_ref(),
                    Some(Space::Fencing),
                )?;
                self.public = next_public;
                Ok(())
            }
            (
                PendingKind::AfterWorkerBuildPastureFromGainedWood {
                    source_card,
                    trigger_space,
                    wood_budget,
                    free_fence_segments,
                },
                PendingResolution::AfterWorkerBuildPastureFromGainedWood { detail },
            ) => {
                let detail = match detail {
                    Some(detail) => detail,
                    None => {
                        // Declined: the printed "may" changes nothing.
                        return Ok(());
                    }
                };
                let player_idx = pending.player;
                let owner = self
                    .public
                    .players
                    .get(player_idx)
                    .ok_or("B015 decision names an invalid player")?;
                // Tamper/stale re-checks: the owner's own card must still
                // be in play and the trigger must be one of the printed
                // wood accumulation spaces (the definition's `spaces`
                // list).
                if !owner.played_cards.iter().any(|id| id == source_card) {
                    return Err("B015 carpenter's bench owner no longer holds the card".into());
                }
                if !matches!(trigger_space, Space::Forest | Space::Copse | Space::Grove) {
                    return Err(
                        "B015 carpenter's bench trigger is not a wood accumulation space".into(),
                    );
                }
                // The printed build is 建設 (construction of a new
                // pasture): the answer carries exactly one region and
                // every cell is empty — splitting or extending an
                // existing pasture is not building one.
                // (`validate_resolution` already refused multi-region
                // and substituted answers.)
                let (regions, occupancy) = match detail {
                    crate::engine::Detail::Fence { pastures } => (pastures.clone(), None),
                    crate::engine::Detail::FenceDetailed {
                        pastures,
                        occupancy,
                    } => (pastures.clone(), Some(occupancy.clone())),
                    _ => {
                        return Err(
                            "B015 resolution must be a one-region Build Fences detail".into()
                        )
                    }
                };
                if regions.len() != 1 || regions[0].is_empty() {
                    return Err("B015 builds exactly one pasture".into());
                }
                for &cell in &regions[0] {
                    if !matches!(
                        owner.farm.get(cell).map(|c| &c.tile),
                        Some(crate::model::Tile::Empty)
                    ) {
                        return Err("B015 pasture cells must be empty farm cells".into());
                    }
                }
                // Explicit animal occupancy is a placement decision the
                // printed build does not include; a new pasture starts
                // empty (stable animals on the cells are collected
                // automatically by the canonical builder).
                if let Some(values) = &occupancy {
                    if values.iter().any(|v| v.animal.is_some() || v.quantity != 0) {
                        return Err("B015 pasture starts without animals".into());
                    }
                }
                // The printed free segment and the wood-only payment are
                // enforced on a trial clone (the E015 nail-basket body's
                // clone-commit pattern): bump `free_fence_wood` — the
                // standing discount channel the canonical builder already
                // reads — pay with an EMPTY substitution plan (the printed
                // 「そこで得た木材（だけ）」 forbids flexible substitutions),
                // restore the standing value before anything commits, and
                // reject any build whose actual wood spend exceeds the
                // trigger use's payout. A rejected plan commits nothing.
                let mut next_public = self.public.clone();
                let player = &mut next_public.players[player_idx];
                let standing_free = player.free_fence_wood;
                player.free_fence_wood = standing_free.saturating_add(*free_fence_segments);
                let wood_before = player.supply.wood;
                let built = crate::engine::build_pastures_with_plan_on_space(
                    player,
                    &regions,
                    occupancy.as_deref(),
                    Some(&crate::model::CostSubstitutionPlan::new(Vec::new())),
                    None,
                );
                player.free_fence_wood = standing_free;
                built?;
                let spent = wood_before.saturating_sub(player.supply.wood);
                if spent > *wood_budget {
                    return Err(format!(
                        "B015 pasture costs {spent} wood but the space use only paid out {wood_budget}"
                    ));
                }
                self.public = next_public;
                Ok(())
            }
            _ => Err("resolution kind does not match pending decision kind".into()),
        }
    }

    fn apply_harvest_bonus_offer(
        &mut self,
        pending: &PendingDecision,
        payload: &crate::harvest_window_and_adjacency::HarvestDecisionWindowPayload,
        choice: crate::harvest_window_and_adjacency::HarvestDecisionChoice,
    ) -> Result<(), String> {
        use crate::harvest_window_and_adjacency::{HarvestDecisionChoice, HarvestSubStage};
        let round = self.public.round;
        let player = &mut self.public.players[pending.player];
        if payload.offer.player != pending.player
            || payload.offer.stage != HarvestSubStage::FieldPhaseAfterFields
            || !payload.offer.optional
            || !payload.follow_up_choices.is_empty()
            || !payload.offer.discard_down_to.is_empty()
            || !matches!(
                &pending.continuation,
                crate::pending::Continuation::HarvestWindow(window)
                    if window.round == round
                        && window.paused_stage == HarvestSubStage::FieldPhaseAfterFields
            )
            || !player.played_cards.contains(&payload.offer.card_id)
        {
            return Err("bonus-point exchange requires its active field offer".into());
        }
        let rule =
            crate::harvest::field_bonus_exchange_rule(&self.card_set, &payload.offer.card_id)
                .ok_or("bonus-point exchange requires a valid played card")?;
        if choice == HarvestDecisionChoice::Accept {
            let other_gain = rule.other_players_gain;
            crate::bonus_scoring_ops::apply_harvest_bonus_exchange(player, rule, 1)?;
            if let Some((good, amount)) = other_gain {
                let owner = pending.player;
                for (i, other) in self.public.players.iter_mut().enumerate() {
                    if i != owner {
                        let next = other
                            .supply
                            .get(good)
                            .checked_add(amount)
                            .ok_or("resource overflow")?;
                        other.supply.set(good, next);
                    }
                }
            }
        }
        Ok(())
    }

    fn apply_harvest_breeding_buy_offer(
        &mut self,
        pending: &PendingDecision,
        payload: &crate::harvest_window_and_adjacency::HarvestDecisionWindowPayload,
        choice: crate::harvest_window_and_adjacency::HarvestDecisionChoice,
    ) -> Result<(), String> {
        use crate::harvest_window_and_adjacency::{HarvestDecisionChoice, HarvestSubStage};
        let round = self.public.round;
        let harvest_idx = crate::harvest::harvest_index_for_round(round)
            .ok_or("breeding-phase buy requires a harvest round")?;
        let player = &mut self.public.players[pending.player];
        if payload.offer.player != pending.player
            || payload.offer.stage != HarvestSubStage::BreedingPhase
            || !player
                .played_cards
                .iter()
                .any(|id| id == &payload.offer.card_id)
        {
            return Err("breeding-phase buy requires a valid played card".into());
        }
        let (costs, gain_good, gain_amount) =
            crate::harvest::breeding_optional_buy_rule(&self.card_set, &payload.offer.card_id)
                .ok_or("breeding-phase buy requires a matching card effect")?;
        // C108 居候: the owner's breeding phase is skipped in this harvest,
        // so a C124 offer that somehow reaches resolution cannot buy.
        if player.c108_next_harvest_skip.armed {
            return Ok(());
        }
        if choice == HarvestDecisionChoice::Accept {
            player.supply.pay(Good::Food, costs[harvest_idx])?;
            player
                .supply
                .set(gain_good, player.supply.get(gain_good) + gain_amount);
        }
        Ok(())
    }

    /// D132 隠れ農夫 (Hide Farmer): commit the owner's scoring-time
    /// exemption. Accepting pays 1 food per selected unused farm space and
    /// records the count once on
    /// `Player::unused_space_food_exemptions`; declining (or an empty
    /// selection) commits nothing. The decision must still be its own
    /// round-14 EndOfHarvest offer held by a D132 owner, and every named
    /// cell must be one of the owner's unused scoring spaces at resolution
    /// time, so a stale or tampered answer is refused instead of buying off
    /// a used space or another player's farm.
    fn apply_d132_unused_space_exemption(
        &mut self,
        pending: &PendingDecision,
        payload: &crate::harvest_window_and_adjacency::HarvestDecisionWindowPayload,
        choice: crate::harvest_window_and_adjacency::HarvestDecisionChoice,
        sites: &[usize],
    ) -> Result<(), String> {
        use crate::harvest_window_and_adjacency::{HarvestDecisionChoice, HarvestSubStage};
        if self.public.round != 14
            || self.public.finished
            || !matches!(
                &pending.continuation,
                crate::pending::Continuation::HarvestWindow(window)
                    if window.round == 14
                        && window.paused_stage == HarvestSubStage::EndOfHarvest
            )
            || payload.offer.player != pending.player
            || payload.offer.stage != HarvestSubStage::EndOfHarvest
            || payload.offer.follow_up.as_ref()
                != Some(
                    &crate::harvest_window_and_adjacency::HarvestFollowUpAction::Custom(
                        "d132_unused_space_exemption".to_string(),
                    ),
                )
        {
            return Err("unused-space exemption requires its real final harvest offer".into());
        }
        let player = &mut self.public.players[pending.player];
        if !player
            .played_cards
            .iter()
            .any(|id| id == &payload.offer.card_id)
        {
            return Err("unused-space exemption requires the played D132".into());
        }
        if choice == HarvestDecisionChoice::Decline {
            return Ok(());
        }
        crate::player_targeting::commit_unused_space_food_exemption(player, sites).map(|_| ())
    }

    /// A149's grant builds real rooms without placing a worker on Farm Expansion.
    /// E052 observes only actual new rooms of its owner, after successful
    /// payment and before continuation, including a last-worker harvest.
    fn settle_a149_room_event(
        &mut self,
        before: &Game,
        pending: &PendingDecision,
        source: RoomEventSource<'_>,
    ) -> Result<Option<crate::room_renovation_events::RoomConstructionEvent>, String> {
        use crate::room_renovation_events::RoomConstructionEvent;
        if matches!(source, RoomEventSource::Replay { recorded: None, .. }) {
            return Ok(None);
        }
        let owner = pending.player;
        let is_a149 = pending.is_a149_room_grant()
            || (matches!(source, RoomEventSource::Preview) && pending.is_a149_room_offer());
        let rule = if is_a149
            && before.public.players[owner]
                .played_cards
                .iter()
                .any(|card| card == "E052")
        {
            before.card_set.definition("E052").and_then(|card| {
                card.effects.iter().find_map(|effect| match effect {
                    crate::cards::CardEffect::AfterRoomBuildPlaceOnCard { good, amount }
                        if *amount > 0 =>
                    {
                        Some((*good, *amount))
                    }
                    _ => None,
                })
            })
        } else {
            None
        };
        let event = rule.and_then(|_| {
            RoomConstructionEvent::from_players(
                &before.public.players[owner],
                &self.public.players[owner],
                before.public.round,
            )
        });
        if let RoomEventSource::Replay {
            recorded: Some(recorded),
            ..
        } = source
        {
            if event.as_ref() != Some(recorded) {
                return Err(
                    "recorded room construction does not match the actual A149 grant".into(),
                );
            }
        }
        if let (Some(event), Some((good, amount))) = (&event, rule) {
            let rooms = u32::try_from(event.rooms_built()).map_err(|_| "room count overflow")?;
            crate::card_events::apply_room_build_counter(
                &mut self.public.card_accumulations,
                owner,
                "E052",
                good,
                amount,
                rooms,
            )?;
        }
        Ok(event)
    }

    /// Append the `pending_resolution` event for a resolved decision, in the
    /// `RecordedAction::PendingResolution` shape that [`Self::apply_recorded`]
    /// deserialises. `before` is the paused pre-decision state; `after` is the
    /// state once the resolution (and any continuation) has been applied.
    fn record_pending_resolution(
        &mut self,
        pending: &PendingDecision,
        resolution: &PendingResolution,
        from_resume: bool,
        room_event: Option<&crate::room_renovation_events::RoomConstructionEvent>,
    ) -> Result<(), String> {
        if !self.record_events {
            return Ok(());
        }
        let mut payload = serde_json::to_value(crate::engine::RecordedAction::PendingResolution {
            player: pending.player,
            decision_id: pending.id,
            resolution: resolution.clone(),
            from_resume,
        })
        .map_err(|e| e.to_string())?;
        if let (
            PendingKind::RoundSpace { round, entries },
            PendingResolution::RoundSpace { entry, .. },
        ) = (&pending.kind, resolution)
        {
            let delivery = entries
                .get(*entry)
                .ok_or("invalid reservation event index")?;
            payload
                .get_mut("PendingResolution")
                .and_then(serde_json::Value::as_object_mut)
                .ok_or("invalid pending event payload")?
                .insert(
                    "round_space".into(),
                    serde_json::json!({ "round": round, "delivery": delivery }),
                );
        }
        if let Some(room_event) = room_event {
            payload
                .get_mut("PendingResolution")
                .and_then(serde_json::Value::as_object_mut)
                .ok_or("invalid pending event payload")?
                .insert(
                    "room_construction".into(),
                    serde_json::to_value(room_event).map_err(|e| e.to_string())?,
                );
        }
        self.log.events.push(Event {
            player: Some(pending.player),
            kind: "pending_resolution".into(),
            payload,
            before: pending.state_hash_before.clone(),
            after: self.state_hash(),
        });
        Ok(())
    }
}

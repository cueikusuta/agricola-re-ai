//! Pending decision inspection, resolution, replay, and post-work resumption.
//! Split from `src/model.rs` with no behavior changes.

use super::*;

mod harvest_offers;
mod post_work;
mod room_event;
mod worker_placement;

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

    /// Queue the printed on-play bake pause for a minor oven played through a
    /// granted or discounted improvement action (A095, E130). The child carries
    /// the parent's post-work continuation with its resume cursor moved onto the
    /// newly played card, exactly where the direct-purchase path pauses, so the
    /// typed-grant check and the AfterCardPlay scan agree on the played card.
    fn open_granted_on_play_bake(
        &mut self,
        parent: &crate::pending::PendingDecision,
        owner: usize,
        card_id: &str,
        trigger_space: Space,
    ) -> Result<(), String> {
        let Some(card_index) = self.public.players[owner]
            .played_cards
            .iter()
            .rposition(|id| id == card_id)
        else {
            return Ok(());
        };
        let Some(effect_count) = self
            .card_set
            .definition(card_id)
            .map(|card| card.effects.len())
        else {
            return Ok(());
        };
        for effect_index in 0..effect_count {
            let Some(mut decision) = crate::baking_capability::on_play_bake_offer(
                &self.card_set,
                &self.public.players[owner],
                card_id,
                trigger_space,
                card_index,
                effect_index,
            ) else {
                continue;
            };
            let position = crate::pending::ChainPosition {
                card_index,
                effect_index,
            };
            let continuation = match &parent.continuation {
                crate::pending::Continuation::PostWork {
                    player,
                    resume,
                    completion,
                } => {
                    let mut resume = resume.clone();
                    resume.step = crate::pending::ChainStep::AfterCardPlay;
                    resume.phase = crate::card_events::TriggerPhase::After;
                    resume.after = position;
                    crate::pending::Continuation::PostWork {
                        player: *player,
                        resume,
                        completion: completion.clone(),
                    }
                }
                crate::pending::Continuation::BeforeWork {
                    player, completion, ..
                } => crate::pending::Continuation::PostWork {
                    player: *player,
                    resume: crate::pending::PostWorkResume {
                        step: crate::pending::ChainStep::AfterCardPlay,
                        phase: crate::card_events::TriggerPhase::After,
                        after: position,
                        space_applied: false,
                        optional_tail_next: 0,
                        optional_tail_eligible: None,
                    },
                    completion: completion.clone(),
                },
                _ => return Err("on-play bake needs the parent work continuation".into()),
            };
            decision.id = self.next_decision_id;
            self.next_decision_id = decision.id.checked_add(1).ok_or("decision ID overflow")?;
            decision.continuation = continuation;
            decision.state_hash_before = self.state_hash();
            self.pending = Some(decision);
            return Ok(());
        }
        Ok(())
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

    /// Resolve an oven/E115 choice on the disposable final-worker projection.
    pub(crate) fn preview_resume_typed_bake_grant(
        &mut self,
        resolution: PendingResolution,
        space: Space,
    ) -> Result<Transition, String> {
        let sibling = self.pending().and_then(|pending| {
            crate::baking_capability::registered_b130_sibling_destination(self, pending)
        });
        if let Some(destination) = sibling {
            let stop_space = if matches!(&resolution, PendingResolution::Custom { payload }
                if payload["confirmed"] == true)
            {
                destination
            } else {
                space
            };
            return self.resume_pending_with_room_event(
                resolution,
                RoomEventSource::PostWorkBeforeHarvest(stop_space),
            );
        }
        if !self.pending().is_some_and(|pending| {
            crate::baking_capability::typed_bake_grant_is_genuine(self, pending)
                || crate::baking_capability::registered_legacy_bake_pending(self, pending)
                || crate::baking_capability::oven_cottar_pending(pending)
                || crate::baking_capability::site_manager_registered_parent(self, pending)
        }) {
            return Err("expected typed bake grant or preceding oven choice".into());
        }
        self.resume_pending_with_room_event(
            resolution,
            RoomEventSource::PostWorkBeforeHarvest(space),
        )
    }

    /// Preview a card answer without starting feeding on the discarded clone.
    pub(crate) fn preview_resume_card_before_harvest(
        &mut self,
        resolution: PendingResolution,
        space: Space,
    ) -> Result<Transition, String> {
        self.resume_pending_with_room_event(
            resolution,
            RoomEventSource::PostWorkBeforeHarvest(space),
        )
    }

    pub(crate) fn preview_resume_workshop(
        &mut self,
        option: Option<usize>,
        space: Space,
    ) -> Result<Transition, String> {
        self.resume_pending_with_room_event(
            PendingResolution::AfterTurnBuildWorkshop { option },
            RoomEventSource::PostWorkBeforeHarvest(space),
        )
    }

    /// E138 家畜の専門家 (Livestock Expert): the mandatory species choice is
    /// queued after the play turn's work, so the Web final-worker harvest has
    /// to replay it before the feeding editor opens (Issue #3915).
    pub(crate) fn preview_resume_livestock_double(
        &mut self,
        resolution: PendingResolution,
        space: Space,
    ) -> Result<Transition, String> {
        if !self.pending().is_some_and(|pending| {
            matches!(
                &pending.kind,
                PendingKind::ChooseAnimalDouble { source_card, .. } if source_card == "E138"
            ) && matches!(
                &pending.continuation,
                crate::pending::Continuation::PostWork { completion, player, .. }
                    if completion.action.space == space && *player == pending.player
            )
        }) || !matches!(&resolution, PendingResolution::ChooseAnimalDouble { .. })
        {
            return Err("expected the recorded E138 choice".into());
        }
        self.resume_pending_with_room_event(
            resolution,
            RoomEventSource::PostWorkBeforeHarvest(space),
        )
    }

    /// E130's discounted improvement offer precedes the Web final-worker harvest.
    pub(crate) fn preview_resume_e130_discounted(
        &mut self,
        resolution: PendingResolution,
        space: Space,
    ) -> Result<Transition, String> {
        if !self.pending().is_some_and(|pending| {
            matches!(
                &pending.kind,
                PendingKind::DiscountedImprovementAction { .. }
            ) && matches!(
                &pending.continuation,
                crate::pending::Continuation::PostWork { completion, .. }
                    if completion.action.space == space
            ) || matches!(
                &pending.continuation,
                crate::pending::Continuation::BeforeWork { completion, .. }
                    if completion.action.space == space
            )
        }) || !matches!(
            &resolution,
            PendingResolution::MajorOrMinorImprovementAction { .. }
        ) {
            return Err("expected the recorded E130 discounted improvement choice".into());
        }
        self.resume_pending_with_room_event(
            resolution,
            RoomEventSource::PostWorkBeforeHarvest(space),
        )
    }

    /// B015's gained-wood pasture offer precedes the Web final-worker harvest.
    pub(crate) fn preview_resume_b015_pasture(
        &mut self,
        resolution: PendingResolution,
        space: Space,
    ) -> Result<Transition, String> {
        if !self.pending().is_some_and(|pending| {
            matches!(
                &pending.kind,
                PendingKind::AfterWorkerBuildPastureFromGainedWood { .. }
            ) && matches!(
                &pending.continuation,
                crate::pending::Continuation::PostWork { completion, .. }
                    if completion.action.space == space
            )
        }) || !matches!(
            &resolution,
            PendingResolution::AfterWorkerBuildPastureFromGainedWood { .. }
        ) {
            return Err("expected the recorded B015 pasture choice".into());
        }
        self.resume_pending_with_room_event(
            resolution,
            RoomEventSource::PostWorkBeforeHarvest(space),
        )
    }

    /// C016's immediate fencing decision precedes the Web final-worker harvest.
    pub(crate) fn preview_resume_c016_fences(
        &mut self,
        resolution: PendingResolution,
        space: Space,
    ) -> Result<Transition, String> {
        if !self.pending().is_some_and(|pending| matches!(&pending.kind,
            PendingKind::GrantedAction { source_card, action: crate::turn_flow_ops::GrantedActionKind::BuildFences, .. }
                if source_card == "C016"))
        {
            return Err("expected a C016 fencing choice".into());
        }
        self.resume_pending_with_room_event(
            resolution,
            RoomEventSource::PostWorkBeforeHarvest(space),
        )
    }

    /// C015 resolves its before-worker fencing choice before the Pig Market work.
    pub(crate) fn preview_resume_c015_fences(
        &mut self,
        resolution: PendingResolution,
        space: Space,
    ) -> Result<Transition, String> {
        if space != Space::PigMarket
            || !self.pending().is_some_and(|pending| {
                (matches!(&pending.kind, PendingKind::GrantedAction {
                    source_card, action: crate::turn_flow_ops::GrantedActionKind::BuildFences,
                    trigger_space: Space::PigMarket, optional: true,
                } if source_card == "C015")
                    && matches!(&resolution, PendingResolution::GrantedAction { .. })
                    || pending.is_c015_market_placement()
                        && matches!(&resolution, PendingResolution::Custom { .. }))
                    && matches!(&pending.continuation,
                        crate::pending::Continuation::BeforeWork { player, completion, .. }
                            if *player == pending.player && completion.action.space == space)
            })
        {
            return Err("expected a C015 before-work choice".into());
        }
        self.resume_pending_with_room_event(
            resolution,
            RoomEventSource::PostWorkBeforeHarvest(space),
        )
    }

    /// A030/C061's after-bake optional exchange precedes the Web final-worker harvest.
    pub(crate) fn preview_resume_after_bake_bread_optional_exchange(
        &mut self,
        resolution: PendingResolution,
        space: Space,
    ) -> Result<Transition, String> {
        if !self.pending().is_some_and(|pending| {
            matches!(
                &pending.kind,
                PendingKind::AfterBakeBreadOptionalExchange { .. }
            ) && matches!(
                &pending.continuation,
                crate::pending::Continuation::PostWork { completion, .. }
                    if completion.action.space == space
            )
        }) || !matches!(
            &resolution,
            PendingResolution::AfterBakeBreadOptionalExchange { .. }
        ) {
            return Err("expected the recorded after-bake exchange choice".into());
        }
        self.resume_pending_with_room_event(
            resolution,
            RoomEventSource::PostWorkBeforeHarvest(space),
        )
    }

    /// Continue the actual A048 wood-deposit exchange choice before manual harvest.
    pub(crate) fn preview_resume_a048_exchange(
        &mut self,
        resolution: PendingResolution,
        space: Space,
    ) -> Result<Transition, String> {
        if !self.pending().is_some_and(|pending| {
            matches!(
                &pending.kind,
                PendingKind::AfterWoodDepositThresholdExchange { .. }
            ) && matches!(
                &pending.continuation,
                crate::pending::Continuation::PostWork { completion, .. }
                    if completion.action.space == space
            )
        }) || !matches!(
            &resolution,
            PendingResolution::AfterWoodDepositThresholdExchange { .. }
        ) {
            return Err("expected the actual A048 wood exchange".into());
        }
        self.resume_pending_with_room_event(
            resolution,
            RoomEventSource::PostWorkBeforeHarvest(space),
        )
    }

    /// D066's before-bake optional exchange precedes the Web final-worker harvest.
    pub(crate) fn preview_resume_before_bake_bread_optional_exchange(
        &mut self,
        resolution: PendingResolution,
        space: Space,
    ) -> Result<Transition, String> {
        if !self
            .pending()
            .is_some_and(|pending| match (&pending.kind, &resolution) {
                (
                    PendingKind::BeforeBakeBreadOptionalExchange { .. },
                    PendingResolution::BeforeBakeBreadOptionalExchange { .. },
                ) => true,
                (
                    PendingKind::BeforeWorkerExchange {
                        source_card,
                        pay_good: Good::Clay,
                        pay_amount: 1,
                        gain_good: Good::Grain,
                        gain_amount: 1,
                        ..
                    },
                    PendingResolution::BeforeWorkerExchange { .. },
                ) => {
                    source_card == "D066"
                        && (matches!(&pending.continuation,
                    crate::pending::Continuation::BeforeWork { completion, .. }
                        if completion.action.space == space)
                            || (pending.context.get("c025_before_bake").is_some()
                                && matches!(&pending.continuation,
                                    crate::pending::Continuation::PostWork { completion, .. }
                                        if completion.action.space == space)))
                }
                _ => false,
            })
        {
            return Err("expected the recorded before-bake exchange choice".into());
        }
        self.resume_pending_with_room_event(
            resolution,
            RoomEventSource::PostWorkBeforeHarvest(space),
        )
    }

    /// E015's stone payment choice precedes the Web final-worker harvest
    /// the same way C016's fencing grant does (Issue #3912).
    pub(crate) fn preview_resume_nail_basket(
        &mut self,
        resolution: PendingResolution,
        space: Space,
    ) -> Result<Transition, String> {
        if !self.pending().is_some_and(|pending| {
            matches!(&pending.kind, PendingKind::AfterWorkerPlaceStoneBuildFences { source_card, trigger_space }
                if source_card == "E015" && *trigger_space == space)
                && matches!(&pending.continuation, crate::pending::Continuation::PostWork { completion, player, .. }
                    if completion.action.space == space && *player == pending.player)
        }) {
            return Err("expected an E015 worker continuation".into());
        }
        self.resume_pending_with_room_event(
            resolution,
            RoomEventSource::PostWorkBeforeHarvest(space),
        )
    }

    /// B026's optional Build Fences replacement precedes the Web final-worker
    /// harvest the same way C016's fencing grant does (Issue #3897).
    pub(crate) fn preview_resume_b026_fences(
        &mut self,
        resolution: PendingResolution,
        space: Space,
    ) -> Result<Transition, String> {
        if !self.pending().is_some_and(|pending| {
            matches!(&pending.kind,
            PendingKind::AfterWorkerBuildFencesReplacement { source_card, .. }
                if source_card == "B026")
        }) {
            return Err("expected a B026 agrarian fences choice".into());
        }
        self.resume_pending_with_room_event(
            resolution,
            RoomEventSource::PostWorkBeforeHarvest(space),
        )
    }

    /// C042's optional extra accumulation placement precedes the Web final-worker harvest.
    pub(crate) fn preview_resume_c042(
        &mut self,
        resolution: PendingResolution,
        space: Space,
    ) -> Result<Transition, String> {
        if !self.pending().is_some_and(|pending| {
            matches!(&pending.kind, PendingKind::Custom { source_card, payload }
                if source_card == "C042"
                    && payload.get("action").and_then(|v| v.as_str())
                        == Some("c042_extra_accumulation_placement"))
        }) {
            return Err("expected a C042 extra accumulation placement".into());
        }
        self.resume_pending_with_room_event(
            resolution,
            RoomEventSource::PostWorkBeforeHarvest(space),
        )
    }

    /// C093's optional paired-space placement precedes the Web final-worker harvest.
    pub(crate) fn preview_resume_after_worker_optional(
        &mut self,
        resolution: PendingResolution,
        space: Space,
    ) -> Result<Transition, String> {
        if !self.pending().is_some_and(|pending| {
            matches!(&pending.kind, PendingKind::Custom { payload, .. }
                if payload.get("type").and_then(|v| v.as_str())
                    == Some("after_worker_optional")
                    && payload.get("action").and_then(|v| v.as_str())
                        == Some("place_on_other_and_extra_worker"))
        }) {
            return Err("expected a paired accumulation placement".into());
        }
        self.resume_pending_with_room_event(
            resolution,
            RoomEventSource::PostWorkBeforeHarvest(space),
        )
    }

    /// Stop the real C147 market continuation before manual harvest.
    pub(crate) fn preview_resume_c147_animal(
        &mut self,
        resolution: PendingResolution,
        space: Space,
    ) -> Result<Transition, String> {
        let pending = self.pending().ok_or("C147 animal choice is not pending")?;
        let is_a167 = matches!(&pending.kind, PendingKind::ChooseAnimalPlacement { source_card, amount: 1, .. } if source_card == "A167");
        let expected_animal = match space {
            Space::SheepMarket => Animal::Sheep,
            Space::PigMarket => Animal::Boar,
            Space::CattleMarket => Animal::Cattle,
            _ if is_a167 => Animal::Sheep,
            _ => return Err("expected a C147 animal market".into()),
        };
        let exact_order = space == Space::CattleMarket
            && pending.is_c147_d164_cattle_order()
            && (pending.player == 0
                || pending.headless_default_resolution().as_ref() == Some(&resolution));
        let a167_order = pending.player == 0
            && matches!(&pending.kind, PendingKind::ChooseAnimalPlacement { source_card, amount: 1, .. } if source_card == "A167")
            && matches!(&pending.continuation, crate::pending::Continuation::PostWork { completion, .. }
                if completion.action.space == space);
        if !exact_order
            && !a167_order
            && (!matches!(&pending.kind, PendingKind::ChooseAnimalPlacement {
                source_card, animal, amount: 1,
            } if source_card == "C147" && *animal == expected_animal)
                || !matches!(&pending.continuation, crate::pending::Continuation::PostWork { completion, .. }
                    if completion.action.space == space))
        {
            return Err("expected the recorded C147 market choice".into());
        }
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

    /// Stop at manual feeding after a stable choice on the last placement.
    pub(crate) fn preview_resume_build_stable(
        &mut self,
        resolution: PendingResolution,
        space: Space,
    ) -> Result<Transition, String> {
        let pending = self.pending().ok_or("stable decision is not pending")?;
        let PendingKind::BuildStable { trigger_space, .. } = &pending.kind else {
            return Err("expected a stable choice".into());
        };
        if *trigger_space != space {
            return Err("expected a stable choice for this placement".into());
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

    /// Resolve the shared after-worker occupation offer (B028/C028/D028/E131)
    /// on a disposable final-work projection.
    pub(crate) fn preview_resume_after_worker_occupation(
        &mut self,
        resolution: PendingResolution,
        space: Space,
    ) -> Result<Transition, String> {
        if !self.pending().is_some_and(|pending| {
            matches!(&pending.kind, PendingKind::AfterWorkerPlaceWoodPlayOccupation { .. })
                && matches!(&pending.continuation, crate::pending::Continuation::PostWork { completion, .. }
                    if completion.action.space == space)
        }) || !matches!(&resolution, PendingResolution::AfterWorkerPlaceWoodPlayOccupation { .. }) {
            return Err("expected the recorded after-worker occupation choice".into());
        }
        self.resume_pending_with_room_event(
            resolution,
            RoomEventSource::PostWorkBeforeHarvest(space),
        )
    }

    /// Resolve the actual C152 owner choice on a disposable final-work projection.
    pub(crate) fn preview_resume_c152_interrupt(
        &mut self,
        resolution: PendingResolution,
        space: Space,
    ) -> Result<Transition, String> {
        if space != Space::TravelingPlayers || !self.pending().is_some_and(|pending| {
            matches!(&pending.kind, PendingKind::C152PuppeteerInterrupt { .. })
                && matches!(&pending.continuation, crate::pending::Continuation::PostWork { completion, .. }
                    if completion.action.space == space)
        }) || !matches!(&resolution,PendingResolution::C152PuppeteerInterrupt { .. }) {
            return Err("expected the recorded C152 interrupt".into());
        }
        self.resume_pending_with_room_event(
            resolution,
            RoomEventSource::PostWorkBeforeHarvest(space),
        )
    }

    /// Resolve the A131 free-play choice on a disposable final-work projection.
    pub(crate) fn preview_resume_a131_after_craft(
        &mut self,
        resolution: PendingResolution,
        space: Space,
    ) -> Result<Transition, String> {
        if !self.pending().is_some_and(|pending| {
            matches!(&pending.kind, PendingKind::AfterCraftImprovementPlayOccupation { .. })
                && matches!(&pending.continuation, crate::pending::Continuation::PostWork { completion, .. }
                    if completion.action.space == space)
        }) || !matches!(&resolution, PendingResolution::AfterCraftImprovementPlayOccupation { .. }) {
            return Err("expected the recorded A131 craft choice".into());
        }
        self.resume_pending_with_room_event(
            resolution,
            RoomEventSource::PostWorkBeforeHarvest(space),
        )
    }

    /// Resolve E148's mandatory free-stable placement on a disposable
    /// final-worker projection, stopping before the manual harvest.
    pub(crate) fn preview_resume_e148_reserved_stable(
        &mut self,
        resolution: PendingResolution,
        space: Space,
    ) -> Result<Transition, String> {
        if !self.pending().is_some_and(|pending| {
            matches!(&pending.kind, PendingKind::PlaceTriggeredReservedStable { trigger_space, .. } if *trigger_space == space)
                && matches!(&pending.continuation, crate::pending::Continuation::PostWork { completion, .. } if completion.action.space == space)
        }) {
            return Err("expected the recorded E148 reserved-stable choice".into());
        }
        self.resume_pending_with_room_event(
            resolution,
            RoomEventSource::PostWorkBeforeHarvest(space),
        )
    }

    /// Resolve the C138 choice from the actual final Day Laborer placement.
    pub(crate) fn preview_resume_c138_choice(
        &mut self,
        resolution: PendingResolution,
        space: Space,
    ) -> Result<Transition, String> {
        if space != Space::DayLaborer
            || !self.pending().is_some_and(|p| {
                p.is_c138_day_laborer_offer()
                    && matches!(&p.continuation, crate::pending::Continuation::PostWork { completion, .. }
                        if completion.action.space == space)
            })
        {
            return Err("expected a C138 Day Laborer choice".into());
        }
        self.resume_pending_with_room_event(
            resolution,
            RoomEventSource::PostWorkBeforeHarvest(space),
        )
    }

    /// Resolve the B087 build-or-renovate choice from the actual final Day
    /// Laborer placement, before the manual harvest.
    pub(crate) fn preview_resume_b087_choice(
        &mut self,
        resolution: PendingResolution,
        space: Space,
    ) -> Result<Transition, String> {
        if space != Space::DayLaborer
            || !self.pending().is_some_and(|p| {
                p.is_b087_build_or_renovate_offer()
                    && matches!(&p.continuation, crate::pending::Continuation::PostWork { completion, .. }
                        if completion.action.space == space)
            })
        {
            return Err("expected a B087 Day Laborer choice".into());
        }
        self.resume_pending_with_room_event(
            resolution,
            RoomEventSource::PostWorkBeforeHarvest(space),
        )
    }

    /// Resolve one E167 affected-player answer before the manual harvest.
    pub(crate) fn preview_resume_e167_dairy(
        &mut self,
        resolution: PendingResolution,
        space: Space,
    ) -> Result<Transition, String> {
        if !self.pending().is_some_and(|pending| {
            pending.is_e167_dairy_offer()
                && matches!(&pending.continuation, crate::pending::Continuation::PostWork { completion, .. }
                    if completion.action.space == space)
        }) {
            return Err("expected an E167 affected-player choice".into());
        }
        self.resume_pending_with_room_event(
            resolution,
            RoomEventSource::PostWorkBeforeHarvest(space),
        )
    }

    /// Resolve E146's printed-cost answer on a disposable final-worker
    /// projection, stopping at the same pre-harvest boundary as the other
    /// Web card choices.
    pub(crate) fn preview_resume_e146_printed_cost(
        &mut self,
        resolution: PendingResolution,
        space: Space,
    ) -> Result<Transition, String> {
        if !self.pending().is_some_and(|pending| {
            matches!(
                &pending.kind,
                PendingKind::AfterImprovementPrintedCostGain { source_card, .. }
                    if source_card == "E146"
            ) && matches!(
                &pending.continuation,
                crate::pending::Continuation::PostWork { completion, .. }
                    if completion.action.space == space
            )
        }) {
            return Err("expected an E146 printed-cost choice".into());
        }
        self.resume_pending_with_room_event(
            resolution,
            RoomEventSource::PostWorkBeforeHarvest(space),
        )
    }

    /// Resolve a D093 answer at the actual post-work boundary, before harvest.
    pub(crate) fn preview_resume_d093_return(
        &mut self,
        resolution: PendingResolution,
        space: Space,
    ) -> Result<Transition, String> {
        if !self.pending().is_some_and(|pending| {
            pending.is_d093_return_placed_person_home_offer()
                && matches!(&pending.continuation, crate::pending::Continuation::PostWork { completion, .. }
                    if completion.action.space == space)
        }) || !matches!(&resolution, PendingResolution::Custom { payload } if payload.get("space").is_some_and(serde_json::Value::is_null))
        {
            return Err("expected the recorded D093 decline before harvest".into());
        }
        self.resume_pending_with_room_event(
            resolution,
            RoomEventSource::PostWorkBeforeHarvest(space),
        )
    }

    /// Resolve the actual A154 owner answer on a disposable final-work projection.
    pub(crate) fn preview_resume_a154_paymaster(
        &mut self,
        resolution: PendingResolution,
        space: Space,
    ) -> Result<Transition, String> {
        if !self.pending().is_some_and(|pending| {
            pending.a154_paymaster_offer().is_some()
                && matches!(&pending.continuation, crate::pending::Continuation::PostWork { completion, .. }
                    if completion.action.space == space)
        }) {
            return Err("expected an A154 worker continuation".into());
        }
        self.resume_pending_with_room_event(
            resolution,
            RoomEventSource::PostWorkBeforeHarvest(space),
        )
    }

    /// Resolve the actual C167 owner answer on a disposable final-work
    /// projection, before the Web presents manual feeding.
    pub(crate) fn preview_resume_c167_cattle_buyer(
        &mut self,
        resolution: PendingResolution,
        space: Space,
    ) -> Result<Transition, String> {
        if space != Space::Fencing
            || !self.pending().is_some_and(|pending| {
                pending.c167_cattle_buyer_offer().is_some()
                    && matches!(&pending.continuation, crate::pending::Continuation::PostWork { completion, .. }
                        if completion.action.space == space)
            })
            || !matches!(&resolution, PendingResolution::Custom { .. })
        {
            return Err("expected the recorded C167 worker continuation".into());
        }
        self.resume_pending_with_room_event(
            resolution,
            RoomEventSource::PostWorkBeforeHarvest(space),
        )
    }

    /// Resolve the actual D149 owner answer on a disposable final-work
    /// projection, before the Web presents manual feeding.
    pub(crate) fn preview_resume_d149_casual_worker(
        &mut self,
        resolution: PendingResolution,
        space: Space,
    ) -> Result<Transition, String> {
        if !matches!(space, Space::WesternQuarry | Space::EasternQuarry)
            || !self.pending().is_some_and(|pending| {
                pending.d149_casual_worker_offer().is_some()
                    && matches!(&pending.continuation, crate::pending::Continuation::PostWork { completion, .. }
                        if completion.action.space == space)
            })
            || !matches!(&resolution, PendingResolution::Custom { .. })
        {
            return Err("expected the recorded D149 worker continuation".into());
        }
        self.resume_pending_with_room_event(
            resolution,
            RoomEventSource::PostWorkBeforeHarvest(space),
        )
    }

    /// Resolve the actual A159 owner answer on a disposable final-work projection.
    pub(crate) fn preview_resume_a159_joiner(
        &mut self,
        resolution: PendingResolution,
        space: Space,
    ) -> Result<Transition, String> {
        if !self.pending().is_some_and(|pending| {
            pending.a159_joiner_offer().is_some()
                && matches!(&pending.continuation, crate::pending::Continuation::PostWork { completion, .. }
                    if completion.action.space == space)
        }) {
            return Err("expected an A159 worker continuation".into());
        }
        self.resume_pending_with_room_event(
            resolution,
            RoomEventSource::PostWorkBeforeHarvest(space),
        )
    }

    /// Resolve the actual A156 owner answer on a disposable final-work projection.
    pub(crate) fn preview_resume_a156_buyer(
        &mut self,
        resolution: PendingResolution,
        space: Space,
    ) -> Result<Transition, String> {
        if !self.pending().is_some_and(|pending| {
            pending.a156_buyer_offer().is_some()
                && matches!(&pending.continuation, crate::pending::Continuation::PostWork { completion, .. }
                    if completion.action.space == space)
        }) {
            return Err("expected an A156 worker continuation".into());
        }
        self.resume_pending_with_room_event(
            resolution,
            RoomEventSource::PostWorkBeforeHarvest(space),
        )
    }

    /// Resolve the actual A128 owner answer on a disposable final-work projection.
    pub(crate) fn preview_resume_a128_riparian_builder(
        &mut self,
        resolution: PendingResolution,
        space: Space,
    ) -> Result<Transition, String> {
        if !self.pending().is_some_and(|pending| {
            pending.a128_riparian_builder_offer().is_some()
                && matches!(&pending.continuation, crate::pending::Continuation::PostWork { completion, .. }
                    if completion.action.space == space)
        }) {
            return Err("expected an A128 worker continuation".into());
        }
        self.resume_pending_with_room_event(
            resolution,
            RoomEventSource::PostWorkBeforeHarvest(space),
        )
    }

    /// Resolve an A132 Publican owner answer on a disposable final-work
    /// projection without entering harvest.
    pub(crate) fn preview_resume_a132_publican(
        &mut self,
        resolution: PendingResolution,
        space: Space,
    ) -> Result<Transition, String> {
        if !self.pending().is_some_and(|pending| {
            pending.a132_publican_offer().is_some()
                && matches!(&pending.continuation, crate::pending::Continuation::BeforeWork { completion, .. }
                    if completion.action.space == space)
        }) {
            return Err("expected an A132 before-work continuation".into());
        }
        self.resume_pending_with_room_event(
            resolution,
            RoomEventSource::PostWorkBeforeHarvest(space),
        )
    }

    /// Resolve the actual A150 owner branch choice on a disposable
    /// final-work projection. Accepting a branch spawns the sub-action
    /// decision inside the projection; the preview caller then continues
    /// with that following decision.
    pub(crate) fn preview_resume_a150_stagehand(
        &mut self,
        resolution: PendingResolution,
        space: Space,
    ) -> Result<Transition, String> {
        if !self.pending().is_some_and(|pending| {
            pending.a150_stagehand_offer().is_some()
                && matches!(&pending.continuation, crate::pending::Continuation::PostWork { completion, .. }
                    if completion.action.space == space)
        }) {
            return Err("expected an A150 worker continuation".into());
        }
        self.resume_pending_with_room_event(
            resolution,
            RoomEventSource::PostWorkBeforeHarvest(space),
        )
    }

    /// A150's granted fencing branch precedes the Web final-worker harvest
    /// the same way C016's fencing grant does.
    pub(crate) fn preview_resume_a150_fences(
        &mut self,
        resolution: PendingResolution,
        space: Space,
    ) -> Result<Transition, String> {
        let expected = self.pending().is_some_and(|pending| {
            pending.is_a150_stagehand_child()
                && matches!(
                    &pending.kind,
                    PendingKind::GrantedAction {
                        source_card,
                        action: crate::turn_flow_ops::GrantedActionKind::BuildFences,
                        ..
                    } if source_card == "A150"
                )
        });
        if !expected {
            return Err("expected an A150 fencing choice".into());
        }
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
    pub(crate) fn preview_resume_c080_sequence(
        &mut self,
        resolution: PendingResolution,
        space: Space,
    ) -> Result<Transition, String> {
        if !self.pending().is_some_and(|pending| {
            crate::cards::per_card_generated::c080::web_sequence_pending(self, pending)
        }) {
            return Err("expected the C080 purchase or preceding B091 plow".into());
        }
        self.resume_pending_with_room_event(
            resolution,
            RoomEventSource::PostWorkBeforeHarvest(space),
        )
    }

    /// Leave staged Farmland or Cultivation work at the real pre-harvest
    /// boundary after resolving an extra-plow decision (A018).
    pub(crate) fn preview_resume_plows_after_space(
        &mut self,
        resolution: PendingResolution,
        space: Space,
    ) -> Result<Transition, String> {
        if !matches!(space, Space::Farmland | Space::Cultivation) {
            return Err("expected a plow-capable worker space".into());
        }
        self.resume_pending_with_room_event(
            resolution,
            RoomEventSource::PostWorkBeforeHarvest(space),
        )
    }

    pub(crate) fn preview_resume_renovation_exchange(
        &mut self,
        resolution: PendingResolution,
        space: Space,
    ) -> Result<Transition, String> {
        let b087_day_laborer = space == Space::DayLaborer
            && self
                .pending()
                .is_some_and(|pending| pending.is_b087_nested_renovation_work_choice());
        if !matches!(space, Space::HouseRedevelopment | Space::FarmRedevelopment)
            && !b087_day_laborer
        {
            return Err("expected a renovation worker space".into());
        }
        self.resume_pending_with_room_event(
            resolution,
            RoomEventSource::PostWorkBeforeHarvest(space),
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

    /// Internal: apply a validated pending resolution to the game state.
    ///
    /// Recording is deliberately NOT done here: `pending_resolution` events are
    /// appended by [`Self::record_pending_resolution`], which the two public
    /// resolvers call at the point where the event's `before`/`after` hashes
    /// form a valid replay chain. For a resumed work action that means AFTER the
    /// continuation, so the logged order is
    /// `work.before -> work.after == paused -> pending_resolution.after`.
    fn apply_optional_resource_exchange(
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
        let in_flight_space = match &pending.continuation {
            crate::pending::Continuation::PostWork {
                player,
                completion,
                resume,
            } if *player == card_owner
                && !resume.space_applied
                && resume.step == crate::pending::ChainStep::AfterWorker
                && resume.phase == crate::card_events::TriggerPhase::After =>
            {
                Some(completion.action.space)
            }
            _ => None,
        };
        let allow_worker_order_pause = order.phase == crate::card_events::TriggerPhase::After
            && matches!(
                &pending.continuation,
                crate::pending::Continuation::PostWork {
                    player,
                    resume,
                    ..
                } if *player == card_owner
                    && resume.step == crate::pending::ChainStep::AfterWorker
                    && resume.phase == crate::card_events::TriggerPhase::After
            );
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
            | crate::pending::Continuation::AfterWorkPhaseRooms
            | crate::pending::Continuation::ReturningHome(_) => None,
        };
        let mut all_players = self.public.players.clone();
        let owner_history_available = crate::card_events::set_e131_owner_history_snapshot(
            &mut all_players,
            &self.public.used_by_player,
            Some(&self.public.round_placement_history),
            card_owner,
            in_flight_space,
            placement.map_or(0, |placement| placement.ordinal),
        );
        if !owner_history_available {
            // E131 is the only consumer of worker_is_last. A missing saved
            // history must not turn into a permissive empty owner history.
            order.trigger_data.worker_is_last = false;
        }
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
            card_stacks: Some(&self.public.card_stacks),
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
            ) || (matches!(
                &pending.continuation,
                crate::pending::Continuation::PostWork { .. }
            ) && order.trigger_data.site
                == crate::registry::EventKind::ClayConstruction
                && match &pending.kind {
                    PendingKind::ChooseTriggerOrder { triggers, .. } => {
                        triggers.iter().any(|(card, _, _)| self.card_set.definition(card).is_some_and(|def| def.effects.iter().any(|effect| matches!(effect, crate::cards::CardEffect::AfterRenovationOptionalExchange { .. }))))
                    }
                    PendingKind::RenovationExchange { .. }
                    | PendingKind::AfterRenovationBuildStable { .. } => true,
                    _ => false,
                }),
            previous_accumulations: placement.map(|p| &p.accumulations),
            previous_animal_accumulations: placement.map(|p| &p.animal_accumulations),
            worker_ordinal: placement.map_or(0, |p| p.ordinal),
            animal_accumulations_mut: None,
            space_extra_goods: None,
            player_count: self.config.players,
        };

        let previous_family = ctx.player.family;
        let result = crate::card_events::execute_ordered_effects_with_players(
            &mut ctx,
            card_owner,
            order.phase,
            &order.trigger_data,
            player_count,
            order.effects.iter(),
            &all_players,
            allow_worker_order_pause,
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
            ) && !matches!(
                &child.kind,
                PendingKind::AfterRenovationBuildStable { .. }
                    | PendingKind::RenovationExchange { .. }
            ))
        {
            return Err("unexpected ordered effect continuation".into());
        }
        // Keep the handler's payload and the parent's resume point. The
        // child concerns one effect; its card position is NOT the position
        // from which regular post-work scanning should restart.
        order.effects.drain(..consumed);
        let order_val = serde_json::to_value(order).map_err(|e| e.to_string())?;
        let is_c025_child = child.context.get("c025_before_bake").is_some()
            || child.context.get("c025_must_bake").is_some()
            || matches!(
                &child.kind,
                PendingKind::GrantedAction { source_card, .. } if source_card == "C025"
            );
        if is_c025_child {
            child.context["c025_outer_ordered_effects"] = order_val;
        } else {
            child.context["ordered_effects"] = order_val;
        }
        for key in ["c025_parent_resume", "c025_outer_ordered_effects"] {
            if let Some(val) = pending.context.get(key) {
                if child.context.get(key).is_none() {
                    child.context[key] = val.clone();
                }
            }
        }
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
                PendingKind::PlowFields {
                    source_card,
                    valid_sites,
                    ..
                },
                PendingResolution::PlowFields { site_indices },
            ) => {
                // E004 discards grain from an existing field; it does not
                // plow a new field, so it must not trigger plow field gains.
                if source_card == "E004" {
                    return Ok(());
                }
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

    /// B087 日雇い農夫 (Cottager): apply the owner's build-or-renovate choice
    /// after using Day Laborer. The stamped `can_*` flags guard every branch
    /// before anything changes; `none` is the printed decline. Building pays
    /// the normal room cost on the chosen site and awards the room-build gains
    /// (the A149 pending-build shape, plus the ordinary post-resolution
    /// `dispatch_room_build_rewards`). Renovating pays the normal renovation
    /// cost and then re-runs the canonical renovation After/Interrupt phases
    /// (`Continuation::FreeRenovation`): the Day Laborer step already passed the
    /// post-work `AfterClayConstruction` scan, so `AfterRenovationGain` and its
    /// siblings must fire here. The Day Laborer continuation is stashed as the
    /// renovation phases' `parent`, so the work action resumes — and its worker
    /// commits exactly once — after they finish.
    fn apply_b087_build_or_renovate(
        &mut self,
        pending: &PendingDecision,
        payload: &serde_json::Value,
    ) -> Result<(), String> {
        let crate::pending::PendingKind::Custom {
            payload: kind_payload,
            ..
        } = &pending.kind
        else {
            return Err("B087 decision is not a custom pending".into());
        };
        let choice = payload
            .get("choice")
            .and_then(serde_json::Value::as_str)
            .ok_or("B087 choice is required")?;
        if choice == "none" {
            return Ok(());
        }
        let flag = match choice {
            "build_room" => "can_build_room",
            "renovate" => "can_renovate",
            other => return Err(format!("unsupported B087 choice: {other}")),
        };
        let available = kind_payload
            .get(flag)
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false);
        if !available {
            return Err(format!("B087 option {choice} is not available"));
        }
        let seat = pending.player;
        let payment = payload
            .get("payment")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("ordinary");
        if !matches!(
            payment,
            "ordinary" | "wood" | "frame_builder" | "clay_supports"
        ) {
            return Err(format!("unsupported B087 payment: {payment}"));
        }
        let payments_key = match choice {
            "build_room" => "build_payments",
            "renovate" => "renovate_payments",
            _ => unreachable!(),
        };
        let allowed = kind_payload
            .get(payments_key)
            .and_then(serde_json::Value::as_array)
            .ok_or_else(|| format!("B087 payment metadata {payments_key} is missing"))?;
        if !allowed.iter().any(|v| v.as_str() == Some(payment)) {
            return Err(format!("B087 payment {payment} was not offered"));
        }
        match choice {
            "build_room" => {
                let site = payload
                    .get("site")
                    .and_then(serde_json::Value::as_u64)
                    .ok_or("B087 build_room requires a site")? as usize;
                let offered = kind_payload
                    .get("build_sites")
                    .and_then(serde_json::Value::as_array)
                    .map(|sites| {
                        sites
                            .iter()
                            .filter_map(serde_json::Value::as_u64)
                            .map(|s| s as usize)
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                if !offered.contains(&site) {
                    return Err(format!("B087 room site {site} was not offered"));
                }
                if !crate::engine::room_build_site_available(&self.public.players[seat], site) {
                    return Err(format!("B087 room site {site} is no longer legal"));
                }
                // Re-estimate the exact offered tuple with the canonical
                // payment kernel. The candidate contains the state produced by
                // that same kernel, so the commit cannot silently turn a B145
                // choice into an E123 ordinary payment.
                let payment_choice = match payment {
                    "ordinary" => crate::engine::GrantedConstructionPayment::Ordinary,
                    "wood" => crate::engine::GrantedConstructionPayment::ReedForWood,
                    "frame_builder" => crate::engine::GrantedConstructionPayment::FrameBuilder,
                    "clay_supports" => crate::engine::GrantedConstructionPayment::ClaySupports,
                    _ => unreachable!("validated above"),
                };
                let options = kind_payload
                    .get("build_options")
                    .and_then(serde_json::Value::as_array)
                    .ok_or_else(|| "B087 exact build options are missing".to_string())?;
                let offered = options.iter().any(|option| {
                    option.get("site").and_then(serde_json::Value::as_u64) == Some(site as u64)
                        && option.get("payment").and_then(serde_json::Value::as_str)
                            == Some(payment)
                });
                if !offered {
                    return Err(format!(
                        "B087 room payment {payment} was not offered for site {site}"
                    ));
                }
                let previous = self.public.players[seat].clone();
                let candidate = crate::engine::room_payment_candidate(
                    &previous,
                    site,
                    Some(self.public.round),
                    &self.card_set,
                    &self.public.card_stacks,
                    payment_choice,
                )
                .ok_or_else(|| format!("B087 room payment {payment} is not available"))?;
                let mut projected = candidate.player;
                let projected_stacks = candidate.stacks;
                // The common pending resolver handles the other reward
                // categories; these two granted-build reward paths are settled
                // here exactly once.
                crate::card_events::award_pending_room_build_gains(
                    &self.card_set,
                    &previous,
                    &mut projected,
                )?;
                self.public.players[seat] = projected;
                self.public.card_stacks = projected_stacks;
                crate::card_events::dispatch_other_player_room_build_gains(
                    &self.card_set,
                    seat,
                    &previous,
                    &mut self.public.players,
                    &mut self.event_budget,
                    &mut self.public.card_uses,
                    &self.card_use_limits,
                )?;
                Ok(())
            }
            "renovate" => {
                let previous = self.public.players[seat].clone();
                let payment_choice = match payment {
                    "ordinary" => crate::engine::GrantedConstructionPayment::Ordinary,
                    "wood" => crate::engine::GrantedConstructionPayment::ReedForWood,
                    "frame_builder" => crate::engine::GrantedConstructionPayment::FrameBuilder,
                    "clay_supports" => crate::engine::GrantedConstructionPayment::ClaySupports,
                    _ => unreachable!("validated above"),
                };
                let candidate = crate::engine::renovation_payment_candidate(
                    &previous,
                    &self.card_set,
                    &self.public.card_stacks,
                    payment_choice,
                )
                .ok_or_else(|| format!("B087 renovation payment {payment} is not available"))?;
                let projected = candidate.player;
                let projected_stacks = candidate.stacks;
                self.public.players[seat] = projected;
                self.public.card_stacks = projected_stacks;
                // Renovation effects can pause (stable-entry/exchange and
                // simultaneous trigger ordering). `advance_renovation_phases`
                // stores such a child in `self.pending` with the Day Laborer
                // continuation as its parent; the surrounding PostWork resume
                // then reports that child instead of committing the worker.
                if let Err(e) = self.advance_free_renovation_with_parent(
                    seat,
                    &previous,
                    crate::card_effect_meta::TriggerPhase::After,
                    crate::card_events::RenovationOwnerChoiceSuppression::default(),
                    Some(pending.continuation.clone()),
                ) {
                    return Err(e.to_string());
                }
                Ok(())
            }
            _ => unreachable!("validated above"),
        }
    }

    /// C138 家畜餌やり (Animal Feeder): apply the owner's one-of-four choice
    /// after using Day Laborer. The stamped `can_*` flags guard every branch
    /// before anything changes; `none` is the printed 「〜できる」 declined.
    fn apply_c138_day_laborer_choice(
        &mut self,
        pending: &PendingDecision,
        payload: &serde_json::Value,
    ) -> Result<(), String> {
        let crate::pending::PendingKind::Custom {
            payload: kind_payload,
            ..
        } = &pending.kind
        else {
            return Err("C138 decision is not a custom pending".into());
        };
        let choice = payload
            .get("choice")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("none");
        if choice == "none" {
            return Ok(());
        }
        let flag = match choice {
            "sheep" => "can_sheep",
            "grain" => "can_grain",
            "buy_boar" => "can_boar",
            "buy_cattle" => "can_cattle",
            other => return Err(format!("unsupported C138 choice: {other}")),
        };
        let available = kind_payload
            .get(flag)
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false);
        if !available {
            return Err(format!("C138 option {choice} is not available"));
        }
        let seat = pending.player;
        match choice {
            "grain" => {
                let amount = kind_payload
                    .get("grain_amount")
                    .and_then(serde_json::Value::as_u64)
                    .unwrap_or(1) as u32;
                {
                    let player = &mut self.public.players[seat];
                    let next = player
                        .supply
                        .get(Good::Grain)
                        .checked_add(amount)
                        .ok_or("resource overflow")?;
                    player.supply.set(Good::Grain, next);
                }
                crate::card_events::settle_game_grain_receipt(
                    self,
                    seat,
                    amount,
                    crate::trigger_phase::GainSource::CardEffect,
                )
            }
            "sheep" | "buy_boar" | "buy_cattle" => {
                let (animal, amount, food_cost) = match choice {
                    "sheep" => (
                        Animal::Sheep,
                        kind_payload
                            .get("sheep_amount")
                            .and_then(serde_json::Value::as_u64)
                            .unwrap_or(1) as u32,
                        0u32,
                    ),
                    "buy_boar" => (
                        Animal::Boar,
                        1u32,
                        kind_payload
                            .get("boar_food")
                            .and_then(serde_json::Value::as_u64)
                            .unwrap_or(1) as u32,
                    ),
                    _ => (
                        Animal::Cattle,
                        1u32,
                        kind_payload
                            .get("cattle_food")
                            .and_then(serde_json::Value::as_u64)
                            .unwrap_or(2) as u32,
                    ),
                };
                let player = &mut self.public.players[seat];
                if food_cost > 0 {
                    player.supply.pay(Good::Food, food_cost)?;
                }
                let plan = crate::card_events::auto_animal_plan(player, animal, amount);
                if plan.discard > 0 {
                    return Err(format!("C138 {choice} has no room on the farm"));
                }
                crate::engine::place_animals(player, &plan, amount, &self.card_set.definitions)
                    .map_err(|e| format!("C138 animal placement failed: {e}"))?;
                crate::card_events::award_animal_acquisition_bonuses(&self.card_set, player)
            }
            _ => unreachable!("validated above"),
        }
    }

    /// E082 不当利得 (Profiteering): apply the owner's optional post-Day-Laborer
    /// exchange of one building resource for a distinct one. A null `give`
    /// declines the optional exchange unchanged.
    fn apply_e082_post_space_exchange(
        &mut self,
        pending: &PendingDecision,
        payload: &serde_json::Value,
    ) -> Result<(), String> {
        use crate::model::Good;
        let give_value = payload
            .get("give")
            .cloned()
            .ok_or("E082 give resource is required")?;
        if give_value.is_null() {
            return Ok(());
        }
        let give: Good =
            serde_json::from_value(give_value).map_err(|_| "E082 give resource is invalid")?;
        let receive: Good = serde_json::from_value(
            payload
                .get("receive")
                .cloned()
                .ok_or("E082 receive resource is required")?,
        )
        .map_err(|_| "E082 receive resource is invalid")?;
        let seat = pending.player;
        let choice = crate::card_special_ops::BuildingResourceExchangeChoice {
            card_id: "E082".to_owned(),
            give,
            receive,
        };
        crate::card_special_ops::apply_post_space_building_resource_exchanges(
            &mut self.public.players[seat],
            crate::model::Space::DayLaborer,
            &[choice],
        )?;
        Ok(())
    }

    /// E167 酪農家 (Dairy Crier): apply one affected player's independent
    /// choice (`decision_owner: affected_player`), then either queue the
    /// next affected player in turn order or — when the queue empties —
    /// grant the owner's printed extra animal. The queued child decision
    /// carries the same continuation as its parent, so
    /// `resolve_pending_and_resume` pauses again (`Transition::Paused`)
    /// instead of completing the owner's work action early.
    /// D159 (Reed Seller): resolve one step of the buyout queue stamped by
    /// `declare_d159`. Phases: `offer_reed` (owner; decline cancels with
    /// no exchange), then `volunteer` for each remaining candidate in
    /// clockwise order (volunteer records the seat; decline passes), then
    /// `choose_buyer` (owner; exactly one volunteer, or one of several).
    /// With no volunteer the fallback printed conversion (1 reed -> 3 food)
    /// applies; with a buyer, that buyer pays 2 food to the owner and gains
    /// the reed. Runs inside the caller's snapshot transaction, so an
    /// unoffered answer is a hard error leaving the decision untouched.
    fn apply_d159_reed_seller(
        &mut self,
        pending: &PendingDecision,
        payload: &serde_json::Value,
    ) -> Result<(), String> {
        use crate::model::Good;
        let owner = pending
            .context
            .get("owner")
            .and_then(serde_json::Value::as_u64)
            .and_then(|v| usize::try_from(v).ok())
            .filter(|&seat| seat < self.public.players.len())
            .ok_or("D159 decision names an invalid owner")?;
        let phase = pending
            .context
            .get("phase")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .to_owned();
        let action = payload
            .get("action")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .to_owned();
        let read_seats = |key: &str| -> Vec<usize> {
            pending
                .context
                .get(key)
                .and_then(serde_json::Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(|v| v.as_u64().and_then(|n| usize::try_from(n).ok()))
                        .filter(|&seat| seat < self.public.players.len())
                        .collect()
                })
                .unwrap_or_default()
        };
        let settle_buyout = |game: &mut Self, buyer: usize| -> Result<(), String> {
            if buyer == owner || buyer >= game.public.players.len() {
                return Err("D159 buyer must be another player".into());
            }
            if game.public.players[owner].supply.get(Good::Reed) < 1 {
                return Err("D159 owner no longer holds the reed".into());
            }
            if game.public.players[buyer].supply.get(Good::Food) < 2 {
                return Err("D159 buyer cannot pay the 2-food buyout".into());
            }
            game.public.players[owner].supply.pay(Good::Reed, 1)?;
            game.public.players[buyer].supply.pay(Good::Food, 2)?;
            game.public.players[owner].supply.gain(Good::Food, 2);
            game.public.players[buyer].supply.gain(Good::Reed, 1);
            Ok(())
        };
        let settle_conversion = |game: &mut Self| -> Result<(), String> {
            if game.public.players[owner].supply.get(Good::Reed) < 1 {
                return Err("D159 owner no longer holds the reed".into());
            }
            game.public.players[owner].supply.pay(Good::Reed, 1)?;
            game.public.players[owner].supply.gain(Good::Food, 3);
            Ok(())
        };
        let queue_child = |game: &mut Self,
                           player: usize,
                           phase: &str,
                           volunteers: Vec<usize>,
                           remaining: Vec<usize>|
         -> Result<(), String> {
            let mut context = pending.context.clone();
            context["phase"] = serde_json::json!(phase);
            context["volunteers"] = serde_json::json!(volunteers);
            context["remaining_players"] = serde_json::json!(remaining);
            let mut child = PendingDecision::new(
                game.next_decision_id,
                player,
                pending.kind.clone(),
                String::new(),
                context,
            );
            game.next_decision_id = game
                .next_decision_id
                .checked_add(1)
                .ok_or("decision ID overflow")?;
            child.continuation = pending.continuation.clone();
            child.state_hash_before = game.state_hash();
            game.pending = Some(child);
            Ok(())
        };
        match (phase.as_str(), action.as_str()) {
            ("offer_reed", "offer_reed") => {
                if pending.player != owner {
                    return Err("D159 offer question belongs to the owner".into());
                }
                let first = pending
                    .context
                    .get("first_candidate")
                    .and_then(serde_json::Value::as_u64)
                    .and_then(|v| usize::try_from(v).ok())
                    .filter(|&seat| seat < self.public.players.len() && seat != owner)
                    .ok_or("D159 decision lacks its first candidate")?;
                let rest = read_seats("remaining_players");
                queue_child(self, first, "volunteer", Vec::new(), rest)
            }
            ("offer_reed", "decline") if pending.player == owner => Ok(()),
            ("volunteer", "volunteer") => {
                if pending.player == owner {
                    return Err("D159 volunteer question belongs to another player".into());
                }
                if self.public.players[pending.player].supply.get(Good::Food) < 2 {
                    return Err("D159 volunteer cannot pay the buyout".into());
                }
                let mut volunteers = read_seats("volunteers");
                volunteers.push(pending.player);
                let rest = read_seats("remaining_players");
                match rest.split_first() {
                    Some((&next_player, tail)) => {
                        queue_child(self, next_player, "volunteer", volunteers, tail.to_vec())
                    }
                    None if volunteers.len() == 1 => {
                        let buyer = volunteers[0];
                        settle_buyout(self, buyer)
                    }
                    None => queue_child(self, owner, "choose_buyer", volunteers, Vec::new()),
                }
            }
            ("volunteer", "decline") => {
                if pending.player == owner {
                    return Err("D159 volunteer question belongs to another player".into());
                }
                let volunteers = read_seats("volunteers");
                let rest = read_seats("remaining_players");
                match rest.split_first() {
                    Some((&next_player, tail)) => {
                        queue_child(self, next_player, "volunteer", volunteers, tail.to_vec())
                    }
                    None if volunteers.is_empty() => settle_conversion(self),
                    None if volunteers.len() == 1 => settle_buyout(self, volunteers[0]),
                    None => queue_child(self, owner, "choose_buyer", volunteers, Vec::new()),
                }
            }
            ("choose_buyer", "choose_buyer") => {
                if pending.player != owner {
                    return Err("D159 buyer choice belongs to the owner".into());
                }
                let buyer = payload
                    .get("buyer")
                    .and_then(serde_json::Value::as_u64)
                    .and_then(|v| usize::try_from(v).ok())
                    .filter(|&seat| read_seats("volunteers").contains(&seat))
                    .ok_or("D159 buyer was not among the volunteers")?;
                settle_buyout(self, buyer)
            }
            _ => Err(format!(
                "D159 action {action:?} was not offered in phase {phase:?}"
            )),
        }
    }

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

    #[cfg(test)]
    pub(crate) fn e097_fixture_before_third(harvesting: bool) -> Game {
        e097_live_followup_tests::before_third_occupation(harvesting)
    }

    #[cfg(test)]
    pub(crate) fn e097_paper_knife_fixture(harvesting: bool) -> Game {
        e097_live_followup_tests::paper_knife_third_occupation(harvesting)
    }

    /// Only the directly supported ordinary Lessons continuation has this
    /// Web route. Other granted/workerless chains still require integration.
    pub(crate) fn e097_work_offer(pending: &PendingDecision) -> bool {
        matches!(&pending.kind, PendingKind::Custom { source_card, payload }
            if source_card == "E097" && payload["type"] == "e097_beneficiary_play")
            && matches!(&pending.continuation, crate::pending::Continuation::PostWork { completion, .. }
                if matches!(completion.action.space, Space::Lessons | Space::ExtraLessons))
    }

    /// Read-only bounded quote for the two independent choices. Use exactly
    /// the engine's actual transaction, not an affordability approximation.
    pub(crate) fn e097_work_quotes(&self, pending: &PendingDecision) -> Vec<serde_json::Value> {
        if !Self::e097_work_offer(pending) || self.pending() != Some(pending) {
            return Vec::new();
        }
        let occupations: Vec<String> =
            serde_json::from_value(pending.context["occupation_candidates"].clone())
                .unwrap_or_default();
        let minor_cards: Vec<String> =
            serde_json::from_value(pending.context["minor_hand_candidates"].clone())
                .unwrap_or_default();
        let quote = |occupation: &serde_json::Value, minor: serde_json::Value| {
            let mut trial = self.clone();
            trial.pending = None;
            trial
                .apply_e097_beneficiary_play(
                    pending,
                    &serde_json::json!({
                        "type":"e097_beneficiary_play", "occupation":occupation, "minor":minor,
                    }),
                )
                .is_ok()
        };
        let mut selections = vec![(serde_json::Value::Null, "職業を出さない".to_owned())];
        for card_id in occupations {
            let Some(card) = self.card_set.definition(&card_id) else {
                continue;
            };
            selections.push((serde_json::json!({"card_id":card_id}), String::new()));
            for effect in &card.effects {
                match effect {
                    crate::cards::CardEffect::OnPlayDoubleChosenSupplyIfRoundAtMost {
                        max_round,
                        goods,
                    } if self.public.round <= *max_round => {
                        for (option, good) in goods.iter().enumerate() {
                            selections.push((
                                serde_json::json!({"card_id":card_id,"option":option}),
                                format!("{good:?} ×2"),
                            ));
                        }
                    }
                    crate::cards::CardEffect::OnPlayChoiceGain { options } if card_id == "E125" => {
                        for (option, gain) in options.iter().enumerate() {
                            selections.push((
                                serde_json::json!({"card_id":card_id,"option":option}),
                                format!("{gain:?}"),
                            ));
                        }
                    }
                    _ => {}
                }
            }
            if card_id == "B113" {
                for (option, label) in ["食料1で麦1", "食料3で野菜1"].into_iter().enumerate()
                {
                    selections.push((
                        serde_json::json!({"card_id":card_id,"option":option}),
                        label.to_owned(),
                    ));
                }
            }
            if card_id == "C085"
                && matches!(
                    self.public.players[pending.player].house,
                    House::Clay | House::Stone
                )
            {
                selections.push((
                    serde_json::json!({"card_id":card_id,"option":crate::cards::per_card_generated::c085::C085_PAY_OPTION}),
                    "麦1と食料2で人物の住居を追加".to_owned(),
                ));
            }
            if card_id == "B141" {
                for option in 0..crate::cards::B141_TIERS.len() {
                    selections.push((
                        serde_json::json!({"card_id":card_id,"option":option}),
                        format!("選択肢 {}", option + 1),
                    ));
                }
            }
        }
        selections
            .into_iter()
            .filter_map(|(occupation, label)| {
                if !quote(&occupation, serde_json::Value::Null) {
                    return None;
                }
                let minors: Vec<_> = minor_cards
                    .iter()
                    .filter(|card_id| quote(&occupation, serde_json::json!({"card_id":card_id})))
                    .collect();
                Some(serde_json::json!({"occupation":occupation, "label":label, "minors":minors}))
            })
            .collect()
    }

    pub(crate) fn preview_resume_e097_work(
        &mut self,
        resolution: PendingResolution,
        space: Space,
    ) -> Result<Transition, String> {
        if !self.pending().is_some_and(|pending| Self::e097_work_offer(pending)
            && matches!(&pending.continuation, crate::pending::Continuation::PostWork { completion, .. }
                if completion.action.space == space))
        {
            return Err("expected an ordinary Beneficiary work offer".into());
        }
        self.resume_pending_with_room_event(
            resolution,
            RoomEventSource::PostWorkBeforeHarvest(space),
        )
    }

    /// E106 急ぎの売り手 (Emergency Seller): resolve the optional on-play sale.
    /// The answer names how many of each building resource to convert
    /// (`{"type":"e106_emergency_seller","sell":{"wood":1,"stone":1}}`);
    /// missing goods are zero and an empty sale declines. The shared cap is
    /// the owner's family size and the rates are wood/clay 2 food, reed/stone
    /// 3 food, both enforced by
    /// `on_play_immediate_ops::apply_emergency_seller_exchange`. A malformed
    /// answer or a sale over the cap / stock is an error and leaves the
    /// pending decision untouched.
    /// A027 窯置き場 (Oven Site): resolve the optional immediate Clay Oven /
    /// Stone Oven build at the card's fixed 1 clay + 1 stone cost. `null`
    /// declines; otherwise the improvement must be one of the offered payable
    /// options pinned in the decision payload.
    fn apply_a027_oven_build(
        &mut self,
        pending: &PendingDecision,
        payload: &serde_json::Value,
    ) -> Result<(), String> {
        let crate::pending::PendingKind::Custom { payload: offer, .. } = &pending.kind else {
            return Err("A027 decision payload missing".into());
        };
        if !payload.as_object().is_some_and(|object| object.len() == 1) {
            return Err("A027 answer must name one improvement or null".into());
        }
        let choice = payload
            .get("improvement")
            .cloned()
            .ok_or("A027 answer must name one improvement or null")?;
        if choice.is_null() {
            return Ok(());
        }
        let improvement_id = choice
            .as_str()
            .ok_or("choose the oven to build or decline")?;
        let options = offer
            .get("options")
            .and_then(serde_json::Value::as_array)
            .ok_or("A027 decision options missing")?;
        let chosen = options
            .iter()
            .find(|option| {
                option
                    .get("improvement_id")
                    .and_then(serde_json::Value::as_str)
                    == Some(improvement_id)
            })
            .ok_or("chosen A027 improvement was not offered")?;
        let cost: std::collections::BTreeMap<Good, u32> = serde_json::from_value(
            chosen
                .get("cost")
                .cloned()
                .unwrap_or(serde_json::Value::Null),
        )
        .map_err(|error| format!("invalid A027 cost in decision: {error}"))?;
        let item = *crate::model::Improvement::ALL
            .iter()
            .find(|improvement| {
                serde_json::to_value(**improvement)
                    .ok()
                    .and_then(|value| value.as_str().map(str::to_owned))
                    .as_deref()
                    == Some(improvement_id)
            })
            .ok_or("unknown A027 improvement")?;
        let round = self.public.round;
        let position = self
            .public
            .improvement_market
            .iter()
            .position(|&entry| entry == item)
            .ok_or("A027 improvement is no longer in the market")?;
        let player = &mut self.public.players[pending.player];
        for (good, amount) in &cost {
            player.supply.pay(*good, *amount)?;
        }
        self.public.improvement_market.remove(position);
        player.improvements.push(item);
        crate::engine::grant_after_improvement_printed_cost_gain(
            player,
            &self.card_set.definitions,
            &item.cost(),
        )?;
        crate::engine::schedule_after_major_improvement(player, &self.card_set.definitions, round);
        crate::card_events::trigger_wares_salesman_for_building_resources(
            &mut self.public.players,
            &self.card_set,
            crate::card_events::building_resources_converted_to_food_by_improvement(item),
            None,
        );
        crate::card_events::trigger_claypit_owner_improvement(
            pending.player,
            &mut self.public.players,
            &item.cost(),
        )?;
        crate::card_events::trigger_charcoal_burner_for_major(&mut self.public.players, item)?;
        Ok(())
    }

    /// B003 密造酒 (Moonshine): apply the owner's explicit choice for the
    /// drawn occupation. `pay` spends the printed 2 food to play the
    /// occupation immediately; `pass` hands it to the left neighbour.
    fn apply_b003_moonshine(
        &mut self,
        pending: &PendingDecision,
        payload: &serde_json::Value,
    ) -> Result<(), String> {
        let crate::pending::PendingKind::Custom { payload: offer, .. } = &pending.kind else {
            return Err("B003 decision payload missing".into());
        };
        if offer.get("type").and_then(serde_json::Value::as_str) != Some("b003_moonshine") {
            return Err("B003 decision payload missing".into());
        }
        let Some(fields) = payload.as_object() else {
            return Err("B003 answer must be an object".into());
        };
        if fields.len() != 2
            || fields.get("type").and_then(serde_json::Value::as_str) != Some("b003_moonshine")
        {
            return Err("invalid B003 answer fields".into());
        }
        let decision = match fields.get("choice").and_then(serde_json::Value::as_str) {
            Some("pay") => crate::card_events::MoonshineDecision::Pay,
            Some("pass") => crate::card_events::MoonshineDecision::Pass,
            _ => {
                return Err("choose whether to pay for the drawn occupation or pass it left".into())
            }
        };
        let chosen = offer
            .get("occupation")
            .and_then(serde_json::Value::as_str)
            .ok_or("B003 decision occupation missing")?
            .to_owned();
        let food_cost = offer
            .get("food_cost")
            .and_then(serde_json::Value::as_u64)
            .ok_or("B003 decision food cost missing")? as u32;
        let actor = pending.player;
        let num_players = self.public.players.len();
        let mut slot = None;
        let continuation = pending.continuation.clone();
        let mut ctx = crate::card_events::DispatchContext {
            card_set: &self.card_set,
            player: &mut self.public.players[actor],
            card_accumulations: &mut self.public.card_accumulations,
            cards: &mut self.cards,
            card_stacks: Some(&self.public.card_stacks),
            improvement_market: &mut self.public.improvement_market,
            delayed_well: &mut self.delayed_well,
            round: self.public.round,
            start_player: self.public.start_player,
            used_spaces: &self.public.used,
            accumulations: Some(&mut self.public.accumulations),
            well_food_schedule: Some(&mut self.public.well_food_schedule),
            animal_accumulations: Some(&self.public.animal_accumulations),
            animal_accumulations_mut: None,
            space_extra_goods: None,
            player_count: num_players,
            event_budget: &mut self.event_budget,
            card_uses: &mut self.public.card_uses,
            card_uses_game: &mut self.public.card_uses_game,
            card_use_limits: &self.card_use_limits,
            pending: &mut slot,
            actor,
            card_owner: actor,
            beneficiary: actor,
            pause_permitted: false,
            previous_accumulations: None,
            previous_animal_accumulations: None,
            worker_ordinal: 0,
        };
        crate::card_events::handle_moonshine_chosen(
            &mut ctx,
            &chosen,
            food_cost,
            num_players,
            decision,
        )?;
        let mut child = slot;
        if child.is_none()
            && self.public.players[pending.player]
                .played_cards
                .iter()
                .any(|id| id == &chosen)
            && self.card_set.definition(&chosen).is_some_and(|card| {
                card.effects.iter().any(|effect| {
                    matches!(effect, crate::cards::CardEffect::OnPlaySiteManagerPurchase)
                })
            })
        {
            let options = self.site_manager_options(pending.player)?;
            if !options.is_empty() {
                child = Some(PendingDecision::new(
                    0,
                    pending.player,
                    PendingKind::SiteManagerPurchase { options },
                    String::new(),
                    serde_json::json!({"phase": "After"}),
                ));
            }
        }
        let mut move_ctx = crate::card_zones::CardMoveCtx {
            cards: &mut self.cards,
            players: &mut self.public.players,
            improvement_market: &mut self.public.improvement_market,
        };
        crate::card_zones::handle_post_play_destination(
            &mut move_ctx,
            &self.card_set,
            pending.player,
            "B003",
            num_players,
        )?;
        if let Some(mut child) = child {
            let id = self.next_decision_id;
            self.next_decision_id = id.checked_add(1).ok_or("decision ID overflow")?;
            child.id = id;
            child.state_hash_before = self.state_hash();
            child.continuation = continuation;
            self.pending = Some(child);
        }
        Ok(())
    }

    /// B009 むち (Beating Rod): apply the owner's gain-or-exchange answer.
    fn apply_b009_choice(
        &mut self,
        pending: &PendingDecision,
        payload: &serde_json::Value,
    ) -> Result<(), String> {
        let crate::pending::PendingKind::Custom { payload: offer, .. } = &pending.kind else {
            return Err("B009 decision payload missing".into());
        };
        if offer.get("type").and_then(serde_json::Value::as_str) != Some("b009_choice") {
            return Err("B009 decision payload missing".into());
        }
        let Some(fields) = payload.as_object() else {
            return Err("B009 answer must be an object".into());
        };
        if fields.len() != 2
            || fields.get("type").and_then(serde_json::Value::as_str) != Some("b009_choice")
        {
            return Err("invalid B009 answer fields".into());
        }
        let exchange = match fields.get("choice").and_then(serde_json::Value::as_str) {
            Some("exchange") => true,
            Some("gain") => false,
            _ => return Err("choose gain or exchange for the beating rod".into()),
        };
        let gain_good: crate::model::Good = serde_json::from_value(offer["gain_good"].clone())
            .map_err(|_| "B009 gain good missing")?;
        let gain_amount = offer["gain_amount"]
            .as_u64()
            .ok_or("B009 gain amount missing")? as u32;
        let pay_good: crate::model::Good = serde_json::from_value(offer["pay_good"].clone())
            .map_err(|_| "B009 pay good missing")?;
        let pay_amount = offer["pay_amount"]
            .as_u64()
            .ok_or("B009 pay amount missing")? as u32;
        let animal: crate::model::Animal =
            serde_json::from_value(offer["animal"].clone()).map_err(|_| "B009 animal missing")?;
        crate::card_events::apply_gain_or_exchange_animal(
            &mut self.public.players[pending.player],
            gain_good,
            gain_amount,
            pay_good,
            pay_amount,
            animal,
            &self.card_set.definitions,
            exchange,
        )?;
        let player_count = self.public.players.len();
        let mut move_ctx = crate::card_zones::CardMoveCtx {
            cards: &mut self.cards,
            players: &mut self.public.players,
            improvement_market: &mut self.public.improvement_market,
        };
        crate::card_zones::handle_post_play_destination(
            &mut move_ctx,
            &self.card_set,
            pending.player,
            "B009",
            player_count,
        )?;
        Ok(())
    }

    /// B167 厩舎長 (Stable Sergeant): resolve the optional pay-2-food bundle
    /// (1 sheep + 1 boar + 1 cattle). `confirmed: false` is the printed
    /// 「〜すれば」 declined and changes nothing; acceptance pays and places
    /// all three through `on_play_immediate_batch_ops::apply_b167_stable_master`
    /// on a clone, committed only when every placement succeeds.
    fn apply_b167_stable_master(
        &mut self,
        pending: &PendingDecision,
        payload: &serde_json::Value,
    ) -> Result<(), String> {
        let owner = pending.player;
        if owner >= self.public.players.len()
            || !self.public.players[owner]
                .played_cards
                .iter()
                .any(|id| id == "B167")
        {
            return Err("stale B167 decision".into());
        }
        let kind = payload.get("type").and_then(serde_json::Value::as_str);
        if kind != Some("b167_stable_master") {
            return Err("invalid B167 answer type".into());
        }
        let accept = payload
            .get("confirmed")
            .and_then(serde_json::Value::as_bool)
            .ok_or("B167 answer needs a confirmed accept or decline")?;
        if !accept {
            return Ok(());
        }
        let mut settled = self.public.players[owner].clone();
        if !crate::on_play_immediate_batch_ops::apply_b167_stable_master(
            &mut settled,
            &self.card_set,
        )? {
            return Err("B167 requires 2 food and room for all three animals".into());
        }
        self.public.players[owner] = settled;
        Ok(())
    }

    fn apply_e106_emergency_seller(
        &mut self,
        pending: &PendingDecision,
        payload: &serde_json::Value,
    ) -> Result<(), String> {
        let owner = pending.player;
        if owner >= self.public.players.len()
            || !self.public.players[owner]
                .played_cards
                .iter()
                .any(|id| id == "E106")
        {
            return Err("stale E106 decision".into());
        }
        let fields = payload.as_object().ok_or("E106 answer must be an object")?;
        if fields.len() != 2
            || fields.get("type").and_then(serde_json::Value::as_str)
                != Some("e106_emergency_seller")
        {
            return Err("invalid E106 answer fields".into());
        }
        let sell = fields
            .get("sell")
            .ok_or("missing E106 sale answer")?
            .as_object()
            .ok_or("invalid E106 sale answer")?;
        let mut give: Vec<(Good, u32)> = Vec::new();
        for (key, value) in sell {
            let good = match key.as_str() {
                "wood" => Good::Wood,
                "clay" => Good::Clay,
                "reed" => Good::Reed,
                "stone" => Good::Stone,
                other => return Err(format!("invalid E106 good: {other}")),
            };
            let count = value
                .as_u64()
                .and_then(|count| u32::try_from(count).ok())
                .ok_or("invalid E106 sale count")?;
            if count > 0 {
                give.push((good, count));
            }
        }
        let cap = u32::from(self.public.players[owner].family);
        crate::on_play_immediate_ops::apply_emergency_seller_exchange(
            &mut self.public.players[owner].supply,
            cap,
            &give,
        )
        .map(|_| ())
        .map_err(|error| format!("E106 exchange failed: {error:?}"))
    }

    /// E097 受益者 (Beneficiary): resolve the 3rd-occupation follow-up offer.
    /// The resolution payload names at most one occupation
    /// (`{"card_id": ..., "option": ...?}`) and at most one minor
    /// (`{"card_id": ...}`); each half is independently optional, so both may
    /// be `null` (decline). The occupation must be in the initial quote;
    /// the minor uses the original hand and a fresh quote after occupation. The occupation play
    /// runs through the canonical additive helper at fee 1 — the printed
    /// individual cost plus the 1-food occupation cost stated on E097's own
    /// text (2016 Lookout appendix: a card effect states the occupation cost;
    /// the card's printed cost is the separate individual cost and a food
    /// individual cost cannot be removed). The minor play runs through the
    /// ordinary hand→played minor chain at normal cost. Both execute inside
    /// one snapshot transaction: errors and unsupported nested decisions
    /// restore the paused state unchanged. A granted Paper Knife uses its
    /// existing canonical child continuation.
    fn apply_e097_beneficiary_play(
        &mut self,
        pending: &PendingDecision,
        payload: &serde_json::Value,
    ) -> Result<(), String> {
        let owner = pending.player;
        if owner >= self.public.players.len()
            || !self.public.players[owner]
                .played_cards
                .iter()
                .any(|id| id == "E097")
        {
            return Err("stale E097 decision".into());
        }
        // Keep the frozen occupation candidates, but a successful extra
        // occupation can unlock a held minor (occupation count or income).
        // Validate the actual second play on the updated board, not on its
        // pre-occupation affordability. Reject malformed answers, never turn
        // them into a decline.
        let occupation_candidates: Vec<String> =
            serde_json::from_value(pending.context["occupation_candidates"].clone())
                .map_err(|_| "invalid E097 occupation candidates")?;
        let minor_candidates: Vec<String> =
            serde_json::from_value(pending.context["minor_candidates"].clone())
                .map_err(|_| "invalid E097 minor candidates")?;
        let minor_hand_candidates: Vec<String> =
            serde_json::from_value(pending.context["minor_hand_candidates"].clone())
                .map_err(|_| "invalid E097 minor hand candidates")?;
        let fields = payload.as_object().ok_or("E097 answer must be an object")?;
        if fields.len() != 3
            || fields.get("type").and_then(serde_json::Value::as_str)
                != Some("e097_beneficiary_play")
        {
            return Err("invalid E097 answer fields".into());
        }
        let occupation_value = fields
            .get("occupation")
            .ok_or("missing E097 occupation answer")?;
        let occupation_choice = if occupation_value.is_null() {
            None
        } else {
            let choice = occupation_value
                .as_object()
                .ok_or("invalid E097 occupation answer")?;
            if choice.keys().any(|key| key != "card_id" && key != "option") {
                return Err("invalid E097 occupation answer fields".into());
            }
            let card_id = choice
                .get("card_id")
                .and_then(serde_json::Value::as_str)
                .ok_or("missing E097 occupation card")?
                .to_owned();
            let option = match choice.get("option") {
                None | Some(serde_json::Value::Null) => None,
                Some(value) => Some(value.as_u64().ok_or("invalid E097 occupation option")?),
            };
            Some((card_id, option))
        };
        let minor_value = fields.get("minor").ok_or("missing E097 minor answer")?;
        let minor_choice = if minor_value.is_null() {
            None
        } else {
            let choice = minor_value.as_object().ok_or("invalid E097 minor answer")?;
            if choice.len() != 1 {
                return Err("invalid E097 minor answer fields".into());
            }
            Some(
                choice
                    .get("card_id")
                    .and_then(serde_json::Value::as_str)
                    .ok_or("missing E097 minor card")?
                    .to_owned(),
            )
        };
        if let Some((card_id, _)) = &occupation_choice {
            if !occupation_candidates.contains(card_id) {
                return Err("E097 occupation choice is not an offered candidate".into());
            }
        }
        if let Some(card_id) = &minor_choice {
            let candidates = if occupation_choice.is_some() {
                &minor_hand_candidates
            } else {
                &minor_candidates
            };
            if !candidates.contains(card_id) {
                return Err("E097 minor choice is not an offered candidate".into());
            }
        }
        let original = self.clone();
        let result = (|| -> Result<(), String> {
            // (a) the extra occupation: occupation cost 1 food (additive) plus
            // the selected card's printed individual cost.
            if let Some((card_id, option)) = &occupation_choice {
                let option = option.map(|o| usize::try_from(o).map_err(|_| "option overflow"));
                let option = option.transpose()?;
                self.play_occupation_with_fee(owner, card_id, option, 1, None, None)?;
                if self.pending.is_some() {
                    return Err(
                        "nested decision from the E097 occupation play is not supported".into(),
                    );
                }
            }
            // (b) the minor at its normal cost. (a) may have changed the
            // supply, so the minor is validated and paid after (a) resolves.
            if let Some(card_id) = &minor_choice {
                // A003 is already supported as a granted minor by the
                // canonical Paper Knife parent/child protocol. It is the
                // last of E097's two plays, so no deferred minor remains.
                let paper_knife = card_id == "A003" && Self::e097_work_offer(pending);
                let unplaced_people = self
                    .public
                    .work_quota
                    .get(owner)
                    .copied()
                    .unwrap_or(0)
                    .saturating_sub(self.public.workers_placed.get(owner).copied().unwrap_or(0))
                    .saturating_sub(1);
                let context = crate::cards::CardPlayContext::with_worker_spaces(
                    self.public.round,
                    Some(crate::model::owned_used_spaces(
                        &self.public.used_by_player,
                        owner,
                    )),
                )
                .with_card_counters(self.public.card_accumulations.get(&owner))
                .with_unplaced_people(Some(unplaced_people));
                crate::cards::play_validate_pay_with_plan(crate::cards::PlayValidatePayArgs {
                    set: &self.card_set,
                    hand: &mut self.cards.hands[owner],
                    player: &mut self.public.players[owner],
                    id: card_id,
                    kind: crate::cards::CardKind::MinorImprovement,
                    context,
                    extra_food: 0,
                    substitution_plan: None,
                    cost_option: None,
                    e123_stacks: Some(&mut self.public.card_stacks),
                })?;
                let mut ctx = crate::card_zones::CardMoveCtx {
                    cards: &mut self.cards,
                    players: &mut self.public.players,
                    improvement_market: &mut self.public.improvement_market,
                };
                crate::card_zones::play_from_hand_in_round(
                    &mut ctx,
                    owner,
                    card_id,
                    self.public.round,
                )
                .map_err(|e| e.to_string())?;
                self.load_played_card_stacks(owner, card_id);
                let placements = crate::model::owned_card_play_spaces(
                    &self.public.used_by_player,
                    &self.public.space_occupancy_ledger,
                    owner,
                    card_id,
                    None,
                );
                let placements = if paper_knife {
                    placements.with_granted_paper_knife()
                } else {
                    placements
                };
                crate::card_events::dispatch_play_with_board_spaces(
                    &self.card_set,
                    owner,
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
                    false, // card-granted minor play, not a Major-or-Minor action
                    None,
                    &self.public.accumulations,
                    &mut self.public.card_stacks,
                    &mut self.public.card_uses_game,
                    Some(&mut self.public.animal_accumulations),
                    Some(&mut self.public.space_extra_goods),
                )?;
                if self.pending.is_some() {
                    return Err("nested decision from the E097 minor play is not supported".into());
                }
                // An E097 minor has the same actual on-play engine hooks as a
                // normally purchased minor (card spaces and worker retrieval).
                // This is not a second worker placement.
                self.apply_post_play_engine_effects(owner, card_id, None)?;
                if paper_knife {
                    // The existing child stamps the original E097 work
                    // continuation, does its own genuine draw and passes
                    // A003 left only after the child finishes.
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
                    owner,
                    card_id,
                    num_players,
                )
                .map_err(|e| e.to_string())?;
            }
            Ok(())
        })();
        if result.is_err() {
            *self = original;
        }
        result
    }

    /// C022 籠椅子 (Basket Chair), confirmed follow-up: move the first
    /// person placed this work phase onto this card (origin space
    /// vacated) and grant the immediate extra turn. Two cases, because
    /// the offer pauses before the current placement commits: Case A
    /// (a first record already exists) retrieves and hosts that worker
    /// now; Case B (the playing person will be the first on commit)
    /// arms the `c022::after_commit_marker`, which
    /// `commit_worker_placement` consumes right after recording the
    /// placement. A first person on MeetingPlace cannot move (BGA
    /// restriction recorded in data/bga-card-specs/C022.json): Case A
    /// offers are never created for it, and a Case B confirmation on
    /// MeetingPlace is a no-op. Runs inside the caller's snapshot
    /// transaction, so any failure restores the paused state. A decline
    /// changes nothing.
    fn apply_c022_basket_chair(
        &mut self,
        player: usize,
        completion: &crate::pending::WorkCompletion,
        resolution: &PendingResolution,
        offered_from_space: Option<Space>,
    ) -> Result<(), String> {
        let PendingResolution::Custom { payload } = resolution else {
            return Err("C022 requires a custom resolution".into());
        };
        let confirmed = payload
            .get("confirmed")
            .and_then(serde_json::Value::as_bool)
            .ok_or("C022 resolution missing confirmed flag")?;
        if !confirmed {
            return Ok(());
        }
        if !self.public.players[player]
            .played_cards
            .iter()
            .any(|id| id == "C022")
        {
            return Err("C022 is not in play for this player".into());
        }
        let first = self
            .public
            .round_placement_history
            .records
            .iter()
            .find(|record| record.player == player && record.player_ordinal == 1)
            .map(|record| (record.space, record.status));
        match first {
            Some((space, status)) => {
                if status != crate::worker_relocation::PlacementStatus::Active {
                    return Err("C022 first person is no longer placed".into());
                }
                if space == Space::MeetingPlace {
                    return Err("C022 cannot move a person from MeetingPlace".into());
                }
                if offered_from_space != Some(space) {
                    return Err("C022 offer does not match the first placement".into());
                }
                crate::worker_relocation::retrieve_worker_mid_round(
                    &mut self.public,
                    player,
                    space,
                    crate::worker_relocation::ReturnHomeSpacePolicy::VacateSpace,
                )?;
                crate::worker_relocation::place_worker_on_card(&mut self.public, player, "C022")?;
                self.immediate_extra_worker_player = Some(player);
                Ok(())
            }
            None => {
                // Case B: the playing person becomes the first placement
                // when `resume_post_work` commits this action.
                if completion.action.space == Space::MeetingPlace {
                    return Ok(());
                }
                let key = crate::cards::per_card_generated::c022::after_commit_marker(player);
                self.public.card_uses.insert(key, 1);
                Ok(())
            }
        }
    }

    /// C003 馬車旅行 (Carriage Trip), confirmed follow-up: grant the owner
    /// the immediate extra placement through `immediate_extra_worker_player`.
    /// The offer is created only when a person remains after the current
    /// placement; the check is repeated here inside the caller's snapshot
    /// transaction. A decline changes nothing.
    fn apply_c003_carriage_trip(
        &mut self,
        player: usize,
        resolution: &PendingResolution,
    ) -> Result<(), String> {
        let PendingResolution::Custom { payload } = resolution else {
            return Err("C003 requires a custom resolution".into());
        };
        let confirmed = payload
            .get("confirmed")
            .and_then(serde_json::Value::as_bool)
            .ok_or("C003 resolution missing confirmed flag")?;
        if !confirmed {
            return Ok(());
        }
        let Some(left_neighbor) =
            crate::post_play_destination::left_neighbor_seat(player, self.public.players.len())
        else {
            return Err("C003 was not passed to the left neighbor".into());
        };
        if !self
            .cards
            .hands
            .get(left_neighbor)
            .is_some_and(|hand| hand.iter().any(|id| id == "C003"))
        {
            return Err("C003 was not passed to the left neighbor".into());
        }
        let placed = self.public.workers_placed.get(player).copied().unwrap_or(0);
        let quota = self.public.work_quota.get(player).copied().unwrap_or(0);
        if placed.saturating_add(1) >= quota {
            return Err("C003 requires another unplaced person".into());
        }
        self.immediate_extra_worker_player = Some(player);
        Ok(())
    }

    /// Only the actual E010 home queue may resume a committed move.
    fn valid_straw_hat_followup(
        &self,
        pending: &PendingDecision,
        player: usize,
        completion: &crate::pending::WorkCompletion,
    ) -> bool {
        let Some(parent) = pending.context.get("straw_hat_parent").and_then(|value| {
            serde_json::from_value::<crate::returning_home::StrawHatParent>(value.clone()).ok()
        }) else {
            return false;
        };
        let Some(ordinal) = completion.placement.as_ref().map(|p| p.ordinal) else {
            return false;
        };
        let source = completion.action.space;
        matches!(self.public.round, 3 | 6)
            && parent.last_worker < self.public.players.len()
            && parent.home.stage == crate::returning_home::ReturningHomeStage::ReturningHomeStart
            && self
                .public
                .players
                .get(player)
                .is_some_and(|owner| owner.played_cards.iter().any(|id| id == "E010"))
            && self.public.space_occupant_owner.get(&source) == Some(&player)
            && self.public.space_occupancy_ledger.occupant_count(source) == 1
            && self
                .public
                .round_placement_history
                .records
                .iter()
                .any(|record| {
                    record.player == player
                        && record.player_ordinal == ordinal
                        && record.space == Space::Farmland
                        && record.currently_occupies(source)
                })
    }

    /// Move a worker already relocated by E010 through a B130/B152 follow-up.
    /// The round's original placement ordinal, history and both occupancy
    /// views must agree before and after the move. Never commit another worker.
    fn move_straw_hat_followup_worker(
        &mut self,
        player: usize,
        completion: &crate::pending::WorkCompletion,
        target: Space,
    ) -> Result<u8, String> {
        let source = completion.action.space;
        let ordinal = completion
            .placement
            .as_ref()
            .ok_or("missing Straw Hat placement ordinal")?
            .ordinal;
        let owns_source = self
            .public
            .round_placement_history
            .records
            .iter()
            .rev()
            .find(|r| r.player == player && r.currently_occupies(source))
            .is_some_and(|r| r.player_ordinal == ordinal);
        if !owns_source
            || self.public.space_occupant_owner.get(&source) != Some(&player)
            || self.public.space_occupancy_ledger.occupant_count(source) != 1
        {
            return Err("invalid committed Straw Hat follow-up worker".into());
        }
        crate::worker_relocation::relocate_worker(
            &mut self.public,
            player,
            source,
            target,
            crate::worker_relocation::WorkerRelocationMode::MoveAndVacate {
                ignore_occupancy: false,
            },
        )?;
        self.public
            .space_occupancy_ledger
            .move_latest_worker(source, target, player);
        if self.public.space_occupancy_ledger.occupant_count(target) != 1
            || self.public.space_occupant_owner.get(&target) != Some(&player)
            || !self.public.round_placement_history.records.iter().any(|r| {
                r.player == player && r.player_ordinal == ordinal && r.currently_occupies(target)
            })
        {
            return Err("invalid relocated Straw Hat follow-up worker".into());
        }
        Ok(ordinal)
    }

    /// B130 汎農 (Full Peasant), confirmed follow-up: pay the printed food,
    /// execute the sibling space's core action with the same person, run its
    /// post-work card effects, and rewrite the pending completion onto the
    /// sibling space so `resume_post_work` commits the placement there
    /// (the first space is vacated and never enters `used`). Runs inside
    /// the caller's snapshot transaction, so any failure restores the
    /// paused state unchanged. A decline changes nothing.
    fn apply_b130_full_peasant(
        &mut self,
        player: usize,
        completion: &mut crate::pending::WorkCompletion,
        resolution: &PendingResolution,
        relocated: bool,
    ) -> Result<Option<(PendingDecision, crate::pending::ChainStep)>, String> {
        let PendingResolution::Custom { payload } = resolution else {
            return Err("B130 requires a custom resolution".into());
        };
        let confirmed = payload
            .get("confirmed")
            .and_then(serde_json::Value::as_bool)
            .ok_or("B130 resolution missing confirmed flag")?;
        if !confirmed {
            return Ok(None);
        }
        let first_space = completion.action.space;
        let other_space = match first_space {
            Space::Fencing => Space::GrainUtilization,
            Space::GrainUtilization => Space::Fencing,
            _ => return Err("B130 requires the Fencing/Grain Utilization pair".into()),
        };
        if self.public.used.contains(&other_space)
            || self.public.space_occupancy_ledger.is_occupied(other_space)
        {
            return Err("B130 sibling space is no longer empty".into());
        }
        let (cost_good, cost_amount, max_per_turn) = self.public.players[player]
            .played_cards
            .iter()
            .find_map(|id| {
                let card = self.card_set.definition(id)?;
                card.effects.iter().find_map(|effect| match effect {
                    crate::cards::CardEffect::AfterWorkerMoveSamePersonToOtherSpace {
                        cost_good,
                        cost_amount,
                        max_per_turn,
                        ..
                    } => Some((*cost_good, *cost_amount, *max_per_turn)),
                    _ => None,
                })
            })
            .ok_or("B130 is not in play for this player")?;
        let ordinal = completion
            .placement
            .as_ref()
            .map_or(self.public.workers_placed[player] + 1, |p| p.ordinal);
        let key = crate::pending::full_peasant_turn_key(player, self.public.round, ordinal);
        let spent = self.public.card_uses.get(&key).copied().unwrap_or(0);
        if spent >= max_per_turn {
            return Err("B130 already used this turn".into());
        }
        if self.public.players[player].supply.get(cost_good) < cost_amount {
            return Err("B130 requires the printed food payment".into());
        }
        let detail: crate::engine::Detail = match payload.get("detail") {
            Some(value) => serde_json::from_value(value.clone())
                .map_err(|e| format!("B130 sibling detail is invalid: {e}"))?,
            None => match other_space {
                Space::Fencing => {
                    let cell = crate::engine::single_cell_pasture(&self.public.players[player])
                        .ok_or("B130 has no legal fencing detail")?;
                    crate::engine::Detail::Fence {
                        pastures: vec![vec![cell]],
                    }
                }
                // Grain Utilization has no legal empty detail ("must sow
                // or bake"), so the deterministic fallback bakes one grain
                // when the owner can; otherwise confirmation needs an
                // explicit detail from the caller.
                Space::GrainUtilization => {
                    if self.public.players[player].supply.grain == 0
                        || !crate::engine::can_bake_bread(&self.public.players[player])
                    {
                        return Err("B130 requires an explicit Grain Utilization detail".into());
                    }
                    crate::engine::Detail::Sow {
                        plantings: vec![],
                        bake: 1,
                    }
                }
                _ => return Err("B130 sibling space has no default detail".into()),
            },
        };
        let detail_ok = match other_space {
            Space::Fencing => matches!(
                detail,
                crate::engine::Detail::Fence { .. } | crate::engine::Detail::FenceDetailed { .. }
            ),
            _ => matches!(
                detail,
                crate::engine::Detail::Sow { .. }
                    | crate::engine::Detail::SowDetailed { .. }
                    | crate::engine::Detail::AgrarianFences { .. }
                    | crate::engine::Detail::BakeWithSources { .. }
            ),
        };
        if !detail_ok {
            return Err("B130 detail does not match the sibling space".into());
        }
        if let crate::engine::Detail::BakeWithSources { baking } = &detail {
            // The ordinary typed bake route is not itself a work placement
            // here. Reuse only its actual registered-source kernel, holding
            // nested optional pre/post-bake exchanges until the continuation
            // can represent their decisions.
            if !baking.iter().any(|entry| {
                matches!(
                    entry.source,
                    crate::baking_capability::BakingSource::Minor(_)
                )
            }) || !crate::baking_capability::can_open_typed_bake_grant(
                self.card_set.card_set(),
                &self.public.players[player],
            ) {
                return Err("B130 registered bake requires a legal explicit source quote".into());
            }
        }
        self.public.players[player]
            .supply
            .pay(cost_good, cost_amount)?;
        self.public.card_uses.insert(key, spent + 1);
        let before = self.public.players[player].clone();
        let second = crate::engine::Action {
            space: other_space,
            detail,
        };
        // E010 already committed this person on the trigger space. Move
        // that exact worker again, without consuming a placement or changing
        // its ordinal. Ordinary pending placements retain the original path.
        let moved_ordinal = if relocated {
            Some(self.move_straw_hat_followup_worker(player, completion, other_space)?)
        } else {
            None
        };
        let moved_goods = self.public.accumulations.clone();
        let moved_animals = self.public.animal_accumulations.clone();
        self.execute_worker_with_field_gains(&before, &second)?;
        let goods = if relocated {
            moved_goods
        } else {
            self.public.accumulations.clone()
        };
        let animals = if relocated {
            moved_animals
        } else {
            self.public.animal_accumulations.clone()
        };
        let (transition, step) = if relocated && self.pending.is_some() {
            (
                Transition::Paused(Box::new(self.pending.take().expect("checked pending"))),
                Some(crate::pending::ChainStep::AfterWorker),
            )
        } else {
            self.apply_post_work_card_effects(
                player,
                &second,
                &before,
                moved_ordinal.map_or(crate::engine::PostWorkMode::Commit(false), |ordinal| {
                    crate::engine::PostWorkMode::Relocated(ordinal, true)
                }),
                &goods,
                &animals,
            )?
        };
        if !relocated && !matches!(transition, Transition::Completed) {
            return Err("unresolved B130 follow-up choice".into());
        }
        if let Some(ordinal) = moved_ordinal {
            completion.previous_player = before;
            completion.placement = Some(crate::pending::PlacementSnapshot {
                ordinal,
                accumulations: goods,
                animal_accumulations: animals,
            });
        }
        completion.action = second;
        let child = match transition {
            Transition::Paused(child) => Some(*child),
            Transition::Completed if relocated => self.pending.take(),
            Transition::Completed => None,
        };
        Ok(child.map(|child| {
            (
                child,
                step.unwrap_or(crate::pending::ChainStep::AfterWorker),
            )
        }))
    }

    /// E053 ボアスピア (Boar Spear), confirmed conversion: convert `count` of
    /// the wild boars gained by the current work action into 4 food each.
    /// `count == 0` is the printed decline and changes nothing. The converted
    /// boars are removed from the owner's livestock directly, so the
    /// conversion never needs pasture/house capacity (the printed bypass).
    /// E103 Wolf: confirmed top-good take. `accept == false` is the printed
    /// decline and changes nothing. Accepting pops the current top good of
    /// this card's pile into the owner's supply (credited directly, so the
    /// moved good never re-fires the trigger) and places 1 wild boar through
    /// the ordinary `place_animals` funnel, so accommodation rules apply.
    /// The offer payload's good is re-checked against the live top, an
    /// emptied stack entry is pruned, and a shortage anywhere errors with
    /// the caller's snapshot transaction leaving the paused state intact.
    fn apply_e103_wolf_take(
        &mut self,
        pending: &PendingDecision,
        payload: &serde_json::Value,
    ) -> Result<(), String> {
        let PendingKind::Custom { payload: offer, .. } = &pending.kind else {
            return Err("E103 requires a custom offer".into());
        };
        let accept = payload
            .get("accept")
            .and_then(serde_json::Value::as_bool)
            .ok_or("E103 resolution missing accept flag")?;
        if !accept {
            return Ok(());
        }
        let good_name = offer
            .get("good")
            .and_then(serde_json::Value::as_str)
            .ok_or("E103 offer missing good")?;
        let good = crate::cards::per_card_generated::e103::good_from_name(good_name)
            .ok_or("E103 offer carries an unknown good")?;
        let player_idx = pending.player;
        let top =
            crate::cards::per_card_generated::e103::top_good(&self.public.card_stacks, player_idx)
                .ok_or("E103 pile is empty")?;
        if top != good {
            return Err("E103 top good changed since the offer".into());
        }
        let key = crate::card_stack::CardStackKey {
            player: player_idx,
            card_id: crate::cards::per_card_generated::e103::CARD_ID.to_owned(),
        };
        let stack = self
            .public
            .card_stacks
            .get_mut(&key)
            .ok_or("E103 pile is missing")?;
        let popped = stack.pop().map_err(|e| e.to_string())?;
        if !matches!(popped, crate::card_stack::CardStackToken::Good(g) if g == good) {
            return Err("E103 pile top is not the offered good".into());
        }
        let emptied = stack.is_empty();
        if emptied {
            self.public.card_stacks.remove(&key);
        }
        let owner = &mut self.public.players[player_idx];
        let next = owner
            .supply
            .get(good)
            .checked_add(1)
            .ok_or("resource overflow")?;
        owner.supply.set(good, next);
        let plan = crate::card_events::auto_animal_plan(owner, crate::model::Animal::Boar, 1);
        if let Err(e) = crate::engine::place_animals(owner, &plan, 1, &self.card_set.definitions) {
            // Atomic resolution: undo the pile pop and the credited good so a
            // failed boar placement leaves the pre-offer state untouched.
            owner
                .supply
                .set(good, owner.supply.get(good).saturating_sub(1));
            if emptied {
                self.public.card_stacks.insert(
                    key.clone(),
                    crate::card_stack::CardStack::new_stack(vec![popped]),
                );
            } else if let Some(stack) = self.public.card_stacks.get_mut(&key) {
                let _ = stack.push(popped);
            }
            return Err(format!("E103 boar placement failed: {e}"));
        }
        Ok(())
    }
    fn apply_e053_boar_spear_convert(
        &mut self,
        pending: &PendingDecision,
        payload: &serde_json::Value,
    ) -> Result<(), String> {
        let PendingKind::Custom { payload: offer, .. } = &pending.kind else {
            return Err("E053 requires a custom offer".into());
        };
        let max_boars = offer
            .get("max_boars")
            .and_then(serde_json::Value::as_u64)
            .and_then(|value| u32::try_from(value).ok())
            .ok_or("E053 offer missing max_boars")?;
        let count = payload
            .get("count")
            .and_then(serde_json::Value::as_u64)
            .and_then(|value| u32::try_from(value).ok())
            .ok_or("E053 resolution missing count")?;
        if count > max_boars {
            return Err("E053 cannot convert more boars than were gained".into());
        }
        if count == 0 {
            return Ok(());
        }
        crate::cards::per_card_generated::e053::convert_boars_to_food(
            &mut self.public.players[pending.player],
            count,
        )
    }

    /// B152 駆け出し画家 (Junior Artist), confirmed follow-up: pay the
    /// printed food, execute the chosen empty target space's core action
    /// with the same person (Traveling Players takes its accumulation with
    /// `Detail::None`; Lessons plays the confirmed occupation for its normal
    /// fee), run the target's post-work card effects, and rewrite the
    /// pending completion onto the target so `resume_post_work` commits the
    /// placement there — Day Laborer is vacated and never enters `used`.
    /// A decline changes nothing. Runs inside the caller's snapshot
    /// transaction, so any failure restores the paused state unchanged.
    fn apply_b152_junior_artist(
        &mut self,
        player: usize,
        completion: &mut crate::pending::WorkCompletion,
        resolution: &PendingResolution,
        relocated: bool,
    ) -> Result<Option<(PendingDecision, crate::pending::ChainStep)>, String> {
        let PendingResolution::Custom { payload } = resolution else {
            return Err("B152 requires a custom resolution".into());
        };
        let confirmed = payload
            .get("confirmed")
            .and_then(serde_json::Value::as_bool)
            .ok_or("B152 resolution missing confirmed flag")?;
        if !confirmed {
            return Ok(None);
        }
        let (trigger_space, target_spaces, cost_good, cost_amount) = self.public.players[player]
            .played_cards
            .iter()
            .find_map(|id| {
                let card = self.card_set.definition(id)?;
                card.effects.iter().find_map(|effect| match effect {
                    crate::cards::CardEffect::AfterWorkerMoveSamePersonToChoiceSpace {
                        trigger_space,
                        target_spaces,
                        cost_good,
                        cost_amount,
                    } => Some((
                        *trigger_space,
                        target_spaces.clone(),
                        *cost_good,
                        *cost_amount,
                    )),
                    _ => None,
                })
            })
            .ok_or("B152 is not in play for this player")?;
        if completion.action.space != trigger_space {
            return Err("B152 requires the printed trigger space".into());
        }
        let target_space: Space = match payload.get("target_space") {
            Some(value) => serde_json::from_value(value.clone())
                .map_err(|e| format!("B152 target space is invalid: {e}"))?,
            None => return Err("B152 resolution missing target_space".into()),
        };
        if !target_spaces.contains(&target_space) {
            return Err("B152 target space is not printed on the card".into());
        }
        if self.public.used.contains(&target_space)
            || self.public.space_occupancy_ledger.is_occupied(target_space)
        {
            return Err("B152 target space is no longer empty".into());
        }
        let detail: crate::engine::Detail = match payload.get("detail") {
            Some(value) => serde_json::from_value(value.clone())
                .map_err(|e| format!("B152 target detail is invalid: {e}"))?,
            // Traveling Players is a pure accumulation take with no detail;
            // Lessons has no deterministic occupation selection, so it needs
            // an explicit detail from the caller (the B130 Grain Utilization
            // precedent).
            None => match target_space {
                Space::TravelingPlayers => crate::engine::Detail::None,
                _ => return Err("B152 requires an explicit Lessons detail".into()),
            },
        };
        let detail_ok = match target_space {
            Space::TravelingPlayers => matches!(detail, crate::engine::Detail::None),
            Space::Lessons | Space::ExtraLessons => matches!(
                detail,
                crate::engine::Detail::PlayOccupation { .. }
                    | crate::engine::Detail::PlayOccupationChoice { .. }
                    | crate::engine::Detail::PlayOccupationWithRoundSpaces { .. }
            ),
            _ => false,
        };
        if !detail_ok {
            return Err("B152 detail does not match the target space".into());
        }
        self.public.players[player]
            .supply
            .pay(cost_good, cost_amount)?;
        let before = self.public.players[player].clone();
        let second = crate::engine::Action {
            space: target_space,
            detail,
        };
        // E010 already committed this person on the trigger space. Move
        // that exact worker again, without consuming a placement or changing
        // its ordinal. Ordinary pending placements retain the original path.
        let moved_ordinal = if relocated {
            Some(self.move_straw_hat_followup_worker(player, completion, target_space)?)
        } else {
            None
        };
        let moved_goods = self.public.accumulations.clone();
        let moved_animals = self.public.animal_accumulations.clone();
        self.execute_worker_with_field_gains(&before, &second)?;
        let goods = if relocated {
            moved_goods
        } else {
            self.public.accumulations.clone()
        };
        let animals = if relocated {
            moved_animals
        } else {
            self.public.animal_accumulations.clone()
        };
        let (transition, step) = if relocated && self.pending.is_some() {
            (
                Transition::Paused(Box::new(self.pending.take().expect("checked pending"))),
                Some(crate::pending::ChainStep::AfterWorker),
            )
        } else {
            self.apply_post_work_card_effects(
                player,
                &second,
                &before,
                moved_ordinal.map_or(crate::engine::PostWorkMode::Commit(false), |ordinal| {
                    crate::engine::PostWorkMode::Relocated(ordinal, true)
                }),
                &goods,
                &animals,
            )?
        };
        if !relocated && !matches!(transition, Transition::Completed) {
            return Err("unresolved B152 follow-up choice".into());
        }
        if let Some(ordinal) = moved_ordinal {
            completion.previous_player = before;
            completion.placement = Some(crate::pending::PlacementSnapshot {
                ordinal,
                accumulations: goods,
                animal_accumulations: animals,
            });
        }
        completion.action = second;
        let child = match transition {
            Transition::Paused(child) => Some(*child),
            Transition::Completed if relocated => self.pending.take(),
            Transition::Completed => None,
        };
        Ok(child.map(|child| {
            (
                child,
                step.unwrap_or(crate::pending::ChainStep::AfterWorker),
            )
        }))
    }

    /// B150 大規模農家 (Large-Scale Farmer), confirmed follow-up: pay 1 food,
    /// execute the other space's core action with the same person, run its
    /// post-work card effects, and rewrite the completion onto that space so
    /// the first space is vacated. A decline changes nothing.
    fn apply_b150_move(
        &mut self,
        player: usize,
        completion: &mut crate::pending::WorkCompletion,
        resolution: &PendingResolution,
    ) -> Result<Option<(PendingDecision, crate::pending::ChainStep)>, String> {
        use crate::cards::per_card_generated::b150;
        let PendingResolution::Custom { payload } = resolution else {
            return Err("B150 requires a custom resolution".into());
        };
        let confirmed = payload
            .get("confirmed")
            .and_then(serde_json::Value::as_bool)
            .ok_or("B150 resolution missing confirmed flag")?;
        if !confirmed {
            return Ok(None);
        }
        let owns_b150 = self.public.players[player].played_cards.iter().any(|id| {
            self.card_set.definition(id).is_some_and(|card| {
                card.effects.iter().any(|effect| {
                    matches!(
                        effect,
                        crate::cards::CardEffect::Passive {
                            rule: crate::cards::PassiveRule::LargeScaleFarmer
                        }
                    )
                })
            })
        });
        if !owns_b150 {
            return Err("B150 is not in play for this player".into());
        }
        let first_space = completion.action.space;
        let target_space = b150::other_space(first_space)
            .ok_or("B150 requires Farm Expansion or Major Improvement")?;
        if self.public.used.contains(&target_space)
            || self.public.space_occupancy_ledger.is_occupied(target_space)
        {
            return Err("B150 other space is no longer empty".into());
        }
        let food = self.public.players[player].supply.get(Good::Food);
        if food < b150::MOVE_FOOD_COST {
            return Err("B150 requires 1 food to move to the other space".into());
        }
        let detail = match payload.get("detail") {
            Some(value) if !value.is_null() => serde_json::from_value(value.clone())
                .map_err(|e| format!("B150 second detail is invalid: {e}"))?,
            _ => self.b150_default_detail(target_space)?,
        };
        self.public.players[player]
            .supply
            .set(Good::Food, food - b150::MOVE_FOOD_COST);
        self.public.card_uses.insert(
            crate::pending::b150_turn_key(
                player,
                self.public.round,
                self.public.workers_placed[player] + 1,
            ),
            1,
        );
        let before = self.public.players[player].clone();
        let second = crate::engine::Action {
            space: target_space,
            detail,
        };
        self.execute_worker_with_field_gains(&before, &second)?;
        let goods = self.public.accumulations.clone();
        let animals = self.public.animal_accumulations.clone();
        let (transition, step) = self.apply_post_work_card_effects(
            player,
            &second,
            &before,
            crate::engine::PostWorkMode::Commit(false),
            &goods,
            &animals,
        )?;
        completion.action = second;
        match transition {
            Transition::Completed => Ok(None),
            Transition::Paused(child) => Ok(Some((
                *child,
                step.unwrap_or(crate::pending::ChainStep::AfterWorker),
            ))),
        }
    }

    /// Deterministic legal detail for B150's second space when the caller
    /// confirms without choosing one: an affordable Major Improvement, or a
    /// room / stable on the Farm Expansion space's first legal site.
    fn b150_default_detail(&self, space: Space) -> Result<crate::engine::Detail, String> {
        let hints = self.detail_hints(space);
        if space == Space::MajorImprovement {
            let improvement = hints
                .improvements
                .first()
                .copied()
                .ok_or("B150 requires an explicit Major Improvement detail")?;
            return Ok(crate::engine::Detail::Buy {
                improvement,
                instant_bake: 0,
            });
        }
        if space == Space::FarmExpansion {
            if let Some(&cell) = hints.room_cells.first() {
                return Ok(crate::engine::Detail::Build {
                    rooms: vec![cell],
                    stables: vec![],
                });
            }
            if let Some(&cell) = hints.stable_cells.first() {
                return Ok(crate::engine::Detail::Build {
                    rooms: vec![],
                    stables: vec![cell],
                });
            }
        }
        Err("B150 requires an explicit detail for the other space".into())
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

    /// D161 キャベツ買い: resolve the owner's buy/decline answer after a
    /// completed renovation. Both answers re-validate the frozen renovation
    /// receipt, context, and continuation (including the executed action and
    /// post-play zone state for `RenovateAndPlayMinor`). Accepting pays the
    /// verified price and grants 1 vegetable atomically; declining changes
    /// nothing.
    fn apply_d161_cabbage_buyer_offer(
        &mut self,
        pending: &PendingDecision,
        answer: &serde_json::Value,
    ) -> Result<(), String> {
        use crate::other_player_interrupt_t3_ops::{
            d161_buy_vegetable, d161_price, d161_renovation_receipt, D161ImprovementSize,
            D161RenovationReceipt, OtherPlayerInterruptCardKind,
        };
        let accept = answer
            .as_object()
            .filter(|fields| fields.len() == 1)
            .and_then(|fields| fields.get("accept"))
            .and_then(serde_json::Value::as_bool)
            .ok_or("D161 answer must be {\"accept\": bool}")?;
        let (source_card, offer) = pending
            .d161_cabbage_buyer_offer()
            .ok_or("D161 offer is not a custom decision")?;
        let actor = offer["actor_seat"]
            .as_u64()
            .and_then(|seat| usize::try_from(seat).ok())
            .ok_or("D161 offer is missing the acting seat")?;
        let from_house: crate::model::House =
            serde_json::from_value(offer["from_house"].clone())
                .map_err(|_| "D161 offer names an unknown previous house".to_string())?;
        let to_house: crate::model::House = serde_json::from_value(offer["to_house"].clone())
            .map_err(|_| "D161 offer names an unknown house".to_string())?;
        if from_house == to_house {
            return Err("D161 requires an actual renovation".into());
        }
        let size: D161ImprovementSize =
            serde_json::from_value(offer["improvement_size"].clone())
                .map_err(|_| "D161 offer names an unknown improvement size".to_string())?;
        let receipt: D161RenovationReceipt =
            serde_json::from_value(offer["improvement_receipt"].clone())
                .map_err(|_| "D161 offer is missing a valid improvement receipt".to_string())?;
        if receipt.size() != size {
            return Err("D161 offer improvement size does not match its receipt".into());
        }
        if offer["price"].as_u64() != Some(u64::from(d161_price(size))) {
            return Err("D161 offer price does not match its improvement size".into());
        }
        if pending.context["card"].as_str() != Some(source_card.as_str())
            || pending.context["actor_seat"].as_u64() != Some(actor as u64)
            || pending.context["from_house"] != offer["from_house"]
            || pending.context["to_house"] != offer["to_house"]
            || pending.context["improvement_size"] != offer["improvement_size"]
            || pending.context["improvement_receipt"] != offer["improvement_receipt"]
            || pending.context["price"] != offer["price"]
        {
            return Err("D161 payload and renovation context disagree".into());
        }
        // Both answers require the same committed renovation continuation.
        let (previous_player, renovation_action) = match &pending.continuation {
            crate::pending::Continuation::PostWork {
                player, completion, ..
            } => {
                if *player != actor {
                    return Err("D161 actor does not match the renovation continuation".into());
                }
                (&completion.previous_player, Some(&completion.action))
            }
            crate::pending::Continuation::FreeRenovation {
                player, previous, ..
            } => {
                if *player != actor {
                    return Err("D161 actor does not match the renovation continuation".into());
                }
                (previous.as_ref(), None)
            }
            _ => return Err("D161 offer is not attached to a renovation".into()),
        };
        if previous_player.house != from_house {
            return Err("D161 renovation receipt does not match its continuation".into());
        }
        let owner_seat = pending.player;
        let owner = self
            .public
            .players
            .get(owner_seat)
            .ok_or_else(|| format!("D161 owner {owner_seat} is not a valid player"))?;
        if !owner.played_cards.iter().any(|id| id == source_card) {
            return Err("D161 owner no longer holds the card".into());
        }
        let source_definition = self
            .card_set
            .definition(source_card)
            .ok_or("D161 source card is not in the active card set")?;
        if !source_definition.effects.iter().any(|effect| {
            matches!(
                effect,
                crate::cards::CardEffect::OtherPlayerInterruptCard {
                    kind: OtherPlayerInterruptCardKind::D161CabbageBuyer,
                }
            )
        }) {
            return Err("D161 source card does not declare the purchase".into());
        }
        let actor_player = self
            .public
            .players
            .get(actor)
            .ok_or_else(|| format!("D161 acting player {actor} is not a valid player"))?;
        if actor_player.house != to_house {
            return Err("D161 renovation receipt does not match the live house".into());
        }
        let expected_receipt = d161_renovation_receipt(
            renovation_action,
            &self.card_set,
            actor,
            previous_player,
            actor_player,
            &self.cards,
            self.public.players.len(),
        )?;
        if expected_receipt.as_ref() != Some(&receipt) {
            return Err("D161 improvement receipt does not match the executed action".into());
        }
        if !accept {
            return Ok(());
        }
        let mut next_owner = owner.clone();
        d161_buy_vegetable(&mut next_owner, size)?;
        self.public.players[owner_seat] = next_owner;
        Ok(())
    }

    /// C153 原型製作者: resolve the card owner's answer to another seat's
    /// completed renovation. The frozen from/to receipt and the live actor
    /// house are checked before either answer is accepted. Acceptance pays
    /// exactly 2 wood and grants grain, food and one bonus point atomically;
    /// decline changes nothing.
    fn apply_c153_pattern_maker_offer(
        &mut self,
        pending: &PendingDecision,
        answer: &serde_json::Value,
    ) -> Result<(), String> {
        let (source_card, offer) = pending
            .c153_pattern_maker_offer()
            .ok_or("C153 offer is not a custom decision")?;
        if !answer.as_object().is_some_and(|fields| fields.len() == 1) {
            return Err("C153 answer must be {\"confirmed\": bool}".into());
        }
        let confirmed = answer["confirmed"]
            .as_bool()
            .ok_or("C153 answer must be {\"confirmed\": bool}")?;
        let actor = offer["actor_seat"]
            .as_u64()
            .and_then(|seat| usize::try_from(seat).ok())
            .ok_or("C153 offer is missing the acting seat")?;
        let from_house: crate::model::House =
            serde_json::from_value(offer["from_house"].clone())
                .map_err(|_| "C153 offer names an unknown previous house")?;
        let to_house: crate::model::House = serde_json::from_value(offer["to_house"].clone())
            .map_err(|_| "C153 offer names an unknown resulting house")?;
        if actor == pending.player || from_house == to_house {
            return Err("C153 requires another player's actual renovation".into());
        }
        if pending.context["card"].as_str() != Some(source_card.as_str())
            || pending.context["actor_seat"].as_u64() != Some(actor as u64)
            || pending.context["from_house"] != offer["from_house"]
            || pending.context["to_house"] != offer["to_house"]
        {
            return Err("C153 payload and renovation context disagree".into());
        }
        // Both answers require the same committed renovation receipt. A
        // continuation-less or forged Custom payload is not a presented C153
        // offer, even for a decline.
        let previous_house = match &pending.continuation {
            crate::pending::Continuation::PostWork {
                player, completion, ..
            } => {
                if *player != actor {
                    return Err("C153 actor does not match the renovation continuation".into());
                }
                completion.previous_player.house
            }
            crate::pending::Continuation::FreeRenovation {
                player, previous, ..
            } => {
                if *player != actor {
                    return Err("C153 actor does not match the renovation continuation".into());
                }
                previous.house
            }
            _ => return Err("C153 offer is not attached to a renovation".into()),
        };
        if previous_house != from_house {
            return Err("C153 renovation receipt does not match its continuation".into());
        }
        let owner = self
            .public
            .players
            .get(pending.player)
            .ok_or_else(|| format!("C153 owner {} is not a valid player", pending.player))?;
        if !owner.played_cards.iter().any(|id| id == source_card) {
            return Err("C153 owner no longer holds the card".into());
        }
        let source_definition = self
            .card_set
            .definition(source_card)
            .ok_or("C153 source card is not in the active card set")?;
        if !source_definition.effects.iter().any(|effect| {
            matches!(
                effect,
                crate::cards::CardEffect::OtherPlayerInterruptCard {
                    kind:
                        crate::other_player_interrupt_t3_ops::OtherPlayerInterruptCardKind::C153PatternMaker,
                }
            )
        }) {
            return Err("C153 source card does not declare the exchange".into());
        }
        let actor_player = self
            .public
            .players
            .get(actor)
            .ok_or_else(|| format!("C153 acting player {actor} is not a valid player"))?;
        if actor_player.house != to_house {
            return Err("C153 renovation receipt does not match the live house".into());
        }
        if !confirmed {
            return Ok(());
        }
        if owner.supply.get(Good::Wood) < 2 {
            return Err("C153 exchange requires 2 wood".into());
        }
        let mut next_owner = owner.clone();
        crate::other_player_interrupt_t3_ops::c153_exchange_on_other_renovation(
            &mut next_owner,
            actor,
            pending.player,
        )?;
        self.public.players[pending.player] = next_owner;
        crate::card_events::settle_game_grain_receipt(
            self,
            pending.player,
            1,
            crate::trigger_phase::GainSource::CardEffect,
        )?;
        Ok(())
    }

    /// A128 岸辺の建築士 (Riparian Builder): resolve the owner's answer to
    /// another player's Reed Bank use. `{"cell": null}` is the printed
    /// decline and changes nothing; `{"cell": n}` builds the discounted room
    /// on the chosen cell. The cell must have been offered and is re-validated
    /// against the current farm, the acting seat and trigger space are
    /// re-validated against the frozen offer, and the discounted cost is paid
    /// atomically by the engine helper.
    fn apply_a128_riparian_builder_offer(
        &mut self,
        pending: &PendingDecision,
        answer: &serde_json::Value,
    ) -> Result<(), String> {
        let object = answer
            .as_object()
            .ok_or("A128 answer must be a JSON object")?;
        if object.keys().any(|key| key != "cell") || object.len() != 1 {
            return Err("A128 answer must be exactly {\"cell\": number | null}".into());
        }
        let cell = &object["cell"];
        if cell.is_null() {
            return Ok(());
        }
        let chosen = cell
            .as_u64()
            .and_then(|index| usize::try_from(index).ok())
            .ok_or("A128 chosen cell must be a farm cell index")?;
        let Some((source_card, offer)) = pending.a128_riparian_builder_offer() else {
            return Err("A128 offer is not a custom decision".into());
        };
        let actor = offer
            .get("actor")
            .and_then(serde_json::Value::as_u64)
            .and_then(|seat| usize::try_from(seat).ok())
            .ok_or("A128 offer is missing the acting seat")?;
        let space: Space = serde_json::from_value(
            offer
                .get("space")
                .cloned()
                .ok_or("A128 offer is missing the trigger space")?,
        )
        .map_err(|_| "A128 offer names an unknown trigger space".to_string())?;
        if space != Space::ReedBank {
            return Err("A128 triggers only on Reed Bank".into());
        }
        let owner_seat = pending.player;
        if owner_seat == actor {
            return Err("A128 triggers only when another player uses Reed Bank".into());
        }
        if self.public.players.get(actor).is_none() {
            return Err(format!("A128 acting player {actor} is not a valid player"));
        }
        if !self
            .public
            .players
            .get(owner_seat)
            .is_some_and(|owner| owner.played_cards.iter().any(|id| id == source_card))
        {
            return Err("A128 owner no longer holds the card".into());
        }
        let offered = offer
            .get("valid_cells")
            .and_then(serde_json::Value::as_array)
            .ok_or("A128 offer is missing its valid cells")?;
        if !offered
            .iter()
            .any(|offered_cell| offered_cell.as_u64() == Some(chosen as u64))
        {
            return Err("A128 chosen cell was not offered".into());
        }
        crate::other_player_interrupt_t3_ops::a128_build_discounted_room_at(
            &mut self.public.players[owner_seat],
            actor,
            owner_seat,
            space,
            chosen,
        )?;
        Ok(())
    }

    /// A154 主計官 (Paymaster): resolve the owner's accept/decline answer for
    /// another player's food accumulation space use. Accepting gives the actor
    /// 1 grain from the owner's supply and awards the owner 1 bonus point;
    /// declining changes nothing. Every accepted step is re-validated against
    /// the live state (played A154, trigger space, distinct seats, grain).
    fn apply_a154_paymaster_offer(
        &mut self,
        pending: &PendingDecision,
        answer: &serde_json::Value,
    ) -> Result<(), String> {
        let accept = answer
            .get("accept")
            .and_then(serde_json::Value::as_bool)
            .ok_or("A154 answer must be {\"accept\": bool}")?;
        if !accept {
            return Ok(());
        }
        let Some((source_card, offer)) = pending.a154_paymaster_offer() else {
            return Err("A154 offer is not a custom decision".into());
        };
        let actor = offer
            .get("actor")
            .and_then(serde_json::Value::as_u64)
            .and_then(|seat| usize::try_from(seat).ok())
            .ok_or("A154 offer is missing the acting seat")?;
        let space: Space = serde_json::from_value(
            offer
                .get("space")
                .cloned()
                .ok_or("A154 offer is missing the trigger space")?,
        )
        .map_err(|_| "A154 offer names an unknown trigger space".to_string())?;
        if !matches!(space, Space::Fishing | Space::TravelingPlayers) {
            return Err("A154 triggers only on Fishing or Traveling Players".into());
        }
        let owner_seat = pending.player;
        if owner_seat == actor {
            return Err("A154 triggers only when another player uses the space".into());
        }
        if !self
            .public
            .players
            .get(owner_seat)
            .is_some_and(|owner| owner.played_cards.iter().any(|id| id == source_card))
        {
            return Err("A154 owner no longer holds the card".into());
        }
        if self.public.players.get(actor).is_none() {
            return Err(format!("A154 acting player {actor} is not a valid player"));
        }
        let (owner_slot, actor_slot) = if owner_seat < actor {
            let (left, right) = self.public.players.split_at_mut(actor);
            (&mut left[owner_seat], &mut right[0])
        } else {
            let (left, right) = self.public.players.split_at_mut(owner_seat);
            (&mut right[0], &mut left[actor])
        };
        crate::other_player_interrupt_t3_ops::a154_on_other_food_accumulation(
            owner_slot, actor_slot, actor, owner_seat, space,
        )?;
        Ok(())
    }

    /// C167 家畜買い取り人: resolve the owner's optional purchase after
    /// another player's Fencing action. The answer is `{ "accept": false }`
    /// to decline, or `{ "accept": true, "animal": "sheep" | "boar" |
    /// "cattle" }` to buy one animal. The engine, rather than the client,
    /// recomputes the standard accommodation and acquisition bonuses.
    fn apply_c167_cattle_buyer_offer(
        &mut self,
        pending: &PendingDecision,
        answer: &serde_json::Value,
    ) -> Result<(), String> {
        let object = answer
            .as_object()
            .ok_or("C167 answer must be a JSON object")?;
        if object
            .keys()
            .any(|key| !matches!(key.as_str(), "accept" | "animal"))
        {
            return Err("C167 answer contains an unknown field".into());
        }
        let accept = object
            .get("accept")
            .and_then(serde_json::Value::as_bool)
            .ok_or("C167 answer must be {\"accept\": bool}")?;
        if (!accept && object.len() != 1) || (accept && object.len() != 2) {
            return Err("C167 answer must contain exactly one animal choice or decline".into());
        }

        // Validate the offer before honoring either branch. In particular a
        // decline is not a blanket bypass for a malformed or unrelated custom
        // decision. The continuation belongs to the acting worker, while the
        // pending decision belongs to the C167 owner.
        let Some((source_card, offer)) = pending.c167_cattle_buyer_offer() else {
            return Err("C167 offer is not a custom decision".into());
        };
        let actor = offer
            .get("actor")
            .and_then(serde_json::Value::as_u64)
            .and_then(|seat| usize::try_from(seat).ok())
            .ok_or("C167 offer is missing the acting seat")?;
        let space: Space = serde_json::from_value(
            offer
                .get("space")
                .cloned()
                .ok_or("C167 offer is missing the trigger space")?,
        )
        .map_err(|_| "C167 offer names an unknown trigger space".to_string())?;
        if space != Space::Fencing {
            return Err("C167 triggers only on Fencing".into());
        }
        let owner_seat = pending.player;
        if owner_seat == actor {
            return Err("C167 triggers only when another player uses Fencing".into());
        }
        let actor_player = self
            .public
            .players
            .get(actor)
            .ok_or_else(|| format!("C167 acting player {actor} is not a valid player"))?;
        let owner = self
            .public
            .players
            .get(owner_seat)
            .ok_or_else(|| format!("C167 owner {owner_seat} is not a valid player"))?;
        if !owner.played_cards.iter().any(|id| id == source_card) {
            return Err("C167 owner no longer holds the card".into());
        }
        let has_c167_effect = self.card_set.definition(source_card).is_some_and(|card| {
            card.effects.iter().any(|effect| {
                matches!(
                    effect,
                    crate::cards::CardEffect::OtherPlayerInterruptCard { kind }
                        if *kind
                            == crate::other_player_interrupt_t3_ops::OtherPlayerInterruptCardKind::C167CattleBuyer
                )
            })
        });
        if !has_c167_effect {
            return Err("C167 owner does not have the Cattle Buyer effect".into());
        }
        if owner.supply.get(Good::Food) < 1 {
            return Err("C167 offer is no longer affordable".into());
        }

        let crate::pending::Continuation::PostWork {
            player: continuing_actor,
            resume,
            completion,
        } = &pending.continuation
        else {
            return Err("C167 offer requires a post-work continuation".into());
        };
        if *continuing_actor != actor || completion.action.space != space {
            return Err("C167 offer does not match its triggering worker".into());
        }
        let placement = completion
            .placement
            .as_ref()
            .ok_or("C167 offer is missing its placement snapshot")?;
        if placement.ordinal == 0 {
            return Err("C167 offer has an invalid worker ordinal".into());
        }
        if !matches!(resume.step, crate::pending::ChainStep::AfterWorker)
            || !matches!(resume.phase, crate::card_events::TriggerPhase::Interrupt)
            || resume.after.effect_index != 0
            || resume.after.card_index != actor_player.played_cards.len()
            || resume.optional_tail_next != crate::pending::OPTIONAL_TAIL_C167_NEXT
            || (resume.space_applied && !self.public.used.contains(&space))
        {
            return Err("C167 offer has an invalid resume position".into());
        }
        let eligible = resume
            .optional_tail_eligible
            .as_ref()
            .ok_or("C167 offer is missing its optional-tail eligibility")?;
        if !eligible
            .iter()
            .any(|(seat, card_id)| *seat == owner_seat && card_id == source_card)
        {
            return Err("C167 owner was not eligible for this trigger".into());
        }
        let eligible_json = serde_json::to_value(eligible).map_err(|error| error.to_string())?;
        let context_number =
            |key: &str| pending.context.get(key).and_then(serde_json::Value::as_u64);
        if context_number("card_index") != Some(actor_player.played_cards.len() as u64)
            || context_number("effect_index") != Some(0)
            || context_number("optional_tail_next")
                != Some(u64::from(crate::pending::OPTIONAL_TAIL_C167_NEXT))
            || context_number("actor") != Some(actor as u64)
            || pending
                .context
                .get("card")
                .and_then(serde_json::Value::as_str)
                != Some(source_card.as_str())
            || pending
                .context
                .get("phase")
                .and_then(serde_json::Value::as_str)
                != Some("Interrupt")
            || pending.context.get("optional_tail_eligible") != Some(&eligible_json)
        {
            return Err("C167 offer context is inconsistent".into());
        }

        if !accept {
            return Ok(());
        }
        let animal = match answer.get("animal").and_then(serde_json::Value::as_str) {
            Some("sheep") => Animal::Sheep,
            Some("boar") => Animal::Boar,
            Some("cattle") => Animal::Cattle,
            _ => return Err("C167 answer must name sheep, boar, or cattle".into()),
        };
        let card_set = self.card_set.clone();
        crate::other_player_interrupt_t3_ops::c167_buy_animal_with_card_set(
            &mut self.public.players[owner_seat],
            actor,
            owner_seat,
            space,
            animal,
            &card_set,
        )?;
        Ok(())
    }

    /// A159 海の指物師 (Joiner of the Sea): resolve the owner's accept/decline
    /// answer for another player's Fishing / Reed Bank use. Accepting hands the
    /// acting player 1 of the owner's wood and takes 2 (Fishing) or 3 (Reed
    /// Bank) food from the common stock; declining changes nothing. The answer
    /// is `{"accept": bool}`, and every accepted step is re-validated against
    /// the live state (played card, trigger space, distinct seats, wood).
    fn apply_a159_joiner_offer(
        &mut self,
        pending: &PendingDecision,
        answer: &serde_json::Value,
    ) -> Result<(), String> {
        use crate::multiplayer_and_pass_ops::{apply_marine_carpenter_trade, MarineAccumSpace};
        let accept = answer
            .get("accept")
            .and_then(serde_json::Value::as_bool)
            .ok_or("A159 answer must be {\"accept\": bool}")?;
        if !accept {
            // Declining the printed "may" changes nothing.
            return Ok(());
        }
        let Some((source_card, offer)) = pending.a159_joiner_offer() else {
            return Err("A159 offer is not a custom decision".into());
        };
        let actor = offer
            .get("actor")
            .and_then(serde_json::Value::as_u64)
            .and_then(|seat| usize::try_from(seat).ok())
            .ok_or("A159 offer is missing the acting seat")?;
        let space_value = offer
            .get("space")
            .cloned()
            .ok_or("A159 offer is missing the trigger space")?;
        let space: Space = serde_json::from_value(space_value)
            .map_err(|_| "A159 offer names an unknown trigger space".to_string())?;
        let accumulation = MarineAccumSpace::from_space(space);
        if accumulation.a159_food_reward().is_none() {
            return Err("A159 triggers only on Fishing or Reed Bank".into());
        }
        let owner_seat = pending.player;
        if owner_seat == actor {
            return Err("A159 triggers only when another player uses the space".into());
        }
        let owner = self
            .public
            .players
            .get(owner_seat)
            .ok_or_else(|| format!("A159 owner {owner_seat} is not a valid player"))?;
        if !owner.played_cards.iter().any(|id| id == source_card) {
            return Err("A159 owner no longer holds the card".into());
        }
        if self.public.players.get(actor).is_none() {
            return Err(format!("A159 acting player {actor} is not a valid player"));
        }
        let (owner_slot, actor_slot) = if owner_seat < actor {
            let (left, right) = self.public.players.split_at_mut(actor);
            (&mut left[owner_seat], &mut right[0])
        } else {
            let (left, right) = self.public.players.split_at_mut(owner_seat);
            (&mut right[0], &mut left[actor])
        };
        apply_marine_carpenter_trade(
            owner_seat,
            actor,
            accumulation,
            &mut owner_slot.supply,
            &mut actor_slot.supply,
            true,
        )?;
        Ok(())
    }

    /// A132 居酒屋の店主 (Publican): resolve the owner's accept/decline answer
    /// for another player's unconditional Sow. Accepting hands the acting
    /// player 1 of the owner's grain and awards the owner 1 bonus point;
    /// declining changes nothing. Every accepted step is re-validated against
    /// the live state (played card, distinct seats, owner's grain).
    fn apply_a132_publican_offer(
        &mut self,
        pending: &PendingDecision,
        answer: &serde_json::Value,
    ) -> Result<(), String> {
        let accept = answer
            .get("accept")
            .and_then(serde_json::Value::as_bool)
            .ok_or("A132 answer must be {\"accept\": bool}")?;
        if !accept {
            return Ok(());
        }
        let Some((source_card, offer)) = pending.a132_publican_offer() else {
            return Err("A132 offer is not a custom decision".into());
        };
        let actor = offer
            .get("actor")
            .and_then(serde_json::Value::as_u64)
            .and_then(|seat| usize::try_from(seat).ok())
            .ok_or("A132 offer is missing the acting seat")?;
        let owner_seat = pending.player;
        if owner_seat == actor {
            return Err("A132 triggers only before another player's Sow".into());
        }
        if owner_seat >= self.public.players.len() || actor >= self.public.players.len() {
            return Err("A132 offer names an invalid seat".into());
        }
        if !self.public.players[owner_seat]
            .played_cards
            .iter()
            .any(|id| id == source_card)
        {
            return Err("A132 owner no longer holds the card".into());
        }
        if self.public.players[owner_seat].supply.get(Good::Grain) < 1 {
            return Err("A132 owner no longer has the grain to hand over".into());
        }
        {
            let (owner_slot, actor_slot) = if owner_seat < actor {
                let (left, right) = self.public.players.split_at_mut(actor);
                (&mut left[owner_seat], &mut right[0])
            } else {
                let (left, right) = self.public.players.split_at_mut(owner_seat);
                (&mut right[0], &mut left[actor])
            };
            crate::other_player_interrupt_t3_ops::a132_give_grain_before_other_sow(
                owner_slot, actor_slot, actor, owner_seat,
            )?;
        }
        crate::card_events::settle_game_grain_receipt(
            self,
            actor,
            1,
            crate::trigger_phase::GainSource::CardEffect,
        )
    }

    /// A158 台所の芸術家 (Culinary Artist): settle the owner's optional
    /// 1 wheat / sheep / vegetable -> 4 / 5 / 7 food exchange on another
    /// player's Traveling Players use. `{"choice": null}` declines; any key
    /// outside the recorded affordable options or any invalid value is
    /// refused atomically by the engine helper.
    fn apply_a158_culinary_artist_offer(
        &mut self,
        pending: &PendingDecision,
        answer: &serde_json::Value,
    ) -> Result<(), String> {
        let choice = answer
            .get("choice")
            .ok_or("A158 answer must be {\"choice\": string | null}")?;
        let PendingKind::Custom {
            source_card,
            payload,
        } = &pending.kind
        else {
            return Err("A158 offer is not a custom decision".into());
        };
        if source_card != "A158"
            || payload.get("type").and_then(|v| v.as_str()) != Some("a158_culinary_artist")
        {
            return Err("A158 offer is not a culinary artist decision".into());
        }
        let actor = payload
            .get("actor")
            .and_then(serde_json::Value::as_u64)
            .and_then(|seat| usize::try_from(seat).ok())
            .ok_or("A158 offer is missing the acting seat")?;
        let space: Space = serde_json::from_value(
            payload
                .get("space")
                .cloned()
                .ok_or("A158 offer is missing the trigger space")?,
        )
        .map_err(|_| "A158 offer names an unknown trigger space".to_string())?;
        if space != Space::TravelingPlayers {
            return Err("A158 triggers only on Traveling Players".into());
        }
        let owner_seat = pending.player;
        if owner_seat == actor {
            return Err("A158 triggers only when another player uses the space".into());
        }
        if self.public.players.get(actor).is_none() {
            return Err(format!("A158 acting player {actor} is not a valid player"));
        }
        let owner = self
            .public
            .players
            .get(owner_seat)
            .ok_or("A158 owner is not a valid player")?;
        if !owner.played_cards.iter().any(|id| id == "A158") {
            return Err("A158 owner no longer holds the card".into());
        }
        let Some(choice_key) = choice.as_str() else {
            if choice.is_null() {
                return Ok(());
            }
            return Err("A158 choice must be an option key or null".into());
        };
        let offered = payload
            .get("options")
            .and_then(serde_json::Value::as_array)
            .ok_or("A158 offer is missing its affordable options")?;
        if !offered
            .iter()
            .any(|option| option.as_str() == Some(choice_key))
        {
            return Err("A158 choice was not offered".into());
        }
        let exchange =
            crate::other_player_interrupt_t3_ops::A158ExchangeChoice::from_key(choice_key)
                .ok_or("A158 choice was not offered")?;
        crate::other_player_interrupt_t3_ops::a158_exchange_on_other_traveling_players(
            &mut self.public.players[owner_seat],
            actor,
            owner_seat,
            space,
            exchange,
        )
    }

    fn apply_a156_buyer_offer(
        &mut self,
        pending: &PendingDecision,
        answer: &serde_json::Value,
    ) -> Result<(), String> {
        let accept = answer
            .get("accept")
            .and_then(serde_json::Value::as_bool)
            .ok_or("A156 answer must be {\"accept\": bool}")?;
        if !accept {
            return Ok(());
        }
        let PendingKind::Custom {
            source_card,
            payload,
        } = &pending.kind
        else {
            return Err("A156 offer is not a custom decision".into());
        };
        if source_card != "A156"
            || payload.get("type").and_then(|v| v.as_str()) != Some("a156_buyer")
        {
            return Err("A156 offer is not a buyer decision".into());
        }
        let actor = payload
            .get("actor")
            .and_then(serde_json::Value::as_u64)
            .and_then(|seat| usize::try_from(seat).ok())
            .ok_or("A156 offer is missing the acting seat")?;
        let space: Space = serde_json::from_value(
            payload
                .get("space")
                .cloned()
                .ok_or("A156 offer is missing the trigger space")?,
        )
        .map_err(|_| "A156 offer names an unknown trigger space".to_string())?;
        if crate::other_player_interrupt_t3_ops::A156GainedItem::from_space(space).is_none() {
            return Err("A156 triggers only on reed, stone, sheep or pig spaces".into());
        }
        let owner_seat = pending.player;
        if owner_seat == actor {
            return Err("A156 triggers only when another player uses the space".into());
        }
        if !self
            .public
            .players
            .get(owner_seat)
            .is_some_and(|owner| owner.played_cards.iter().any(|id| id == "A156"))
        {
            return Err("A156 owner no longer holds the card".into());
        }
        if self.public.players.get(actor).is_none() {
            return Err(format!("A156 acting player {actor} is not a valid player"));
        }
        let (owner_slot, actor_slot) = if owner_seat < actor {
            let (left, right) = self.public.players.split_at_mut(actor);
            (&mut left[owner_seat], &mut right[0])
        } else {
            let (left, right) = self.public.players.split_at_mut(owner_seat);
            (&mut right[0], &mut left[actor])
        };
        crate::other_player_interrupt_t3_ops::a156_buy_from_space(
            owner_slot, actor_slot, actor, owner_seat, space,
        )?;
        Ok(())
    }

    /// A150 舞台の裏方 (Stagehand): resolve the owner's branch choice for
    /// another player's Traveling Players use. Declining changes nothing;
    /// accepting one printed branch spawns that ordinary action's own pending
    /// decision (granted Build Fences / BuildStable at 2 wood / BuildRooms at
    /// the normal room price) carrying this offer's post-work continuation,
    /// so the acting player's chain resumes only after the owner's
    /// sub-action is answered. Every step is re-validated against the live
    /// state: the frozen offer (actor, trigger space, offered branches), the
    /// distinct seats, the played A150 card, and the branch's current
    /// legality/affordability.
    fn apply_a150_stagehand_offer(
        &mut self,
        pending: &PendingDecision,
        answer: &serde_json::Value,
    ) -> Result<(), String> {
        use crate::other_player_interrupt_t3_ops::{a150_performable_options, a150_stable_sites};
        let choice = answer
            .get("choice")
            .and_then(serde_json::Value::as_str)
            .ok_or("A150 answer must be {\"choice\": string}")?;
        if choice == "decline" {
            // Declining the printed optional grant changes nothing.
            return Ok(());
        }
        let Some(offer) = pending.a150_stagehand_offer() else {
            return Err("A150 offer is not a stagehand decision".into());
        };
        let actor = offer
            .get("actor")
            .and_then(serde_json::Value::as_u64)
            .and_then(|seat| usize::try_from(seat).ok())
            .ok_or("A150 offer is missing the acting seat")?;
        let space: Space = serde_json::from_value(
            offer
                .get("space")
                .cloned()
                .ok_or("A150 offer is missing the trigger space")?,
        )
        .map_err(|_| "A150 offer names an unknown trigger space".to_string())?;
        if space != Space::TravelingPlayers {
            return Err("A150 triggers only on Traveling Players".into());
        }
        let owner_seat = pending.player;
        if owner_seat == actor {
            return Err("A150 triggers only when another player uses the space".into());
        }
        let offered: Vec<String> = serde_json::from_value(
            offer
                .get("options")
                .cloned()
                .ok_or("A150 offer is missing its options")?,
        )
        .map_err(|_| "A150 offer options are invalid".to_string())?;
        if !offered.iter().any(|option| option == choice) {
            return Err("A150 choice was not offered".into());
        }
        if !self
            .public
            .players
            .get(owner_seat)
            .is_some_and(|owner| owner.played_cards.iter().any(|id| id == "A150"))
        {
            return Err("A150 owner no longer holds the card".into());
        }
        if self.public.players.get(actor).is_none() {
            return Err(format!("A150 acting player {actor} is not a valid player"));
        }
        let round = self.public.round;
        let (kind, context) = {
            let owner = &self.public.players[owner_seat];
            let performable_now: Vec<String> =
                a150_performable_options(owner, self.card_set.card_set(), round)
                    .iter()
                    .map(|option| (*option).to_owned())
                    .collect();
            if !performable_now.iter().any(|option| option == choice) {
                return Err("A150 chosen branch is not currently performable".into());
            }
            let kind = match choice {
                "fencing" => PendingKind::GrantedAction {
                    source_card: "A150".into(),
                    action: crate::turn_flow_ops::GrantedActionKind::BuildFences,
                    trigger_space: Space::TravelingPlayers,
                    optional: true,
                },
                "build_stables" => {
                    let valid_sites = a150_stable_sites(owner);
                    if valid_sites.is_empty() || owner.supply.get(Good::Wood) < 2 {
                        return Err("A150 stable branch is not currently performable".into());
                    }
                    PendingKind::BuildStable {
                        source_card: "A150".into(),
                        valid_sites,
                        wood_cost: 2,
                        trigger_space: Space::TravelingPlayers,
                    }
                }
                "build_rooms" => {
                    let valid_sites = crate::engine::room_build_candidates(owner);
                    let default_sites =
                        crate::engine::default_room_build_sites(owner, 0, Some(round));
                    if valid_sites.is_empty()
                        || (default_sites.is_empty()
                            && !crate::engine::can_pay_room_with_wood(
                                owner,
                                0,
                                self.card_set.card_set(),
                            ))
                    {
                        return Err("A150 room branch is not currently performable".into());
                    }
                    PendingKind::BuildRooms {
                        source_card: "A150".into(),
                        valid_sites,
                        default_sites,
                        reed_discount_per_room: 0,
                        trigger_space: Space::TravelingPlayers,
                    }
                }
                _ => return Err("A150 choice was not offered".into()),
            };
            let mut context = pending.context.clone();
            context["a150_stagehand_child"] = serde_json::Value::Bool(true);
            (kind, context)
        };
        let id = self.next_decision_id;
        self.next_decision_id = id.checked_add(1).ok_or("decision ID overflow")?;
        let mut child = PendingDecision::new(id, owner_seat, kind, String::new(), context);
        child.continuation = pending.continuation.clone();
        child.state_hash_before = self.state_hash();
        self.pending = Some(child);
        Ok(())
    }

    /// D149 臨時労働者 (Casual Worker): resolve the owner's exclusive choice
    /// after another player used a Quarry (石切り場). The answer is
    /// `{"accept": false}` to decline, `{"choice": "food"}` to take 1 food,
    /// or `{"choice": "stable", "cell": n}` to build the printed free stable
    /// (no wood) on that cell. Every field is re-validated against the live
    /// board: the trigger seat/space must still be another player's Quarry
    /// use, the owner must still hold the card, and the cell must still be a
    /// legal stable site.
    fn apply_d149_casual_worker_offer(
        &mut self,
        pending: &PendingDecision,
        answer: &serde_json::Value,
    ) -> Result<(), String> {
        let object = answer
            .as_object()
            .ok_or("D149 answer must be a JSON object")?;
        if object
            .keys()
            .any(|key| !matches!(key.as_str(), "accept" | "choice" | "cell"))
        {
            return Err("D149 answer contains an unknown field".into());
        }
        let accept = object
            .get("accept")
            .and_then(serde_json::Value::as_bool)
            .ok_or("D149 answer must be {\"accept\": bool}")?;
        if !accept {
            // The printed 「〜できる」 declined: nothing changes. The decline
            // carries no branch.
            if object.len() != 1 {
                return Err("D149 decline carries no other field".into());
            }
            return Ok(());
        }
        let choice = object
            .get("choice")
            .and_then(serde_json::Value::as_str)
            .ok_or("D149 acceptance must name food or stable")?;
        let cell = match (choice, object.get("cell")) {
            ("food", None) if object.len() == 2 => None,
            ("food", _) => return Err("D149 food needs no farm cell".into()),
            ("stable", Some(cell)) if object.len() == 3 => Some(
                cell.as_u64()
                    .and_then(|cell| usize::try_from(cell).ok())
                    .ok_or("D149 stable cell must be a farm-cell index")?,
            ),
            ("stable", _) => return Err("D149 stable needs exactly one farm cell".into()),
            _ => return Err("D149 acceptance must name food or stable".into()),
        };
        let Some((source_card, offer)) = pending.d149_casual_worker_offer() else {
            return Err("D149 offer is not a custom decision".into());
        };
        let actor = offer
            .get("actor")
            .and_then(serde_json::Value::as_u64)
            .and_then(|seat| usize::try_from(seat).ok())
            .ok_or("D149 offer is missing the acting seat")?;
        let space: Space = serde_json::from_value(
            offer
                .get("space")
                .cloned()
                .ok_or("D149 offer is missing the trigger space")?,
        )
        .map_err(|_| "D149 offer names an unknown trigger space".to_string())?;
        if !matches!(space, Space::WesternQuarry | Space::EasternQuarry) {
            return Err("D149 triggers only on a Quarry accumulation space".into());
        }
        let owner_seat = pending.player;
        if owner_seat == actor {
            return Err("D149 triggers only when another player uses Quarry".into());
        }
        if self.public.players.get(actor).is_none() {
            return Err(format!("D149 acting player {actor} is not a valid player"));
        }
        if !self
            .public
            .players
            .get(owner_seat)
            .is_some_and(|owner| owner.played_cards.iter().any(|id| id == source_card))
        {
            return Err("D149 owner no longer holds the card".into());
        }
        let choice = match choice {
            "food" => crate::other_player_interrupt_t3_ops::D149Choice::Food,
            _ => crate::other_player_interrupt_t3_ops::D149Choice::Stable,
        };
        crate::other_player_interrupt_t3_ops::d149_casual_worker_with_cell(
            &mut self.public.players[owner_seat],
            actor,
            owner_seat,
            space,
            choice,
            cell,
        )?;
        Ok(())
    }

    fn apply_c025_bake_grant(
        &mut self,
        pending: &PendingDecision,
        trigger_space: Space,
        detail: Option<&crate::engine::Detail>,
    ) -> Result<(), String> {
        let Some(detail) = detail else {
            if pending.context["c025_must_bake"] == true {
                return Err(
                    "C025 Bake Bread is mandatory after accepting a pre-bake effect".into(),
                );
            }
            return Ok(());
        };
        let crate::engine::Detail::BakeWithSources { baking } = detail else {
            return Err("C025 baking requires typed allocation".into());
        };
        if baking.is_empty() {
            return Err("C025 baking requires at least one grain".into());
        }
        let crate::pending::Continuation::PostWork {
            player,
            resume: parent_resume,
            completion,
        } = &pending.continuation
        else {
            return Err("C025 baking requires a post-work continuation".into());
        };
        let mut next = self.clone();
        let family = next.public.players[*player].family;
        let extra_accum = u32::from(
            !parent_resume.space_applied
                && next.public.space_occupant_owner.get(&trigger_space) != Some(player),
        );
        next.apply_before_bake_gains_with_extra(*player, extra_accum)?;
        crate::engine::bake_registered_sources(
            next.card_set.card_set(),
            &mut next.public.players[*player],
            baking,
        )?;
        crate::card_events::settle_family_growth(&mut next, *player, family)?;
        let parent_value = serde_json::to_value(parent_resume).map_err(|e| e.to_string())?;
        let attach_child = |next: &mut Game,
                            step: crate::pending::ChainStep,
                            mut child: Box<PendingDecision>|
         -> Result<(), String> {
            let after_pos = child
                .context
                .get("card_index")
                .and_then(|v| v.as_u64())
                .zip(child.context.get("effect_index").and_then(|v| v.as_u64()))
                .map(|(ci, ei)| crate::pending::ChainPosition {
                    card_index: ci as usize,
                    effect_index: ei as usize,
                })
                .ok_or_else(|| "C025 bake child pause without chain position".to_string())?;
            let phase = match child.context.get("phase").and_then(|v| v.as_str()) {
                Some("After") => crate::card_events::TriggerPhase::After,
                _ => crate::card_events::TriggerPhase::Interrupt,
            };
            child.context["c025_parent_resume"] = parent_value.clone();
            child.id = next.next_decision_id;
            next.next_decision_id = child.id.checked_add(1).ok_or("decision ID overflow")?;
            child.continuation = crate::pending::Continuation::PostWork {
                player: *player,
                resume: crate::pending::PostWorkResume {
                    step,
                    phase,
                    after: after_pos,
                    space_applied: parent_resume.space_applied,
                    optional_tail_next: parent_resume.optional_tail_next,
                    optional_tail_eligible: parent_resume.optional_tail_eligible.clone(),
                },
                completion: completion.clone(),
            };
            child.state_hash_before = next.state_hash();
            next.pending = Some(*child);
            Ok(())
        };
        let harvest_result = crate::card_events::dispatch_after_harvest_bake_with_accumulations(
            &next.card_set,
            *player,
            &mut next.cards,
            &mut next.public.players,
            &mut next.public.card_accumulations,
            &mut next.public.improvement_market,
            &mut next.delayed_well,
            next.public.round,
            &next.public.used,
            &mut next.event_budget,
            &mut next.public.card_uses,
            &next.card_use_limits,
            &mut next.pending,
            true,
        )?;
        if let Transition::Paused(child) = harvest_result {
            attach_child(
                &mut next,
                crate::pending::ChainStep::AfterHarvestBake,
                child,
            )?;
            *self = next;
            return Ok(());
        }
        let after_bake_result = crate::card_events::dispatch_after_bake_bread(
            &next.card_set,
            *player,
            &mut next.cards,
            &mut next.public.players,
            &mut next.public.improvement_market,
            &mut next.delayed_well,
            next.public.round,
            &next.public.used,
            &mut next.event_budget,
            &mut next.public.card_uses,
            &next.card_use_limits,
            &mut next.pending,
            true,
        )?;
        if let Transition::Paused(child) = after_bake_result {
            attach_child(&mut next, crate::pending::ChainStep::AfterBakeBread, child)?;
        }
        *self = next;
        Ok(())
    }

    fn advance_c025_before_bake(
        &mut self,
        pending: &PendingDecision,
        resolution: &PendingResolution,
    ) -> Result<(), String> {
        let meta = pending
            .context
            .get("c025_before_bake")
            .ok_or("missing C025 before-bake context")?;
        let next_card_index = meta
            .get("next_card_index")
            .and_then(serde_json::Value::as_u64)
            .ok_or("invalid C025 before-bake card index")? as usize;
        let next_effect_index =
            meta.get("next_effect_index")
                .and_then(serde_json::Value::as_u64)
                .ok_or("invalid C025 before-bake effect index")? as usize;
        let trigger_space: Space = serde_json::from_value(
            meta.get("trigger_space")
                .cloned()
                .ok_or("missing C025 before-bake trigger space")?,
        )
        .map_err(|e| format!("invalid C025 before-bake trigger space: {e}"))?;
        let prev_must_bake = meta
            .get("must_bake")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false);
        let space_applied = meta
            .get("space_applied")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false);
        let accepted = match resolution {
            PendingResolution::BeforeWorkerExchange { take } => *take,
            PendingResolution::BeforeBakeBreadOptionalExchange { confirmed } => *confirmed,
            PendingResolution::Custom { payload } => payload
                .get("build")
                .is_some_and(serde_json::Value::is_string),
            _ => false,
        };
        let must_bake = prev_must_bake || accepted;
        let owner_idx = pending.player;
        if let Some(mut next_before) = crate::card_events::c025_next_before_bake_offer(
            &self.card_set,
            owner_idx,
            &self.public.players[owner_idx],
            &self.public.improvement_market,
            trigger_space,
            space_applied,
            &mut self.event_budget,
            &mut self.public.card_uses,
            &self.card_use_limits,
            next_card_index,
            next_effect_index,
            must_bake,
        )? {
            next_before.id = self.next_decision_id;
            self.next_decision_id = next_before
                .id
                .checked_add(1)
                .ok_or("decision ID overflow")?;
            next_before.continuation = pending.continuation.clone();
            if let Some(outer) = pending.context.get("c025_outer_ordered_effects") {
                next_before.context["c025_outer_ordered_effects"] = outer.clone();
            }
            next_before.state_hash_before = self.state_hash();
            self.pending = Some(next_before);
            return Ok(());
        }
        if crate::baking_capability::c025_can_open_bake_grant_in_game(
            self,
            owner_idx,
            trigger_space,
            space_applied,
        ) {
            let mut grant = PendingDecision::new(
                self.next_decision_id,
                owner_idx,
                PendingKind::GrantedAction {
                    source_card: "C025".to_owned(),
                    action: crate::turn_flow_ops::GrantedActionKind::BakeBread,
                    trigger_space,
                    optional: !must_bake,
                },
                String::new(),
                serde_json::json!({
                    "card": "C025",
                    "space": trigger_space,
                    "worker_is_last": true,
                    "c025_must_bake": must_bake,
                }),
            );
            self.next_decision_id = grant.id.checked_add(1).ok_or("decision ID overflow")?;
            grant.continuation = pending.continuation.clone();
            if let Some(outer) = pending.context.get("c025_outer_ordered_effects") {
                grant.context["c025_outer_ordered_effects"] = outer.clone();
            }
            grant.state_hash_before = self.state_hash();
            self.pending = Some(grant);
            return Ok(());
        }
        if must_bake {
            return Err("accepted pre-bake effect cannot complete C025 Bake Bread".into());
        }
        Ok(())
    }

    fn apply_c060_before_bake_build(
        &mut self,
        pending: &PendingDecision,
        payload: &serde_json::Value,
    ) -> Result<(), String> {
        let Some(choice) = payload.get("build").and_then(serde_json::Value::as_str) else {
            return Ok(());
        };
        let item = match choice {
            "clay_oven" => crate::model::Improvement::ClayOven,
            "stone_oven" => crate::model::Improvement::StoneOven,
            _ => return Err("unsupported C060 oven choice".into()),
        };
        let crate::pending::PendingKind::Custom { payload: offer, .. } = &pending.kind else {
            return Err("C060 decision is not a custom pending".into());
        };
        let options: Vec<crate::model::Improvement> =
            serde_json::from_value(offer.get("options").cloned().unwrap_or_default())
                .map_err(|_| "invalid C060 offer payload".to_string())?;
        if !options.contains(&item) {
            return Err("C060 oven was not offered".into());
        }
        let round = self.public.round;
        crate::engine::buy_major_improvement(
            &mut self.public.players[pending.player],
            &mut self.public.improvement_market,
            &mut self.delayed_well,
            &mut self.public.well_food_schedule,
            round,
            item,
            &self.card_set.definitions,
        )
    }

    fn apply_pending_resolution(
        &mut self,
        pending: &PendingDecision,
        resolution: &PendingResolution,
    ) -> Result<(), String> {
        // Issue #2697: the generic nested hand-card play resolves through
        // its dedicated helper before the big kind/resolution match, so the
        // new vocabulary arm never disturbs the existing arms.
        if matches!(pending.kind, PendingKind::PlayOneHandCard { .. }) {
            return self.apply_play_one_hand_card(pending, resolution);
        }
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
                // Round-opening reservations (B097, E152) can pay for a minor
                // before the starting player's first work turn. Keep only
                // receipts from the actual turn, including repeat placements.
                let seat = pending.player;
                let before = &self.public.players[seat].special_ops;
                let paid = before.d074_wood_paid_this_turn;
                let qualifying = before.d074_qualifying_this_turn;
                self.execute_round_space_delivery(seat, delivery, detail.as_ref())?;
                let state = &mut self.public.players[seat].special_ops;
                state.d074_wood_paid_this_turn = paid;
                state.d074_qualifying_this_turn = qualifying;
                Ok(())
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
                Self::apply_optional_resource_exchange(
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
            // E022 ゲストルーム (Guest Room): the on-play answer moves the chosen
            // food from the owner's supply ONTO the card's own counter
            // (`public.card_accumulations`) instead of gaining it, so it must
            // not fall through to the gain arm below. "Place 0" changes
            // nothing and writes no zero counter (the validators reject those).
            (
                PendingKind::ChooseGain { source_card, .. },
                PendingResolution::ChooseGain { chosen },
            ) if source_card == "E022" => {
                if chosen.good != Good::Food {
                    return Err("E022 only places food on the card".into());
                }
                if chosen.amount == 0 {
                    return Ok(());
                }
                self.public.players[pending.player]
                    .supply
                    .pay(Good::Food, chosen.amount)?;
                let entry = self
                    .public
                    .card_accumulations
                    .entry(pending.player)
                    .or_default()
                    .entry("E022".to_owned())
                    .or_default()
                    .entry(Good::Food)
                    .or_insert(0);
                *entry = entry
                    .checked_add(chosen.amount)
                    .ok_or("card counter overflow")?;
                Ok(())
            }
            (
                PendingKind::ChooseGain { source_card, .. },
                PendingResolution::ChooseGain { chosen },
            ) => {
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
                let before_work_bonus = if pending
                    .context
                    .get("phase")
                    .and_then(serde_json::Value::as_str)
                    == Some("BeforeWork")
                {
                    let bonus_good: Good = pending
                        .context
                        .get("bonus_good")
                        .cloned()
                        .and_then(|v| serde_json::from_value(v).ok())
                        .ok_or("missing bonus_good in BeforeWork ChooseGain context")?;
                    let bonus_amount = pending
                        .context
                        .get("bonus_amount")
                        .and_then(serde_json::Value::as_u64)
                        .and_then(|n| u32::try_from(n).ok())
                        .ok_or("missing bonus_amount in BeforeWork ChooseGain context")?;
                    Some((bonus_good, bonus_amount))
                } else {
                    None
                };
                let mut supply = player.supply.clone();
                let next = supply
                    .get(chosen.good)
                    .checked_add(chosen.amount)
                    .ok_or("resource overflow")?;
                supply.set(chosen.good, next);
                if let Some((bonus_good, bonus_amount)) = before_work_bonus {
                    let next_bonus = supply
                        .get(bonus_good)
                        .checked_add(bonus_amount)
                        .ok_or("resource overflow")?;
                    supply.set(bonus_good, next_bonus);
                }
                player.supply = supply;
                if chosen.good == Good::Grain {
                    crate::card_events::settle_game_grain_receipt(
                        self,
                        pending.player,
                        chosen.amount,
                        crate::trigger_phase::GainSource::CardEffect,
                    )?;
                }
                if let Some((Good::Grain, bonus_amount)) = before_work_bonus {
                    crate::card_events::settle_game_grain_receipt(
                        self,
                        pending.player,
                        bonus_amount,
                        crate::trigger_phase::GainSource::CardEffect,
                    )?;
                }
                if before_work_bonus.is_some() {
                    crate::card_events::consume_budget(&mut self.event_budget)?;
                    let limit = self
                        .card_use_limits
                        .get(source_card)
                        .copied()
                        .unwrap_or(u32::MAX);
                    crate::card_events::check_card_use(
                        &mut self.public.card_uses,
                        source_card,
                        crate::registry::EventKind::WorkerPlaced,
                        limit,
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
            (PendingKind::Custom { payload: offer, .. }, PendingResolution::Custom { payload })
                if pending.is_c015_market_placement() =>
            {
                let plan: crate::engine::AnimalPlan = serde_json::from_value(payload.clone())
                    .map_err(|e| format!("invalid C015 market allocation: {e}"))?;
                let amount = self
                    .public
                    .animal_accumulations
                    .get(&Space::PigMarket)
                    .copied()
                    .unwrap_or(0);
                if plan.animal != Animal::Boar
                    || offer["amount"].as_u64() != Some(u64::from(amount))
                {
                    return Err("invalid C015 market stock or animal".into());
                }
                let mut trial = self.public.players[pending.player].clone();
                crate::engine::place_animals(&mut trial, &plan, amount, &self.card_set.definitions)
                    .map_err(|e| format!("invalid C015 market placement: {e}"))?;
                Ok(())
            }
            (PendingKind::Custom { source_card, .. }, PendingResolution::Custom { payload })
                if payload.get("type").and_then(serde_json::Value::as_str)
                    == Some("before_worker_gain_or_exchange") =>
            {
                let choice: crate::action_timing_ops::GainOrExchangeChoice =
                    serde_json::from_value(
                        payload
                            .get("choice")
                            .cloned()
                            .ok_or("D119 choice missing")?,
                    )
                    .map_err(|e| format!("invalid D119 choice: {e}"))?;
                let rule = self
                    .card_set
                    .definition(source_card)
                    .and_then(|definition| {
                        definition.effects.iter().find_map(|effect| {
                            if let crate::cards::CardEffect::Passive {
                                rule: crate::cards::PassiveRule::ActionTiming(rule),
                            } = effect
                            {
                                if matches!(
                                    &rule.effect,
                                    crate::action_timing_ops::ActionTimingEffect::OptionalGainOrOneForOneExchange { .. }
                                ) {
                                    return Some(rule.clone());
                                }
                            }
                            None
                        })
                    })
                    .ok_or("D119 timing rule missing")?;
                crate::action_timing_ops::apply_gain_or_exchange_choice(
                    &mut self.public.players[pending.player],
                    &rule,
                    choice,
                )
                .map_err(|e| format!("D119 choice failed: {e}"))?;
                Ok(())
            }
            (PendingKind::Custom { source_card, .. }, PendingResolution::Custom { payload })
                if source_card == "A003" =>
            {
                crate::paper_knife::answer(self, pending, payload)
            }
            (
                PendingKind::Custom {
                    payload: offers, ..
                },
                PendingResolution::Custom { payload },
            ) if pending.is_d093_return_placed_person_home_offer() => {
                self.apply_d093_return_placed_person_home(pending, offers, payload)
            }
            (
                PendingKind::Custom {
                    payload: offers, ..
                },
                PendingResolution::Custom { payload },
            ) if pending.is_a092_adopt_newborn_offer() => {
                self.apply_a092_adopt_newborn(pending, offers, payload)
            }
            (PendingKind::Custom { .. }, PendingResolution::Custom { payload })
                if pending.is_b085_center_stable_offer() =>
            {
                self.apply_b085_center_stable(pending, payload)
            }
            // E097 受益者 (Beneficiary): the owner's answer to the 3rd-
            // occupation follow-up offer. The resolution names at most one
            // occupation and at most one minor; each half is independently
            // optional. Both runs go through the canonical play helpers with
            // snapshot rollback, and a nested decision from either play is
            // refused (the B028/D028/E131 shape) so the resume never strands
            // a second decision inside this one.
            (PendingKind::Custom { source_card, .. }, PendingResolution::Custom { payload })
                if source_card == "E097"
                    && payload.get("type").and_then(serde_json::Value::as_str)
                        == Some("e097_beneficiary_play") =>
            {
                self.apply_e097_beneficiary_play(pending, payload)
            }
            // C153 原型製作者: the owner's explicit answer to another seat's
            // completed renovation. The resolver revalidates the frozen
            // receipt and the current played card before applying anything.
            (PendingKind::Custom { .. }, PendingResolution::Custom { payload })
                if pending.c153_pattern_maker_offer().is_some() =>
            {
                self.apply_c153_pattern_maker_offer(pending, payload)
            }
            // D161 キャベツ買い: the owner's buy/decline answer to a completed
            // renovation. `{"accept": false}` declines and changes nothing.
            (PendingKind::Custom { .. }, PendingResolution::Custom { payload })
                if pending.d161_cabbage_buyer_offer().is_some() =>
            {
                self.apply_d161_cabbage_buyer_offer(pending, payload)
            }
            // C167 家畜買い取り人: the owner chooses whether to buy one animal
            // after another player's Fencing action.
            (PendingKind::Custom { .. }, PendingResolution::Custom { payload })
                if pending.c167_cattle_buyer_offer().is_some() =>
            {
                self.apply_c167_cattle_buyer_offer(pending, payload)
            }
            // A159 海の指物師: the owner's accept/decline answer to another
            // player's Fishing / Reed Bank use. `{"accept": false}` is the
            // printed "may" declined and changes nothing.
            (PendingKind::Custom { .. }, PendingResolution::Custom { payload })
                if pending.a159_joiner_offer().is_some() =>
            {
                self.apply_a159_joiner_offer(pending, payload)
            }
            // A150: resolve the owner branch, retaining the shared tail
            // cursor on any child opened by that branch.
            (PendingKind::Custom { .. }, PendingResolution::Custom { payload })
                if pending.a150_stagehand_offer().is_some() =>
            {
                self.apply_a150_stagehand_offer(pending, payload)
            }
            // D149 臨時労働者: the owner's exclusive 1-food / free-stable
            // choice after another player's Quarry use. `{"accept": false}`
            // is the printed "may" declined and changes nothing.
            (PendingKind::Custom { .. }, PendingResolution::Custom { payload })
                if pending.d149_casual_worker_offer().is_some() =>
            {
                self.apply_d149_casual_worker_offer(pending, payload)
            }
            // A128 岸辺の建築士: the owner's room-cell choice (or
            // `{"cell": null}` decline) after another player's Reed Bank use.
            (PendingKind::Custom { .. }, PendingResolution::Custom { payload })
                if pending.a128_riparian_builder_offer().is_some() =>
            {
                self.apply_a128_riparian_builder_offer(pending, payload)
            }
            // A132 居酒屋の店主: the owner's accept/decline answer to another
            // player's unconditional Sow. `{"accept": false}` declines.
            (PendingKind::Custom { .. }, PendingResolution::Custom { payload })
                if pending.a132_publican_offer().is_some() =>
            {
                self.apply_a132_publican_offer(pending, payload)
            }
            // A154 主計官: the owner's accept/decline answer to another
            // player's Fishing / Traveling Players use. `{"accept": false}` is
            // the printed "may" declined and changes nothing.
            (PendingKind::Custom { .. }, PendingResolution::Custom { payload })
                if pending.a154_paymaster_offer().is_some() =>
            {
                self.apply_a154_paymaster_offer(pending, payload)
            }
            (PendingKind::Custom { .. }, PendingResolution::Custom { payload })
                if crate::cards::per_card_generated::e087::is_order_offer(pending) =>
            {
                if !payload.as_object().is_some_and(|object| object.len() == 2)
                    || !matches!(payload["first"].as_str(), Some("D130" | "E087"))
                    || payload["manual"].as_bool().is_none()
                {
                    return Err("invalid E087/D130 order answer".into());
                }
                Ok(())
            }
            (
                PendingKind::Custom {
                    source_card,
                    payload: offer,
                },
                PendingResolution::Custom { payload },
            ) if source_card == "B109"
                && offer
                    .get("b109_pre_play")
                    .and_then(serde_json::Value::as_bool)
                    == Some(true) =>
            {
                let confirmed = payload
                    .get("confirmed")
                    .and_then(serde_json::Value::as_bool)
                    .unwrap_or(false);
                if confirmed {
                    let cost_good: Good = serde_json::from_value(offer["cost_good"].clone())
                        .map_err(|e| format!("invalid B109 cost good: {e}"))?;
                    let cost_amount = offer["cost_amount"]
                        .as_u64()
                        .and_then(|n| u32::try_from(n).ok())
                        .ok_or("missing B109 cost amount")?;
                    let food_gain = offer["food_gain"]
                        .as_u64()
                        .and_then(|n| u32::try_from(n).ok())
                        .ok_or("missing B109 food gain")?;
                    let player = &mut self.public.players[pending.player];
                    player.supply.pay(cost_good, cost_amount)?;
                    player.supply.gain(Good::Food, food_gain);
                }
                if let Some(deferred) = offer.get("b109_deferred").cloned() {
                    // Only the optional A152 occupation that required B109
                    // funding cancels on decline; ordinary deferred plays
                    // keep their previous answer-and-resume contract.
                    if confirmed || offer["a152_decline_cancels_play"] != true {
                        self.resume_occupation_after_b109(&deferred)?;
                    }
                }
                Ok(())
            }
            (
                PendingKind::Custom {
                    source_card,
                    payload: offer,
                },
                PendingResolution::Custom { payload },
            ) if source_card == "E078"
                && offer["type"] == "after_worker_optional"
                && offer["action"] == "building_resource_exchange" =>
            {
                if !matches!(
                    &pending.continuation,
                    crate::pending::Continuation::PostWork { player, resume, .. }
                        if *player == pending.player
                            && resume.step == crate::pending::ChainStep::AfterCardPlay
                ) || !self.public.players[pending.player]
                    .played_cards
                    .iter()
                    .any(|id| id == "E078")
                {
                    return Err("E078 requires its genuine on-play exchange offer".into());
                }
                if !payload
                    .get("confirmed")
                    .and_then(serde_json::Value::as_bool)
                    .ok_or("E078 requires confirmation or decline")?
                {
                    return Ok(());
                }
                let exchanges: Vec<(Good, Good)> = serde_json::from_value(
                    payload
                        .get("exchanges")
                        .cloned()
                        .ok_or("E078 requires exchanges")?,
                )
                .map_err(|err| err.to_string())?;
                if exchanges.is_empty() || exchanges.iter().any(|(from, to)| from == to) {
                    return Err("E078 requires distinct exchange pairs or decline".into());
                }
                let owner = &mut self.public.players[pending.player];
                let occupations = owner
                    .played_cards
                    .iter()
                    .filter(|id| {
                        self.card_set
                            .definition(id)
                            .is_some_and(|card| card.kind == crate::cards::CardKind::Occupation)
                    })
                    .count() as u32;
                let give: Vec<_> = exchanges.iter().map(|&(from, _)| (from, 1)).collect();
                let receive: Vec<_> = exchanges.iter().map(|&(_, to)| (to, 1)).collect();
                crate::on_play_immediate_ops::apply_sleight_of_hand_exchange(
                    &mut owner.supply,
                    occupations,
                    &give,
                    &receive,
                )
                .map_err(|err| format!("E078 exchange: {err:?}"))?;
                Ok(())
            }
            (
                PendingKind::Custom {
                    source_card,
                    payload: offer,
                },
                PendingResolution::Custom { payload },
            ) if source_card == "E127"
                && offer["type"] == "after_worker_optional"
                && offer["action"] == "optional_free_room" =>
            {
                if !matches!(
                    &pending.continuation,
                    crate::pending::Continuation::PostWork { player, resume, .. }
                        if *player == pending.player
                            && resume.step == crate::pending::ChainStep::AfterCardPlay
                ) || !self.public.players[pending.player]
                    .played_cards
                    .iter()
                    .any(|id| id == "E127")
                {
                    return Err("E127 requires its genuine on-play room offer".into());
                }
                let confirmed = payload
                    .get("confirmed")
                    .and_then(serde_json::Value::as_bool)
                    .ok_or("E127 requires confirmation or decline")?;
                if !confirmed {
                    return Ok(());
                }
                let site = payload
                    .get("room_site")
                    .and_then(serde_json::Value::as_u64)
                    .and_then(|n| usize::try_from(n).ok())
                    .ok_or("E127 requires one chosen room site")?;
                if !offer["room_sites"].as_array().is_some_and(|sites| {
                    sites
                        .iter()
                        .any(|offered| offered.as_u64() == Some(site as u64))
                }) {
                    return Err("E127 room site was not offered".into());
                }
                // The common apply_pending_with_field_gains boundary compares
                // the pre-answer farm and dispatches this receipt exactly once.
                crate::on_play_immediate_batch_ops::apply_e127_room_at(
                    &mut self.public.players[pending.player],
                    site,
                )?;
                Ok(())
            }
            (PendingKind::Custom { .. }, PendingResolution::Custom { payload }) => {
                if matches!(
                    &pending.kind,
                    crate::pending::PendingKind::Custom { source_card, payload: p }
                        if source_card == "A158"
                            && p.get("type").and_then(|v| v.as_str())
                                == Some("a158_culinary_artist")
                ) {
                    return self.apply_a158_culinary_artist_offer(pending, payload);
                }
                if matches!(
                    &pending.kind,
                    crate::pending::PendingKind::Custom { source_card, payload: p }
                        if source_card == "A156"
                            && p.get("type").and_then(|v| v.as_str()) == Some("a156_buyer")
                ) {
                    return self.apply_a156_buyer_offer(pending, payload);
                }
                if matches!(
                    &pending.kind,
                    crate::pending::PendingKind::Custom { source_card, payload: p }
                        if source_card == "C060"
                            && p.get("type").and_then(|v| v.as_str())
                                == Some("c060_before_bake_build")
                ) {
                    return self.apply_c060_before_bake_build(pending, payload);
                }
                if matches!(
                    &pending.kind,
                    crate::pending::PendingKind::Custom { source_card, payload: p }
                        if source_card == "A027"
                            && p.get("type").and_then(|v| v.as_str())
                                == Some("a027_oven_build")
                ) {
                    return self.apply_a027_oven_build(pending, payload);
                }
                if matches!(
                    &pending.kind,
                    crate::pending::PendingKind::Custom { source_card, payload: p }
                        if source_card == "B003"
                            && p.get("type").and_then(|v| v.as_str())
                                == Some("b003_moonshine")
                ) {
                    return self.apply_b003_moonshine(pending, payload);
                }
                if matches!(
                    &pending.kind,
                    crate::pending::PendingKind::Custom { source_card, payload: p }
                        if source_card == "B009"
                            && p.get("type").and_then(|v| v.as_str()) == Some("b009_choice")
                ) {
                    return self.apply_b009_choice(pending, payload);
                }
                if matches!(
                    &pending.kind,
                    crate::pending::PendingKind::Custom { source_card, payload: p }
                        if source_card == "B167"
                            && p.get("type").and_then(|v| v.as_str())
                                == Some("b167_stable_master")
                ) {
                    return self.apply_b167_stable_master(pending, payload);
                }
                if matches!(
                    &pending.kind,
                    crate::pending::PendingKind::Custom { source_card, payload: p }
                        if source_card == "E106"
                            && p.get("type").and_then(|v| v.as_str())
                                == Some("e106_emergency_seller")
                ) {
                    return self.apply_e106_emergency_seller(pending, payload);
                }
                if pending.is_d159_reed_seller_offer() {
                    return self.apply_d159_reed_seller(pending, payload);
                }
                if pending.is_e167_dairy_offer() {
                    return self.apply_e167_dairy_choice(pending, payload);
                }
                if pending.is_c138_day_laborer_offer() {
                    return self.apply_c138_day_laborer_choice(pending, payload);
                }
                if pending.is_b087_build_or_renovate_offer() {
                    return self.apply_b087_build_or_renovate(pending, payload);
                }
                if pending.is_e082_exchange_offer() {
                    return self.apply_e082_post_space_exchange(pending, payload);
                }
                if pending.is_e053_boar_spear_offer() {
                    return self.apply_e053_boar_spear_convert(pending, payload);
                }
                if pending.is_e103_wolf_offer() {
                    return self.apply_e103_wolf_take(pending, payload);
                }
                if let Some(result) = self.try_apply_worker_placement(pending, payload) {
                    return result;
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
                if pending.is_c022_offer() {
                    // C022 籠椅子: shape-check only here; the confirmed move
                    // itself runs in `apply_c022_basket_chair` just before
                    // `resume_post_work` commits the placement. A decline
                    // changes nothing.
                    let crate::pending::Continuation::PostWork { player, .. } =
                        &pending.continuation
                    else {
                        return Err("C022 requires a real work action".into());
                    };
                    if *player != pending.player
                        || payload
                            .get("confirmed")
                            .and_then(serde_json::Value::as_bool)
                            .is_none()
                    {
                        return Err("invalid basket chair follow-up".into());
                    }
                    return Ok(());
                }
                if pending.is_c003_offer() {
                    // C003 馬車旅行: shape-check only here; the confirmed
                    // extra placement grant runs in `apply_c003_carriage_trip`
                    // just before `resume_post_work` commits the placement.
                    let crate::pending::Continuation::PostWork { player, .. } =
                        &pending.continuation
                    else {
                        return Err("C003 requires a real work action".into());
                    };
                    if *player != pending.player
                        || payload
                            .get("confirmed")
                            .and_then(serde_json::Value::as_bool)
                            .is_none()
                    {
                        return Err("invalid carriage trip follow-up".into());
                    }
                    return Ok(());
                }
                if pending.is_full_peasant_offer() {
                    // B130 汎農: shape-check only here; the confirmed move
                    // itself runs in `apply_b130_full_peasant` just before
                    // `resume_post_work` rewrites the completion onto the
                    // sibling space. A decline changes nothing.
                    let crate::pending::Continuation::PostWork {
                        player,
                        completion,
                        resume,
                    } = &pending.continuation
                    else {
                        return Err("B130 requires a real work action".into());
                    };
                    if *player != pending.player
                        || (resume.space_applied
                            && !self.valid_straw_hat_followup(pending, *player, completion))
                        || resume.step != crate::pending::ChainStep::FinishPlacement
                        || !matches!(
                            completion.action.space,
                            Space::Fencing | Space::GrainUtilization
                        )
                        || payload
                            .get("confirmed")
                            .and_then(serde_json::Value::as_bool)
                            .is_none()
                    {
                        return Err("invalid full peasant follow-up".into());
                    }
                    return Ok(());
                }
                if pending.is_junior_artist_offer() {
                    // B152 駆け出し画家: shape-check only here; the confirmed
                    // move itself runs in `apply_b152_junior_artist` just
                    // before `resume_post_work` rewrites the completion onto
                    // the chosen target space. A decline changes nothing.
                    let crate::pending::Continuation::PostWork {
                        player,
                        completion,
                        resume,
                    } = &pending.continuation
                    else {
                        return Err("B152 requires a real work action".into());
                    };
                    if *player != pending.player
                        || (resume.space_applied
                            && !self.valid_straw_hat_followup(pending, *player, completion))
                        || resume.step != crate::pending::ChainStep::FinishPlacement
                        || completion.action.space != Space::DayLaborer
                        || payload
                            .get("confirmed")
                            .and_then(serde_json::Value::as_bool)
                            .is_none()
                    {
                        return Err("invalid junior artist follow-up".into());
                    }
                    return Ok(());
                }
                if pending.is_b150_move_offer() {
                    // B150 大規模農家: shape-check only here; the confirmed
                    // combined turn runs in `apply_b150_move` before the
                    // completion is rewritten onto the other space.
                    let crate::pending::Continuation::PostWork {
                        player,
                        completion,
                        resume,
                    } = &pending.continuation
                    else {
                        return Err("B150 requires a real work action".into());
                    };
                    if *player != pending.player
                        || resume.space_applied
                        || resume.step != crate::pending::ChainStep::FinishPlacement
                        || !matches!(
                            completion.action.space,
                            Space::FarmExpansion | Space::MajorImprovement
                        )
                        || payload
                            .get("confirmed")
                            .and_then(serde_json::Value::as_bool)
                            .is_none()
                    {
                        return Err("invalid B150 follow-up".into());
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
                    == Some("a076_work_phase_start_exchange")
                {
                    let confirmed = payload
                        .get("confirmed")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    if confirmed {
                        let give: Good = serde_json::from_value(
                            pending
                                .context
                                .get("give")
                                .cloned()
                                .unwrap_or(serde_json::Value::Null),
                        )
                        .map_err(|e| format!("invalid A076 give good: {e}"))?;
                        let give_amount = pending
                            .context
                            .get("give_amount")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(1) as u32;
                        let receive: Vec<(Good, u32)> = serde_json::from_value(
                            pending
                                .context
                                .get("receive")
                                .cloned()
                                .unwrap_or(serde_json::Value::Null),
                        )
                        .map_err(|e| format!("invalid A076 receive goods: {e}"))?;
                        let round = self.public.round;
                        let grain_receipt: u32 = receive
                            .iter()
                            .filter(|(good, _)| *good == Good::Grain)
                            .map(|(_, amount)| *amount)
                            .sum();
                        let player = &mut self.public.players[pending.player];
                        let mut paid = player.supply.clone();
                        paid.pay(give, give_amount)?;
                        for (good, amount) in &receive {
                            let next = paid
                                .get(*good)
                                .checked_add(*amount)
                                .ok_or("resource overflow")?;
                            paid.set(*good, next);
                        }
                        player.supply = paid;
                        if grain_receipt > 0 {
                            let player = &mut self.public.players[pending.player];
                            crate::card_events::settle_grain_receipt(
                                player,
                                &mut self.public.card_accumulations,
                                &mut self.public.card_uses_game,
                                round,
                                grain_receipt,
                                crate::trigger_phase::GainSource::CardEffect,
                            )?;
                        }
                    }
                    return Ok(());
                }
                if pending.context.get("type").and_then(|v| v.as_str())
                    == Some("c103_round_start_exchange")
                {
                    let choice = payload
                        .get("choice")
                        .and_then(|v| v.as_str())
                        .unwrap_or("decline");
                    if choice == "decline" {
                        return Ok(());
                    }
                    if choice != "accept" {
                        return Err("invalid C103 exchange choice".into());
                    }
                    let option_index = payload
                        .get("option_index")
                        .and_then(|v| v.as_u64())
                        .ok_or("C103 option index required")?;
                    let options = pending
                        .context
                        .get("options")
                        .and_then(|v| v.as_array())
                        .cloned()
                        .unwrap_or_default();
                    let chosen = options
                        .iter()
                        .find(|option| {
                            option.get("index").and_then(|v| v.as_u64()) == Some(option_index)
                        })
                        .ok_or("C103 option is not offered")?
                        .clone();
                    let give: Vec<(Good, u32)> = serde_json::from_value(
                        chosen
                            .get("give")
                            .cloned()
                            .unwrap_or(serde_json::Value::Null),
                    )
                    .map_err(|e| format!("invalid C103 give goods: {e}"))?;
                    let give_animals: Vec<(Animal, u32)> = serde_json::from_value(
                        chosen
                            .get("give_animals")
                            .cloned()
                            .unwrap_or(serde_json::Value::Null),
                    )
                    .map_err(|e| format!("invalid C103 give animals: {e}"))?;
                    let receive: Vec<(Good, u32)> = serde_json::from_value(
                        chosen
                            .get("receive")
                            .cloned()
                            .unwrap_or(serde_json::Value::Null),
                    )
                    .map_err(|e| format!("invalid C103 receive goods: {e}"))?;
                    let receive_animals: Vec<(Animal, u32)> = serde_json::from_value(
                        chosen
                            .get("receive_animals")
                            .cloned()
                            .unwrap_or(serde_json::Value::Null),
                    )
                    .map_err(|e| format!("invalid C103 receive animals: {e}"))?;
                    if !self.public.players[pending.player]
                        .played_cards
                        .iter()
                        .any(|id| id == "C103")
                    {
                        return Err("stale C103 exchange".into());
                    }
                    let mut next = self.public.players[pending.player].clone();
                    for (good, amount) in &give {
                        next.supply.pay(*good, *amount)?;
                    }
                    for (animal, amount) in &give_animals {
                        crate::field_sow_occ_ops::remove_animals_from_any_location(
                            &mut next, *animal, *amount,
                        )?;
                    }
                    let mut grain_receipt = 0;
                    for (good, amount) in &receive {
                        next.supply.gain(*good, *amount);
                        if *good == Good::Grain {
                            grain_receipt += *amount;
                        }
                    }
                    for (animal, amount) in &receive_animals {
                        let plan = crate::card_events::auto_animal_plan(&next, *animal, *amount);
                        if plan.discard > 0 {
                            return Err("C103 received animal has no room".into());
                        }
                        crate::engine::place_animals(
                            &mut next,
                            &plan,
                            *amount,
                            &self.card_set.definitions,
                        )?;
                    }
                    if !receive_animals.is_empty() {
                        crate::card_events::award_animal_acquisition_bonuses(
                            &self.card_set,
                            &mut next,
                        )?;
                    }
                    self.public.players[pending.player] = next;
                    if grain_receipt > 0 {
                        let player = &mut self.public.players[pending.player];
                        crate::card_events::settle_grain_receipt(
                            player,
                            &mut self.public.card_accumulations,
                            &mut self.public.card_uses_game,
                            self.public.round,
                            grain_receipt,
                            crate::trigger_phase::GainSource::CardEffect,
                        )?;
                    }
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
                            if matches!(
                                payload.get("action").and_then(|v| v.as_str()),
                                Some("optional_pay_good_gain_animal" | "c168_day_laborer_animals")
                            )
                    );
                    let optional_grain_receipt = confirmed
                        && matches!(
                            &pending.kind,
                            crate::pending::PendingKind::Custom { source_card, payload }
                                if (source_card == "D138"
                                    && payload.get("action").and_then(|v| v.as_str())
                                        == Some("animal_space_leave_one"))
                                    || (source_card == "C102"
                                        && payload.get("action").and_then(|v| v.as_str())
                                            == Some("space_return_or_place_exchange"))
                        );
                    let grain_before = self.public.players[beneficiary].supply.grain;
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
                    if optional_grain_receipt {
                        let grain = self.public.players[beneficiary]
                            .supply
                            .grain
                            .saturating_sub(grain_before);
                        crate::card_events::settle_game_grain_receipt(
                            self,
                            beneficiary,
                            grain,
                            crate::trigger_phase::GainSource::CardEffect,
                        )?;
                    }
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
                        if let Some(offer) = crate::round_boundary::opening_offer(pending) {
                            return crate::round_boundary::resolve_opening_offer(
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
                            (
                                RoundBoundaryOfferKind::ResourceChoice { options },
                                RoundBoundaryResolution::AcceptResourceChoice { option_index },
                            ) => options.get(*option_index).map_or(0, |bundle| bundle.grain),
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
            (PendingKind::NightLoot { .. }, PendingResolution::NightLoot { goods }) => {
                if !crate::on_play_real_actions::is_e005_pending(self, pending, pending.player) {
                    return Err(
                        "E005 building-resource choice requires its real on-play offer".into(),
                    );
                }
                crate::on_play_real_actions::finish_e005(self, pending.player, goods)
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
                // D001: the offered completion (or an explicit decline) is
                // resolved through the zigzag-specific finisher, which plows
                // the chosen cell and only then passes the card left. The
                // generic field-gain settlement in the caller still runs on
                // the chosen site afterwards.
                if source_card == "D001" {
                    if !crate::on_play_real_actions::is_d001_pending(self, pending, pending.player)
                    {
                        return Err("D001 zigzag choice requires its real on-play offer".into());
                    }
                    let site = match site_indices.as_slice() {
                        [] => None,
                        [index] => Some(valid_sites[*index]),
                        _ => return Err("D001 offers at most one zigzag field".into()),
                    };
                    return crate::on_play_real_actions::finish_d001(self, pending.player, site);
                }
                if source_card == "E004" {
                    if !crate::on_play_real_actions::is_e004_pending(self, pending, pending.player)
                    {
                        return Err(
                            "E004 grain-field choice requires its real on-play offer".into()
                        );
                    }
                    let [index] = site_indices.as_slice() else {
                        return Err("E004 requires exactly one grain field".into());
                    };
                    let site = *valid_sites
                        .get(*index)
                        .ok_or("E004 grain-field choice is not offered")?;
                    return crate::on_play_real_actions::finish_e004(self, pending.player, site);
                }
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
                // C037 Dwelling Mound: the mandatory per-tile food cost is
                // charged for these tiles on top of the offer's own cost,
                // and the whole resolution is refused when the owner cannot
                // cover both (checked before anything is paid or consumed).
                let field_food_cost = player
                    .field_tile_food_cost_per_tile
                    .saturating_mul(site_indices.len() as u32);
                let food_cost_total = field_food_cost
                    + match cost {
                        Some((crate::model::Good::Food, amt)) => *amt,
                        _ => 0,
                    };
                if player.supply.food < food_cost_total {
                    return Err("field tile requires food payment (C037)".into());
                }
                if source_card == "B019" || source_card == "C019" || source_card == "D020" {
                    let legal = crate::sow_hooks::valid_plow_sites_for_player(player);
                    let max_fields = if source_card == "B019" { 1 } else { 2 };
                    let valid_space = *trigger_space == Space::Farmland
                        || (*source_card == "D020" && *trigger_space == Space::Cultivation);
                    let sites_ok = if *source_card == "D020" {
                        let mut preview = player.clone();
                        let mut remaining = site_indices.clone();
                        let mut ok = true;
                        while !remaining.is_empty() {
                            let step = crate::sow_hooks::valid_plow_sites_for_player(&preview);
                            let Some(position) = remaining
                                .iter()
                                .position(|&index| step.contains(&valid_sites[index]))
                            else {
                                ok = false;
                                break;
                            };
                            let site = valid_sites[remaining.remove(position)];
                            preview.farm[site].tile = crate::model::Tile::Field {
                                crop: None,
                                remaining: 0,
                            };
                        }
                        ok
                    } else {
                        site_indices
                            .iter()
                            .all(|&index| legal.contains(&valid_sites[index]))
                    };
                    if !valid_space
                        || site_indices.is_empty()
                        || site_indices.len() > max_fields
                        || cost.is_some()
                        || !player.played_cards.iter().any(|id| id == source_card)
                        || !sites_ok
                    {
                        return Err(format!("invalid {source_card} extra field"));
                    }
                    for _ in 0..site_indices.len() {
                        crate::card_events::consume_card_field_tile(
                            &mut self.public.card_accumulations,
                            pending.player,
                            source_card,
                        )?;
                    }
                }
                if let Some((good, cost_amt)) = cost {
                    player.supply.pay(*good, *cost_amt)?;
                }
                if field_food_cost > 0 {
                    player.supply.food -= field_food_cost;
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
                // E156 粘土坑所有者: a granted-action build is a 「建設」
                // for other players' Claypit Owner (printed cost).
                crate::card_events::trigger_claypit_owner_improvement(
                    pending.player,
                    &mut self.public.players,
                    &item.cost(),
                )?;
                // C137 炭焼き: a baking major build is a 「建設」 event for every
                // seat holding the card; the builder's own seat fires too.
                crate::card_events::trigger_charcoal_burner_for_major(
                    &mut self.public.players,
                    item,
                )?;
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
                PendingKind::MajorOrMinorImprovementAction {
                    source_card,
                    options,
                    trigger_space,
                    ..
                },
                PendingResolution::MajorOrMinorImprovementAction { option },
            ) => {
                // A095 釣り師: the granted "Major or Minor Improvement" action
                // plays exactly one improvement and nothing else. `None`
                // declines (only a declinable decision may offer that; the
                // pattern `validate_resolution` already refused it otherwise).
                let is_d096 = source_card == "D096";
                let Some(position) = option else {
                    if is_d096 {
                        self.queue_d096_next_improvement_offer(pending)?;
                    }
                    return Ok(());
                };
                // C096: the repeat costs its printed 1 food, paid only on
                // acceptance (spec spend_resource step). Declining above
                // returns before this charge.
                if matches!(&pending.kind, PendingKind::MajorOrMinorImprovementAction { source_card, .. } if source_card == "C096")
                {
                    self.public.players[pending.player]
                        .supply
                        .pay(crate::model::Good::Food, 1)?;
                }
                let candidate = options
                    .get(*position)
                    .ok_or("invalid major-or-minor improvement index")?;
                // D102 厩の見本作り grants a Minor Improvement action only:
                // a hand-made Major candidate under this source is refused,
                // keeping the printed 「小さい進歩」scope tamper-proof.
                if matches!(&pending.kind, PendingKind::MajorOrMinorImprovementAction { source_card, .. } if source_card == "D102")
                    && matches!(candidate, crate::pending::MajorOrMinorOption::Major { .. })
                {
                    return Err("D102 granted action is a minor improvement only".into());
                }
                if is_d096 {
                    let offered = match candidate {
                        crate::pending::MajorOrMinorOption::Major { cost, .. }
                        | crate::pending::MajorOrMinorOption::Minor { cost, .. } => cost,
                    };
                    let base = match candidate {
                        crate::pending::MajorOrMinorOption::Major { improvement_id, .. } => {
                            let item = *Improvement::ALL
                                .iter()
                                .find(|imp| imp.id() == improvement_id.as_str())
                                .ok_or("unknown major improvement in decision")?;
                            let player = &self.public.players[pending.player];
                            crate::improvement_discount_ops::cost_bundle(
                                &crate::engine::major_cost(player, item),
                            )
                        }
                        crate::pending::MajorOrMinorOption::Minor { card_id, .. } => {
                            let card = self
                                .card_set
                                .definition(card_id)
                                .ok_or("unknown minor improvement in decision")?;
                            let player = &self.public.players[pending.player];
                            crate::cards::card_costs(card, player, 0, None)
                                .ok_or("the minor improvement cost overflowed")?
                        }
                    };
                    let base_wood = base.get(&crate::model::Good::Wood).copied().unwrap_or(0);
                    let offered_wood = offered.get(&crate::model::Good::Wood).copied().unwrap_or(0);
                    let credit = base_wood.saturating_sub(offered_wood);
                    if credit > 0 {
                        let current = self.public.players[pending.player]
                            .supply
                            .get(crate::model::Good::Wood);
                        self.public.players[pending.player].supply.set_uncounted(
                            crate::model::Good::Wood,
                            current.saturating_add(credit),
                        );
                    }
                }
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
                        // E156 粘土坑所有者: a granted-action build is a
                        // 「建設」 for other players' Claypit Owner (printed cost).
                        crate::card_events::trigger_claypit_owner_improvement(
                            pending.player,
                            &mut self.public.players,
                            &item.cost(),
                        )?;
                        // C137 炭焼き: a baking major build is a 「建設」 event for every
                        // seat holding the card; the builder's own seat fires too.
                        crate::card_events::trigger_charcoal_burner_for_major(
                            &mut self.public.players,
                            item,
                        )?;
                        if is_d096 {
                            self.queue_d096_next_improvement_offer(pending)?;
                        }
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
                        self.check_night_loot_prereqs(card_id)?;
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
                        self.apply_night_loot_effects(pending.player, card_id, None)?;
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
                        let result = crate::card_zones::handle_post_play_destination(
                            &mut ctx,
                            &card_set,
                            pending.player,
                            card_id,
                            num_players,
                        )
                        .map_err(|e| e.to_string());
                        result?;
                        if is_d096 {
                            self.queue_d096_next_improvement_offer(pending)?;
                        } else {
                            self.open_granted_on_play_bake(
                                pending,
                                pending.player,
                                card_id,
                                *trigger_space,
                            )?;
                        }
                        Ok(())
                    }
                }
            }
            (
                PendingKind::DiscountedImprovementAction {
                    options, discount, ..
                },
                PendingResolution::MajorOrMinorImprovementAction { option },
            ) => {
                // E130 やり手 (Overachiever): the granted action plays exactly
                // one improvement whose cost is `discount` lower in one material
                // of the owner's choice. The offer already holds one entry per
                // (improvement, material) pair, so the chosen POSITION selects
                // both the improvement and the material; the engine never picks
                // the material for the owner.
                //
                // The reduction is applied by crediting the chosen material for
                // the length of the payment and then paying the canonical,
                // undiscounted price. The improvement is therefore bought /
                // played through the same engine path as any other (well
                // schedule, fireplace exchange, A053 gains, after-improvement
                // triggers, on-play dispatch) and the net supply change is
                // exactly the printed "one lower in that material". The credit
                // uses the uncounted setter, so it never inflates A053's
                // work-phase building-resource count, and it is rolled back when
                // the canonical payment refuses.
                let Some(position) = option else {
                    // The printed 「〜できる」 is declined: nothing changes.
                    return Ok(());
                };
                let candidate = options
                    .get(*position)
                    .ok_or("invalid discounted improvement index")?;
                let owner = pending.player;
                match candidate {
                    crate::pending::MajorOrMinorOption::Major {
                        improvement_id,
                        cost: offered,
                    } => {
                        let item = *Improvement::ALL
                            .iter()
                            .find(|imp| imp.id() == improvement_id.as_str())
                            .ok_or("unknown major improvement in decision")?;
                        let base = {
                            let player = &self.public.players[owner];
                            let entries = crate::engine::major_cost(player, item);
                            crate::improvement_discount_ops::cost_bundle(&entries)
                        };
                        let material = crate::improvement_discount_ops::discount_material(
                            &base, offered, *discount,
                        );
                        let Some(material) = material else {
                            return Err("the offered cost is not the printed discount".into());
                        };
                        // Refuse a decision the owner can no longer pay for
                        // before touching the supply: the canonical purchase
                        // re-derives its own price, so a stale offer must not
                        // leave a credit behind.
                        let payable = {
                            let player = &self.public.players[owner];
                            crate::engine::payable_major_cost(player, item)
                        };
                        if payable.is_none() {
                            return Err("cannot pay for the offered major improvement".into());
                        }
                        let before_supply = self.public.players[owner].supply.clone();
                        if let Some(good) = material {
                            let current = self.public.players[owner].supply.get(good);
                            self.public.players[owner]
                                .supply
                                .set_uncounted(good, current.saturating_add(*discount));
                        }
                        let round = self.public.round;
                        let bought = crate::engine::buy_major_improvement(
                            &mut self.public.players[owner],
                            &mut self.public.improvement_market,
                            &mut self.delayed_well,
                            &mut self.public.well_food_schedule,
                            round,
                            item,
                            &self.card_set.definitions,
                        );
                        if let Err(error) = bought {
                            self.public.players[owner].supply = before_supply;
                            return Err(error.to_string());
                        }
                        // The granted action builds the major like any other
                        // purchase: E144 Wares Salesman fires for converter
                        // improvements and E156 Claypit Owner sees the printed
                        // cost (the A095 grant's contract).
                        crate::card_events::trigger_wares_salesman_for_building_resources(
                            &mut self.public.players,
                            &self.card_set,
                            crate::card_events::building_resources_converted_to_food_by_improvement(
                                item,
                            ),
                            None,
                        );
                        crate::card_events::trigger_claypit_owner_improvement(
                            owner,
                            &mut self.public.players,
                            &item.cost(),
                        )?;
                        // C137 炭焼き: a baking major build is a 「建設」 event for every
                        // seat holding the card; the builder's own seat fires too.
                        crate::card_events::trigger_charcoal_burner_for_major(
                            &mut self.public.players,
                            item,
                        )?;
                        Ok(())
                    }
                    crate::pending::MajorOrMinorOption::Minor {
                        card_id,
                        cost: offered,
                    } => {
                        let round = self.public.round;
                        let material = {
                            let card = self
                                .card_set
                                .definition(card_id)
                                .ok_or("unknown minor improvement in decision")?;
                            if card.kind != crate::cards::CardKind::MinorImprovement {
                                return Err("the offered card is not a minor improvement".into());
                            }
                            let player = &self.public.players[owner];
                            let playable =
                                crate::cards::can_play(&self.card_set, card, player, round, 0);
                            if !playable {
                                return Err(
                                    "the offered minor improvement is no longer playable".into()
                                );
                            }
                            let base = crate::cards::card_costs(card, player, 0, None)
                                .ok_or("the offered minor improvement cost overflowed")?;
                            let material = crate::improvement_discount_ops::discount_material(
                                &base, offered, *discount,
                            );
                            material.ok_or("the offered cost is not the printed discount")?
                        };
                        self.check_night_loot_prereqs(card_id)?;
                        let before_supply = self.public.players[owner].supply.clone();
                        if let Some(good) = material {
                            let current = self.public.players[owner].supply.get(good);
                            self.public.players[owner]
                                .supply
                                .set_uncounted(good, current.saturating_add(*discount));
                        }
                        // Validate and pay through the canonical card-play path,
                        // so prerequisites, discounts, substitutions and printed
                        // extra payments behave exactly as they do on a Minor
                        // Improvement action; the credit above is the reduction.
                        let paid = crate::cards::play_validate_pay(
                            &self.card_set,
                            &mut self.cards.hands[owner],
                            &mut self.public.players[owner],
                            card_id,
                            crate::cards::CardKind::MinorImprovement,
                            round,
                            0,
                        );
                        if let Err(error) = paid {
                            self.public.players[owner].supply = before_supply;
                            return Err(error);
                        }
                        let mut ctx = crate::card_zones::CardMoveCtx {
                            cards: &mut self.cards,
                            players: &mut self.public.players,
                            improvement_market: &mut self.public.improvement_market,
                        };
                        crate::card_zones::play_from_hand(&mut ctx, owner, card_id)
                            .map_err(|e| e.to_string())?;
                        self.load_played_card_stacks(owner, card_id);
                        // The offer opens before the space resolves, so no
                        // action-space occupancy is in flight for this play.
                        let owned_spaces = owned_card_play_spaces(
                            &self.public.used_by_player,
                            &self.public.space_occupancy_ledger,
                            owner,
                            card_id,
                            None,
                        );
                        crate::card_events::dispatch_play_with_accumulations_and_space(
                            &self.card_set,
                            owner,
                            card_id,
                            0,
                            &mut self.cards,
                            &mut self.public.players,
                            &mut self.public.card_accumulations,
                            &mut self.public.improvement_market,
                            &mut self.delayed_well,
                            self.public.round,
                            owned_spaces,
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
                        self.apply_night_loot_effects(owner, card_id, None)?;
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
                            owner,
                            card_id,
                            num_players,
                        )
                        .map_err(|e| e.to_string())
                    }
                }
            }
            (
                PendingKind::A111RoomBuildRoundFood {
                    source_card,
                    trigger_round,
                    good,
                    amount,
                    rounds,
                },
                PendingResolution::A111RoomBuildRoundFood { accept },
            ) => {
                if *accept {
                    let player = &mut self.public.players[pending.player];
                    for offset in 1..=*rounds {
                        let round = (*trigger_round).saturating_add(offset);
                        player.schedule_round_space_delivery(
                            round,
                            source_card,
                            crate::model::RoundSpacePayload::Good {
                                good: *good,
                                amount: *amount,
                            },
                        );
                    }
                }
                Ok(())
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
            ) => {
                let typed_parent =
                    crate::baking_capability::site_manager_registered_parent(self, pending);
                let item = options
                    .get(*option_index)
                    .ok_or("invalid Site Manager option")?
                    .improvement;
                self.resolve_site_manager_purchase(pending.player, options, *option_index, baking)?;
                if typed_parent && baking.is_empty() {
                    if let Some(mut child) =
                        crate::baking_capability::site_manager_registered_oven_offer(
                            self, pending, item,
                        )
                    {
                        child.id = self.next_decision_id;
                        self.next_decision_id =
                            child.id.checked_add(1).ok_or("decision ID overflow")?;
                        child.continuation = pending.continuation.clone();
                        child.state_hash_before = self.state_hash();
                        self.pending = Some(child);
                    }
                }
                Ok(())
            }
            (PendingKind::BakeBread { .. }, PendingResolution::BakeBreadWithSources { baking }) => {
                if baking.is_empty() {
                    return Err("must bake at least one grain".into());
                }
                crate::engine::baking::bake_registered_sources(
                    self.card_set.card_set(),
                    &mut self.public.players[pending.player],
                    baking,
                )
            }
            (PendingKind::BakeBread { .. }, PendingResolution::BakeBread { confirmed }) => {
                if *confirmed {
                    // Execute the granted Bake Bread action with the engine's
                    // canonical baking (oven capacity/rate table), so the
                    // granted action and the space action can never disagree.
                    let owner = &mut self.public.players[pending.player];
                    if crate::baking_capability::can_open_typed_bake_grant(
                        self.card_set.card_set(),
                        owner,
                    ) {
                        crate::engine::bake_registered_max(self.card_set.card_set(), owner)
                            .map(|_| ())
                    } else {
                        crate::engine::bake_bread_max(owner).map(|_| ())
                    }
                } else {
                    Ok(())
                }
            }
            (
                PendingKind::GrantedAction {
                    source_card,
                    action,
                    ..
                },
                PendingResolution::GrantedAction { detail },
            ) if source_card == "C016"
                && *action == crate::turn_flow_ops::GrantedActionKind::BuildFences =>
            {
                crate::cards::per_card_generated::c016::resolve_fences(
                    &mut self.public.players[pending.player],
                    detail.as_ref(),
                )
            }
            (
                PendingKind::GrantedAction {
                    source_card,
                    action,
                    trigger_space,
                    optional,
                },
                PendingResolution::GrantedAction { detail },
            ) if source_card == "C015" => {
                if *action != crate::turn_flow_ops::GrantedActionKind::BuildFences
                    || *trigger_space != Space::PigMarket
                    || !*optional
                    || !matches!(&pending.continuation,
                        crate::pending::Continuation::BeforeWork { player, completion, .. }
                            if *player == pending.player
                                && completion.action.space == Space::PigMarket)
                {
                    return Err("invalid C015 before-worker fencing grant".into());
                }
                crate::cards::per_card_generated::c015::resolve_fences(
                    &mut self.public.players[pending.player],
                    detail.as_ref(),
                )
            }
            (
                PendingKind::GrantedAction {
                    source_card,
                    action,
                    trigger_space,
                    ..
                },
                PendingResolution::GrantedAction { detail },
            ) if source_card == "C025" => {
                if *action != crate::turn_flow_ops::GrantedActionKind::BakeBread
                    || !crate::baking_capability::typed_bake_grant_is_genuine(self, pending)
                {
                    return Err("invalid C025 Bake Bread grant".into());
                }
                self.apply_c025_bake_grant(pending, *trigger_space, detail.as_ref())
            }
            // A150 舞台の裏方: the granted Build Fences branch of the
            // owner's accepted choice. Only a genuine A150 child decision
            // (spawned by `apply_a150_stagehand_offer`) may resolve here, and
            // the fences go through the ordinary fencing builder at the
            // printed action price.
            (
                PendingKind::GrantedAction {
                    source_card,
                    action,
                    trigger_space,
                    optional,
                },
                PendingResolution::GrantedAction { detail },
            ) if source_card == "A150"
                && *action == crate::turn_flow_ops::GrantedActionKind::BuildFences
                && *trigger_space == Space::TravelingPlayers
                && *optional =>
            {
                if !pending.is_a150_stagehand_child()
                    || !self.public.players[pending.player]
                        .played_cards
                        .iter()
                        .any(|id| id == "A150")
                {
                    return Err("invalid A150 fencing grant".into());
                }
                crate::other_player_interrupt_t3_ops::a150_resolve_fences(
                    &mut self.public.players[pending.player],
                    detail.as_ref(),
                )
            }
            (
                PendingKind::GrantedAction {
                    action,
                    trigger_space,
                    ..
                },
                PendingResolution::GrantedAction { detail },
            ) => {
                if matches!(detail, Some(crate::engine::Detail::BakeWithSources { .. }))
                    && !crate::baking_capability::typed_bake_grant_is_genuine(self, pending)
                {
                    return Err("typed bake requires a genuine granted action".into());
                }
                // The oven's printed grant has only this explicit route;
                // legacy physical-only formats cannot bypass ownership.
                if (pending.context["minor_oven_on_play"] == true
                    || pending.context.get("major_oven_on_purchase").is_some()
                    || pending.context.get("site_manager_oven_purchase").is_some())
                    && detail.is_some()
                    && !matches!(detail, Some(crate::engine::Detail::BakeWithSources { .. }))
                {
                    return Err("oven on-play baking requires typed allocation".into());
                }
                self.execute_granted_action(
                    pending.player,
                    *action,
                    detail.as_ref(),
                    Some(*trigger_space),
                    Some(&pending.continuation),
                )
            }
            (
                PendingKind::BuildRooms {
                    valid_sites,
                    reed_discount_per_room,
                    ..
                },
                choice @ (PendingResolution::BuildRooms { sites }
                | PendingResolution::WorkPhaseRoomsManual { sites, .. }
                | PendingResolution::BuildRoomsWithWood { sites, .. }),
            ) => {
                let wood_sites = match choice {
                    PendingResolution::WorkPhaseRoomsManual { wood_sites, .. } => {
                        if !wood_sites.is_empty() {
                            crate::engine::check_wood_sites(sites, wood_sites)?;
                        }
                        wood_sites.as_slice()
                    }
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
                PendingKind::ChooseAnimalPlacement { animal, amount, .. },
                PendingResolution::ChooseAnimalPlacement { plan },
            ) => {
                if plan.animal != *animal {
                    return Err("animal placement species differs from offer".into());
                }
                let player = &mut self.public.players[pending.player];
                crate::engine::place_animals(player, plan, *amount, &self.card_set.definitions)
                    .map_err(|e| format!("animal placement failed: {e}"))?;
                // A153/B154: pending-resolution placement completed — the spec
                // trigger `after_animal_acquisition` evaluates after every
                // acquisition route.
                crate::card_events::award_animal_acquisition_bonuses(&self.card_set, player)?;
                Ok(())
            }
            (
                PendingKind::RenovationExchange {
                    source_card,
                    give,
                    give_amount,
                    receive,
                    receive_amount,
                    bonus_points,
                },
                PendingResolution::RenovationExchange { confirmed },
            ) => {
                let player = &mut self.public.players[pending.player];
                if !player.played_cards.contains(source_card) {
                    return Err("renovation exchange requires its played card".into());
                }
                Self::apply_optional_resource_exchange(
                    player,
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
                PendingKind::PlaceResourcePairsOnCard {
                    source_card,
                    candidate_pairs,
                    count,
                },
                PendingResolution::PlaceResourcePairsOnCard { pairs },
            ) => {
                // C146 工房の助手: place the chosen distinct pairs from
                // the general supply onto the card. Every pair is
                // normalized to its canonical candidate form and checked
                // against the pairs already stored before anything is
                // recorded, so a rejected placement leaves storage intact.
                let owner = pending.player;
                if !self.public.players[owner]
                    .played_cards
                    .contains(source_card)
                {
                    return Err("C146 placement requires its played card".into());
                }
                if pairs.len() != *count {
                    return Err(format!(
                        "C146 placement must choose exactly {count} pairs, got {}",
                        pairs.len()
                    ));
                }
                let mut normalized: Vec<(Good, Good)> = Vec::with_capacity(pairs.len());
                for pair in pairs {
                    let canonical = candidate_pairs
                        .iter()
                        .copied()
                        .find(|&(a, b)| {
                            (a == pair.0 && b == pair.1) || (a == pair.1 && b == pair.0)
                        })
                        .ok_or("C146 pair was not offered for placement")?;
                    if normalized.contains(&canonical) {
                        return Err("C146 placed pairs must all be different".into());
                    }
                    normalized.push(canonical);
                }
                if let Some(storage) = self.public.card_storage(owner, source_card) {
                    if normalized.iter().any(|pair| storage.pairs.contains(pair)) {
                        return Err("C146 pair is already placed on the card".into());
                    }
                }
                let storage = self.public.card_storage_mut(owner, source_card);
                for (a, b) in normalized {
                    storage.push_pair(a, b);
                }
                Ok(())
            }
            (
                PendingKind::ClaimPlacedResourcePair {
                    source_card,
                    available_pairs,
                },
                PendingResolution::ClaimPlacedResourcePair { pair },
            ) => {
                // C146 工房の助手: move one placed pair into the owner's
                // own supply. Declining changes nothing. The supply
                // credit is checked before the pair leaves the card, and
                // the storage entry is pruned when it empties.
                let Some(pair) = *pair else {
                    return Ok(());
                };
                if !available_pairs.contains(&pair) {
                    return Err("C146 claimed pair is not placed on the card".into());
                }
                let owner = pending.player;
                if !self.public.players[owner]
                    .played_cards
                    .contains(source_card)
                {
                    return Err("C146 claim requires its played card".into());
                }
                for good in [pair.0, pair.1] {
                    self.public.players[owner]
                        .supply
                        .get(good)
                        .checked_add(1)
                        .ok_or("resource overflow")?;
                }
                let removed = {
                    let storage = self.public.card_storage_mut(owner, source_card);
                    let index = storage.pairs.iter().position(|stored| *stored == pair);
                    index.map(|index| storage.pairs.remove(index))
                };
                if removed.is_none() {
                    return Err("C146 claimed pair is no longer on the card".into());
                }
                self.public.prune_empty_card_storage(owner, source_card);
                let player = &mut self.public.players[owner];
                for good in [pair.0, pair.1] {
                    let next = player.supply.get(good) + 1;
                    player.supply.set(good, next);
                }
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
                if source_card == "B001" {
                    return crate::on_play_real_actions::finish_b001_upscale_lifestyle(
                        self,
                        pending.player,
                        choice,
                    );
                }
                crate::engine::settle_renovation_decision_with_e123_stack(
                    &mut self.public.players[pending.player],
                    &self.card_set,
                    *cost,
                    *target_house,
                    choice,
                    &mut self.public.card_stacks,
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
            (PendingKind::HarvestDecisionWindow(_), PendingResolution::Custom { payload })
                if pending.c071_sow_options().is_some() =>
            {
                let plantings = pending.c071_sow_selection(payload)?;
                self.apply_c071_sow_plantings(pending, plantings.as_deref())
            }
            (PendingKind::HarvestDecisionWindow(_), PendingResolution::Custom { payload })
                if pending.d115_sow_options().is_some() =>
            {
                let plantings = pending.d115_sow_selection(payload)?;
                self.apply_d115_sow_plantings(pending, plantings.as_deref())
            }
            (
                PendingKind::HarvestDecisionWindow(payload),
                PendingResolution::HarvestDecisionWindow { choice, sites, .. },
            ) if payload.offer.stage
                == crate::harvest_window_and_adjacency::HarvestSubStage::BreedingPhase
                && payload.offer.card_id == "C071"
                && payload.offer.follow_up.as_ref()
                    == Some(&crate::harvest_window_and_adjacency::HarvestFollowUpAction::Sow) =>
            {
                self.apply_c071_sow_offer(pending, payload, *choice, sites)
            }
            (
                PendingKind::HarvestDecisionWindow(payload),
                PendingResolution::HarvestDecisionWindow { choice, sites, .. },
            ) if payload.offer.stage
                == crate::harvest_window_and_adjacency::HarvestSubStage::BreedingPhase
                && payload.offer.card_id == "D115"
                && payload.offer.follow_up.as_ref()
                    == Some(&crate::harvest_window_and_adjacency::HarvestFollowUpAction::Sow) =>
            {
                self.apply_d115_sow_offer(pending, payload, *choice, sites)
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
                PendingResolution::HarvestDecisionWindow { choice, sites, .. },
            ) if payload.offer.card_id == "C113"
                && payload.offer.stage
                    == crate::harvest_window_and_adjacency::HarvestSubStage::PostHarvestPurchase
                && payload.offer.follow_up.as_ref()
                    == Some(
                        &crate::harvest_window_and_adjacency::HarvestFollowUpAction::Custom(
                            "after_harvest_vegetable_purchase".to_string(),
                        ),
                    ) =>
            {
                if !sites.is_empty() {
                    return Err("C113 purchase takes no farm sites".into());
                }
                self.apply_c113_after_harvest_purchase_offer(pending, payload, *choice)
            }
            (
                PendingKind::HarvestDecisionWindow(payload),
                PendingResolution::HarvestDecisionWindow { choice, sites, .. },
            ) if payload.offer.card_id == "E027"
                && payload.offer.stage
                    == crate::harvest_window_and_adjacency::HarvestSubStage::PostHarvestPurchase
                && payload.offer.follow_up.as_ref()
                    == Some(
                        &crate::harvest_window_and_adjacency::HarvestFollowUpAction::Custom(
                            "e027_after_harvest_food_deposit".to_string(),
                        ),
                    ) =>
            {
                if !sites.is_empty() {
                    return Err("E027 food deposit takes no farm sites".into());
                }
                self.apply_e027_after_harvest_food_deposit_offer(pending, payload, *choice)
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
                    source_card,
                    options,
                    optional,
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
                // The frozen D137 option credits grain only after its full
                // payment and placement succeed. This is gross receipt, not
                // a net supply delta.
                let grain = if source_card == "D137" {
                    option
                        .gain_goods
                        .iter()
                        .filter(|(good, _)| *good == Good::Grain)
                        .try_fold(0u32, |total, (_, amount)| {
                            total.checked_add(*amount).ok_or("grain receipt overflow")
                        })?
                } else {
                    0
                };
                let player = &mut self.public.players[pending.player];
                crate::card_events::apply_resolved_spend_option(player, option, &self.card_set)?;
                if grain > 0 {
                    crate::card_events::settle_game_grain_receipt(
                        self,
                        pending.player,
                        grain,
                        crate::trigger_phase::GainSource::CardEffect,
                    )?;
                }
                Ok(())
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
                // The continuation freezes the actual placement ordinal. Only
                // an AfterWorker/After pause is a valid E131 offer. Before the
                // first commit, the trigger space is an in-flight overlay;
                // after a second pause it must already be in owner history.
                let (is_last, in_flight_space, owner_spaces) = match &pending.continuation {
                    crate::pending::Continuation::PostWork {
                        player,
                        resume,
                        completion,
                    } if *player == player_idx
                        && resume.step == crate::pending::ChainStep::AfterWorker
                        && resume.phase == crate::card_events::TriggerPhase::After =>
                    {
                        let placement = completion.placement.as_ref();
                        let is_last = completion.action.space == *trigger_space
                            && placement.is_some_and(|placement| {
                                self.public
                                    .work_quota
                                    .get(player_idx)
                                    .is_some_and(|quota| placement.ordinal == *quota)
                            });
                        let ordinal = placement.map_or(0, |placement| placement.ordinal);
                        let proposed_in_flight = (!resume.space_applied).then_some(*trigger_space);
                        let Some(owner_spaces) = crate::card_events::e131_owner_spaces(
                            &self.public.used_by_player,
                            Some(&self.public.round_placement_history),
                            player_idx,
                            proposed_in_flight,
                            ordinal,
                        ) else {
                            return Err("E131 resume has incomplete owner history".into());
                        };
                        if !owner_spaces.contains(trigger_space) {
                            return Err(
                                "E131 resume claims a worker missing from owner history".into()
                            );
                        }
                        (is_last, proposed_in_flight, Some(owner_spaces))
                    }
                    _ => (false, None, None),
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
                    self.play_occupation_with_fee_and_in_flight(
                        player_idx,
                        &card_id,
                        chosen_option,
                        crate::space_use_extra_action_ops::E131_OCCUPATION_FOOD_COST,
                        None,
                        None,
                        in_flight_space,
                        owner_spaces.ok_or("E131 resume has no validated owner history")?,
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
            ) if source_card == "C028" => {
                let Some(detail) = detail else {
                    // C028 is optional: declining changes nothing.
                    return Ok(());
                };
                let player_idx = pending.player;
                let owner = self
                    .public
                    .players
                    .get(player_idx)
                    .ok_or("C028 decision names an invalid player")?;
                if !owner.played_cards.iter().any(|id| id == source_card) {
                    return Err("C028 owner no longer holds the card".into());
                }
                let trigger_ok =
                    crate::space_use_extra_action_ops::is_major_or_renovation_space(*trigger_space);
                if !trigger_ok {
                    return Err(
                        "C028 trigger is not the Major Improvement or House Redevelopment space"
                            .into(),
                    );
                }
                let (card_id, chosen_option) = match detail {
                    crate::engine::Detail::PlayOccupation { card_id } => (card_id.clone(), None),
                    crate::engine::Detail::PlayOccupationChoice { card_id, option } => {
                        (card_id.clone(), Some(*option))
                    }
                    _ => return Err("C028 resolution must be an occupation-play detail".into()),
                };

                // C028's food 1 is additive: the canonical helper pays the
                // selected occupation's printed/special costs plus this fee
                // (the E131 市場長 shape, whose printed wording is the same).
                // As with B028/D028/A131, a nested decision is refused and the
                // complete snapshot is restored rather than half-applying it.
                let original = self.clone();
                let result = (|| -> Result<(), String> {
                    self.play_occupation_with_fee(
                        player_idx,
                        &card_id,
                        chosen_option,
                        crate::space_use_extra_action_ops::C028_OCCUPATION_FOOD_COST,
                        None,
                        None,
                    )?;
                    if self.pending.is_some() {
                        return Err(
                            "nested decision from the C028 occupation play is not supported".into(),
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
                PendingKind::A097ReplaceBakeBreadWithFreeOccupation {
                    source_card,
                    turn_ordinal,
                    round,
                    ..
                },
                PendingResolution::A097ReplaceBakeBreadWithFreeOccupation { detail },
            ) => {
                let Some(detail) = detail else {
                    // Declined: the Bake Bread action proceeds normally.
                    return Ok(());
                };
                let player_idx = pending.player;
                let owner = self
                    .public
                    .players
                    .get(player_idx)
                    .ok_or("A097 decision names an invalid player")?;
                if !owner.played_cards.iter().any(|id| id == source_card) {
                    return Err("A097 owner no longer holds the card".into());
                }
                let turn_key = crate::pending::a097_turn_key(player_idx, *round, *turn_ordinal);
                if self.public.card_uses.get(&turn_key).copied().unwrap_or(0) > 0 {
                    return Err("A097 already replaced a Bake Bread action this turn".into());
                }
                let (card_id, chosen_option) = match detail {
                    crate::engine::Detail::PlayOccupation { card_id } => (card_id.clone(), None),
                    crate::engine::Detail::PlayOccupationChoice { card_id, option } => {
                        (card_id.clone(), Some(*option))
                    }
                    _ => return Err("A097 resolution must be an occupation-play detail".into()),
                };
                // The printed occupation cost is waived: the chosen
                // occupation goes through the canonical occupation-play
                // helper at fee 0 with its printed cost replaced by 0,
                // exactly like the B028/A131/D028 fee-0 precedents. Every
                // step executes against a snapshot and commits only when
                // all steps succeeded, so a rejected play never keeps a
                // half-applied grant or a consumed cap.
                let original = self.clone();
                let result = (|| -> Result<(), String> {
                    self.play_occupation_with_replacement_food_cost(
                        player_idx,
                        &card_id,
                        chosen_option,
                        0,
                        None,
                    )?;
                    if self.pending.is_some() {
                        return Err(
                            "nested decision from the A097 occupation play is not supported".into(),
                        );
                    }
                    self.public.card_uses.insert(turn_key.clone(), 1);
                    // The caller owns the continuation clone; the bake-
                    // cancellation flag is set there from this accepted
                    // resolution (see resume_pending_with_room_event), so
                    // resume cancels the bake while committing the placement.
                    let _ = &pending;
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
                    let before = self.public.players[player_idx].farmyard_goods_count();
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
                    // The enclosing placement belongs to the other player.
                    // Account only the actual goods newly placed on C152's
                    // owner's physical farmyard by this successful free play.
                    let owner = &mut self.public.players[player_idx];
                    let after = owner.farmyard_goods_count();
                    let placed =
                        after.0.saturating_sub(before.0) + after.1.saturating_sub(before.1);
                    owner.work_phase_farmyard_goods_placed = owner
                        .work_phase_farmyard_goods_placed
                        .saturating_add(placed);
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
            (
                PendingKind::WorkPhaseEndOptionalAction {
                    source_card,
                    action,
                },
                PendingResolution::E087Renovation {
                    choice,
                    target_house,
                    ..
                },
            ) if source_card == "E087"
                && matches!(
                    action,
                    crate::work_phase_end_triggers::FreeWorkPhaseEndAction::Renovate { .. }
                ) =>
            {
                crate::engine::settle_e087_renovation(
                    &mut self.public.players[pending.player],
                    *choice,
                    *target_house,
                    &mut self.public.card_stacks,
                )
            }
            (
                PendingKind::WorkPhaseEndOptionalAction {
                    source_card,
                    action,
                },
                PendingResolution::WorkPhaseEndOptionalAction { accepted },
            ) if source_card == "E087"
                && matches!(
                    action,
                    crate::work_phase_end_triggers::FreeWorkPhaseEndAction::Renovate { .. }
                ) =>
            {
                // Legacy headless bool keeps the original preferred target, but
                // may use ordinary clay if optional direct stone is unaffordable.
                let player = &mut self.public.players[pending.player];
                let choice = PendingResolution::Renovate {
                    confirmed: *accepted,
                };
                let result = crate::engine::settle_renovation_decision_with_e123_stack(
                    player,
                    &self.card_set,
                    crate::cards::RenovateCost::DiscountOneBuildingResource,
                    None,
                    &choice,
                    &mut self.public.card_stacks,
                );
                if result.is_err() && player.house == crate::model::House::Wood {
                    crate::engine::settle_renovation_decision_with_e123_stack(
                        player,
                        &self.card_set,
                        crate::cards::RenovateCost::DiscountOneBuildingResource,
                        Some(crate::model::House::Clay),
                        &choice,
                        &mut self.public.card_stacks,
                    )
                } else {
                    result
                }
            }
            (
                PendingKind::WorkPhaseEndSowOffer {
                    max_plantings,
                    allow_bake,
                    ..
                },
                PendingResolution::WorkPhaseEndSow { detail, .. },
            ) => {
                if let Some(detail) = detail {
                    self.execute_work_phase_end_sow(
                        pending.player,
                        *max_plantings,
                        *allow_bake,
                        detail,
                    )?;
                }
                Ok(())
            }
            _ => Err("resolution kind does not match pending decision kind".into()),
        }
    }

    /// A149's grant builds real rooms without placing a worker on Farm Expansion.
    /// E052 observes only actual new rooms of its owner, after successful
    /// payment and before continuation, including a last-worker harvest.
    fn settle_a149_room_event(
        &mut self,
        before: &Game,
        pending: &PendingDecision,
        resolution: &PendingResolution,
        source: RoomEventSource<'_>,
    ) -> Result<Option<crate::room_renovation_events::RoomConstructionEvent>, String> {
        use crate::room_renovation_events::RoomConstructionEvent;
        if matches!(source, RoomEventSource::Replay { recorded: None, .. }) {
            return Ok(None);
        }
        let owner = pending.player;
        let is_a149 = pending.is_a149_room_grant()
            || (matches!(source, RoomEventSource::Preview) && pending.is_a149_room_offer());
        // B087's paid room is a real room-construction event even though it
        // does not place a worker on Farm Expansion. Include only the confirmed
        // build choice; declining or renovating must not pay E052.
        let is_b087_build = pending.is_b087_build_or_renovate_offer()
            && matches!(resolution, PendingResolution::Custom { payload }
                if payload.get("choice").and_then(serde_json::Value::as_str) == Some("build_room"));
        let rule = if (is_a149 || is_b087_build)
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

    /// A092 養父母 (Adoptive Parents): answers the optional
    /// 「食料1を払えば、このラウンドで増えた新しい家族1人もアクションを行える」
    /// offer opened by `Game::a092_adopt_newborn_offer`.
    /// `payload.confirmed` is `true` to adopt or `false` to decline the
    /// printed 「払えば〜できる」.
    ///
    /// Accepting pays the printed food, clears one newborn flag (the
    /// printed 「新生児に含めない」: the member requires the adult 2-food
    /// rate at this round's harvest feeding instead of the newborn rate),
    /// expands this round's work quota by one and queues an immediate
    /// repeat turn for the owner (`immediate_extra_worker_player`), so the
    /// adopted member places again this round inside the same work phase.
    /// The quota expansion is the `PublicState::granted_persons` shape
    /// (quota <= family + granted), so every validator bound stays exact.
    /// Every check runs before any mutation, so a stale or tampered answer
    /// leaves the game untouched and returns an error.
    fn apply_a092_adopt_newborn(
        &mut self,
        pending: &crate::pending::PendingDecision,
        offers: &serde_json::Value,
        payload: &serde_json::Value,
    ) -> Result<(), String> {
        let player = pending.player;
        let confirmed = payload
            .get("confirmed")
            .and_then(serde_json::Value::as_bool)
            .ok_or("A092 resolution requires a `confirmed` field (false declines)")?;
        if !confirmed {
            return Ok(());
        }
        let food_cost = offers
            .get("food_cost")
            .and_then(serde_json::Value::as_u64)
            .and_then(|value| u32::try_from(value).ok())
            .ok_or("A092 decision is missing food_cost")?;
        let owner = self
            .public
            .players
            .get(player)
            .ok_or("A092 names no player")?;
        if owner.newborns == 0 {
            return Err("A092 requires a newborn gained this round".into());
        }
        if owner.supply.get(crate::model::Good::Food) < food_cost {
            return Err(format!("A092 needs {food_cost} food in supply"));
        }
        // Pay first, then clear the flag and expand the quota: every check
        // above re-reads the live state, so the payment can never strand.
        self.public.players[player]
            .supply
            .pay(crate::model::Good::Food, food_cost)?;
        let owner = &mut self.public.players[player];
        owner.newborns = owner.newborns.saturating_sub(1);
        if let Some(quota) = self.public.work_quota.get_mut(player) {
            *quota = quota.saturating_add(1);
        }
        self.immediate_extra_worker_player = Some(player);
        Ok(())
    }

    /// B085 作手 (Farm Hand): answers the optional centre-stable offer
    /// opened after a Build Stables action with four fields standing in a
    /// 2x2. `payload.confirmed` is `true` to build or `false` to decline.
    fn apply_b085_center_stable(
        &mut self,
        pending: &crate::pending::PendingDecision,
        payload: &serde_json::Value,
    ) -> Result<(), String> {
        let confirmed = payload
            .get("confirmed")
            .and_then(serde_json::Value::as_bool)
            .ok_or("B085 resolution requires a `confirmed` field (false declines)")?;
        if !confirmed {
            return Ok(());
        }
        let player = self
            .public
            .players
            .get_mut(pending.player)
            .ok_or("B085 names no player")?;
        if !crate::cards::per_card_generated::b085::maybe_build_center_stable(player, true) {
            return Err("B085 centre stable is no longer available".into());
        }
        Ok(())
    }

    /// D093 羊調査員 (Sheep Inspector): answers the optional
    /// 「羊1と食料2を払ってすでに配置している他の人物を家に戻す」 offer opened by
    /// `Game::d093_return_placed_person_home_offer`. `payload.space` names one
    /// of the offered candidates, or is `null` to decline the printed 「〜できる」.
    ///
    /// Accepting pays the printed cost (1 sheep from the farm, 2 food from the
    /// supply) and returns the chosen person home through the shared mid-round
    /// retrieval primitive with `ReturnHomeSpacePolicy::VacateSpace`: the
    /// official Lookout "15 Years of Agricola" appendix says an action space
    /// whose last person leaves during the work phase counts as unoccupied and
    /// may be used again. `public.workers_placed` drops by one, so the returned
    /// person is placeable again in the same work phase. The once-per-work-phase
    /// cap is recorded here (on acceptance only) as
    /// `card_uses["<card>:once_per_work_phase:<player>"]`. Every check runs
    /// before any mutation, so a stale or tampered answer leaves the game
    /// untouched and returns an error.
    fn apply_d093_return_placed_person_home(
        &mut self,
        pending: &crate::pending::PendingDecision,
        offers: &serde_json::Value,
        payload: &serde_json::Value,
    ) -> Result<(), String> {
        let player = pending.player;
        let card_id = match &pending.kind {
            crate::pending::PendingKind::Custom { source_card, .. } => source_card.clone(),
            _ => return Err("D093 requires its custom decision".into()),
        };
        let Some(choice) = payload.get("space") else {
            return Err("D093 resolution requires a `space` field (null declines)".into());
        };
        if choice.is_null() {
            return Ok(());
        }
        let space: Space = serde_json::from_value(choice.clone())
            .map_err(|error| format!("invalid D093 space: {error}"))?;
        let candidates: Vec<Space> = match offers.get("candidates") {
            Some(serde_json::Value::Array(items)) => {
                let mut parsed = Vec::with_capacity(items.len());
                for item in items {
                    let candidate = serde_json::from_value(item.clone())
                        .map_err(|error| format!("invalid D093 candidate: {error}"))?;
                    parsed.push(candidate);
                }
                parsed
            }
            _ => return Err("D093 decision is missing its candidate list".into()),
        };
        let sheep_cost = offers
            .get("sheep_cost")
            .and_then(serde_json::Value::as_u64)
            .and_then(|value| u32::try_from(value).ok())
            .ok_or("D093 decision is missing sheep_cost")?;
        let food_cost = offers
            .get("food_cost")
            .and_then(serde_json::Value::as_u64)
            .and_then(|value| u32::try_from(value).ok())
            .ok_or("D093 decision is missing food_cost")?;
        if !candidates.contains(&space) {
            return Err(format!("D093 cannot return {space:?}: it was not offered"));
        }
        if !self
            .public
            .round_placement_history
            .has_active_worker_on(player, space)
        {
            return Err(format!("D093 cannot return {space:?}: no active placement"));
        }
        let owner = self
            .public
            .players
            .get(player)
            .ok_or("D093 names no player")?;
        if owner.animal_count(crate::model::Animal::Sheep) < sheep_cost {
            return Err(format!("D093 needs {sheep_cost} sheep on the farm"));
        }
        if owner.supply.food < food_cost {
            return Err(format!("D093 needs {food_cost} food in supply"));
        }
        // Pay first, then release the person: both steps are re-checked above,
        // so the payment can never be stranded.
        crate::field_sow_occ_ops::remove_animals_from_any_location(
            &mut self.public.players[player],
            crate::model::Animal::Sheep,
            sheep_cost,
        )?;
        self.public.players[player]
            .supply
            .pay(crate::model::Good::Food, food_cost)?;
        crate::worker_relocation::retrieve_worker_mid_round(
            &mut self.public,
            player,
            space,
            crate::worker_relocation::ReturnHomeSpacePolicy::VacateSpace,
        )
        .map_err(|error| format!("D093 could not return the person home: {error}"))?;
        let key = format!("{card_id}:once_per_work_phase:{player}");
        *self.public.card_uses.entry(key).or_insert(0) += 1;
        Ok(())
    }

    /// Issue #2697: resolve the generic nested hand-card play. The chosen
    /// entry is re-resolved by its stable hand card ID and played through
    /// the canonical occupation / minor-improvement play paths, so payment,
    /// zone move and on-play dispatch can never disagree with an ordinary
    /// hand play. Every step runs against a snapshot and commits only when
    /// all steps succeeded, so a rejected play never keeps a half-applied
    /// grant (the B028 / A131 precedent). A nested decision the played card
    /// raises is refused atomically: the caller restores the snapshot, and
    /// the decision itself stays in place for a retry.
    fn apply_play_one_hand_card(
        &mut self,
        pending: &PendingDecision,
        resolution: &PendingResolution,
    ) -> Result<(), String> {
        let (options, declinable) = match &pending.kind {
            PendingKind::PlayOneHandCard {
                options,
                declinable,
                ..
            } => (options, *declinable),
            _ => return Err("hand-card play requires a PlayOneHandCard decision".into()),
        };
        let PendingResolution::PlayOneHandCard { option } = resolution else {
            return Err("hand-card play requires a PlayOneHandCard resolution".into());
        };
        let Some(position) = option else {
            if !declinable {
                return Err("this hand-card play must be taken, not declined".into());
            }
            // Declined: the printed optional changes nothing.
            return Ok(());
        };
        let candidate = options
            .get(*position)
            .ok_or("invalid hand-card play index")?;
        let player_idx = pending.player;
        let original = self.clone();
        let result = (|| -> Result<(), String> {
            match candidate {
                crate::pending::HandPlayOption::Occupation {
                    card_id,
                    extra_food_cost,
                } => {
                    self.play_occupation_with_fee(
                        player_idx,
                        card_id,
                        None,
                        *extra_food_cost,
                        None,
                        None,
                    )?;
                }
                crate::pending::HandPlayOption::Minor { card_id } => {
                    // A minor improvement is a hand card, played through the
                    // same chain as every grant: validate + pay its normal
                    // printed cost, move hand -> played, then dispatch its
                    // own on-play phases as a non-improvement-action play
                    // (the B131 `execute_granted_action` precedent), so A109's
                    // action gate never sees the nested play.
                    crate::cards::play_validate_pay(
                        &self.card_set,
                        &mut self.cards.hands[player_idx],
                        &mut self.public.players[player_idx],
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
                    crate::card_zones::play_from_hand(&mut ctx, player_idx, card_id)
                        .map_err(|e| e.to_string())?;
                    self.load_played_card_stacks(player_idx, card_id);
                    crate::card_events::dispatch_play_with_accumulations_and_space(
                        &self.card_set,
                        player_idx,
                        card_id,
                        0,
                        &mut self.cards,
                        &mut self.public.players,
                        &mut self.public.card_accumulations,
                        &mut self.public.improvement_market,
                        &mut self.delayed_well,
                        self.public.round,
                        crate::model::owned_card_play_spaces(
                            &self.public.used_by_player,
                            &self.public.space_occupancy_ledger,
                            player_idx,
                            card_id,
                            None,
                        ),
                        &mut self.event_budget,
                        &mut self.public.card_uses,
                        &self.card_use_limits,
                        &mut self.pending,
                        false, // not a Major-or-Minor Improvement action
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
                        player_idx,
                        card_id,
                        num_players,
                    )
                    .map_err(|e| e.to_string())?;
                }
            }
            // A nested decision the played card raised (its own on-play
            // choice) is not supported here; the snapshot rollback makes
            // the refusal atomic (the A131 precedent).
            if self.pending.is_some() {
                return Err("nested decision from the hand-card play is not supported".into());
            }
            Ok(())
        })();
        if result.is_err() {
            *self = original;
            return result;
        }
        Ok(())
    }

    fn queue_d096_next_improvement_offer(
        &mut self,
        pending: &PendingDecision,
    ) -> Result<(), String> {
        let remaining = pending
            .context
            .get("d096_remaining_offers")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0);
        if remaining == 0 {
            return Ok(());
        }
        let discount = pending
            .context
            .get("d096_discount")
            .and_then(serde_json::Value::as_u64)
            .and_then(|value| u32::try_from(value).ok())
            .unwrap_or(1);
        let player = pending.player;
        let options = crate::improvement_discount_ops::d096_improvement_options(
            &self.card_set,
            &self.public.players[player],
            &self.cards.hands[player],
            &self.public.improvement_market,
            self.public.round,
            discount,
        );
        if options.is_empty() {
            return Ok(());
        }
        let trigger_space = match &pending.kind {
            PendingKind::MajorOrMinorImprovementAction { trigger_space, .. } => *trigger_space,
            _ => crate::model::Space::FarmExpansion,
        };
        let mut context = pending.context.clone();
        context["card"] = serde_json::json!("D096");
        context["d096_discount"] = serde_json::json!(discount);
        context["d096_remaining_offers"] = serde_json::json!(remaining - 1);
        let mut child = PendingDecision::new(
            self.next_decision_id,
            player,
            PendingKind::MajorOrMinorImprovementAction {
                source_card: "D096".to_string(),
                options,
                trigger_space,
                declinable: true,
            },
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
        Ok(())
    }
}

#[cfg(test)]
mod e097_live_followup_tests {
    use super::*;
    use crate::cards::{all_per_card_definitions, card_set_for_game, CardKind};
    use crate::engine::{Action, Detail};

    // No preplayed cards or injected goods. E097 is included explicitly in
    // this fixed fixture because its normal deal eligibility is unresolved.
    pub(super) fn before_third_occupation(harvesting: bool) -> Game {
        before_third_with_minor(harvesting, false)
    }

    fn before_third_with_minor(harvesting: bool, paper_knife: bool) -> Game {
        let mut set = card_set_for_game(2, true);
        if set.definition("E097").is_none() {
            set.definitions.push(
                all_per_card_definitions()
                    .into_iter()
                    .find(|card| card.id == "E097")
                    .unwrap(),
            );
        }
        let mut hands = vec![
            ["A104", "A105", "E097", "A112", "B056", "E018"]
                .into_iter()
                .map(str::to_owned)
                .collect::<Vec<_>>(),
            Vec::new(),
        ];
        if paper_knife {
            if set.definition("A003").is_none() {
                set.definitions
                    .push(crate::cards::per_card_generated::a003::card_definition());
            }
            hands[0].push("A003".to_owned());
        }
        for seat in 0..2 {
            for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
                let current = hands[seat]
                    .iter()
                    .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                    .count();
                let fill: Vec<String> = set
                    .definitions
                    .iter()
                    .filter(|card| {
                        card.kind == kind && !hands.iter().any(|hand| hand.contains(&card.id))
                    })
                    .take(7 - current)
                    .map(|card| card.id.clone())
                    .collect();
                hands[seat].extend(fill);
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 512,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .unwrap();
        for (occupation, second) in [("A104", Space::DayLaborer), ("A105", Space::ReedBank)] {
            game.apply(Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: occupation.to_owned(),
                },
            })
            .unwrap();
            game.apply(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .unwrap();
            game.apply(Action {
                space: second,
                detail: Detail::None,
            })
            .unwrap();
            let rival_second = if harvesting && occupation == "A105" {
                Space::MeetingPlace
            } else {
                Space::ClayPit
            };
            game.apply(Action {
                space: rival_second,
                detail: Detail::None,
            })
            .unwrap();
        }
        assert_eq!(game.public.round, 3);
        if harvesting {
            for space in [
                if paper_knife {
                    Space::Fishing
                } else {
                    Space::Forest
                },
                if paper_knife {
                    Space::Forest
                } else {
                    Space::DayLaborer
                },
                Space::ClayPit,
                Space::ReedBank,
            ] {
                game.apply(Action {
                    space,
                    detail: Detail::None,
                })
                .unwrap();
            }
            assert_eq!(game.public.round, 4);
            game.apply(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .unwrap();
            game.apply(Action {
                space: Space::Fishing,
                detail: Detail::None,
            })
            .unwrap();
            game.apply(Action {
                space: Space::ClayPit,
                detail: Detail::None,
            })
            .unwrap();
            assert!(game.will_harvest_after_work());
        } else {
            game.apply(Action {
                space: if paper_knife {
                    Space::Forest
                } else {
                    Space::Fishing
                },
                detail: Detail::None,
            })
            .unwrap();
            game.apply(Action {
                space: if paper_knife {
                    Space::Fishing
                } else {
                    Space::Forest
                },
                detail: Detail::None,
            })
            .unwrap();
        }
        assert_eq!(game.public.active_player, 0);
        game
    }

    pub(super) fn paper_knife_third_occupation(harvesting: bool) -> Game {
        before_third_with_minor(harvesting, true)
    }

    fn real_third_occupation() -> Game {
        let mut game = before_third_occupation(false);
        let transition = game
            .apply_with_decisions(Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "E097".to_owned(),
                },
            })
            .unwrap();
        assert!(matches!(transition, Transition::Paused(_)));
        assert_eq!(
            game.pending().unwrap().context["type"],
            "e097_beneficiary_play"
        );
        game
    }

    fn answer(occupation: serde_json::Value, minor: serde_json::Value) -> PendingResolution {
        PendingResolution::Custom {
            payload: serde_json::json!({
                "type": "e097_beneficiary_play", "occupation": occupation, "minor": minor,
            }),
        }
    }

    #[test]
    fn e097_followup_uses_actual_fishing_and_requotes_fourth_occupation() {
        let game = real_third_occupation();
        let pending = game.pending().unwrap();
        let immediate = pending.context["minor_candidates"].as_array().unwrap();
        assert!(immediate.contains(&serde_json::json!("B056")));
        assert!(!immediate.contains(&serde_json::json!("E018")));
        assert!(pending.context["minor_hand_candidates"]
            .as_array()
            .unwrap()
            .contains(&serde_json::json!("E018")));

        let mut fishing = game.clone();
        fishing
            .resolve_pending_and_resume(answer(
                serde_json::Value::Null,
                serde_json::json!({"card_id":"B056"}),
            ))
            .unwrap();
        assert!(fishing.public.players[0]
            .played_cards
            .contains(&"B056".to_owned()));
        assert_eq!(
            Game::load_json(&fishing.save_json().unwrap())
                .unwrap()
                .state_hash(),
            fishing.state_hash()
        );

        let mut fourth = game.clone();
        let before_food = fourth.public.players[0].supply.food;
        let before_reed = fourth.public.players[0].supply.reed;
        fourth
            .resolve_pending_and_resume(answer(
                serde_json::json!({"card_id":"A112"}),
                serde_json::json!({"card_id":"E018"}),
            ))
            .unwrap();
        assert!(fourth.public.players[0]
            .played_cards
            .contains(&"A112".to_owned()));
        assert!(fourth.public.players[0]
            .played_cards
            .contains(&"E018".to_owned()));
        assert_eq!(fourth.public.players[0].supply.food, before_food - 1);
        assert_eq!(fourth.public.players[0].supply.reed, before_reed - 1);
        assert_eq!(
            Game::load_json(&fourth.save_json().unwrap())
                .unwrap()
                .state_hash(),
            fourth.state_hash()
        );

        let mut unavailable = game.clone();
        assert!(unavailable
            .resolve_pending_and_resume(answer(
                serde_json::Value::Null,
                serde_json::json!({"card_id":"E018"}),
            ))
            .is_err());
        assert_eq!(unavailable.save_json().unwrap(), game.save_json().unwrap());
        let mut malformed = game.clone();
        assert!(malformed
            .resolve_pending_and_resume(answer(
                serde_json::json!({"card_id":7}),
                serde_json::Value::Null,
            ))
            .is_err());
        assert_eq!(malformed.save_json().unwrap(), game.save_json().unwrap());
        let mut forged = game.clone();
        forged.pending.as_mut().unwrap().context["minor_candidates"] = serde_json::json!(["E018"]);
        assert!(Game::load_json(&forged.save_json().unwrap()).is_err());
    }
    #[test]
    fn e097_granted_paper_knife_preserves_actual_child_and_original_worker() {
        let mut game = paper_knife_third_occupation(false);
        let step = game
            .apply_with_decisions(Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "E097".into(),
                },
            })
            .unwrap();
        assert!(matches!(step, Transition::Paused(_)));
        let before = game.public.players[0].supply.wood;
        let workers = game.public.workers_placed.clone();
        let old_id = game.pending().unwrap().id;
        let quote = game.e097_work_quotes(game.pending().unwrap());
        assert!(quote.iter().any(|entry| entry["occupation"].is_null()
            && entry["minors"]
                .as_array()
                .unwrap()
                .contains(&serde_json::json!("A003"))));
        let step = game
            .resolve_pending_and_resume(answer(
                serde_json::Value::Null,
                serde_json::json!({"card_id":"A003"}),
            ))
            .unwrap();
        assert!(
            matches!(step, Transition::Paused(ref child) if crate::paper_knife::is_child(child))
        );
        assert_ne!(game.pending().unwrap().id, old_id);
        assert_eq!(game.public.players[0].supply.wood, before - 1);
        assert_eq!(game.public.workers_placed, workers);
        assert!(game.public.players[0]
            .played_cards
            .contains(&"A003".to_owned()));
        assert!(!game.cards.hands[1].contains(&"A003".to_owned()));
        let saved = game.save_json().unwrap();
        let mut game = Game::load_json(&saved).unwrap();
        let offer =
            crate::paper_knife::PaperKnifeOffer::from_hand(&game.cards.hands[0], &game.card_set);
        let cards = offer
            .eligible()
            .iter()
            .take(offer.required())
            .cloned()
            .collect::<Vec<_>>();
        assert!(matches!(
            game.resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({"answer":"select","cards":cards})
            })
            .unwrap(),
            Transition::Paused(_)
        ));
        let mut game = Game::load_json(&game.save_json().unwrap()).unwrap();
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"answer":"play","play":false}),
        })
        .unwrap();
        assert!(!game.public.players[0]
            .played_cards
            .contains(&"A003".to_owned()));
        assert!(game.cards.hands[1].contains(&"A003".to_owned()));
        assert_eq!(game.public.players[0].supply.wood, before - 1);
        assert_eq!(game.public.workers_placed[0], 2);
        assert_eq!(
            Game::load_json(&game.save_json().unwrap()).unwrap().public,
            game.public
        );
    }
    #[test]
    fn e097_quotes_c085_paid_housing_after_a_real_clay_renovation() {
        let mut set = card_set_for_game(2, true);
        let named = ["A104", "A105", "E097", "C085"];
        set.definitions
            .sort_by_key(|card| !named.contains(&card.id.as_str()));
        let mut hands = vec![Vec::new(); 2];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut pool = set.definitions.iter().filter(|card| card.kind == kind);
            for hand in &mut hands {
                hand.extend(pool.by_ref().take(7).map(|card| card.id.clone()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 3600,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .unwrap();
        for (space, detail) in [
            (
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "A104".into(),
                },
            ),
            (Space::Forest, Detail::None),
            (Space::ClayPit, Detail::None),
            (Space::Fishing, Detail::None),
            (
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "A105".into(),
                },
            ),
            (Space::Forest, Detail::None),
            (Space::ClayPit, Detail::None),
            (Space::Fishing, Detail::None),
            (Space::ReedBank, Detail::None),
            (Space::Forest, Detail::None),
            (Space::GrainSeeds, Detail::None),
            (Space::Fishing, Detail::None),
            (Space::DayLaborer, Detail::None),
            (Space::Forest, Detail::None),
            (Space::Fishing, Detail::None),
            (Space::ClayPit, Detail::None),
        ] {
            game.apply(Action { space, detail }).unwrap();
        }
        for _ in 0..32 {
            let seat = game.public.active_player;
            let player = &game.public.players[seat];
            let legal = game.legal_spaces();
            if seat == 0
                && player.house == House::Clay
                && player.supply.food >= 4
                && player.supply.grain > 0
                && legal.contains(&Space::Lessons)
            {
                break;
            }
            let action = if seat == 0
                && player.house == House::Wood
                && legal.contains(&Space::HouseRedevelopment)
            {
                Action {
                    space: Space::HouseRedevelopment,
                    detail: Detail::Renovate {
                        bonus_improvement: None,
                        instant_bake: 0,
                        pastures: vec![],
                    },
                }
            } else {
                let preferred = if seat == 0 {
                    [
                        Space::DayLaborer,
                        Space::Fishing,
                        Space::GrainSeeds,
                        Space::ReedBank,
                        Space::Forest,
                    ]
                } else {
                    [
                        Space::Forest,
                        Space::ClayPit,
                        Space::ReedBank,
                        Space::GrainSeeds,
                        Space::Fishing,
                    ]
                };
                let choices = if seat == 0
                    && player.supply.grain == 0
                    && legal.contains(&Space::GrainSeeds)
                {
                    Space::GrainSeeds
                } else {
                    preferred
                        .into_iter()
                        .find(|space| legal.contains(space))
                        .unwrap()
                };
                Action {
                    space: choices,
                    detail: Detail::None,
                }
            };
            game.apply(action).unwrap();
        }
        assert_eq!(game.public.active_player, 0);
        assert_eq!(game.public.players[0].house, House::Clay);
        let step = game
            .apply_with_decisions(Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "E097".into(),
                },
            })
            .unwrap();
        assert!(matches!(step, Transition::Paused(_)));
        let before = game.public.players[0].clone();
        let quotes = game.e097_work_quotes(game.pending().unwrap());
        let pay = quotes
            .iter()
            .find(|entry| entry["occupation"] == serde_json::json!({"card_id":"C085","option":0}))
            .unwrap();
        let plain = quotes
            .iter()
            .find(|entry| entry["occupation"] == serde_json::json!({"card_id":"C085"}))
            .unwrap();
        let saved = game.save_json().unwrap();
        for (accepted, entry) in [(false, plain), (true, pay)] {
            let mut branch = Game::load_json(&saved).unwrap();
            branch
                .resolve_pending_and_resume(answer(
                    entry["occupation"].clone(),
                    serde_json::Value::Null,
                ))
                .unwrap();
            let owner = &branch.public.players[0];
            assert_eq!(owner.card_housing_latches.contains("C085"), accepted);
            assert_eq!(
                owner.housing_capacity(),
                before.housing_capacity() + usize::from(accepted)
            );
            assert_eq!(
                owner.supply.food,
                before.supply.food - 1 - 2 * u32::from(accepted)
            );
            assert_eq!(
                owner.supply.grain,
                before.supply.grain - u32::from(accepted)
            );
            assert_eq!(
                Game::load_json(&branch.save_json().unwrap())
                    .unwrap()
                    .public,
                branch.public
            );
        }
    }
}

#[cfg(test)]
mod animal_placement_offer_tests {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::engine::{Action, AnimalPlan, Detail};
    use crate::model::{Animal, Config, Game, Space};
    use crate::pending::{PendingKind, PendingResolution, Transition};

    #[test]
    fn actual_c147_offer_rejects_wrong_species_excess_and_overflow_atomically() {
        let set = card_set_for_game(4, true);
        assert!(set.definition("C147").is_some());
        let mut hands = vec![
            vec![String::from("C147")],
            Vec::new(),
            Vec::new(),
            Vec::new(),
        ];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut pool = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != "C147");
            for hand in &mut hands {
                let have = hand
                    .iter()
                    .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                    .count();
                hand.extend(pool.by_ref().take(7 - have).map(|card| card.id.clone()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 4,
                seed: 19,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .unwrap();
        let work = |g: &mut Game, seat, space, detail| {
            assert_eq!(g.public.active_player, seat);
            let round = g.public.round;
            g.apply(Action { space, detail })
                .unwrap_or_else(|err| panic!("round {round}, seat {seat}, {space:?}: {err}"));
        };
        for (seat, space, detail) in [
            (
                0,
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "C147".into(),
                },
            ),
            (1, Space::Forest, Detail::None),
            (2, Space::Grove, Detail::None),
            (3, Space::Copse, Detail::None),
            (0, Space::DayLaborer, Detail::None),
            (1, Space::Fishing, Detail::None),
            (2, Space::ClayPit, Detail::None),
            (3, Space::Hollow, Detail::None),
        ] {
            work(&mut game, seat, space, detail);
        }
        for _ in 2..=11 {
            if game.available_spaces().contains(&Space::CattleMarket) {
                break;
            }
            for (seat, space) in [
                (0, Space::DayLaborer),
                (1, Space::Forest),
                (2, Space::Grove),
                (3, Space::Copse),
                (0, Space::GrainSeeds),
                (1, Space::Fishing),
                (2, Space::ClayPit),
                (3, Space::Hollow),
            ] {
                work(&mut game, seat, space, Detail::None);
            }
        }
        assert!((10..=11).contains(&game.public.round));
        assert_eq!(game.public.active_player, 0);
        let total = game.public.animal_accumulations[&Space::CattleMarket];
        assert!(total >= 1);
        let step = game
            .apply_with_decisions(Action {
                space: Space::CattleMarket,
                detail: Detail::Animals(AnimalPlan::discard_all(Animal::Cattle, total)),
            })
            .unwrap();
        let Transition::Paused(offer) = step else {
            panic!("actual C147 acquisition offer")
        };
        assert!(
            matches!(&offer.kind,PendingKind::ChooseAnimalPlacement {source_card,animal:Animal::Cattle,amount:1}
            if source_card=="C147")
        );
        let before = game.save_json().unwrap();
        let mut wrong = AnimalPlan::discard_all(Animal::Sheep, 0);
        wrong.pet = true;
        let mut excess = AnimalPlan::discard_all(Animal::Cattle, 1);
        excess.pet = true;
        let mut overflow = AnimalPlan::discard_all(Animal::Cattle, u32::MAX);
        overflow.pet = true;
        for plan in [wrong, excess, overflow] {
            assert!(game
                .resolve_pending_and_resume(PendingResolution::ChooseAnimalPlacement { plan })
                .is_err());
            assert_eq!(game.save_json().unwrap(), before);
        }
        let mut valid = AnimalPlan::discard_all(Animal::Cattle, 0);
        valid.pet = true;
        assert!(matches!(
            game.resolve_pending_and_resume(PendingResolution::ChooseAnimalPlacement {
                plan: valid
            })
            .unwrap(),
            Transition::Completed
        ));
        assert_eq!(game.public.players[0].pet, Some(Animal::Cattle));
        assert_eq!(game.public.players[0].animal_count(Animal::Cattle), 1);
        assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 0);
        assert_eq!(game.public.active_player, 1);
        assert_eq!(
            Game::load_json(&game.save_json().unwrap()).unwrap().public,
            game.public
        );
    }
}

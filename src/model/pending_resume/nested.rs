//! Nested continuations for extra placements (D151 スピンドクター).
//!
//! The extra person's space action runs inside the paused triggering action's
//! pending transaction. That inner action can itself open interactive
//! decisions (family growth follow-ups, occupation/improvement choices, card
//! trigger orders, ...). `Game.pending` holds one decision at a time, so the
//! inner decision is presented with `Continuation::Nested { inner, outer }`:
//! resolving it runs `inner` (the extra action's own chain) to completion and
//! only then resumes `outer` (the paused triggering action). The turn is never
//! advanced in between.
//!
//! This module holds the glue for that frame; the D151 offer itself lives in
//! `worker_placement.rs`.

use super::super::*;

impl Game {
    /// Rebuild the typed post-work resume cursor of a decision that paused
    /// inside the post-work chain of its own action.
    pub(crate) fn post_work_resume_from_pending(
        pending: &PendingDecision,
        pause_step: Option<crate::pending::ChainStep>,
        space_applied: bool,
    ) -> crate::pending::PostWorkResume {
        let after = pending
            .context
            .get("card_index")
            .and_then(|v| v.as_u64())
            .and_then(|ci| {
                pending
                    .context
                    .get("effect_index")
                    .and_then(|v| v.as_u64())
                    .map(|ei| crate::pending::ChainPosition {
                        card_index: ci as usize,
                        effect_index: ei as usize,
                    })
            })
            .unwrap_or(crate::pending::ChainPosition {
                card_index: 0,
                effect_index: 0,
            });
        let step = pause_step.unwrap_or(crate::pending::ChainStep::AfterWorker);
        let phase = pending
            .context
            .get("phase")
            .and_then(|v| v.as_str())
            .map(|s| match s {
                "After" => crate::card_events::TriggerPhase::After,
                _ => crate::card_events::TriggerPhase::Interrupt,
            })
            .unwrap_or(crate::card_events::TriggerPhase::Interrupt);
        crate::pending::PostWorkResume {
            step,
            phase,
            after,
            space_applied,
            optional_tail_next: pending
                .context
                .get("optional_tail_next")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as u8,
            optional_tail_eligible: crate::pending::optional_tail_eligibility_from_context(
                &pending.context,
            ),
        }
    }

    /// Install a decision opened while an outer continuation is paused.
    /// The decision keeps its own `kind`/`context`; only the continuation
    /// becomes the nested frame, and the id plus `state_hash_before` are
    /// stamped exactly once here (the generic pause path is not involved).
    pub(crate) fn install_nested_decision(
        &mut self,
        mut pending: PendingDecision,
        inner: crate::pending::Continuation,
        outer: &crate::pending::Continuation,
        allow_occupied: bool,
    ) -> Result<Transition, String> {
        if let Some(context) = pending.context.as_object_mut() {
            context.remove(crate::card_events::BYPASSED_TRIGGER_ORDER);
        }
        let decision_id = self.next_decision_id;
        self.next_decision_id = decision_id.checked_add(1).ok_or("decision ID overflow")?;
        pending.id = decision_id;
        pending.state_hash_before = self.state_hash();
        pending.continuation = crate::pending::Continuation::Nested {
            inner: Box::new(inner),
            outer: Box::new(outer.clone()),
            allow_occupied,
        };
        let boxed = Box::new(pending.clone());
        self.pending = Some(pending);
        Ok(Transition::Paused(boxed))
    }

    /// Resume an action that paused inside `execute_growth_checked_worker`:
    /// its base effect already ran, the post-work chain and the worker commit
    /// did not. With `nested` set, a fresh pause is wrapped in another
    /// [`crate::pending::Continuation::Nested`] frame and the outer
    /// continuation still owns the turn.
    pub(crate) fn resume_after_action_execution(
        &mut self,
        player: usize,
        completion: crate::pending::WorkCompletion,
        nested: Option<(&crate::pending::Continuation, bool)>,
    ) -> Result<Transition, String> {
        let mut next = self.clone();
        let (goods, animals) = match &completion.placement {
            Some(snapshot) => (
                snapshot.accumulations.clone(),
                snapshot.animal_accumulations.clone(),
            ),
            None => (
                next.public.accumulations.clone(),
                next.public.animal_accumulations.clone(),
            ),
        };
        let (card_transition, pause_step) = if let Some(play_pending) = next.pending.take() {
            (
                Transition::Paused(Box::new(play_pending)),
                Some(crate::pending::ChainStep::AfterWorker),
            )
        } else {
            next.apply_post_work_card_effects(
                player,
                &completion.action,
                &completion.previous_player,
                crate::engine::PostWorkMode::Commit(true),
                &goods,
                &animals,
            )?
        };
        crate::a144_milestone::settle(&mut next, &crate::a144_milestone::snapshot(self));
        let (card_transition, pause_step) =
            next.defer_last_work_occupation_offer(player, card_transition, pause_step);
        if let Transition::Paused(mut pending) = card_transition {
            let resume = Self::post_work_resume_from_pending(&pending, pause_step, false);
            let inner = crate::pending::Continuation::PostWork {
                player,
                resume,
                completion: Box::new(completion),
            };
            if let Some((outer, allow_occupied)) = nested {
                let transition =
                    next.install_nested_decision(*pending, inner, outer, allow_occupied)?;
                *self = next;
                return Ok(transition);
            }
            let decision_id = next.next_decision_id;
            next.next_decision_id = decision_id.checked_add(1).ok_or("decision ID overflow")?;
            pending.id = decision_id;
            pending.state_hash_before = next.state_hash();
            pending.continuation = inner;
            next.pending = Some((*pending).clone());
            *self = next;
            return Ok(Transition::Paused(pending));
        }
        let typed_commit =
            next.commit_typed_card_action(player, &completion.action, &completion.previous_player)?;
        if !typed_commit {
            if let crate::engine::Detail::UseCardActionSpace { card_id } = &completion.action.detail
            {
                next.commit_card_action_space_placement(player, card_id);
            } else {
                next.consume_bassinet_share(player, completion.action.space);
                next.consume_c150_share(player, completion.action.space);
                next.commit_work_action(player, &completion.action)?;
                next.record_work_phase_commit(
                    player,
                    completion.action.space,
                    &completion.previous_player,
                );
            }
        }
        *self = next;
        Ok(Transition::Completed)
    }

    /// Run the inner frame (the extra action) and, once it finishes, the outer
    /// frame (the paused triggering action). A pause inside the inner frame
    /// returns `Paused` and re-enters this function on the next resolution
    /// because `resume_post_work`/`resume_before_work`/
    /// `resume_after_action_execution` re-wrap their own pauses in `Nested`.
    pub(crate) fn resume_nested_continuation(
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
                None,
                false,
                crate::card_events::RenovationOwnerChoiceSuppression::default(),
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
                None,
                Some((&outer, allow_occupied)),
            )?,
            crate::pending::Continuation::AfterActionExecution { player, completion } => self
                .resume_after_action_execution(
                    player,
                    *completion,
                    Some((&outer, allow_occupied)),
                )?,
            crate::pending::Continuation::Nested {
                inner: deep_inner,
                outer: deep_outer,
                allow_occupied: deep_allow,
            } => {
                // Three frames deep (a second nested offer inside the extra
                // action). Keep the middle frame as the new outer.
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
            crate::pending::Continuation::None => {
                Ok(self.pending().map_or(Transition::Completed, |next| {
                    Transition::Paused(Box::new(next.clone()))
                }))
            }
            crate::pending::Continuation::PostWork {
                player,
                resume,
                completion,
            } => self.resume_post_work(
                player,
                resume,
                *completion,
                stop_before_harvest,
                false,
                None,
                false,
                crate::card_events::RenovationOwnerChoiceSuppression::default(),
            ),
            crate::pending::Continuation::BeforeWork {
                player,
                stage,
                next_owner,
                next_card_index,
                completion,
            } => self.resume_before_work(
                player,
                stage,
                next_owner,
                next_card_index,
                *completion,
                stop_before_harvest,
            ),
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

    /// The paused action's space must still be legal at resume time. The
    /// nested frame relaxes only the "already used" gate of its inner action
    /// (the printed "it may be occupied"), never the trigger space itself or
    /// an occupied Meeting Place.
    pub(crate) fn validate_continuation_space_availability(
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
                resume,
                completion,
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
}

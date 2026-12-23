//! Game replay and recorded-event application.
//! Split from `src/engine.rs` with no behavior changes.

use super::*;
use crate::pending::PendingResolution;

impl Game {
    pub fn replay(config: Config, events: &[Event]) -> Result<Self> {
        Self::replay_with_cards(config, crate::cards::CardSet::default(), events)
    }
    pub fn replay_with_cards(
        config: Config,
        cards: crate::cards::CardSet,
        events: &[Event],
    ) -> Result<Self> {
        Self::replay_with_setup(config, cards, None, events)
    }
    /// Replay with explicitly drafted hands, or with a seed-based random deal.
    /// Existing callers preserve the historical game-seed start-player draw.
    pub fn replay_with_setup(
        config: Config,
        cards: crate::cards::CardSet,
        hands: Option<Vec<Vec<String>>>,
        events: &[Event],
    ) -> Result<Self> {
        Self::replay_with_setup_and_start_player(config, cards, hands, None, events)
    }

    /// Replay a draft whose first start player was publicly drawn before picking.
    pub fn replay_with_setup_and_start_player(
        config: Config,
        cards: crate::cards::CardSet,
        hands: Option<Vec<Vec<String>>>,
        first_start_player: Option<usize>,
        events: &[Event],
    ) -> Result<Self> {
        Self::replay_with_setup_and_start_player_inner(
            config,
            cards,
            hands,
            first_start_player,
            events,
            false,
        )
    }
    /// Internal replay with optional pause-at-end handling for load_json verification.
    pub(crate) fn replay_with_setup_and_start_player_inner(
        config: Config,
        cards: crate::cards::CardSet,
        hands: Option<Vec<Vec<String>>>,
        first_start_player: Option<usize>,
        events: &[Event],
        expect_pause_at_end: bool,
    ) -> Result<Self> {
        let mut g = match (hands, first_start_player) {
            (Some(hands), Some(starter)) => {
                Game::with_cards_and_hands_with_start_player(config, cards, hands, starter)?
            }
            (Some(hands), None) => Game::with_cards_and_hands(config, cards, hands)?,
            (None, None) => Game::with_cards(config, cards)?,
            (None, Some(_)) => return Err("start player override requires draft hands".into()),
        };
        for index in 0..events.len() {
            g.apply_recorded_at(events, index, expect_pause_at_end)?;
        }
        Ok(g)
    }

    /// Replay exactly one event at a known log boundary. A work event followed by
    /// a resolution must stop at its original pause, even if the headless policy
    /// would immediately supply a default answer. Saves may also end at a pause.
    pub(crate) fn apply_recorded_at(
        &mut self,
        events: &[Event],
        index: usize,
        expect_pause_at_end: bool,
    ) -> Result<()> {
        let event = &events[index];
        if event.kind != "work" {
            return self.apply_recorded(event);
        }
        let paused = events.get(index + 1).map_or(expect_pause_at_end, |next| {
            next.kind == "pending_resolution"
        });
        // The next event can be either a human order choice or the
        // automatic B060 decline. The work event records the entry mode,
        // and the corresponding resolution still has to pass normal replay.
        let headless_b060 = match event
            .payload
            .get("Work")
            .and_then(|work| work.get("headless_b060_fishing"))
        {
            None => false,
            Some(serde_json::Value::Bool(true)) => true,
            Some(_) => return Err("invalid recorded B060 decision mode".into()),
        };
        if headless_b060 {
            let next = events
                .get(index + 1)
                .ok_or("recorded B060 decline is required")?;
            let decline: RecordedAction =
                serde_json::from_value(next.payload.clone()).map_err(|e| e.to_string())?;
            if next.kind != "pending_resolution"
                || !matches!(decline,
                    RecordedAction::PendingResolution {
                        player, resolution: crate::pending::PendingResolution::Custom { payload },
                        from_resume: true, ..
                    } if Some(player) == event.player
                        && payload == serde_json::json!({"confirmed": false}))
            {
                return Err("recorded B060 decline is required".into());
            }
        }
        let next = events.get(index + 1);
        let headless_post_work = match event
            .payload
            .get("Work")
            .and_then(|work| work.get("headless_post_work"))
        {
            None => false,
            Some(serde_json::Value::Bool(true)) => true,
            Some(_) => return Err("invalid recorded automatic post-work mode".into()),
        };
        let web_wares_salesman = match event
            .payload
            .get("Work")
            .and_then(|work| work.get("web_wares_salesman"))
        {
            None => false,
            Some(serde_json::Value::Bool(true)) => true,
            Some(_) => return Err("invalid recorded Web Wares Salesman mode".into()),
        };
        let stamp = match (headless_b060, headless_post_work, web_wares_salesman) {
            (true, false, false) => PostWorkStamp::B060,
            (false, true, false)
                if next.is_some_and(|event| event.kind == "pending_resolution") =>
            {
                PostWorkStamp::Default
            }
            (false, false, true) if paused => PostWorkStamp::WebWaresSalesman,
            (false, false, false) => PostWorkStamp::None,
            _ => return Err("invalid recorded automatic post-work continuation".into()),
        };
        if paused {
            self.apply_recorded_with_pause(event, stamp, next)
        } else {
            self.apply_recorded_no_pause(event)
        }
    }

    /// Apply one committed event, checking the before/after state hashes.
    /// [`Self::replay_with_setup`] and the M12 episode-data conversion share
    /// this single validation path so they cannot drift apart.
    pub fn apply_recorded(&mut self, event: &Event) -> Result<()> {
        if self.state_hash() != event.before {
            return Err("replay prestate hash mismatch".into());
        }
        let action: RecordedAction =
            serde_json::from_value(event.payload.clone()).map_err(|e| e.to_string())?;
        match action {
            RecordedAction::Work {
                player,
                action,
                harvest_plans,
                breeding_plans,
            } => {
                if event.kind != "work"
                    || event.player != Some(player)
                    || player != self.public.active_player
                {
                    return Err("replay work metadata/player mismatch".into());
                }
                // Determine if this is a harvest turn by checking the state
                // before the action (current replay state).
                let is_harvest_turn = self.will_harvest_after_work();
                if is_harvest_turn {
                    // Harvest turn: the original game used apply_with_harvest_policy
                    // with the recorded feeding/breeding plans.
                    struct ReplayHarvestPolicy {
                        feeding: Vec<FeedingPlan>,
                        breeding: Vec<BreedingPlan>,
                    }
                    impl HarvestDetailPolicy for ReplayHarvestPolicy {
                        fn plan_feeding(&self, obs: &Observation) -> FeedingPlan {
                            self.feeding[obs.player_id].clone()
                        }
                        fn plan_breeding(&self, obs: &Observation) -> BreedingPlan {
                            self.breeding[obs.player_id].clone()
                        }
                    }
                    let feeding = harvest_plans
                        .unwrap_or_else(|| vec![FeedingPlan::default(); self.config.players]);
                    let breeding = breeding_plans.unwrap_or_else(|| {
                        (0..self.config.players)
                            .map(|i| BreedingPlan::simple(&self.public.players[i]))
                            .collect()
                    });
                    let policy = ReplayHarvestPolicy { feeding, breeding };
                    self.apply_with_plans_impl(action, None, None, &policy, false)?;
                } else {
                    // Replay the original one-shot detail, including pre-fix v5 wrappers.
                    self.apply_with_plans_impl(action, None, None, &SimpleHarvestDetails, false)?;
                }
            }
            RecordedAction::Free { player, action } => {
                if event.kind != "free" || event.player != Some(player) {
                    return Err("replay free action metadata/player mismatch".into());
                }
                self.apply_free(player, action)?;
            }
            RecordedAction::PendingResolution {
                player,
                decision_id,
                resolution,
                from_resume,
            } => {
                if event.kind != "pending_resolution" || event.player != Some(player) {
                    return Err("replay pending_resolution metadata/player mismatch".into());
                }
                // Verify the decision ID matches (if we have a pending decision)
                if let Some(pending) = self.pending.as_ref() {
                    if pending.id != decision_id {
                        return Err("replay pending decision ID mismatch".into());
                    }
                    if let (
                        crate::pending::PendingKind::RoundSpace { round, entries },
                        crate::pending::PendingResolution::RoundSpace { entry, .. },
                    ) = (&pending.kind, &resolution)
                    {
                        let delivery = entries
                            .get(*entry)
                            .ok_or("invalid replay reservation index")?;
                        let expected = serde_json::json!({ "round": round, "delivery": delivery });
                        if event
                            .payload
                            .get("PendingResolution")
                            .and_then(|v| v.get("round_space"))
                            != Some(&expected)
                        {
                            return Err("replay reservation metadata mismatch".into());
                        }
                    }
                }
                // A149 logs old enough to omit the annotation must reproduce
                // their historical counter totals. New logs must prove the
                // actual room addition from the replayed decision; the
                // annotation is neither a grant nor a worker action.
                let room_event = event
                    .payload
                    .get("PendingResolution")
                    .and_then(|v| v.get("room_construction"))
                    .map(|value| serde_json::from_value(value.clone()))
                    .transpose()
                    .map_err(|e| format!("invalid room construction event: {e}"))?;
                if let Some(pending) = self.pending.as_ref().filter(|p| p.is_a149_room_grant()) {
                    if player != pending.player || (!from_resume && room_event.is_some()) {
                        return Err("replay room construction metadata/player mismatch".into());
                    }
                    self.replay_pending_room_event(resolution, room_event.as_ref(), &event.after)?;
                } else if room_event.is_some() {
                    return Err("recorded room construction requires a real A149 grant".into());
                } else {
                    // Replay every other decision and its continuation unchanged.
                    // An automatic caller drains the paused decision with its
                    // headless default and suppresses the C069 after-work window
                    // on the open decision (`finish_automatic_work_choices`); an
                    // interactive answer of the same payload keeps the window.
                    // The recorded hash tells the two apart, so replay the
                    // suppressed automatic shape when the unsuppressed replay
                    // opens a C069 window the log does not have.
                    let defaultable = self
                        .pending
                        .as_ref()
                        .is_some_and(|pending| {
                            !pending.is_c069_after_work_offer()
                                && pending.headless_default_resolution().is_some()
                        })
                        .then(|| self.clone());
                    match self
                        .resolve_pending_and_resume(resolution.clone())
                        .map(|_| ())
                    {
                        Err(err) => return Err(err),
                        Ok(()) if self.state_hash() == event.after => {}
                        Ok(())
                            if defaultable.is_some()
                                && self
                                    .pending
                                    .as_ref()
                                    .is_some_and(|pending| pending.is_c069_after_work_offer()) =>
                        {
                            *self = defaultable.expect("snapshotted above");
                            if let Some(open) = self.pending.as_mut() {
                                open.suppress_c069_after_work();
                            }
                            self.resolve_pending_and_resume(resolution).map(|_| ())?;
                        }
                        Ok(()) => {}
                    }
                }
            }
        }
        if self.state_hash() != event.after {
            return Err("replay poststate hash mismatch".into());
        }
        Ok(())
    }

    /// Variant of `apply_recorded` for work events that DID pause in the
    /// original game. Uses `apply_with_plans` (allow_pause=true) to match
    /// the pausing behavior, and expects the next event to be a
    /// `pending_resolution` that will resolve the pause.
    fn apply_recorded_with_pause(
        &mut self,
        event: &Event,
        stamp: PostWorkStamp,
        next: Option<&Event>,
    ) -> Result<()> {
        if self.state_hash() != event.before {
            return Err("replay prestate hash mismatch".into());
        }
        let action: RecordedAction =
            serde_json::from_value(event.payload.clone()).map_err(|e| e.to_string())?;
        match action {
            RecordedAction::Work {
                player,
                action,
                harvest_plans,
                breeding_plans,
            } => {
                if event.kind != "work"
                    || event.player != Some(player)
                    || player != self.public.active_player
                {
                    return Err("replay work metadata/player mismatch".into());
                }
                // Preserve the submitted detail and original pause contract.
                if stamp == PostWorkStamp::B060 && action.space != Space::Fishing {
                    return Err("recorded B060 decision requires Fishing".into());
                }
                let original = self.clone();
                // If the next event resolves a non-C069 decision (e.g. A056 Basket),
                // suppress C069 during this replay so the worker trigger dispatch
                // can create the correct pause first.
                if let Some(next_event) = next {
                    if next_event.kind == "pending_resolution" {
                        if let Ok(RecordedAction::PendingResolution { resolution, .. }) =
                            serde_json::from_value::<RecordedAction>(next_event.payload.clone())
                        {
                            // Check if this resolution is for a non-C069 card.
                            // C069 resolution payload always has "confirmed" key (bool).
                            // A056 resolution payload has "card": "A056", "action": "optional_exchange".
                            let is_c069_resolution = matches!(
                                &resolution,
                                PendingResolution::Custom { payload }
                                    if payload.get("confirmed").is_some()
                            );
                            if !is_c069_resolution {
                                self.replay_suppress_c069 = true;
                            }
                        }
                    }
                }
                // For harvest turns that paused, use the recorded feeding/breeding plans
                // to exactly replay the harvest phase (including final bonus exchanges).
                // For non-harvest turns, SimpleHarvestDetails is sufficient.
                let harvest_policy: &dyn HarvestDetailPolicy =
                    if harvest_plans.is_some() || breeding_plans.is_some() {
                        struct ReplayHarvestPolicy {
                            feeding: Vec<FeedingPlan>,
                            breeding: Vec<BreedingPlan>,
                        }
                        impl HarvestDetailPolicy for ReplayHarvestPolicy {
                            fn plan_feeding(&self, obs: &Observation) -> FeedingPlan {
                                self.feeding[obs.player_id].clone()
                            }
                            fn plan_breeding(&self, obs: &Observation) -> BreedingPlan {
                                self.breeding[obs.player_id].clone()
                            }
                        }
                        // Clone the plans for the policy, keeping the originals for the apply call.
                        let feeding = harvest_plans
                            .clone()
                            .unwrap_or_else(|| vec![FeedingPlan::default(); self.config.players]);
                        let breeding = breeding_plans.clone().unwrap_or_else(|| {
                            (0..self.config.players)
                                .map(|i| BreedingPlan::simple(&self.public.players[i]))
                                .collect()
                        });
                        &ReplayHarvestPolicy { feeding, breeding }
                    } else {
                        &SimpleHarvestDetails
                    };
                let mut transition = self.apply_work_with_pause_options(
                    action.clone(),
                    harvest_plans.clone(),
                    breeding_plans.clone(),
                    harvest_policy,
                    if stamp == PostWorkStamp::WebWaresSalesman {
                        WorkResolution::ReplayWebWaresSalesman
                    } else {
                        WorkResolution::ReplayPaused {
                            offer_trigger_order: stamp == PostWorkStamp::None,
                        }
                    },
                )?;
                if stamp != PostWorkStamp::None {
                    if let Some(pending) = self.pending.as_mut() {
                        pending.suppress_c069_after_work();
                    }
                }
                // C069 区画整理: automatic play is not stopped at the after-work
                // window, so its log goes straight on to a later decision. The
                // recorded hash tells the two apart; replay it as it was played.
                if matches!(&transition, Transition::Paused(p) if p.is_c069_after_work_offer())
                    && self.state_hash() != event.after
                {
                    *self = original;
                    transition = self.apply_work_with_pause_options(
                        action,
                        harvest_plans.clone(),
                        breeding_plans.clone(),
                        harvest_policy,
                        WorkResolution::ReplayPaused {
                            offer_trigger_order: false,
                        },
                    )?;
                }
                if stamp == PostWorkStamp::WebWaresSalesman
                    && !matches!(
                        &transition,
                        Transition::Paused(pending)
                            if pending.player == 0
                                && pending.wares_salesman_options().is_some()
                                && matches!(pending.continuation,
                                    crate::pending::Continuation::PostWork { .. })
                    )
                {
                    return Err("recorded Web Wares Salesman choice did not recur".into());
                }
                if stamp == PostWorkStamp::B060
                    && !matches!(&transition, Transition::Paused(pending) if pending.is_b060_fishing_offer())
                {
                    return Err("recorded B060 decision does not match Fishing".into());
                }
                if stamp == PostWorkStamp::Default {
                    let Transition::Paused(pending) = &transition else {
                        return Err("recorded automatic post-work mode did not pause".into());
                    };
                    if !matches!(
                        pending.continuation,
                        crate::pending::Continuation::PostWork { .. }
                    ) {
                        return Err("recorded automatic decision is not post-work".into());
                    }
                    let expected = pending
                        .headless_default_resolution()
                        .or_else(|| self.wares_salesman_cpu_prefix_default(pending))
                        .filter(|_| !pending.is_b060_fishing_offer())
                        .ok_or("recorded post-work choice has no supported default")?;
                    let following =
                        next.ok_or("recorded default post-work resolution is required")?;
                    let decoded: RecordedAction = serde_json::from_value(following.payload.clone())
                        .map_err(|err| err.to_string())?;
                    if following.player != Some(pending.player)
                        || !matches!(decoded, RecordedAction::PendingResolution {
                            player, decision_id, resolution, from_resume: true, ..
                        } if player == pending.player && decision_id == pending.id && resolution == expected)
                    {
                        return Err("recorded default post-work resolution is required".into());
                    }
                }
                // The work event's `after` hash should be the paused state (if paused)
                // or the final state (if completed). Since we detected a pending_resolution
                // next, we expect a pause.
                if transition == Transition::Completed
                    && (harvest_plans.is_some() || breeding_plans.is_some())
                {
                    return Err("replay harvest decisions missing or unexpected".into());
                }
            }
            RecordedAction::Free { player, action } => {
                if event.kind != "free" || event.player != Some(player) {
                    return Err("replay free action metadata/player mismatch".into());
                }
                self.apply_free(player, action)?;
            }
            RecordedAction::PendingResolution { .. } => {
                return Err("pending_resolution not expected in with-pause path".into());
            }
        }
        if self.state_hash() != event.after {
            return Err("replay poststate hash mismatch".into());
        }
        Ok(())
    }

    /// Variant of `apply_recorded` for work events that did NOT pause in the
    /// original game. Uses `apply_with_harvest_policy` (allow_pause=false) to
    /// match the one-shot apply behavior. Used for work events without a
    /// following pending_resolution, and for all free/pending_resolution events.
    fn apply_recorded_no_pause(&mut self, event: &Event) -> Result<()> {
        if self.state_hash() != event.before {
            return Err("replay prestate hash mismatch".into());
        }
        let action: RecordedAction =
            serde_json::from_value(event.payload.clone()).map_err(|e| e.to_string())?;
        match action {
            RecordedAction::Work {
                player,
                action,
                harvest_plans,
                breeding_plans,
            } => {
                if event.kind != "work"
                    || event.player != Some(player)
                    || player != self.public.active_player
                {
                    return Err("replay work metadata/player mismatch".into());
                }
                self.apply_work_with_pause_options(
                    action,
                    harvest_plans,
                    breeding_plans,
                    &SimpleHarvestDetails,
                    WorkResolution::ReplayComplete,
                )?;
            }
            RecordedAction::Free { player, action } => {
                if event.kind != "free" || event.player != Some(player) {
                    return Err("replay free action metadata/player mismatch".into());
                }
                self.apply_free(player, action)?;
            }
            RecordedAction::PendingResolution { .. } => {
                return Err("pending_resolution not expected in no-pause path".into());
            }
        }
        if self.state_hash() != event.after {
            return Err("replay poststate hash mismatch".into());
        }
        // Reset the C069 suppression flag for the next event.
        self.replay_suppress_c069 = false;
        Ok(())
    }
}

/// This is the single implementation shared by `next_worker_or_round`
/// and the validation layer (`check_incremental`/`check_free_action`).
/// Returns the index of the next player who has not placed all their workers,
/// or `n` (player count) if all players have placed their quota (round should advance).
pub fn expected_active_player(
    start_player: usize,
    workers_placed: &[u8],
    work_quota: &[u8],
) -> usize {
    let n = workers_placed.len();
    let mut next = start_player;
    for _ in 0..n {
        next = (next + 1) % n;
        if workers_placed[next] < work_quota[next] {
            return next;
        }
    }
    n // all players have placed their quota
}

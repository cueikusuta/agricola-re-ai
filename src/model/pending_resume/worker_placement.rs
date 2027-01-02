//! Custom decisions that place an additional person.

use super::super::*;

impl Game {
    /// Only unrelated decisions may fall through to later Custom handlers.
    pub(super) fn try_apply_worker_placement(
        &mut self,
        pending: &PendingDecision,
        payload: &serde_json::Value,
    ) -> Option<Result<(), String>> {
        let PendingKind::Custom {
            source_card,
            payload: offer,
        } = &pending.kind
        else {
            return None;
        };
        let action = offer.get("action")?.as_str()?;
        Some(match (source_card.as_str(), action) {
            ("C042", "c042_extra_accumulation_placement") => {
                self.apply_c042_extra_accumulation_placement(pending, payload)
            }
            ("D103", "place_person_on_card_for_resources") => {
                self.apply_d103_place_person_on_card(pending, payload)
            }
            ("D151", "d151_extra_placement_any_space") => {
                self.apply_d151_spin_doctor_placement(pending, payload)
            }
            _ => return None,
        })
    }

    /// D103 運河の船頭 (Canal Boatman), confirmed follow-up: pay the printed
    /// food, place another unplaced person from the owner's home on this
    /// card through `worker_relocation::place_worker_on_card` (it counts
    /// against the work quota and returns home at the Returning Home phase),
    /// and grant the reward the owner chose (`"stone_3"` or
    /// `"grain_1_vegetable_1"`). A decline changes nothing. Runs inside the
    /// caller's snapshot transaction, so a failure restores the paused
    /// state. Where the person comes from and the card's person limit are
    /// unresolved (U8); see `data/bga-card-specs/D103.json`.
    fn apply_d103_place_person_on_card(
        &mut self,
        pending: &PendingDecision,
        payload: &serde_json::Value,
    ) -> Result<(), String> {
        use crate::model::Good;
        let confirmed = payload
            .get("confirmed")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false);
        if !confirmed {
            return Ok(());
        }
        let owner = pending.player;
        if owner >= self.public.players.len()
            || !self.public.players[owner]
                .played_cards
                .iter()
                .any(|id| id == "D103")
        {
            return Err("stale D103 decision".into());
        }
        let crate::pending::PendingKind::Custom {
            payload: kind_payload,
            ..
        } = &pending.kind
        else {
            return Err("D103 decision is not a custom placement offer".into());
        };
        let food_cost = kind_payload
            .get("cost_food")
            .and_then(serde_json::Value::as_u64)
            .and_then(|v| u32::try_from(v).ok())
            .ok_or("D103 decision lacks its food cost")?;
        let gains: Vec<(Good, u32)> =
            match payload.get("reward").and_then(serde_json::Value::as_str) {
                Some("stone_3") => vec![(Good::Stone, 3)],
                Some("grain_1_vegetable_1") => vec![(Good::Grain, 1), (Good::Vegetable, 1)],
                Some(other) => return Err(format!("invalid D103 reward: {other}")),
                None => return Err("D103 requires a reward choice".into()),
            };
        // The triggering placement may still be uncommitted at this pause
        // and then consumes one quota slot before this person is placed
        // (the C042 reservation rule).
        let triggering_uncommitted = match &pending.continuation {
            crate::pending::Continuation::PostWork { resume, .. } => !resume.space_applied,
            _ => false,
        };
        let reserved = if triggering_uncommitted { 1 } else { 0 };
        if self.public.workers_placed[owner] + reserved >= self.public.work_quota[owner] {
            return Err("D103 requires an unplaced person".into());
        }
        if self.public.players[owner].supply.get(Good::Food) < food_cost {
            return Err("D103 requires food for the placement".into());
        }
        crate::worker_relocation::place_worker_on_card(&mut self.public, owner, "D103")?;
        let supply = &mut self.public.players[owner].supply;
        supply.pay(Good::Food, food_cost)?;
        let mut grain = 0;
        for (good, amount) in gains {
            let next = supply
                .get(good)
                .checked_add(amount)
                .ok_or("resource overflow")?;
            supply.set(good, next);
            if good == Good::Grain {
                grain = amount;
            }
        }
        crate::card_events::settle_game_grain_receipt(
            self,
            owner,
            grain,
            crate::trigger_phase::GainSource::CardEffect,
        )?;
        Ok(())
    }

    /// C042 激しい空腹 (Ravenous Hunger), confirmed follow-up: place another
    /// unplaced person on the chosen unoccupied accumulation space, take
    /// that space's whole accumulation, and additionally gain 1 good (or
    /// animal, on an animal market) of the accumulating kind from the
    /// general supply. The resolution payload may name the target as
    /// `"space"` (and, for animal markets, an explicit `"animal_plan"`);
    /// without a named target the first still-available candidate recorded
    /// in the decision payload is used (the A082 fallback precedent). The
    /// placement counts against the normal worker quota. Runs inside the
    /// caller's snapshot transaction, so any failure restores the paused
    /// state unchanged; a decline changes nothing. Level-1 scope (C125
    /// precedent): the extra placement is a rules placement, so other
    /// cards' after-worker triggers do not fire on it.
    fn apply_c042_extra_accumulation_placement(
        &mut self,
        pending: &PendingDecision,
        payload: &serde_json::Value,
    ) -> Result<(), String> {
        let confirmed = payload
            .get("confirmed")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false);
        if !confirmed {
            return Ok(());
        }
        let owner = pending.player;
        if owner >= self.public.players.len()
            || !self.public.players[owner]
                .played_cards
                .iter()
                .any(|id| id == "C042")
        {
            return Err("stale C042 decision".into());
        }
        // The triggering Vegetable Seeds placement is still uncommitted at
        // this pause (space_applied == false on a first segment), so it
        // consumes one quota slot before this extra person can be placed.
        // A second-segment resume (space_applied == true) already counts it.
        let triggering_uncommitted = match &pending.continuation {
            crate::pending::Continuation::PostWork { resume, .. } => !resume.space_applied,
            _ => false,
        };
        let reserved = if triggering_uncommitted { 1 } else { 0 };
        if self.public.workers_placed[owner] + reserved >= self.public.work_quota[owner] {
            return Err("C042 requires an unplaced person".into());
        }
        let crate::pending::PendingKind::Custom {
            payload: kind_payload,
            ..
        } = &pending.kind
        else {
            return Err("C042 decision is not a custom placement offer".into());
        };
        let players = self.config.players;
        let available = self.available_spaces_for_resume();
        let valid_target = |space: Space| {
            space.is_accumulation_space(players, true)
                && !self.public.used.contains(&space)
                && available.contains(&space)
        };
        let chosen = match payload.get("space") {
            Some(value) => {
                let space: Space = serde_json::from_value(value.clone())
                    .map_err(|e| format!("invalid C042 target space: {e}"))?;
                if !valid_target(space) {
                    return Err("C042 target is not an available accumulation space".into());
                }
                space
            }
            None => {
                let candidates: Vec<Space> = kind_payload
                    .get("candidate_spaces")
                    .and_then(|value| serde_json::from_value(value.clone()).ok())
                    .unwrap_or_default();
                candidates
                    .into_iter()
                    .find(|space| valid_target(*space))
                    .ok_or("C042 has no available accumulation space")?
            }
        };
        // placement.newborn@1 funnel: this extra placement goes through
        // record_work_phase_commit like every commit site, so the returning-
        // home ledger sees its origin and any newborn delta. Snapshot the
        // pre-effect player for the supply/newborn delta.
        let before_player = self.public.players[owner].clone();
        let animal = match chosen {
            Space::SheepMarket => Some(Animal::Sheep),
            Space::PigMarket => Some(Animal::Boar),
            Space::CattleMarket => Some(Animal::Cattle),
            _ => None,
        };
        if let Some(animal) = animal {
            let market_amount = self
                .public
                .animal_accumulations
                .get(&chosen)
                .copied()
                .unwrap_or(0);
            let total = market_amount + 1;
            let mut settled = self.public.players[owner].clone();
            let plan = match payload.get("animal_plan") {
                Some(value) => serde_json::from_value(value.clone())
                    .map_err(|e| format!("invalid C042 animal plan: {e}"))?,
                None => crate::card_events::auto_animal_plan(&settled, animal, total),
            };
            crate::engine::place_animals(&mut settled, &plan, total, &self.card_set.definitions)
                .map_err(|e| format!("C042 animal placement failed: {e}"))?;
            crate::card_events::award_animal_acquisition_bonuses(&self.card_set, &mut settled)?;
            self.public.players[owner] = settled;
            self.public.animal_accumulations.remove(&chosen);
            self.commit_worker_placement(owner, chosen);
            self.record_work_phase_commit(owner, chosen, &before_player);
            return Ok(());
        }
        let (good, _) = chosen
            .accumulation_for(players)
            .ok_or("C042 target is not an accumulation space")?;
        let native = self.public.accumulations.get(&chosen).copied().unwrap_or(0);
        let extras = self
            .public
            .space_extra_goods
            .get(&chosen)
            .cloned()
            .unwrap_or_default();
        let mut totals: BTreeMap<Good, u32> = extras;
        let bonus_total = native.checked_add(1).ok_or("C042 accumulation overflow")?;
        let existing = totals.get(&good).copied().unwrap_or(0);
        totals.insert(
            good,
            existing
                .checked_add(bonus_total)
                .ok_or("C042 accumulation overflow")?,
        );
        for (gain_good, amount) in &totals {
            self.public.players[owner]
                .supply
                .get(*gain_good)
                .checked_add(*amount)
                .ok_or("resource overflow")?;
        }
        self.public.accumulations.remove(&chosen);
        self.public.space_extra_goods.remove(&chosen);
        self.commit_worker_placement(owner, chosen);
        for (gain_good, amount) in &totals {
            self.public.players[owner].supply.gain(*gain_good, *amount);
        }
        // Record after the gains so the returning-home supply delta sees them.
        self.record_work_phase_commit(owner, chosen, &before_player);
        Ok(())
    }

    /// D151 executes the second action inside the pending transaction. A
    /// rejected target, invalid detail or nested choice restores the offer.
    fn apply_d151_spin_doctor_placement(
        &mut self,
        pending: &PendingDecision,
        payload: &serde_json::Value,
    ) -> Result<(), String> {
        let confirmed = payload
            .get("confirmed")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false);
        if !confirmed {
            return Ok(());
        }
        let owner = pending.player;
        if owner >= self.public.players.len()
            || !self.public.players[owner]
                .played_cards
                .iter()
                .any(|id| id == "D151")
        {
            return Err("stale D151 decision".into());
        }
        let triggering_uncommitted = match &pending.continuation {
            crate::pending::Continuation::PostWork { resume, .. } => !resume.space_applied,
            _ => false,
        };
        let reserved = if triggering_uncommitted { 1 } else { 0 };
        if self.public.workers_placed[owner] + reserved >= self.public.work_quota[owner] {
            return Err("D151 requires an unplaced person".into());
        }
        let target_space: Space = match payload.get("space") {
            Some(value) => serde_json::from_value(value.clone())
                .map_err(|e| format!("invalid D151 target space: {e}"))?,
            None => {
                let PendingKind::Custom {
                    payload: kind_payload,
                    ..
                } = &pending.kind
                else {
                    return Err("D151 decision is not a custom placement offer".into());
                };
                let candidates: Vec<Space> = kind_payload
                    .get("candidate_spaces")
                    .and_then(|value| serde_json::from_value(value.clone()).ok())
                    .unwrap_or_default();
                candidates
                    .into_iter()
                    .next()
                    .ok_or("D151 has no candidate action space")?
            }
        };
        if !crate::cards::per_card_generated::d151::targets(self).contains(&target_space) {
            return Err("D151 target is not available on this board".into());
        }
        let detail: crate::engine::Detail = match payload.get("detail") {
            Some(value) => serde_json::from_value(value.clone())
                .map_err(|e| format!("D151 target detail is invalid: {e}"))?,
            None => crate::engine::Detail::None,
        };
        let before = self.public.players[owner].clone();
        let second = crate::engine::Action {
            space: target_space,
            detail,
        };
        // A legacy card action can redirect a board space to a different
        // destination. Require typed card targets to keep the selection exact.
        if matches!(
            second.detail,
            crate::engine::Detail::UseCardActionSpace { .. }
        ) {
            return Err("D151 requires the card space as its target".into());
        }
        let goods = self.public.accumulations.clone();
        let animals = self.public.animal_accumulations.clone();
        let outer = pending.continuation.clone();
        let ordinal = self.public.workers_placed[owner] + 1;
        let make_completion = || crate::pending::WorkCompletion {
            action: second.clone(),
            previous_player: before.clone(),
            placement: Some(crate::pending::PlacementSnapshot {
                ordinal,
                accumulations: goods.clone(),
                animal_accumulations: animals.clone(),
            }),
            harvest_plans: None,
            breeding_plans: None,
            site_manager_baked: false,
            a097_bake_cancelled: false,
            logged_before: String::new(),
        };
        // The extra placement runs the complete action: its before-work card
        // triggers, the space effect, and the post-work chain. Any of those may
        // open an interactive decision; that decision is presented right away
        // inside `Continuation::Nested`, and the triggering action resumes once
        // the extra action finishes.
        if self.card_set.enabled() {
            if let Some((before_decision, next_stage, next_card_index, next_owner)) =
                crate::card_events::dispatch_before_work_step(
                    &self.card_set,
                    owner,
                    &second,
                    &self.public.players,
                    &self.cards.hands,
                    &self.public.improvement_market,
                    self.public.round,
                    &mut self.event_budget,
                    &mut self.public.card_uses,
                    &mut self.public.card_uses_game,
                    &self.card_use_limits,
                    crate::pending::BeforeWorkStage::Actor,
                    0,
                    0,
                    ordinal,
                )?
            {
                let inner = crate::pending::Continuation::BeforeWork {
                    player: owner,
                    stage: next_stage,
                    next_owner,
                    next_card_index,
                    completion: Box::new(make_completion()),
                };
                self.apply_before_work_offer_effects(&before_decision, owner);
                self.install_nested_decision(before_decision, inner, &outer, true)?;
                return Ok(());
            }
        }
        self.execute_growth_checked_worker(&before, &second)?;
        if let Some(play_pending) = self.pending.take() {
            let inner = crate::pending::Continuation::AfterActionExecution {
                player: owner,
                completion: Box::new(make_completion()),
            };
            self.install_nested_decision(play_pending, inner, &outer, true)?;
            return Ok(());
        }
        let (transition, pause_step) = self.apply_post_work_card_effects(
            owner,
            &second,
            &before,
            crate::engine::PostWorkMode::Commit(true),
            &goods,
            &animals,
        )?;
        let (transition, pause_step) =
            self.defer_last_work_occupation_offer(owner, transition, pause_step);
        if let crate::pending::Transition::Paused(inner_pending) = transition {
            let resume =
                Game::post_work_resume_from_pending(&inner_pending, pause_step, false);
            let inner = crate::pending::Continuation::PostWork {
                player: owner,
                resume,
                completion: Box::new(make_completion()),
            };
            self.install_nested_decision(*inner_pending, inner, &outer, true)?;
            return Ok(());
        }
        if !self.commit_typed_card_action(owner, &second, &before)? {
            self.commit_work_action(owner, &second)?;
            self.record_work_phase_commit(owner, target_space, &before);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn worker_placement_dispatch_requires_both_card_and_action_and_preserves_errors() {
        let mut game = Game::new(Config {
            players: 2,
            seed: 4239,
            additional_action_space_enabled: false,
        });
        let before = game.save_json().unwrap();
        let confirm = json!({"confirmed": true});
        for (card, action) in [
            ("C042", "c042_extra_accumulation_placement"),
            ("D103", "place_person_on_card_for_resources"),
            ("D151", "d151_extra_placement_any_space"),
        ] {
            let mut pending = PendingDecision::new(
                1,
                0,
                PendingKind::Custom {
                    source_card: card.into(),
                    payload: json!({"action": action}),
                },
                game.state_hash(),
                json!({}),
            );
            assert_eq!(
                game.try_apply_worker_placement(&pending, &confirm),
                Some(Err(format!("stale {card} decision")))
            );
            for (source, offer) in [
                ("B094", json!({"action": action})),
                (card, json!({"action": "another_action"})),
                (card, json!({})),
            ] {
                pending.kind = PendingKind::Custom {
                    source_card: source.into(),
                    payload: offer,
                };
                assert_eq!(game.try_apply_worker_placement(&pending, &confirm), None);
            }
        }
        assert_eq!(game.save_json().unwrap(), before);
    }
}

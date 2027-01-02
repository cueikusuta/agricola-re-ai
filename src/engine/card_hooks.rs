//! Card-driven alternative actions, housing/plow hooks, and post-work card effects.
//! Split from `src/engine.rs` with no behavior changes.

use super::*;

impl Game {
    /// List currently executable alternative-action options for `player_id` when
    /// gaining `trigger` (e.g. C140 Minor Improvement -> Bake Bread).
    pub fn legal_alternative_actions(
        &self,
        player_id: usize,
        trigger: crate::alt_action_access::ActionSourceKind,
    ) -> Vec<crate::alt_action_access::AlternativeActionOption> {
        self.public
            .players
            .get(player_id)
            .map(|p| crate::alt_action_access::legal_alternative_actions(p, trigger))
            .unwrap_or_default()
    }

    /// Execute (or decline) an alternative action for `player_id` on `trigger`.
    pub fn execute_alternative_action(
        &mut self,
        player_id: usize,
        trigger: crate::alt_action_access::ActionSourceKind,
        chosen_rule_index: Option<usize>,
    ) -> Result<crate::alt_action_access::AlternativeActionOutcome> {
        let player = self
            .public
            .players
            .get_mut(player_id)
            .ok_or_else(|| format!("invalid player id {player_id}"))?;
        crate::alt_action_access::execute_alternative_action(player, trigger, chosen_rule_index)
    }

    /// Check whether `player_id` can build `improvement` via `source` under active
    /// `MajorAccessRule`s, respecting supply availability and normal cost checks.
    pub fn can_build_major_with_minor_action(
        &self,
        player_id: usize,
        improvement: Improvement,
        source: crate::alt_action_access::ActionSourceKind,
    ) -> bool {
        self.public.players.get(player_id).is_some_and(|p| {
            crate::alt_action_access::can_build_major_with_minor_action(
                p,
                improvement,
                &self.public.improvement_market,
                source,
            )
        })
    }

    /// Enumerate legal occupation cost payment plans (including building-resource
    /// substitutions such as E060) for `player_id`.
    pub fn occupation_cost_substitution_plans(
        &self,
        player_id: usize,
        food_cost: u32,
    ) -> Vec<crate::alt_action_access::BuildingResourceSubstitutionPlan> {
        self.public
            .players
            .get(player_id)
            .map(|p| {
                crate::alt_action_access::enumerate_occupation_substitution_plans(p, food_cost)
            })
            .unwrap_or_default()
    }

    /// Check whether `player_id` has at least one legal execution for an immediate
    /// `on_play` real action grant (A139 / D002 / D003).
    pub fn can_execute_on_play_real_action(
        &self,
        player_id: usize,
        grant: &crate::on_play_real_actions::OnPlayRealActionGrant,
    ) -> bool {
        crate::on_play_real_actions::can_execute_on_play_grant(self, player_id, grant)
    }

    /// Validate and execute (or decline) an immediate `on_play` real game action
    /// (A139 Major Improvement / D002 Renovation / D003 Sow).
    pub fn execute_on_play_real_action(
        &mut self,
        player_id: usize,
        grant: &crate::on_play_real_actions::OnPlayRealActionGrant,
        choice: crate::on_play_real_actions::OnPlayRealActionChoice,
    ) -> Result<crate::on_play_real_actions::OnPlayRealActionOutcome> {
        crate::on_play_real_actions::execute_on_play_real_action(self, player_id, grant, choice)
    }

    /// Enumerate legal round-gated resource-gain options (e.g. A114 Seasonal Worker)
    /// for `player_id` on `space` in the current round.
    pub fn legal_round_gated_gains(
        &self,
        player_id: usize,
        space: Space,
    ) -> Vec<crate::vocab_ext_ops::LegalRoundGatedGain> {
        let round = self.public.round;
        self.public
            .players
            .get(player_id)
            .map(|p| crate::vocab_ext_ops::legal_round_gated_gains_for_player(p, space, round))
            .unwrap_or_default()
    }

    /// Apply a chosen round-gated resource-gain option for `player_id` in the current round.
    pub fn apply_round_gated_gain(
        &mut self,
        player_id: usize,
        rule_index: usize,
        option_index: usize,
        space: Space,
    ) -> Result<crate::vocab_ext_ops::RoundGatedChoiceOutcome> {
        let round = self.public.round;
        let player = self
            .public
            .players
            .get_mut(player_id)
            .ok_or_else(|| format!("invalid player id {player_id}"))?;
        crate::vocab_ext_ops::apply_round_gated_gain(player, rule_index, option_index, space, round)
    }

    /// Evaluate and apply same-good prior-accumulation rules (e.g. A161 Patch Caretaker)
    /// for `player_id` against `player.work_phase_used_spaces` before recording `current_space`.
    pub fn apply_same_good_accumulation_rewards(
        &mut self,
        player_id: usize,
        current_space: Space,
    ) -> Result<Vec<crate::vocab_ext_ops::SameGoodRewardOutcome>> {
        let players_count = self.config.players;
        let player = self
            .public
            .players
            .get_mut(player_id)
            .ok_or_else(|| format!("invalid player id {player_id}"))?;
        let prior = player.work_phase_used_spaces.clone();
        Ok(crate::vocab_ext_ops::apply_same_good_accumulation_rewards(
            player,
            &prior,
            current_space,
            players_count,
        ))
    }

    /// Evaluate and apply per-animal-gained payload rules (e.g. C052 Huntsman's Hat)
    /// for `player_id`.
    pub fn apply_per_animal_gained_rules(
        &mut self,
        player_id: usize,
        payload: &crate::vocab_ext_ops::AnimalGainPayload,
    ) -> Result<Vec<crate::vocab_ext_ops::PerAnimalRewardOutcome>> {
        let player = self
            .public
            .players
            .get_mut(player_id)
            .ok_or_else(|| format!("invalid player id {player_id}"))?;
        Ok(crate::vocab_ext_ops::apply_per_animal_gained_rules(
            player, payload,
        ))
    }

    /// Evaluate and apply cross-space accumulation threshold rules (e.g. D110 Fish Farmer)
    /// for `player_id` on `used_space` against `self.public.accumulations`.
    pub fn apply_accumulation_threshold_rules(
        &mut self,
        player_id: usize,
        used_space: Space,
    ) -> Result<Vec<crate::vocab_ext_ops::AccumulationThresholdOutcome>> {
        let accumulations = self.public.accumulations.clone();
        let player = self
            .public
            .players
            .get_mut(player_id)
            .ok_or_else(|| format!("invalid player id {player_id}"))?;
        Ok(crate::vocab_ext_ops::apply_accumulation_threshold_rules(
            player,
            used_space,
            &accumulations,
        ))
    }

    /// Validate and apply a [`crate::alt_action_access::BuildingResourceSubstitutionPlan`]
    /// to `player_id`'s supply.
    pub fn apply_occupation_cost_substitution(
        &mut self,
        player_id: usize,
        food_cost: u32,
        plan: &crate::alt_action_access::BuildingResourceSubstitutionPlan,
    ) -> Result<()> {
        let player = self
            .public
            .players
            .get_mut(player_id)
            .ok_or_else(|| format!("invalid player id {player_id}"))?;
        crate::alt_action_access::apply_occupation_substitution_plan(player, food_cost, plan)
    }

    /// Effective housing capacity for `player_id` in the current round, including
    /// conditional (e.g. C010) and active temporary (e.g. A127) housing modifiers.
    pub fn effective_housing_capacity(&self, player_id: usize) -> usize {
        self.public
            .players
            .get(player_id)
            .map(|p| self.effective_housing_capacity_for(p))
            .unwrap_or(0)
    }

    /// D085 読書家 (Reader) live residence slots for `player`: 1 once the
    /// owner has the threshold number of played occupations in front of
    /// them (6 in a non-draft random-hand game, 7 in a draft-variant
    /// game), else 0. Person capacity only — never a house room.
    pub fn d085_residence_slots(&self, player: &Player) -> usize {
        crate::housing_family_exceptions_ops::d085_reader_residence_slots_for_player(
            player,
            &self.card_set.definitions,
            self.public.draft_variant_enabled,
        ) as usize
    }

    /// Effective housing capacity for `player` in the current round: the
    /// persistent-effects capacity (rooms and card housing modifiers) plus
    /// the live D085 residence slot, which needs the game's card
    /// definitions and selection mode and therefore lives at this level.
    pub fn effective_housing_capacity_for(&self, player: &Player) -> usize {
        crate::persistent_effects::effective_housing_capacity(player, self.public.round)
            + self.d085_residence_slots(player)
    }

    /// Game-aware room-requiring family-growth check: the shared
    /// persistent-effects gate plus the live D085 slot.
    pub fn can_grow_family_with_room(&self, player: &Player) -> bool {
        !crate::persistent_effects::is_action_prohibited(
            player,
            crate::persistent_effects::ActionProhibitionKind::ForbidFamilyGrowth,
        ) && player.family < 5
            && self.effective_housing_capacity_for(player) > usize::from(player.family)
    }

    /// Returns `true` if `player_id` is persistently prohibited from renovating
    /// (e.g. A010 Wooden Shed).
    pub fn is_renovation_forbidden(&self, player_id: usize) -> bool {
        self.public
            .players
            .get(player_id)
            .is_some_and(crate::persistent_effects::is_renovation_forbidden)
    }

    /// Resolve expiring temporary housing rules across all players for `ending_round`,
    /// returning `(player_id, outcome)` for players that had at least one rule expire.
    pub fn resolve_temporary_housing_expiries(
        &mut self,
        ending_round: u8,
    ) -> Vec<(
        usize,
        crate::persistent_effects::TemporaryHousingExpiryOutcome,
    )> {
        let mut outcomes = Vec::new();
        for player in &mut self.public.players {
            let outcome =
                crate::persistent_effects::resolve_temporary_housing_expiry(player, ending_round);
            if !outcome.expired_card_ids.is_empty() {
                outcomes.push((player.id, outcome));
            }
        }
        outcomes
    }

    /// D019 粉砕鋤 (Crusher Plow): after using a clay accumulation space
    /// (`ClayPit` or `Hollow`), pay 1 clay (placed onto that space) to plow 1
    /// field atomically.
    pub fn apply_d019_crusher_plow(&mut self, player_id: usize, space: Space) -> Result<()> {
        if !matches!(
            space.accumulation_for(self.config.players),
            Some((Good::Clay, _))
        ) {
            return Err("D019 requires a clay accumulation space".into());
        }
        let owns_d019 = self
            .public
            .players
            .get(player_id)
            .is_some_and(|p| p.played_cards.iter().any(|card_id| card_id == "D019"));
        if !owns_d019 {
            return Err("player does not own D019".into());
        }
        let snapshot_public = self.public.clone();
        if let Err(err) = crate::accum_hetero_ops::place_good_on_space(
            &mut self.public,
            self.config.players,
            space,
            Good::Clay,
            1,
            crate::accum_hetero_ops::ItemSource::PlayerSupply(player_id),
        ) {
            self.public = snapshot_public;
            return Err(err);
        }
        if let Err(err) = self.public.players[player_id].plow_field() {
            self.public = snapshot_public;
            return Err(err);
        }
        Ok(())
    }

    /// D068 小さなかご (Small Basket): after using `ReedBank`, pay 1 reed to
    /// gain 1 vegetable. In 4+ player games, the paid reed is placed onto
    /// `ReedBank`; in 1–3 player games, it is paid to the general supply.
    pub fn apply_d068_small_basket(&mut self, player_id: usize, space: Space) -> Result<()> {
        if space != Space::ReedBank {
            return Err("D068 requires ReedBank".into());
        }
        let owns_d068 = self
            .public
            .players
            .get(player_id)
            .is_some_and(|p| p.played_cards.iter().any(|card_id| card_id == "D068"));
        if !owns_d068 {
            return Err("player does not own D068".into());
        }
        if self.config.players >= 4 {
            crate::accum_hetero_ops::place_good_on_space(
                &mut self.public,
                self.config.players,
                Space::ReedBank,
                Good::Reed,
                1,
                crate::accum_hetero_ops::ItemSource::PlayerSupply(player_id),
            )?;
        } else {
            self.public.players[player_id].supply.pay(Good::Reed, 1)?;
        }
        self.public.players[player_id]
            .supply
            .gain(Good::Vegetable, 1);
        Ok(())
    }

    /// D101 菓子職人 (Confectioner): after using `GrainUtilization`, pay 1 food
    /// (placed onto `GrainUtilization` for the next user) to gain 1 bonus point.
    pub fn apply_d101_confectioner(&mut self, player_id: usize, space: Space) -> Result<()> {
        if space != Space::GrainUtilization {
            return Err("D101 requires GrainUtilization".into());
        }
        let owns_d101 = self
            .public
            .players
            .get(player_id)
            .is_some_and(|p| p.played_cards.iter().any(|card_id| card_id == "D101"));
        if !owns_d101 {
            return Err("player does not own D101".into());
        }
        crate::accum_hetero_ops::place_good_on_space(
            &mut self.public,
            self.config.players,
            Space::GrainUtilization,
            Good::Food,
            1,
            crate::accum_hetero_ops::ItemSource::PlayerSupply(player_id),
        )?;
        self.public.players[player_id].bonus_points += 1;
        Ok(())
    }

    /// Plow up to `max_fields` legal farmyard tiles for `player_id` and dispatch
    /// `after_field_gained` rewards (Issue #1015: A020/A105).
    pub fn plow_up_to_fields_with_rewards(
        &mut self,
        player_id: usize,
        max_fields: u32,
        source: crate::field_sow_special_ops::FieldGainSource,
    ) -> Result<crate::field_sow_special_ops::FieldGainRewardOutcome> {
        let player = self
            .public
            .players
            .get_mut(player_id)
            .ok_or_else(|| format!("invalid player id {player_id}"))?;
        Ok(
            crate::field_sow_special_ops::plow_up_to_fields_with_rewards(
                player, max_fields, source,
            ),
        )
    }

    /// Resolve an active worker-space bonus plow rule (e.g. C020 Mole Plow on
    /// Farmland / Cultivation) for `player_id`.
    pub fn apply_worker_space_bonus_plow(
        &mut self,
        player_id: usize,
        space: Space,
        card_id: &str,
        accept: bool,
    ) -> Result<crate::field_sow_special_ops::FieldGainRewardOutcome> {
        let player = self
            .public
            .players
            .get_mut(player_id)
            .ok_or_else(|| format!("invalid player id {player_id}"))?;
        crate::field_sow_special_ops::apply_worker_space_bonus_plow(player, space, card_id, accept)
    }

    /// Apply active worker-space resource bonus rules (e.g. D141 Seed Seller on
    /// `Space::GrainSeeds`) for `player_id`.
    pub fn apply_worker_space_resource_bonuses(
        &mut self,
        player_id: usize,
        space: Space,
    ) -> Result<BTreeMap<Good, u32>> {
        let player = self
            .public
            .players
            .get_mut(player_id)
            .ok_or_else(|| format!("invalid player id {player_id}"))?;
        Ok(crate::field_sow_special_ops::apply_worker_space_resource_bonuses(player, space))
    }

    /// Resolve an eligible animal-accommodation plow rule (e.g. A017 Reclamation Plow)
    /// for `player_id`.
    pub fn resolve_animal_accommodation_plow(
        &mut self,
        player_id: usize,
        ctx: crate::field_sow_special_ops::AnimalAccommodationContext,
        card_id: &str,
        accept: bool,
    ) -> Result<crate::field_sow_special_ops::FieldGainRewardOutcome> {
        let player = self
            .public
            .players
            .get_mut(player_id)
            .ok_or_else(|| format!("invalid player id {player_id}"))?;
        crate::field_sow_special_ops::resolve_animal_accommodation_plow(
            player, ctx, card_id, accept,
        )
    }

    /// Enqueue legal post-minor-improvement paid-plow offers (e.g. E018 Seed Almanac)
    /// on `player_id` after playing `played_minor_card_id`.
    pub fn enqueue_post_minor_paid_plow_offers(
        &mut self,
        player_id: usize,
        played_minor_card_id: &str,
        from_hand: bool,
    ) -> Result<usize> {
        let player = self
            .public
            .players
            .get_mut(player_id)
            .ok_or_else(|| format!("invalid player id {player_id}"))?;
        Ok(
            crate::field_sow_special_ops::enqueue_post_minor_paid_plow_offers(
                player,
                played_minor_card_id,
                from_hand,
            ),
        )
    }

    /// Resolve the next queued post-minor-improvement paid-plow offer on `player_id`.
    pub fn resolve_next_paid_plow_offer(
        &mut self,
        player_id: usize,
        decision: crate::field_sow_special_ops::PaidPlowDecision,
    ) -> Result<crate::field_sow_special_ops::PaidPlowOutcome> {
        let player = self
            .public
            .players
            .get_mut(player_id)
            .ok_or_else(|| format!("invalid player id {player_id}"))?;
        crate::field_sow_special_ops::resolve_next_paid_plow_offer(player, decision)
    }

    pub(crate) fn dispatch_room_build_rewards(
        &mut self,
        actor: usize,
        previous: &Player,
    ) -> Result<()> {
        crate::card_events::dispatch_room_build_rewards(
            &self.card_set,
            actor,
            previous,
            &mut self.public.players,
            &mut self.event_budget,
            &mut self.public.card_uses,
            &self.card_use_limits,
        )?;
        // Issue #2694: fire generic room-construction reaction rules (e.g. E049-like
        // "any player builds a wood room -> owner gains goods") once per action.
        let round = self.public.round;
        crate::card_events::dispatch_room_construction_reactions(
            actor,
            previous,
            &mut self.public.players,
            round,
        )
    }

    /// Settle automatic stable-build rewards after a free action that built
    /// stables without a worker placement (C094).
    pub(crate) fn dispatch_stable_build_rewards(
        &mut self,
        actor: usize,
        previous: &Player,
    ) -> Result<()> {
        crate::card_events::dispatch_stable_build_rewards(
            &self.card_set,
            actor,
            previous,
            &mut self.cards,
            &mut self.public.players,
            &mut self.public.card_accumulations,
            &mut self.public.improvement_market,
            &mut self.delayed_well,
            self.public.round,
            &self.public.used,
            &mut self.event_budget,
            &mut self.public.card_uses,
            &mut self.public.card_uses_game,
            &self.card_use_limits,
            &mut self.pending,
        )
    }

    /// E082 不当利得 (Profiteering): build the optional post-Day-Laborer
    /// building-resource exchange offer when the owner has a legal swap.
    pub(crate) fn e082_post_day_laborer_offer(
        &self,
        player: usize,
        space: Space,
    ) -> Option<crate::pending::PendingDecision> {
        if space != Space::DayLaborer {
            return None;
        }
        let owner = self.public.players.get(player)?;
        let rule = owner
            .special_ops
            .post_space_building_exchanges
            .iter()
            .find(|rule| rule.card_id == "E082" && rule.trigger_space == Space::DayLaborer)?
            .clone();
        let goods = [Good::Wood, Good::Clay, Good::Reed, Good::Stone];
        let mut options = Vec::new();
        for give in goods {
            if owner.supply.get(give) < rule.give_amount {
                continue;
            }
            for receive in goods {
                if receive == give {
                    continue;
                }
                options.push(serde_json::json!({
                    "give": give,
                    "receive": receive,
                }));
            }
        }
        if options.is_empty() {
            return None;
        }
        let payload = serde_json::json!({
            "type": "e082_exchange",
            "card": "E082",
            "options": options,
        });
        Some(crate::pending::PendingDecision::new(
            0,
            player,
            crate::pending::PendingKind::Custom {
                source_card: "E082".to_owned(),
                payload,
            },
            String::new(),
            serde_json::json!({
                "card_index": usize::MAX,
                "effect_index": 0,
                "phase": "Interrupt",
            }),
        ))
    }

    /// Apply post-placement card rewards identically in committed moves and
    /// harvest previews, before the space becomes occupied.
    ///
    /// All three triggers go through the phase dispatcher rather than the legacy
    /// `cards::*` hooks, so the event budget and per-card use limits apply on
    /// the production path too. The legacy functions stay for the equivalence
    /// tests: #266 requires staged migration, so the old path is kept as the
    /// differential reference rather than deleted.
    ///
    /// Returns the ChainStep where a pause occurred (if any) so the caller can
    /// record the correct resume position (Issue #268 P1-3).
    ///
    /// When `allow_pause` is false (one-shot `apply` API), ChooseTriggerOrder
    /// pauses are disabled in the post-work chain so the one-shot path never
    /// encounters a pause it cannot represent. When `allow_pause` is true
    /// (`apply_with_plans`), pauses are enabled and propagated to the engine
    /// for the full resume contract.
    pub(crate) fn apply_post_work_card_effects(
        &mut self,
        player: usize,
        action: &Action,
        previous: &Player,
        mode: PostWorkMode<'_>,
        // t_128d1f02: PRE-action public accumulation snapshots, taken by
        // the caller on the pre-action `self` clone (this method runs on
        // the post-action `next` copy). Accumulation spaces pay out
        // everything they hold, so a space's pre-count equals the amount
        // the action took from it and the tier cards can compare against
        // it without a per-action goods ledger.
        previous_accumulations: &std::collections::BTreeMap<Space, u32>,
        previous_animal_accumulations: &std::collections::BTreeMap<Space, u32>,
    ) -> std::result::Result<(Transition, Option<crate::pending::ChainStep>), String> {
        let first = action.swagman_step(action.space);
        let action = first.as_ref().unwrap_or(action);
        let committed = !matches!(mode, PostWorkMode::HarvestPreview { .. });
        let (allow_pause, fireplace_choice, mut site_manager_choice, mut selected_plow) = match mode
        {
            PostWorkMode::Relocated(_, allow_pause) => (allow_pause, None, None, None),
            PostWorkMode::Commit(allow_pause) => (allow_pause, None, None, None),
            PostWorkMode::HarvestPreview {
                fireplace_choice,
                site_manager_choice,
                paid_plow,
            } => (false, fireplace_choice, site_manager_choice, paid_plow),
        };
        // No cards means no card effects; skip the dispatch entirely so the
        // cardless hot path keeps its Step 2 cost.
        if !self.card_set.enabled()
            && fireplace_choice.is_none()
            && site_manager_choice.is_none()
            && selected_plow.is_none()
        {
            return Ok((Transition::Completed, None));
        }
        // A094 怠惰な種まき (Lazy Sowman): a board Sow the owner replaced with a
        // bake or a plow is a declined unconditional Sow, so the follow-up
        // placement is owed at the end of this turn. Only the committing path
        // records it — the harvest preview runs on a throwaway projection.
        if committed {
            self.note_a094_board_declined_sow(player, action);
        }
        self.dispatch_room_build_rewards(player, previous)?;
        if !previous.played_cards.iter().any(|id| id == "A003") {
            if let Some(card_index) = self.public.players[player]
                .played_cards
                .iter()
                .position(|id| id == "A003")
            {
                let decision = crate::paper_knife::start(self, player, card_index)?;
                return Ok((
                    Transition::Paused(Box::new(decision)),
                    Some(crate::pending::ChainStep::AfterCardPlay),
                ));
            }
        }
        if first.is_none() {
            if let Some(offer) = crate::baking_capability::major_oven_purchase_offer(
                self.card_set.card_set(),
                &self.public.players[player],
                previous,
                action,
            ) {
                return Ok((
                    Transition::Paused(Box::new(offer)),
                    Some(crate::pending::ChainStep::AfterCardPlay),
                ));
            }
        }
        // Immediate purchases and optional renovations from newly played cards
        // run before the remaining post-work effects.
        // Optional `operation: renovate` on a card played by this action
        // (e.g., A013 Renovation Company) and post-play improvement choices
        // (e.g., E122 Cottar). Runs BEFORE `AfterClayConstruction` so
        // confirming the renovation lets `renovation_qualifies` see
        // `previous.house != player.house` and fire all `AfterRenovation*`
        // triggers (D081, B016, B134, A120, etc.).
        let mut preview_fireplaces = None;
        let mut preview_site_manager_baked = false;
        // A traveling minor that has already passed is still a played improvement.
        let shelter_played = crate::on_play_real_actions::shelter_work_play(&self.card_set, action);
        if previous.played_cards.len() < self.public.players[player].played_cards.len()
            || shelter_played
        {
            let prev_len = previous.played_cards.len();
            let played = self.public.players[player].played_cards.clone();
            let played_minor_improvement = shelter_played
                || played.iter().skip(prev_len).any(|card_id| {
                    self.card_set
                        .definition(card_id)
                        .is_some_and(|card| card.kind == crate::cards::CardKind::MinorImprovement)
                });
            'new_cards: for (card_index, card_id) in played.iter().enumerate() {
                let Some(card) = self.card_set.definition(card_id) else {
                    continue;
                };
                for (effect_index, effect) in card.effects.iter().enumerate() {
                    // Cards already in play before this action: check for
                    // AfterImprovementChooseGain (E122 Cottar) when a minor
                    // improvement was just played.
                    if card_index < prev_len {
                        if played_minor_improvement {
                            if let crate::cards::CardEffect::AfterImprovementChooseGain {
                                options,
                            } = effect
                            {
                                let mut decision = crate::pending::PendingDecision::new(
                                    0,
                                    player,
                                    crate::pending::PendingKind::ChooseGain {
                                        source_card: card_id.clone(),
                                        options: options
                                            .iter()
                                            .map(|&(good, amount)| crate::pending::GainOption {
                                                good,
                                                amount,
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
                                if shelter_played && card_id == "E122" {
                                    decision.context["shelter_followup"] = serde_json::json!(true);
                                }
                                return Ok((
                                    Transition::Paused(Box::new(decision)),
                                    Some(crate::pending::ChainStep::AfterCardPlay),
                                ));
                            }
                        }
                    }
                    // Newly played cards in this action: check for OnPlayFurrows,
                    // OnPlayBuildFireplace (A139 Hollow Warden), the D095 Site
                    // Manager purchase and OnPlayRenovate (A013, etc.).
                    else {
                        if let Some(decision) = (if first.is_none() {
                            crate::baking_capability::on_play_bake_offer(
                                &self.card_set,
                                &self.public.players[player],
                                card_id,
                                action.space,
                                card_index,
                                effect_index,
                            )
                        } else {
                            None
                        })
                        .or_else(|| {
                            crate::on_play_real_actions::post_play_offer(
                                card,
                                &mut self.public.players[player],
                                action.space,
                                card_index,
                                effect_index,
                            )
                        })
                        .or_else(|| {
                            if !matches!(card.id.as_str(), "B003" | "B009" | "B123" | "B127") {
                                return None;
                            }
                            let hand = self.cards.hands[player].clone();
                            crate::on_play_real_actions::b_deck_post_play_offer(
                                card,
                                &self.card_set,
                                &hand,
                                &self.public.players[player],
                                self.public.round,
                                card_index,
                                effect_index,
                            )
                        }) {
                            return Ok((
                                Transition::Paused(Box::new(decision)),
                                Some(crate::pending::ChainStep::AfterCardPlay),
                            ));
                        }
                        // E022 ゲストルーム (Guest Room): immediately after the
                        // card is played the owner places any amount of food
                        // from the supply on it. The amount is the owner's
                        // choice, so the play pauses on a `ChooseGain` offer of
                        // every amount 0..=supply (the E022 branch in
                        // `pending_resume` moves the chosen food onto the card's
                        // counter). Like E138/E148 this rides the post-work
                        // AfterCardPlay scan because the play executor cannot
                        // pause (Issue #268 R2-P0-2).
                        if card_id == "E022" {
                            if let Some(mut decision) =
                                crate::card_events::e022_food_on_card_decision(
                                    &self.public.players[player],
                                    player,
                                )
                            {
                                // `commit_pause_decision` derives the post-work
                                // resume position from these context fields;
                                // without them the resume scan would re-queue
                                // the same offer after it is resolved.
                                decision.context = serde_json::json!({
                                    "card_index": card_index,
                                    "effect_index": effect_index,
                                    "phase": "After",
                                    "source_card": "E022",
                                    "place_on_card": true,
                                });
                                return Ok((
                                    Transition::Paused(Box::new(decision)),
                                    Some(crate::pending::ChainStep::AfterCardPlay),
                                ));
                            }
                        }
                        if matches!(effect, crate::cards::CardEffect::OnPlayFurrows)
                            && crate::on_play_real_actions::is_furrows(card)
                        {
                            let options = crate::on_play_real_actions::furrows_sow_options(
                                &self.public.players[player],
                            );
                            if !options.is_empty() {
                                let decision = crate::pending::PendingDecision::new(
                                    0,
                                    player,
                                    crate::pending::PendingKind::FurrowsSow { options },
                                    String::new(),
                                    serde_json::json!({
                                        "card_index": card_index,
                                        "effect_index": effect_index,
                                        "phase": "After",
                                    }),
                                );
                                return Ok((
                                    Transition::Paused(Box::new(decision)),
                                    Some(crate::pending::ChainStep::AfterCardPlay),
                                ));
                            }
                        }
                        // D001 ジグザグ鍬: the optional zigzag plow is the
                        // owner's choice (choose a completion or decline), so
                        // ordinary worker plays pause here and pass left only
                        // when the PlowFields decision resolves. With no
                        // payable completion the play already completed in
                        // dispatch (no-op effect + immediate pass-left).
                        if matches!(effect, crate::cards::CardEffect::OnPlayPlowZigzagField)
                            && crate::on_play_real_actions::is_d001(card)
                            && crate::on_play_real_actions::can_defer_d001(
                                card,
                                &self.public.players[player],
                            )
                        {
                            let valid_sites = crate::pass_left_special_ops::zigzag_plow_candidates(
                                &self.public.players[player],
                            );
                            let decision = crate::pending::PendingDecision::new(
                                0,
                                player,
                                crate::pending::PendingKind::PlowFields {
                                    source_card: card_id.clone(),
                                    valid_sites,
                                    amount: 1,
                                    trigger_space: action.space,
                                    once_per_game: false,
                                    cost: None,
                                },
                                String::new(),
                                serde_json::json!({
                                    "card_index": card_index,
                                    "effect_index": effect_index,
                                    "phase": "After",
                                }),
                            );
                            return Ok((
                                Transition::Paused(Box::new(decision)),
                                Some(crate::pending::ChainStep::AfterCardPlay),
                            ));
                        }
                        // E004 落雷: the owner chooses which sown grain field
                        // to discard. Pause only for ordinary worker plays;
                        // other routes keep the deterministic auto-selection.
                        if matches!(
                            effect,
                            crate::cards::CardEffect::OnPlayDiscardGrainFieldForWood { .. }
                        ) && crate::on_play_real_actions::is_e004(card)
                            && crate::on_play_real_actions::e004_work_space(Some(action.space))
                            && crate::on_play_real_actions::can_defer_e004(
                                card,
                                &self.public.players[player],
                            )
                        {
                            let valid_sites = crate::on_play_real_actions::e004_grain_cells(
                                &self.public.players[player],
                            );
                            let decision = crate::pending::PendingDecision::new(
                                0,
                                player,
                                crate::pending::PendingKind::PlowFields {
                                    source_card: card_id.clone(),
                                    valid_sites,
                                    amount: 1,
                                    trigger_space: action.space,
                                    once_per_game: false,
                                    cost: None,
                                },
                                String::new(),
                                serde_json::json!({
                                    "card_index": card_index,
                                    "effect_index": effect_index,
                                    "phase": "After",
                                }),
                            );
                            return Ok((
                                Transition::Paused(Box::new(decision)),
                                Some(crate::pending::ChainStep::AfterCardPlay),
                            ));
                        }
                        // E005 夜の戦利品: when more than the printed two
                        // building-resource types are available, the owner
                        // chooses which two to take. Pause only for ordinary
                        // worker plays; every other route keeps auto-selection.
                        if matches!(
                            effect,
                            crate::cards::CardEffect::OnPlayTakeDistinctBuildingResourcesFromAccumulations { .. }
                        ) && crate::on_play_real_actions::is_e005(card)
                            && crate::on_play_real_actions::e005_work_space(Some(action.space))
                            && crate::on_play_real_actions::can_defer_e005(
                                card,
                                &self.public.accumulations,
                                self.public.players.len(),
                                Some(action.space),
                            )
                        {
                            let offered_goods = crate::on_play_real_actions::e005_available_goods(
                                &self.public.accumulations,
                                self.public.players.len(),
                            );
                            let count = card
                                .effects
                                .iter()
                                .find_map(|effect| match effect {
                                    crate::cards::CardEffect::OnPlayTakeDistinctBuildingResourcesFromAccumulations { count } => Some(u32::from(*count)),
                                    _ => None,
                                })
                                .unwrap_or(2);
                            let decision = crate::pending::PendingDecision::new(
                                0,
                                player,
                                crate::pending::PendingKind::NightLoot {
                                    source_card: card_id.clone(),
                                    available_goods: offered_goods,
                                    count,
                                    trigger_space: action.space,
                                },
                                String::new(),
                                serde_json::json!({
                                    "card_index": card_index,
                                    "effect_index": effect_index,
                                    "phase": "After",
                                }),
                            );
                            return Ok((
                                Transition::Paused(Box::new(decision)),
                                Some(crate::pending::ChainStep::AfterCardPlay),
                            ));
                        }
                        if card_id == "D095"
                            && matches!(effect, crate::cards::CardEffect::OnPlaySiteManagerPurchase)
                        {
                            let options = self.site_manager_options(player)?;
                            if !options.is_empty() {
                                if matches!(mode, PostWorkMode::HarvestPreview { .. }) {
                                    let (index, baking) =
                                        site_manager_choice.take().unwrap_or((0, &[]));
                                    self.resolve_site_manager_purchase(
                                        player, &options, index, baking,
                                    )?;
                                    preview_site_manager_baked = !baking.is_empty();
                                    break 'new_cards;
                                } else {
                                    let decision = crate::pending::PendingDecision::new(
                                        0,
                                        player,
                                        crate::pending::PendingKind::SiteManagerPurchase {
                                            options,
                                        },
                                        String::new(),
                                        serde_json::json!({
                                            "card_index": card_index,
                                            "effect_index": effect_index,
                                            "phase": "After",
                                        }),
                                    );
                                    return Ok((
                                        Transition::Paused(Box::new(decision)),
                                        Some(crate::pending::ChainStep::AfterCardPlay),
                                    ));
                                }
                            }
                        }
                        if matches!(effect, crate::cards::CardEffect::OnPlayBuildFireplace) {
                            let available_improvements = self.payable_fireplace_options(player)?;
                            if card_id == "A139" && fireplace_choice.is_some() {
                                preview_fireplaces = Some(available_improvements);
                                break 'new_cards;
                            }
                            if !available_improvements.is_empty() {
                                let decision = crate::pending::PendingDecision::new(
                                    0,
                                    player,
                                    crate::pending::PendingKind::ImprovementAction {
                                        source_card: card_id.clone(),
                                        available_improvements,
                                        available_minors: Vec::new(),
                                        trigger_space: action.space,
                                        must_spend_stone: false,
                                    },
                                    String::new(),
                                    serde_json::json!({
                                        "card_index": card_index,
                                        "effect_index": effect_index,
                                        "phase": "After",
                                    }),
                                );
                                return Ok((
                                    Transition::Paused(Box::new(decision)),
                                    Some(crate::pending::ChainStep::AfterCardPlay),
                                ));
                            }
                        }
                        // E138 Livestock Expert: mandatory species choice on the
                        // play turn when the round bound holds and the owner
                        // already keeps animals. Queued here (post-work) because
                        // the play executor cannot pause (Issue #268); the
                        // specific scan resumes in `resume_post_work`.
                        if let crate::cards::CardEffect::OnPlayChooseAnimalDoubleIfRoundAtMost {
                            max_round,
                        } = effect
                        {
                            if let Some(mut decision) =
                                crate::card_events::build_choose_animal_double_decision(
                                    &self.public.players[player],
                                    player,
                                    card_id,
                                    self.public.round,
                                    *max_round,
                                )
                            {
                                // `commit_pause_decision` derives the resume
                                // position from these context fields; without
                                // them the post-work resume scan would re-queue
                                // the same choice after resolution.
                                decision.context = serde_json::json!({
                                    "card_index": card_index,
                                    "effect_index": effect_index,
                                    "phase": "After",
                                });
                                return Ok((
                                    Transition::Paused(Box::new(decision)),
                                    Some(crate::pending::ChainStep::AfterCardPlay),
                                ));
                            }
                        }
                        if let crate::cards::CardEffect::OnPlayRenovate {
                            cost,
                            optional: true,
                            target_house,
                        } = effect
                        {
                            if let Some(kind) = crate::engine::renovation_offer(
                                &self.public.players[player],
                                &self.card_set,
                                card_id,
                                *cost,
                                *target_house,
                            ) {
                                let decision = crate::pending::PendingDecision::new(
                                    0,
                                    player,
                                    kind,
                                    String::new(),
                                    serde_json::json!({
                                        "card_index": card_index,
                                        "effect_index": effect_index,
                                        "phase": "After",
                                    }),
                                );
                                return Ok((
                                    Transition::Paused(Box::new(decision)),
                                    Some(crate::pending::ChainStep::AfterCardPlay),
                                ));
                            }
                        }
                        // E148 怠け者: on play, reserve unbuilt stables on the
                        // printed action spaces. Pauses like OnPlayRenovate above
                        // (ChainStep::AfterCardPlay); with no available stable it
                        // completes immediately without pausing.
                        if let crate::cards::CardEffect::LazybonesReserveStables { spaces } = effect
                        {
                            let owner = &self.public.players[player];
                            let max_stables = owner.available_stables().min(spaces.len());
                            if max_stables > 0 {
                                let candidate_spaces: Vec<Space> = spaces
                                    .iter()
                                    .copied()
                                    .filter(|s| !owner.e148_reserved_spaces.contains(s))
                                    .collect();
                                if !candidate_spaces.is_empty() {
                                    let max_stables = max_stables.min(candidate_spaces.len());
                                    let decision = crate::pending::PendingDecision::new(
                                        0,
                                        player,
                                        crate::pending::PendingKind::ReserveStablesOnActionSpaces {
                                            source_card: card_id.clone(),
                                            candidate_spaces,
                                            max_stables,
                                        },
                                        String::new(),
                                        serde_json::json!({
                                            "card_index": card_index,
                                            "effect_index": effect_index,
                                            "phase": "After",
                                        }),
                                    );
                                    return Ok((
                                        Transition::Paused(Box::new(decision)),
                                        Some(crate::pending::ChainStep::AfterCardPlay),
                                    ));
                                }
                            }
                        }
                    }
                }
            }
        }
        if site_manager_choice.is_some() {
            return Err("this work did not grant the Site Manager purchase".into());
        }
        if let Some(choice) = fireplace_choice {
            let options =
                preview_fireplaces.ok_or("this work did not grant the Hollow Warden purchase")?;
            self.buy_offered_major_improvement(player, &options, choice, false)?;
        }
        let mut after = None;
        while let Some((pos, mut decision)) = crate::field_sow_special_ops::after_minor_plow_offer(
            &self.card_set,
            previous,
            &self.public.players[player],
            action.space,
            &action.detail,
            after,
        ) {
            if committed {
                return Ok((
                    Transition::Paused(Box::new(decision)),
                    Some(crate::pending::ChainStep::AfterMinorFromHand),
                ));
            }
            // D002/D003 and their pass-left have already been projected. Use
            // the regular field/payment resolver (also pays other observers)
            // before projecting the rest of the worker's effects.
            if self.pending.is_some() {
                return Err("another decision is pending".into());
            }
            let resolution = if matches!(&decision.kind,
                crate::pending::PendingKind::PlowFields {source_card, ..} if source_card == "E018"
            ) && selected_plow.is_some()
            {
                crate::pending::PendingResolution::PlowFields {
                    site_indices: selected_plow.take().unwrap_or_default().to_vec(),
                }
            } else {
                decision
                    .kind
                    .default_resolution()
                    .ok_or("preview needs a plow choice")?
            };
            decision.state_hash_before = self.state_hash();
            self.pending = Some(decision);
            self.resolve_pending_and_resume(resolution)?;
            after = Some(pos);
        }
        if selected_plow.is_some() {
            return Err("this work did not grant the paid plow".into());
        }
        if let Some(decision) = self.pending.take() {
            return Ok((
                Transition::Paused(Box::new(decision)),
                Some(crate::pending::ChainStep::AfterCardPlay),
            ));
        }
        if let Some(decision) =
            crate::card_events::maybe_offer_after_improvement_printed_cost_for_action(
                &action.detail,
                &mut self.public.players,
                player,
                &self.card_set,
                &mut self.public.card_uses_game,
                &mut self.event_budget,
                self.public.round,
            )?
        {
            return Ok((
                Transition::Paused(Box::new(decision)),
                Some(crate::pending::ChainStep::AfterMinorFromHand),
            ));
        }
        // E054 密輸品: after a minor-improvement play, the owner may pay 1
        // additional building resource of a type in that improvement's
        // printed cost to gain 3 food. The decision rides the shared
        // `SpendResource` carrier and pauses the same way E146's does.
        if let Some(decision) =
            crate::card_events::maybe_offer_after_improvement_pay_printed_cost_for_action(
                &action.detail,
                &mut self.public.players,
                player,
                &self.card_set,
                self.public.round,
            )?
        {
            return Ok((
                Transition::Paused(Box::new(decision)),
                Some(crate::pending::ChainStep::AfterMinorFromHand),
            ));
        }
        // Bake trigger: only when this action actually baked bread, matching
        // cards::after_harvest_baking's own gate (round >= 2, harvest round).
        if preview_site_manager_baked || is_bake_bread_detail(&action.detail) {
            let result = crate::card_events::dispatch_after_harvest_bake_with_accumulations(
                &self.card_set,
                player,
                &mut self.cards,
                &mut self.public.players,
                &mut self.public.card_accumulations,
                &mut self.public.improvement_market,
                &mut self.delayed_well,
                self.public.round,
                &self.public.used,
                &mut self.event_budget,
                &mut self.public.card_uses,
                &self.card_use_limits,
                &mut self.pending,
                allow_pause, // post-work chain: allow ChooseTriggerOrder pause only when allow_pause=true
            )?;
            if let Transition::Paused(_) = result {
                return Ok((result, Some(crate::pending::ChainStep::AfterHarvestBake)));
            }
            let result = crate::card_events::dispatch_after_bake_bread(
                &self.card_set,
                player,
                &mut self.cards,
                &mut self.public.players,
                &mut self.public.improvement_market,
                &mut self.delayed_well,
                self.public.round,
                &self.public.used,
                &mut self.event_budget,
                &mut self.public.card_uses,
                &self.card_use_limits,
                &mut self.pending,
                allow_pause,
            )?;
            if let Transition::Paused(_) = result {
                return Ok((result, Some(crate::pending::ChainStep::AfterBakeBread)));
            }
        }
        // Clay-construction trigger: the improvement this action added,
        // found by set difference against the pre-action snapshot. A plain
        // purchase appends one card, but the Fireplace exchange swaps one
        // card for another (list length unchanged) and a renovation can add
        // its bonus improvement, so compare membership instead of lengths.
        // `None` still dispatches (so the budget/limits apply), but
        // improvement-gated effects cannot fire.
        let bought = self.public.players[player]
            .improvements
            .iter()
            .copied()
            .find(|&i| !previous.improvements.contains(&i));
        let result = crate::card_events::dispatch_clay_construction_phases(
            &self.card_set,
            player,
            previous,
            bought,
            &mut self.cards,
            &mut self.public.players,
            &mut self.public.card_accumulations,
            &mut self.public.card_storage,
            &mut self.public.improvement_market,
            &mut self.delayed_well,
            self.public.round,
            &self.public.used,
            &mut self.event_budget,
            &mut self.public.card_uses,
            &mut self.public.card_uses_game,
            &self.card_use_limits,
            &mut self.pending,
            allow_pause, // post-work chain: allow ChooseTriggerOrder pause only when allow_pause=true
            None,
            crate::card_events::RenovationOwnerChoiceSuppression::default(),
            Some(action),
        )?;
        if let Transition::Paused(_) = result {
            return Ok((
                result,
                Some(crate::pending::ChainStep::AfterClayConstruction),
            ));
        }
        // Legacy card actions carry a placeholder, not a visited board space.
        if matches!(action.detail, Detail::UseCardActionSpace { .. })
            && !action.space.is_card_action_space()
        {
            return Ok((Transition::Completed, None));
        }
        self.apply_post_worker_effects_from(
            player,
            action,
            previous,
            mode,
            previous_accumulations,
            previous_animal_accumulations,
            None,
        )
    }

    /// B092: settle the mandatory Sheep Market growth once for the logical
    /// placement. The normal path supplies the next chronological record
    /// index; a resumed path supplies the already committed record's index.
    pub(crate) fn apply_b092_sheep_market_growth(
        &mut self,
        player: usize,
        space: Space,
        worker_ordinal: u8,
        placement_sequence: usize,
    ) -> Result<()> {
        if space != Space::SheepMarket
            || self.public.round < 5
            || !self.public.players[player]
                .played_cards
                .iter()
                .any(|id| id == "B092")
        {
            return Ok(());
        }
        let carries_rule = self.card_set.definition("B092").is_some_and(|card| {
            card.effects.iter().any(|effect| {
                matches!(
                    effect,
                    crate::cards::CardEffect::Passive {
                        rule: crate::cards::PassiveRule::ActionTiming(rule),
                    } if *rule
                        == crate::action_timing_ops::ActionTimingRule::b092_little_stick_knitter()
                )
            })
        });
        let marker = format!("B092:family_growth:{player}:{worker_ordinal}:{placement_sequence}");
        if !carries_rule || self.public.card_uses.contains_key(&marker) {
            return Ok(());
        }
        // Mark the actual timing even when no room is available. A later
        // FinishPlacement answer must not re-evaluate the same Sheep Market.
        self.public.card_uses.insert(marker, 1);
        if self.can_grow_family_with_room(&self.public.players[player]) {
            let before = self.public.players[player].family;
            self.public.players[player].family += 1;
            self.public.players[player].newborns += 1;
            crate::card_events::settle_family_growth(self, player, before)?;
        }
        Ok(())
    }

    /// Finish the same native AfterWorker dispatcher and its entire tail,
    /// without replaying construction/card-play/bake hooks or worker placement.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn apply_post_worker_effects_from(
        &mut self,
        player: usize,
        action: &Action,
        previous: &Player,
        mode: PostWorkMode<'_>,
        previous_accumulations: &std::collections::BTreeMap<Space, u32>,
        previous_animal_accumulations: &std::collections::BTreeMap<Space, u32>,
        resume_after: Option<crate::pending::ChainPosition>,
    ) -> std::result::Result<(Transition, Option<crate::pending::ChainStep>), String> {
        let allow_pause = matches!(mode, PostWorkMode::Commit(true));
        let committed = !matches!(mode, PostWorkMode::HarvestPreview { .. });
        let worker_ordinal = match mode {
            PostWorkMode::Relocated(ordinal, _) => ordinal,
            _ => self.public.workers_placed[player] + 1,
        };
        // Worker trigger: AfterWorkerGain and AfterWorkerGainIfUsed, in the
        // active player's played_cards order.
        let worker_detail = if matches!(
            action.space,
            Space::GrainSeeds
                | Space::VegetableSeeds
                | Space::GrainUtilization
                | Space::Cultivation
                | Space::Farmland
                | Space::FarmExpansion
                | Space::ResourceMarket
        ) {
            Some(action.detail.clone())
        } else {
            action.day_laborer_gain().map(Detail::DayLaborerGain)
        };
        // An actual receipt can grow a seat other than the worker's owner, so
        // snapshot every seat's family count before the dispatch.
        let previous_family: Vec<_> = self.public.players.iter().map(|p| p.family).collect();
        let result =
            crate::card_events::dispatch_after_worker_with_board_spaces_and_accumulations_from(
                &self.card_set,
                player,
                action.space,
                worker_detail,
                &mut self.cards,
                &mut self.public.players,
                &mut self.public.card_accumulations,
                &mut self.public.improvement_market,
                &mut self.delayed_well,
                self.public.round,
                self.public.start_player,
                &self.public.used,
                &self.public.used_by_player,
                Some(&self.public.round_placement_history),
                self.config.players,
                self.config.additional_action_space_enabled,
                &mut self.public.accumulations,
                &mut self.public.animal_accumulations,
                &mut self.public.space_extra_goods,
                &mut self.event_budget,
                &mut self.public.card_uses,
                &mut self.public.card_uses_game,
                &self.card_use_limits,
                &mut self.pending,
                allow_pause, // post-work chain: allow ChooseTriggerOrder pause only when allow_pause=true
                &mut self.public.well_food_schedule,
                Some(previous.clone()),
                // t_128d1f02 pre-placement snapshots: the caller passes the
                // PRE-action public accumulations (this method runs on the
                // post-action clone), so the accumulation-count tier cards
                // (A103/A107/A146/B162/D140/D143/D146/E055) can compare what was
                // standing before the action took it. The worker ordinal is the
                // just-placed worker's position among this player's workers this
                // round. This dispatch precedes `commit_worker_placement`.
                Some(previous_accumulations),
                Some(previous_animal_accumulations),
                worker_ordinal,
                action_accommodated_all_accumulated_animals(action),
                worker_ordinal == self.public.work_quota[player],
                self.public.revealed.clone(),
                // C081 資源拠点: the on-card multiset registry, so the
                // dedicated after-worker scan can move a marker from the
                // played card to its owner.
                &mut self.public.card_stacks,
                resume_after,
            )?;
        for (seat, before) in previous_family.into_iter().enumerate() {
            crate::card_events::settle_family_growth(self, seat, before)?;
        }
        if let Transition::Paused(mut offer) = result {
            crate::cards::per_card_generated::d151::populate_targets(self, &mut offer);
            let step = if offer.is_cord_maker_offer() {
                crate::pending::ChainStep::FinishPlacement
            } else {
                crate::pending::ChainStep::AfterWorker
            };
            return Ok((Transition::Paused(offer), Some(step)));
        }
        self.apply_b092_sheep_market_growth(
            player,
            action.space,
            worker_ordinal,
            self.public.round_placement_history.records.len(),
        )?;
        if allow_pause
            && self.pending.is_none()
            && self.public.players[player]
                .played_cards
                .iter()
                .any(|id| id == "A040")
        {
            let mut collected = 0u32;
            for cell in 0..crate::model::FARM_CELLS {
                let before = previous.farm[cell].clay_tokens;
                if before > 0 && self.public.players[player].farm[cell].clay_tokens == 0 {
                    collected = collected.saturating_add(before);
                }
            }
            if collected > 0 {
                let food = collected.saturating_mul(2);
                let owner = &mut self.public.players[player];
                if owner.supply.food >= food {
                    owner.supply.food -= food;
                    owner.supply.clay += collected;
                    let option = crate::cards::ResolvedSpendOption {
                        costs: vec![(Good::Clay, collected)],
                        gain_goods: vec![(Good::Food, food)],
                        gain_animal: None,
                        gain_animals: Vec::new(),
                        gain_points: 0,
                        fence_cost: 0,
                    };
                    let pending = crate::pending::PendingDecision::new(
                        0,
                        player,
                        crate::pending::PendingKind::SpendResource {
                            source_card: "A040".to_owned(),
                            options: vec![option],
                            optional: true,
                        },
                        String::new(),
                        serde_json::json!({ "card": "A040", "clay": collected }),
                    );
                    self.pending = Some(pending.clone());
                    return Ok((
                        Transition::Paused(Box::new(pending)),
                        Some(crate::pending::ChainStep::AfterWorker),
                    ));
                }
            }
        }
        // E040 蜂の彫像 (Bee Statue): each time the owner uses the Day Laborer
        // space, take the top good of the five-token pile the card loaded on
        // play (bottom to top: vegetable, stone, grain, stone, grain). The
        // printed "each time" makes the take mandatory, so there is no offer
        // and no per-use cap; an exhausted pile simply takes nothing.
        //
        // The typed `CardEffect` vocabulary has no "after I use this space,
        // take the top of my own ordered pile" variant - its neighbours are
        // `AfterAnyTakeGainFromCardStack` (any player's take from an
        // accumulation space, unordered multiset) and
        // `AnytimeActionKind::TakeTopFromCardStack` (a voluntary purchase) - so
        // the card declares only `CardStackLoad` and this hook owns the take,
        // the same split D126 畑の耕作者 records for its harvest take. The hook
        // sits in the post-After slot (before the placement-completion offers),
        // so one placement takes exactly one token.
        let e040_day_laborer = action.space == Space::DayLaborer
            && self.card_set.enabled()
            && self.public.players.get(player).is_some_and(|owner| {
                owner
                    .played_cards
                    .iter()
                    .any(|id| id == crate::e040_bee_statue_ops::E040_CARD_ID)
            });
        if e040_day_laborer {
            let _ =
                crate::e040_bee_statue_ops::on_after_worker_space_e040(self, player, action.space)?;
        }
        // E082 不当利得 (Profiteering): after the owner uses the Day Laborer
        // space, optionally exchange one building resource for a distinct one.
        // The play dispatcher registers the rule; this hook offers the choice
        // only when the owner can actually give a building resource.
        if committed && action.space == Space::DayLaborer && self.pending.is_none() {
            if let Some(pending) = self.e082_post_day_laborer_offer(player, action.space) {
                self.pending = Some(pending.clone());
                return Ok((
                    Transition::Paused(Box::new(pending)),
                    Some(crate::pending::ChainStep::AfterWorker),
                ));
            }
        }
        // D165 猪追い (Pig Stalker): when the owner uses an animal accumulation
        // space and occupies an immediately above/below space on the 2016 Revised
        // board, grant `amount` of `animal` (1 boar; at most once per use).
        {
            let triggers: Vec<(crate::model::Animal, u32)> = self.public.players[player]
                .played_cards
                .iter()
                .filter_map(|id| self.card_set.definition(id))
                .flat_map(|card| card.effects.iter())
                .filter_map(|eff| match eff {
                    crate::cards::CardEffect::AfterWorkerAnimalMarketAdjacentGain {
                        animal,
                        amount,
                    } => Some((*animal, *amount)),
                    _ => None,
                })
                .collect();
            if !triggers.is_empty() {
                let revealed_spaces: Vec<Space> = self
                    .public
                    .revealed
                    .iter()
                    .copied()
                    .map(|rc| match rc {
                        RoundCard::MajorImprovement => Space::MajorImprovement,
                        RoundCard::Fencing => Space::Fencing,
                        RoundCard::GrainUtilization => Space::GrainUtilization,
                        RoundCard::SheepMarket => Space::SheepMarket,
                        RoundCard::FamilyGrowthWithRoom => Space::FamilyGrowthWithRoom,
                        RoundCard::HouseRedevelopment => Space::HouseRedevelopment,
                        RoundCard::WesternQuarry => Space::WesternQuarry,
                        RoundCard::VegetableSeeds => Space::VegetableSeeds,
                        RoundCard::PigMarket => Space::PigMarket,
                        RoundCard::CattleMarket => Space::CattleMarket,
                        RoundCard::EasternQuarry => Space::EasternQuarry,
                        RoundCard::FamilyGrowthNoRoom => Space::FamilyGrowthNoRoom,
                        RoundCard::Cultivation => Space::Cultivation,
                        RoundCard::FarmRedevelopment => Space::FarmRedevelopment,
                    })
                    .collect();
                let layout = crate::harvest_window_and_adjacency::BoardLayout::revised_2016(
                    self.config.players,
                    &revealed_spaces,
                );
                if layout.d165_pig_stalker_triggers(
                    &self.public,
                    player,
                    action.space,
                    crate::harvest_window_and_adjacency::AdjacencyAxis::AboveOrBelow,
                ) {
                    for (animal, amount) in triggers {
                        let plan = crate::card_events::auto_animal_plan(
                            &self.public.players[player],
                            animal,
                            amount,
                        );
                        crate::engine::place_animals(
                            &mut self.public.players[player],
                            &plan,
                            amount,
                            &self.card_set.definitions,
                        )
                        .map_err(|e| format!("pig stalker placement failed: {e}"))?;
                        crate::card_events::award_animal_acquisition_bonuses(
                            &self.card_set,
                            &mut self.public.players[player],
                        )?;
                    }
                }
            }
        }
        // D150 信仰深い配偶者 (Godly Spouse): each time the owner's 2nd
        // worker placed this round performs a Family Growth action, return
        // the 1st worker placed this round to home (VacateSpace: the space
        // empties once it is no longer occupied by anyone else and can be
        // re-used the same round). Recall from MeetingPlace is forbidden
        // (BGA bug #118212/#193508, fixed 2026-07-31). The effect fires at
        // most once per round per owner; the cap lives in
        // `public.card_uses` (cleared at round start).
        if committed {
            // Family Growth from any source counts: the printed action
            // spaces and a card effect that grew the family during this
            // owner's second placement of the round. (The engine-specific
            // ModestFamilyGrowth is a 2-player action, so it cannot coexist
            // with this 4-player-only card.)
            let is_family_growth = matches!(
                action.space,
                Space::FamilyGrowthWithRoom | Space::FamilyGrowthNoRoom
            ) || self.public.players[player].family > previous.family;
            let owns_d150 = self.public.players[player]
                .played_cards
                .iter()
                .any(|id| id == "D150");
            let cap_key = format!("D150:once_per_round:{player}");
            if is_family_growth
                && worker_ordinal == 2
                && owns_d150
                && !self.public.card_uses.contains_key(&cap_key)
            {
                let first_space = self
                    .public
                    .round_placement_history
                    .player_nth_placement(player, 1)
                    .and_then(|record| record.occupied_spaces().first().copied());
                if let Some(first_space) = first_space {
                    if crate::worker_relocation::can_retrieve_worker_from(
                        &self.public,
                        player,
                        first_space,
                        false,
                    ) && crate::worker_relocation::retrieve_worker_mid_round(
                        &mut self.public,
                        player,
                        first_space,
                        crate::worker_relocation::ReturnHomeSpacePolicy::VacateSpace,
                    )
                    .is_ok()
                    {
                        self.public.card_uses.insert(cap_key, 1);
                    }
                }
            }

            // D094 恐妻家 (Henpecked Husband): each time the owner's 2nd
            // worker placed this round performs a Build Rooms action,
            // return the 1st worker placed this round home unless it is on
            // MeetingPlace (VacateSpace — the space can be re-used the same
            // round). The ledger card_text returns only the 1st person at
            // action spaces other than Meeting Place ("unless it is on the
            // Meeting Place"), confirmed by BGA's D094 entry and the Agricola
            // compendium. At most once per round per owner; cap lives in
            // public.card_uses (cleared at round start).
            // Printed text ("部屋の建設" = room construction, not merely entering
            // the Farm Expansion space) requires the 2nd person to actually
            // build at least one room. The Farm Expansion space provides both
            // "Build Rooms" and "Build Stables"; the official wording ("use a
            // 'Build Rooms' action", Playagricola/uwe) means building a room, so
            // building only stables is the "Build Stables" action and must NOT
            // trigger the recall. The FarmExpansion guard also excludes a room
            // built via a card bonus on another space (BGA bug #132797). Matches
            // card-acceptance-policy.md §0/§2.4 ("厩のみの建築では発動しない").
            let is_build_room = action.space == Space::FarmExpansion
                && matches!(&action.detail, Detail::Build { rooms, .. } if !rooms.is_empty());
            let owns_d094 = self.public.players[player]
                .played_cards
                .iter()
                .any(|id| id == "D094");
            let cap_key = format!("D094:once_per_round:{player}");
            if is_build_room
                && worker_ordinal == 2
                && owns_d094
                && !self.public.card_uses.contains_key(&cap_key)
            {
                let first_space = self
                    .public
                    .round_placement_history
                    .player_nth_placement(player, 1)
                    .and_then(|record| record.occupied_spaces().first().copied());
                if let Some(first_space) = first_space {
                    if crate::worker_relocation::can_retrieve_worker_from(
                        &self.public,
                        player,
                        first_space,
                        false,
                    ) && crate::worker_relocation::retrieve_worker_mid_round(
                        &mut self.public,
                        player,
                        first_space,
                        crate::worker_relocation::ReturnHomeSpacePolicy::VacateSpace,
                    )
                    .is_ok()
                    {
                        self.public.card_uses.insert(cap_key, 1);
                    }
                }
            }
        }
        if committed {
            let order_is_interactive = allow_pause;
            // B085 is offered once per placement, not once per round: a
            // returned worker may legally build stables again later in the
            // same round. Clearing the placement marker here lets a later
            // placement reopen the offer while the resumed tail of this one
            // still sees the marker set when the offer is presented.
            self.public
                .card_uses
                .remove(&format!("B085:center_stable_offer:{player}"));
            if let Some(mut offer) = crate::card_events::wares_salesman_work_offer(
                &self.card_set,
                &self.public.players,
                player,
                previous,
                action,
            ) {
                if !order_is_interactive {
                    offer.context[crate::card_events::BYPASSED_TRIGGER_ORDER] =
                        serde_json::Value::Bool(true);
                }
                return Ok((
                    Transition::Paused(Box::new(offer)),
                    Some(crate::pending::ChainStep::FinishPlacement),
                ));
            }
            if let Some(mut offer) = self.stock_protector_offer(player, action.space, false) {
                if !order_is_interactive {
                    // This offer follows the entire After phase. Preserve the
                    // mode of that phase even when none of its effects paused.
                    offer.context[crate::card_events::BYPASSED_TRIGGER_ORDER] =
                        serde_json::Value::Bool(true);
                }
                return Ok((
                    Transition::Paused(Box::new(offer)),
                    Some(crate::pending::ChainStep::FinishPlacement),
                ));
            }
            if let Some(mut offer) = self.a092_adopt_newborn_offer(player, previous) {
                if !order_is_interactive {
                    // A092 follows the entire After phase like the D093 offer
                    // below: keep the headless marker so the one-shot `apply`
                    // path resolves the printed optional with its decline
                    // default instead of erroring on an unrepresentable pause.
                    offer.context[crate::card_events::BYPASSED_TRIGGER_ORDER] =
                        serde_json::Value::Bool(true);
                }
                return Ok((
                    Transition::Paused(Box::new(offer)),
                    Some(crate::pending::ChainStep::FinishPlacement),
                ));
            }
            if let Some(mut offer) = self.d093_return_placed_person_home_offer(player) {
                if !order_is_interactive {
                    // D093 follows the entire After phase like the two offers
                    // above: keep the headless marker so the one-shot `apply`
                    // path resolves the printed optional with its decline
                    // default instead of erroring on an unrepresentable pause.
                    offer.context[crate::card_events::BYPASSED_TRIGGER_ORDER] =
                        serde_json::Value::Bool(true);
                }
                return Ok((
                    Transition::Paused(Box::new(offer)),
                    Some(crate::pending::ChainStep::FinishPlacement),
                ));
            }
            if let Some(mut offer) =
                self.full_peasant_offer_for_ordinal(player, action.space, worker_ordinal)
            {
                if !order_is_interactive {
                    // Same FinishPlacement contract as the B094 offer above:
                    // preserve the After phase's bypass mode so the one-shot
                    // path records the decline default faithfully.
                    offer.context[crate::card_events::BYPASSED_TRIGGER_ORDER] =
                        serde_json::Value::Bool(true);
                }
                return Ok((
                    Transition::Paused(Box::new(offer)),
                    Some(crate::pending::ChainStep::FinishPlacement),
                ));
            }
            if let Some(mut offer) = self.e053_boar_spear_offer(player) {
                if !order_is_interactive {
                    // Same FinishPlacement contract as the B130 offer above:
                    // preserve the After phase's bypass mode so the one-shot
                    // path records the decline default faithfully.
                    offer.context[crate::card_events::BYPASSED_TRIGGER_ORDER] =
                        serde_json::Value::Bool(true);
                }
                return Ok((
                    Transition::Paused(Box::new(offer)),
                    Some(crate::pending::ChainStep::FinishPlacement),
                ));
            }
            if let Some(mut offer) = self.junior_artist_offer(player, action.space) {
                if !order_is_interactive {
                    // Same FinishPlacement contract as the B094/B130 offers
                    // above: preserve the After phase's bypass mode so the
                    // one-shot path records the decline default faithfully.
                    offer.context[crate::card_events::BYPASSED_TRIGGER_ORDER] =
                        serde_json::Value::Bool(true);
                }
                return Ok((
                    Transition::Paused(Box::new(offer)),
                    Some(crate::pending::ChainStep::FinishPlacement),
                ));
            }
            // E103 Wolf: each time the owner gains a good matching the top
            // item piled on this card, the owner may move that item to the
            // supply and gain 1 wild boar. The typed vocabulary has no
            // generic good-gain trigger, so the per-card file owns the
            // offer and this hook supplies the pre-action snapshot and the
            // card-stacks registry. It precedes the C080 offer below.
            {
                use crate::cards::per_card_generated::e103;
                let owner = &self.public.players[player];
                if let Some(mut offer) = e103::wolf_offer(owner, previous, &self.public.card_stacks)
                {
                    if !order_is_interactive {
                        // Same FinishPlacement contract as the offers above:
                        // the one-shot path records the printed decline.
                        offer.context[crate::card_events::BYPASSED_TRIGGER_ORDER] =
                            serde_json::Value::Bool(true);
                    }
                    return Ok((
                        Transition::Paused(Box::new(offer)),
                        Some(crate::pending::ChainStep::FinishPlacement),
                    ));
                }
            }

            if let Some(mut offer) =
                self.b150_move_offer_for_ordinal(player, action.space, worker_ordinal)
            {
                let key = crate::pending::b150_turn_key(player, self.public.round, worker_ordinal);
                self.public.card_uses.insert(key, 1);
                if !order_is_interactive {
                    offer.context[crate::card_events::BYPASSED_TRIGGER_ORDER] =
                        serde_json::Value::Bool(true);
                }
                return Ok((
                    Transition::Paused(Box::new(offer)),
                    Some(crate::pending::ChainStep::FinishPlacement),
                ));
            }
            // C080 岩石地帯 (Rocky Terrain): each time the owner plows a field
            // (a field tile or a card that gives one) they may buy 1 stone for
            // 1 food. The typed vocabulary has no paid field/plow trigger, so
            // the per-card file owns the offer and this hook supplies only the
            // plow count of this action (`c080::plowed_fields`). It stays the
            // LAST FinishPlacement offer so every offer above keeps its
            // existing priority.
            {
                use crate::cards::per_card_generated::c080;
                let owner = &self.public.players[player];
                if let Some(mut offer) = c080::plow_purchase_offer(owner, previous) {
                    if !order_is_interactive {
                        // Same FinishPlacement contract as the offers above:
                        // the one-shot path records the printed decline.
                        offer.context[crate::card_events::BYPASSED_TRIGGER_ORDER] =
                            serde_json::Value::Bool(true);
                    }
                    return Ok((
                        Transition::Paused(Box::new(offer)),
                        Some(crate::pending::ChainStep::FinishPlacement),
                    ));
                }
            }
            // B085 作手 (Farm Hand): after the Build Stables action builds a
            // stable while four fields stand in a 2x2, offer the printed
            // optional centre stable (once per game). It stays last so the
            // established FinishPlacement offers keep their priority, and the
            // resumed tail re-checks it after an earlier offer resolves. The
            // marker stops a declined or accepted offer from reopening there.
            let b085_marker = format!("B085:center_stable_offer:{player}");
            if !self.public.card_uses.contains_key(&b085_marker) {
                if let Some(mut offer) = self.b085_center_stable_offer(player, action) {
                    self.public.card_uses.insert(b085_marker, 1);
                    if !order_is_interactive {
                        offer.context[crate::card_events::BYPASSED_TRIGGER_ORDER] =
                            serde_json::Value::Bool(true);
                    }
                    return Ok((
                        Transition::Paused(Box::new(offer)),
                        Some(crate::pending::ChainStep::FinishPlacement),
                    ));
                }
            }
        }
        self.apply_post_worker_space_reactions(player, action, previous);
        Ok((Transition::Completed, None))
    }

    /// Native post-worker reaction tail. A returning-home relocation that
    /// paused at the final C080 offer resumes here once that choice is settled.
    pub(crate) fn apply_post_worker_space_reactions(
        &mut self,
        player: usize,
        action: &Action,
        previous: &Player,
    ) {
        self.apply_post_worker_space_reactions_at(
            player,
            action,
            previous,
            self.public.workers_placed[player],
        );
    }

    pub(crate) fn apply_post_worker_space_reactions_at(
        &mut self,
        player: usize,
        action: &Action,
        previous: &Player,
        turn_index_in_round: u8,
    ) {
        // Other-player action-space reactions (Issue #553): after all card
        // effects for this worker placement have resolved, evaluate reactions
        // from other players' cards that respond to this action space use.
        // Renovation reactions are NOT handled here — they are the V01
        // trigger vocabulary (`crate::renovation_reaction_ops`), dispatched
        // from `dispatch_other_player_renovation` when the house material
        // actually changed (Issue #2586).
        if self.card_set.enabled() {
            // Growth granted by a card on this placement (C127 愛人 played on
            // Lessons) counts as well, per the D160 ruling in
            // docs/rule-decisions.md.
            let performed_family_growth = self.public.players[player].family > previous.family
                || matches!(
                    (action.space, &action.detail),
                    (
                        Space::FamilyGrowthWithRoom | Space::FamilyGrowthNoRoom,
                        Detail::None | Detail::DayLaborerGain(_) | Detail::GrowWithMinor { .. }
                    )
                );
            // Compute adjacent occupied spaces for C145-style adjacency conditions.
            let adjacent_occupied_spaces = {
                let mut adj = BTreeSet::new();
                let neighbors = crate::model::action_board_orthogonal_neighbors(
                    action.space,
                    self.config.players,
                    self.config.additional_action_space_enabled,
                );
                for neighbor in neighbors {
                    if self.public.space_occupancy_ledger.is_occupied(neighbor) {
                        adj.insert(neighbor);
                    }
                }
                adj
            };
            let action_uid = format!(
                "r{}-t{}-p{}",
                self.public.round, turn_index_in_round, player
            );
            let ctx = crate::other_player_reactions::ActionSpaceReactionContext {
                action_uid,
                round: self.public.round,
                turn_index_in_round: turn_index_in_round as usize,
                acting_player: player,
                used_space: action.space,
                performed_family_growth,
                adjacent_occupied_spaces,
            };
            let rules = crate::other_player_reactions::collect_other_player_reaction_rules(
                &self.card_set,
                &self.public.players,
            );
            if !rules.is_empty() {
                let _ = crate::other_player_reactions::apply_action_space_reactions(
                    &mut self.public.players,
                    &rules,
                    &ctx,
                    &mut self.public.reaction_execution_guard,
                );
            }
        }
    }

    pub(crate) fn stock_protector_offer(
        &self,
        player: usize,
        space: Space,
        placement_already_applied: bool,
    ) -> Option<crate::pending::PendingDecision> {
        let placed = self.public.workers_placed[player];
        if stock_protector_income(
            &self.card_set.definitions,
            &self.public.players[player],
            space,
        ) == 0
            || placed + u8::from(!placement_already_applied) >= self.public.work_quota[player]
        {
            return None;
        }
        Some(crate::pending::PendingDecision::new(
            0,
            player,
            crate::pending::PendingKind::Custom {
                source_card: "B094".into(),
                payload: serde_json::json!({"type":"b094_followup"}),
            },
            String::new(),
            serde_json::json!({"phase":"After","card_index":0,"effect_index":0}),
        ))
    }

    /// D093 羊調査員 (Sheep Inspector): the printed optional
    /// 「各労働フェイズに1回、人物のアクションを完了した後で、羊1と食料2を払って
    /// すでに配置している他の人物を家に戻すことができる」 offer.
    ///
    /// Opened at the tail of the `PostWorkMode::Commit` block of
    /// [`Self::apply_post_work_card_effects`], exactly like the B094 fencing
    /// offer, so the answer lands after the acting player completed one of
    /// their own people's actions and before the placement commits
    /// (`ChainStep::FinishPlacement`).
    ///
    /// Candidates are the owner's other currently placed people
    /// (`round_placement_history::active_spaces_for_player`, filtered through
    /// `worker_relocation::can_retrieve_worker_from`). The person of the
    /// triggering action is not among them: its record is written by
    /// `commit_work_action` after this hook. The Meeting Place is never a
    /// candidate — the official Lookout "15 Years of Agricola" appendix keeps
    /// that space at one person per round and forbids card effects from
    /// reopening it (`allow_meeting_place = false`).
    ///
    /// `public.card_uses["D093:once_per_work_phase:{player}"]` is the
    /// once-per-work-phase cap and is recorded when the owner accepts, never
    /// when the offer opens or is declined, so a declined offer can still be
    /// taken on a later own turn of the same work phase. A round holds exactly
    /// one work phase, which also satisfies the spec's `once_per_round`.
    pub(crate) fn d093_return_placed_person_home_offer(
        &self,
        player: usize,
    ) -> Option<crate::pending::PendingDecision> {
        let owner = self.public.players.get(player)?;
        let (card_id, sheep_cost, food_cost) = owner.played_cards.iter().find_map(|id| {
            let card = self.card_set.definition(id)?;
            card.effects.iter().find_map(|effect| match effect {
                crate::cards::CardEffect::AfterWorkerOptionalReturnPlacedPersonHome {
                    sheep_cost,
                    food_cost,
                } => Some((id.clone(), *sheep_cost, *food_cost)),
                _ => None,
            })
        })?;
        let cap_key = format!("{card_id}:once_per_work_phase:{player}");
        if self.public.card_uses.contains_key(&cap_key) {
            return None;
        }
        if owner.supply.food < food_cost
            || owner.animal_count(crate::model::Animal::Sheep) < sheep_cost
        {
            return None;
        }
        let candidates: Vec<Space> = self
            .public
            .round_placement_history
            .active_spaces_for_player(player)
            .into_iter()
            .filter(|space| {
                crate::worker_relocation::can_retrieve_worker_from(
                    &self.public,
                    player,
                    *space,
                    false,
                )
            })
            .collect();
        if candidates.is_empty() {
            return None;
        }
        Some(crate::pending::PendingDecision::new(
            0,
            player,
            crate::pending::PendingKind::Custom {
                source_card: card_id,
                payload: serde_json::json!({
                    "type": "d093_return_placed_person_home",
                    "sheep_cost": sheep_cost,
                    "food_cost": food_cost,
                    "candidates": candidates,
                }),
            },
            String::new(),
            serde_json::json!({
                "phase": "After",
                "card_index": 0,
                "effect_index": 0,
                "type": "d093_return_placed_person_home",
            }),
        ))
    }

    /// A092 養父母 (Adoptive Parents): when the owner has just grown their
    /// family during this placement, offer paying the printed food so the
    /// newborn gained this round can act in the same round. Opened at the
    /// tail of the `PostWorkMode::Commit` block of
    /// [`Self::apply_post_work_card_effects`], exactly like the D093 offer,
    /// so the answer lands after the growth resolved and before the
    /// placement commits (`ChainStep::FinishPlacement`). `previous` is the
    /// pre-action player snapshot, so the newborn-delta test names only the
    /// member gained by THIS placement (a newborn retained from an earlier
    /// growth this round is not re-offered). Accepting pays the food and
    /// clears one newborn flag in `model::pending_resume`, which also
    /// expands this round's quota by one and queues an immediate repeat
    /// turn for the owner, so the adopted member places again this round
    /// and requires the adult 2-food rate at harvest feeding.
    /// B085 作手 (Farm Hand): after a Build Stables action (Farm Expansion
    /// building at least one stable) while four fields stand in a 2x2, and
    /// with the once-per-game latch still absent, offer the printed optional
    /// centre stable. Returns `None` when the action or conditions do not
    /// match.
    pub(crate) fn b085_center_stable_offer(
        &self,
        player: usize,
        action: &Action,
    ) -> Option<crate::pending::PendingDecision> {
        let built_stable_this_action = action.space == Space::FarmExpansion
            && matches!(&action.detail, Detail::Build { stables, .. } if !stables.is_empty());
        if !built_stable_this_action {
            return None;
        }
        let owner = self.public.players.get(player)?;
        if !crate::cards::per_card_generated::b085::center_stable_ready(owner) {
            return None;
        }
        Some(crate::pending::PendingDecision::new(
            0,
            player,
            crate::pending::PendingKind::Custom {
                source_card: "B085".to_owned(),
                payload: serde_json::json!({
                    "type": "b085_center_stable",
                }),
            },
            String::new(),
            serde_json::json!({
                "phase": "After",
                "card_index": 0,
                "effect_index": 0,
                "type": "b085_center_stable",
            }),
        ))
    }

    pub(crate) fn a092_adopt_newborn_offer(
        &self,
        player: usize,
        previous: &crate::model::Player,
    ) -> Option<crate::pending::PendingDecision> {
        let owner = self.public.players.get(player)?;
        let (card_id, food_cost) = owner.played_cards.iter().find_map(|id| {
            let card = self.card_set.definition(id)?;
            card.effects.iter().find_map(|effect| match effect {
                crate::cards::CardEffect::AdoptNewbornPayToActSameRound { food_cost } => {
                    Some((id.clone(), *food_cost))
                }
                _ => None,
            })
        })?;
        // The growth must have happened on this very placement.
        if owner.newborns <= previous.newborns {
            return None;
        }
        if owner.supply.get(crate::model::Good::Food) < food_cost {
            return None;
        }
        Some(crate::pending::PendingDecision::new(
            0,
            player,
            crate::pending::PendingKind::Custom {
                source_card: card_id,
                payload: serde_json::json!({
                    "type": "a092_adopt_newborn",
                    "food_cost": food_cost,
                }),
            },
            String::new(),
            serde_json::json!({
                "phase": "After",
                "card_index": 0,
                "effect_index": 0,
                "type": "a092_adopt_newborn",
            }),
        ))
    }

    /// B130 汎農 (Full Peasant): after the owner used one space of the
    /// printed pair, offer paying the printed food to move the SAME person
    /// to the other space — only while that other space is still empty and
    /// the once-per-turn cap for this placement has not been spent. The
    /// offer pauses at FinishPlacement (the B094 shape); confirmation
    /// rewrites the pending completion onto the sibling space in
    /// `model::pending_resume`, so the first space is vacated.
    pub(crate) fn full_peasant_offer(
        &self,
        player: usize,
        space: Space,
    ) -> Option<crate::pending::PendingDecision> {
        self.full_peasant_offer_for_ordinal(player, space, self.public.workers_placed[player] + 1)
    }

    /// An already-placed E010 worker continues with its original turn ordinal.
    /// Reusing the next-placement ordinal would re-offer B130 after it moved
    /// the same worker onto the sibling space and spent its once-per-turn use.
    pub(crate) fn full_peasant_offer_for_ordinal(
        &self,
        player: usize,
        space: Space,
        ordinal: u8,
    ) -> Option<crate::pending::PendingDecision> {
        let (spaces, cost_good, cost_amount, max_per_turn) = self.public.players[player]
            .played_cards
            .iter()
            .find_map(|id| {
                let card = self.card_set.definition(id)?;
                card.effects.iter().find_map(|effect| match effect {
                    crate::cards::CardEffect::AfterWorkerMoveSamePersonToOtherSpace {
                        spaces,
                        cost_good,
                        cost_amount,
                        max_per_turn,
                    } => Some((spaces.clone(), *cost_good, *cost_amount, *max_per_turn)),
                    _ => None,
                })
            })?;
        if spaces.len() != 2 || !spaces.contains(&space) {
            return None;
        }
        let other_space = *spaces.iter().find(|s| **s != space)?;
        if self.public.used.contains(&other_space)
            || self.public.space_occupancy_ledger.is_occupied(other_space)
            || self.public.players[player].supply.get(cost_good) < cost_amount
        {
            return None;
        }
        let key = crate::pending::full_peasant_turn_key(player, self.public.round, ordinal);
        if self.public.card_uses.get(&key).copied().unwrap_or(0) >= max_per_turn {
            return None;
        }
        Some(crate::pending::PendingDecision::new(
            0,
            player,
            crate::pending::PendingKind::Custom {
                source_card: "B130".into(),
                payload: serde_json::json!({
                    "type": "full_peasant_followup",
                    "space": space,
                    "other_space": other_space,
                    "cost_good": cost_good,
                    "cost_amount": cost_amount,
                }),
            },
            String::new(),
            serde_json::json!({"phase":"After","card_index":0,"effect_index":0}),
        ))
    }

    /// E053 ボアスピア (Boar Spear): when the owner gained wild boars during
    /// this work action — outside the harvest breeding phase, since breeding
    /// births never reach `engine::place_animals` — offer the optional
    /// conversion of any subset (0..=gained) of the newly gained boars at
    /// 4 food each. The counter behind the offer is cleared at the start of
    /// every work action, so it only ever holds boars gained by the action
    /// currently executing.
    pub(crate) fn e053_boar_spear_offer(
        &self,
        player: usize,
    ) -> Option<crate::pending::PendingDecision> {
        if !self.public.players[player]
            .played_cards
            .iter()
            .any(|id| id == "E053")
        {
            return None;
        }
        let gained = self.public.players[player].boars_gained_pending_convert;
        if gained == 0 {
            return None;
        }
        Some(crate::pending::PendingDecision::new(
            0,
            player,
            crate::pending::PendingKind::Custom {
                source_card: "E053".into(),
                payload: serde_json::json!({
                    "type": "boar_spear_convert",
                    "max_boars": gained,
                }),
            },
            String::new(),
            serde_json::json!({"phase":"After","card_index":0,"effect_index":0}),
        ))
    }

    /// B152 駆け出し画家 (Junior Artist): after the owner used the printed
    /// trigger space (Day Laborer), offer paying the printed food to move
    /// the SAME person to one of the printed target spaces — Small Theater
    /// (the four-player Traveling Players space) or either Lessons space —
    /// only while that target is still empty. The offer pauses at
    /// FinishPlacement (the B130 汎農 shape); confirmation pays, executes
    /// the chosen target with the confirmed detail, and rewrites the
    /// pending completion onto the target in `model::pending_resume`, so
    /// Day Laborer is vacated and stays usable again this round.
    pub(crate) fn junior_artist_offer(
        &self,
        player: usize,
        space: Space,
    ) -> Option<crate::pending::PendingDecision> {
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
            })?;
        if space != trigger_space {
            return None;
        }
        // 空いている: the target must neither have been used this round nor
        // carry a worker right now. A mid-round vacated target stays usable
        // (BGG Job-Contract & Junior Artist thread, Feb 2024, unofficial),
        // an occupied one never opens the offer (fan-wiki Forest School
        // incompatibility reading — the printed 空いている is a hard
        // condition, A028's as-if-unoccupied passive does not lift it).
        let targets: Vec<Space> = target_spaces
            .into_iter()
            .filter(|target| {
                !self.public.used.contains(target)
                    && !self.public.space_occupancy_ledger.is_occupied(*target)
            })
            .collect();
        if targets.is_empty() || self.public.players[player].supply.get(cost_good) < cost_amount {
            return None;
        }
        Some(crate::pending::PendingDecision::new(
            0,
            player,
            crate::pending::PendingKind::Custom {
                source_card: "B152".into(),
                payload: serde_json::json!({
                    "type": "junior_artist_followup",
                    "space": space,
                    "targets": targets,
                    "cost_good": cost_good,
                    "cost_amount": cost_amount,
                }),
            },
            String::new(),
            serde_json::json!({"phase":"After","card_index":0,"effect_index":0}),
        ))
    }

    /// B150 大規模農家 (Large-Scale Farmer): after the owner used Farm
    /// Expansion or Major Improvement, offer paying 1 food to move the SAME
    /// person onto the other space of the pair when it is still empty. Once
    /// per turn, tracked through the same `card_uses` ledger as B130 so the
    /// second step or a resumed tail can never reopen the offer.
    pub(crate) fn b150_move_offer_for_ordinal(
        &self,
        player: usize,
        space: Space,
        ordinal: u8,
    ) -> Option<crate::pending::PendingDecision> {
        use crate::cards::per_card_generated::b150;
        if !self.player_has_passive(player, crate::cards::PassiveRule::LargeScaleFarmer) {
            return None;
        }
        let other_space = b150::other_space(space)?;
        if self.public.used.contains(&other_space)
            || self.public.space_occupancy_ledger.is_occupied(other_space)
            || self.public.players[player].supply.get(Good::Food) < b150::MOVE_FOOD_COST
        {
            return None;
        }
        let key = crate::pending::b150_turn_key(player, self.public.round, ordinal);
        if self.public.card_uses.contains_key(&key) {
            return None;
        }
        let hints = self.detail_hints(other_space);
        Some(crate::pending::PendingDecision::new(
            0,
            player,
            crate::pending::PendingKind::Custom {
                source_card: "B150".into(),
                payload: serde_json::json!({
                    "type": "b150_move_to_other",
                    "space": space,
                    "other_space": other_space,
                    "cost_good": Good::Food,
                    "cost_amount": b150::MOVE_FOOD_COST,
                    "improvements": hints.improvements,
                    "minors": hints.minors,
                    "room_cells": hints.room_cells,
                    "stable_cells": hints.stable_cells,
                }),
            },
            String::new(),
            serde_json::json!({"phase":"After","card_index":0,"effect_index":0}),
        ))
    }
}

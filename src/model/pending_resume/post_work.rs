//! Post-work continuation resumption and chained pause handling.
//! Extracted from `src/model/pending_resume.rs` with no behavior changes.

use super::super::*;

impl crate::pending::WorkCompletion {
    pub(crate) fn baked_for_post_work(&self) -> bool {
        // Older pending saves may still carry the original bake request.
        // A separate Site Manager bake has its own successful receipt.
        self.site_manager_baked
            || (!self.a097_bake_cancelled && is_bake_bread_detail(&self.action.detail))
    }
}

impl Game {
    /// Execute the post-work continuation after a decision resolves.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn resume_post_work(
        &mut self,
        player: usize,
        resume: crate::pending::PostWorkResume,
        completion: crate::pending::WorkCompletion,
        stop_before_harvest: Option<Space>,
        keep_fencing_actor: bool,
        c025_parent: Option<(crate::pending::PostWorkResume, Option<serde_json::Value>)>,
        relocated: bool,
        owner_choice_suppressed: crate::card_events::RenovationOwnerChoiceSuppression,
    ) -> Result<Transition, String> {
        let orig_space_applied = resume.space_applied;
        self.resume_post_work_with_origin(
            player,
            resume,
            completion,
            stop_before_harvest,
            keep_fencing_actor,
            c025_parent,
            orig_space_applied,
            relocated,
            owner_choice_suppressed,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn resume_post_work_with_origin(
        &mut self,
        player: usize,
        resume: crate::pending::PostWorkResume,
        mut completion: crate::pending::WorkCompletion,
        stop_before_harvest: Option<Space>,
        keep_fencing_actor: bool,
        c025_parent: Option<(crate::pending::PostWorkResume, Option<serde_json::Value>)>,
        orig_space_applied: bool,
        relocated: bool,
        owner_choice_suppressed: crate::card_events::RenovationOwnerChoiceSuppression,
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
                    next.consume_c150_share(player, completion.action.space);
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
            let mut all_players = players.clone();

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
                                                    optional_tail_next: resume.optional_tail_next,
                                                    optional_tail_eligible: resume
                                                        .optional_tail_eligible
                                                        .clone(),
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
                                                optional_tail_next: resume.optional_tail_next,
                                                optional_tail_eligible: resume
                                                    .optional_tail_eligible
                                                    .clone(),
                                            },
                                            completion: Box::new(completion),
                                        };
                                        next.pending = Some(dec.clone());
                                        *self = next;
                                        return Ok(Transition::Paused(Box::new(dec)));
                                    }
                                }
                                if card_index >= prev_len {
                                    // E022 ゲストルーム (Guest Room): the on-play
                                    // "place any amount of food on this card"
                                    // offer, re-derived on the resume path the
                                    // same way the initial play queues it
                                    // (`engine::card_hooks`, Issue #268). The
                                    // `after` chain position recorded by
                                    // `commit_second_pause` keeps the resolved
                                    // offer from being re-queued.
                                    let e022_offer = if card_id == "E022" {
                                        crate::card_events::e022_food_on_card_decision(
                                            &players[player],
                                            player,
                                        )
                                    } else {
                                        None
                                    };
                                    if let Some(mut dec) = e022_offer {
                                        dec.id = next.next_decision_id;
                                        next.next_decision_id =
                                            dec.id.checked_add(1).ok_or("decision ID overflow")?;
                                        dec.context = serde_json::json!({
                                            "card_index": card_index,
                                            "effect_index": effect_index,
                                            "phase": "After",
                                            "source_card": "E022",
                                            "place_on_card": true,
                                        });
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
                                                optional_tail_next: resume.optional_tail_next,
                                                optional_tail_eligible: resume
                                                    .optional_tail_eligible
                                                    .clone(),
                                            },
                                            completion: Box::new(completion),
                                        };
                                        next.pending = Some(dec.clone());
                                        *self = next;
                                        return Ok(Transition::Paused(Box::new(dec)));
                                    }
                                    if let Some(dec) = crate::baking_capability::on_play_bake_offer(
                                        &card_set,
                                        &players[player],
                                        card_id,
                                        completion.action.space,
                                        card_index,
                                        effect_index,
                                    )
                                    .or_else(|| {
                                        crate::on_play_real_actions::post_play_offer(
                                            card,
                                            &mut players[player],
                                            completion.action.space,
                                            card_index,
                                            effect_index,
                                        )
                                    })
                                    .or_else(|| {
                                        if !matches!(
                                            card.id.as_str(),
                                            "B003" | "B009" | "B123" | "B127"
                                        ) {
                                            return None;
                                        }
                                        let hand = cards.hands[player].clone();
                                        crate::on_play_real_actions::b_deck_post_play_offer(
                                            card,
                                            &card_set,
                                            &hand,
                                            &players[player],
                                            round,
                                            card_index,
                                            effect_index,
                                        )
                                    }) {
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
                                            resume.optional_tail_next,
                                            resume.optional_tail_eligible.clone(),
                                        );
                                    }
                                }
                                if card_index >= prev_len
                                    && matches!(
                                        effect,
                                        crate::cards::CardEffect::OnPlayPlowZigzagField
                                    )
                                    && crate::on_play_real_actions::is_d001(card)
                                    && crate::on_play_real_actions::can_defer_d001(
                                        card,
                                        &players[player],
                                    )
                                {
                                    // D001: re-derive the zigzag choice on
                                    // resume for the same reason E022/E138 are
                                    // re-derived above — an earlier pause in
                                    // this chain must not lose the deferred
                                    // pass-left choice. The resume cursor
                                    // (pos == the D001 offer position after it
                                    // resolves) keeps it from being re-queued.
                                    let valid_sites =
                                        crate::pass_left_special_ops::zigzag_plow_candidates(
                                            &players[player],
                                        );
                                    let dec = crate::pending::PendingDecision::new(
                                        0,
                                        player,
                                        crate::pending::PendingKind::PlowFields {
                                            source_card: card_id.clone(),
                                            valid_sites,
                                            amount: 1,
                                            trigger_space: completion.action.space,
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
                                        resume.optional_tail_next,
                                        resume.optional_tail_eligible.clone(),
                                    );
                                }
                                if card_index >= prev_len
                                    && matches!(
                                        effect,
                                        crate::cards::CardEffect::OnPlayDiscardGrainFieldForWood { .. }
                                    )
                                    && crate::on_play_real_actions::is_e004(card)
                                    && crate::on_play_real_actions::e004_work_space(Some(
                                        completion.action.space,
                                    ))
                                    && crate::on_play_real_actions::can_defer_e004(
                                        card,
                                        &players[player],
                                    )
                                {
                                    // E004: re-derive the grain-field choice on
                                    // resume so an earlier pause in this chain
                                    // does not lose the owner's choice.
                                    let valid_sites = crate::on_play_real_actions::e004_grain_cells(
                                        &players[player],
                                    );
                                    let dec = crate::pending::PendingDecision::new(
                                        0,
                                        player,
                                        crate::pending::PendingKind::PlowFields {
                                            source_card: card_id.clone(),
                                            valid_sites,
                                            amount: 1,
                                            trigger_space: completion.action.space,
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
                                        resume.optional_tail_next,
                                        resume.optional_tail_eligible.clone(),
                                    );
                                }
                                if card_index >= prev_len
                                    && matches!(
                                        effect,
                                        crate::cards::CardEffect::OnPlayTakeDistinctBuildingResourcesFromAccumulations { .. }
                                    )
                                    && crate::on_play_real_actions::is_e005(card)
                                    && crate::on_play_real_actions::e005_work_space(Some(
                                        completion.action.space,
                                    ))
                                    && crate::on_play_real_actions::can_defer_e005(
                                        card,
                                        &next.public.accumulations,
                                        players.len(),
                                        Some(completion.action.space),
                                    )
                                {
                                    // E005: re-derive the building-resource choice
                                    // on resume after an earlier pause in this
                                    // chain.
                                    let offered_goods =
                                        crate::on_play_real_actions::e005_available_goods(
                                            &next.public.accumulations,
                                            players.len(),
                                        );
                                    let count = card
                                        .effects
                                        .iter()
                                        .find_map(|effect| match effect {
                                            crate::cards::CardEffect::OnPlayTakeDistinctBuildingResourcesFromAccumulations { count } => Some(u32::from(*count)),
                                            _ => None,
                                        })
                                        .unwrap_or(2);
                                    let dec = crate::pending::PendingDecision::new(
                                        0,
                                        player,
                                        crate::pending::PendingKind::NightLoot {
                                            source_card: card_id.clone(),
                                            available_goods: offered_goods,
                                            count,
                                            trigger_space: completion.action.space,
                                        },
                                        String::new(),
                                        serde_json::json!({
                                            "card_index": card_index,
                                            "effect_index": effect_index,
                                            "phase": "After",
                                        }),
                                    );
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
                                        resume.optional_tail_next,
                                        resume.optional_tail_eligible.clone(),
                                    );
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
                                        next.next_decision_id =
                                            dec.id.checked_add(1).ok_or("decision ID overflow")?;
                                        dec.context = serde_json::json!({
                                            "card_index": card_index,
                                            "effect_index": effect_index,
                                            "phase": "After",
                                        });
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
                                                optional_tail_next: resume.optional_tail_next,
                                                optional_tail_eligible: resume
                                                    .optional_tail_eligible
                                                    .clone(),
                                            },
                                            completion: Box::new(completion),
                                        };
                                        next.pending = Some(dec.clone());
                                        *self = next;
                                        return Ok(Transition::Paused(Box::new(dec)));
                                    }
                                }
                                if card_index >= prev_len
                                    && matches!(
                                        effect,
                                        crate::cards::CardEffect::OnPlayPlaceResourcePairsOnImprovements
                                    )
                                {
                                    // C146 工房の助手: re-derive the on-play
                                    // pair placement here for the same reason
                                    // E022/E138 are re-derived above. When an
                                    // earlier play-time pause pre-empts
                                    // `dispatch_play`'s dedicated placement
                                    // scan — e.g. B109 紙すき stamps its
                                    // optional-pay offer into the single
                                    // pending slot first — the placement
                                    // decision is never created on the fresh
                                    // path, and the generic on-play scan stays
                                    // dormant for this effect. Re-deriving it
                                    // on resume (once per play: the resume
                                    // position skips this effect afterwards,
                                    // and already-stored pairs suppress it)
                                    // keeps the printed placement from being
                                    // lost in that combination.
                                    let already_stored = next
                                        .public
                                        .card_storage(player, card_id)
                                        .is_some_and(|storage| !storage.pairs.is_empty());
                                    let count = crate::cards::improvement_count_in_front(
                                        &card_set,
                                        &players[player],
                                    )
                                    .min(6) as usize;
                                    if !already_stored && count > 0 {
                                        let dec = crate::pending::PendingDecision::new(
                                            0,
                                            player,
                                            crate::pending::PendingKind::PlaceResourcePairsOnCard {
                                                source_card: card_id.clone(),
                                                candidate_pairs:
                                                    crate::cards::C146_RESOURCE_PAIRS.to_vec(),
                                                count,
                                            },
                                            String::new(),
                                            serde_json::json!({
                                                "card": card_id,
                                                "card_index": card_index,
                                                "effect_index": effect_index,
                                                "phase": "Interrupt",
                                            }),
                                        );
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
                                            resume.optional_tail_next,
                                        resume.optional_tail_eligible.clone(),
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
                crate::pending::ChainStep::AfterMinorFromHand => {
                    // No worker dispatcher has run yet. A prior card play
                    // decision (e.g. renovate then pass left) is now settled.
                    if let Some((_, dec)) = crate::field_sow_special_ops::after_minor_plow_offer(
                        &card_set,
                        &completion.previous_player,
                        &players[player],
                        completion.action.space,
                        &completion.action.detail,
                        after,
                    ) {
                        return self.commit_second_pause(
                            next,
                            &dec,
                            player,
                            step,
                            &completion,
                            resume.optional_tail_next,
                            resume.optional_tail_eligible.clone(),
                        );
                    }
                    if let Some(dec) =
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
                            &dec,
                            player,
                            step,
                            &completion,
                            resume.optional_tail_next,
                            resume.optional_tail_eligible.clone(),
                        );
                    }
                    // E054 密輸品: the same resume path offers the pay-1-
                    // building-resource-for-food decision after a minor play
                    // whose own on-play decision paused the chain first.
                    // Skipped when this resume IS the continuation of the
                    // E054 offer itself (its cursor carries the sentinel):
                    // E054 is repeatable, so re-offering would pause forever.
                    let e054_already_offered = after.is_some_and(|pos| {
                        pos.effect_index == crate::card_events::E054_OFFER_CURSOR_EFFECT_INDEX
                    });
                    if !e054_already_offered {
                        if let Some(dec) = crate::card_events::
                            maybe_offer_after_improvement_pay_printed_cost_for_action(
                                &completion.action.detail,
                                &mut players,
                                player,
                                &card_set,
                                round,
                            )?
                        {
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
                                &dec,
                                player,
                                step,
                                &completion,
                                resume.optional_tail_next,
                            resume.optional_tail_eligible.clone(),
                            );
                        }
                    }
                }
                crate::pending::ChainStep::AfterHarvestBake
                | crate::pending::ChainStep::AfterBakeBread => {
                    // Only run if this action actually baked bread (or C025's
                    // granted bake just finished and carries a parent resume).
                    if completion.baked_for_post_work() || c025_parent.is_some() {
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
                            card_stacks: Some(&next.public.card_stacks),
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
                            d074_wood_paid: 0,
                            d074_qualifying: false,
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
                            let mut child = p.as_ref().clone();
                            if let Some((parent, outer_tail)) = c025_parent.as_ref() {
                                let mut saved = parent.clone();
                                saved.space_applied = true;
                                child.context["c025_parent_resume"] =
                                    serde_json::to_value(saved).map_err(|e| e.to_string())?;
                                if let Some(outer) = outer_tail {
                                    child.context["c025_outer_ordered_effects"] = outer.clone();
                                }
                            }
                            return self.commit_second_pause(
                                next,
                                &child,
                                player,
                                step,
                                &completion,
                                resume.optional_tail_next,
                                resume.optional_tail_eligible.clone(),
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
                            let mut child = p.as_ref().clone();
                            if let Some((parent, outer_tail)) = c025_parent.as_ref() {
                                let mut saved = parent.clone();
                                saved.space_applied = true;
                                child.context["c025_parent_resume"] =
                                    serde_json::to_value(saved).map_err(|e| e.to_string())?;
                                if let Some(outer) = outer_tail {
                                    child.context["c025_outer_ordered_effects"] = outer.clone();
                                }
                            }
                            return self.commit_second_pause(
                                next,
                                &child,
                                player,
                                step,
                                &completion,
                                resume.optional_tail_next,
                                resume.optional_tail_eligible.clone(),
                            );
                        }
                    }
                }
                crate::pending::ChainStep::AfterClayConstruction => {
                    // C025's granted bake jumped into AfterHarvestBake /
                    // AfterBakeBread without re-running clay construction or
                    // restarting AfterWorker from card 0. Now restore the
                    // parent AfterWorker cursor strictly after C025.
                    if let Some((mut parent, outer_tail)) = c025_parent {
                        next.public.players = players;
                        next.cards = cards;
                        next.public.improvement_market = improvement_market;
                        next.delayed_well = delayed_well;
                        next.public.well_food_schedule = well_food_schedule;
                        next.event_budget = event_budget;
                        next.public.card_uses = card_uses;
                        next.public.card_uses_game = card_uses_game;
                        next.pending = None;
                        parent.space_applied = true;
                        if let Some(outer_tail) = outer_tail {
                            let order: OrderedEffects =
                                serde_json::from_value(outer_tail).map_err(|e| e.to_string())?;
                            if !order.effects.is_empty() {
                                let mut synth = crate::pending::PendingDecision::new(
                                    0,
                                    player,
                                    crate::pending::PendingKind::ChooseTriggerOrder {
                                        phase: crate::card_events::TriggerPhase::After,
                                        site: order.trigger_data.site,
                                        triggers: Vec::new(),
                                    },
                                    String::new(),
                                    serde_json::json!({}),
                                );
                                synth.continuation = crate::pending::Continuation::PostWork {
                                    player,
                                    resume: parent.clone(),
                                    completion: Box::new(completion.clone()),
                                };
                                next.run_ordered_effects(&synth, order)?;
                                if let Some(child) = next.pending.clone() {
                                    if !relocated && stop_before_harvest.is_none() {
                                        use crate::validation;
                                        if orig_space_applied {
                                            validation::check_incremental_resume_completion_or_full(
                                                &next, self,
                                            )?;
                                        } else {
                                            validation::check_incremental_or_full(&next, self)?;
                                        }
                                    }
                                    *self = next;
                                    return Ok(Transition::Paused(Box::new(child)));
                                }
                            }
                        }
                        let transition = next.resume_post_work_with_origin(
                            player,
                            parent,
                            completion,
                            stop_before_harvest,
                            keep_fencing_actor,
                            None,
                            true,
                            relocated,
                            owner_choice_suppressed.clone(),
                        )?;
                        if !relocated && stop_before_harvest.is_none() {
                            if orig_space_applied {
                                crate::validation::check_incremental_resume_completion_or_full(
                                    &next, self,
                                )?;
                            } else {
                                crate::validation::check_incremental_or_full(&next, self)?;
                            }
                        }
                        *self = next;
                        return Ok(transition);
                    }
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
                    let e156_improvements_before = players[player].improvements.len();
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
                        card_stacks: Some(&next.public.card_stacks),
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
                        worker_is_last: false,
                        d074_wood_paid: next.public.players[player]
                            .special_ops
                            .d074_wood_paid_this_turn,
                        d074_qualifying: next.public.players[player]
                            .special_ops
                            .d074_qualifying_this_turn,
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
                    // E156 粘土坑所有者: report major improvements that
                    // handler effects built during this resumed clay-construction
                    // After phase (e.g. E027's free build) before any second
                    // pause is committed, exactly once. Builds made before a
                    // pause in the fresh pass are already in the snapshot.
                    crate::card_events::trigger_claypit_owner_for_new_improvements(
                        player,
                        &mut players,
                        e156_improvements_before,
                    )?;
                    let e156_interrupt_before = players[player].improvements.len();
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
                            resume.optional_tail_next,
                            resume.optional_tail_eligible.clone(),
                        );
                    }
                    // The After phase's context is dead by now, so its borrow of
                    // `players` has ended and in-scan builds were reported to
                    // E156 exactly once. Re-create the context for the Interrupt
                    // phase instead of reusing the After one (the two borrows of
                    // `players` must not overlap).
                    let mut ctx = crate::card_events::DispatchContext {
                        card_set: &card_set,
                        player: &mut players[player],
                        card_accumulations: &mut next.public.card_accumulations,
                        cards: &mut cards,
                        card_stacks: Some(&next.public.card_stacks),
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
                    // E156 粘土坑所有者: report major improvements that
                    // handler effects built during this resumed
                    // clay-construction Interrupt phase. The snapshot excludes
                    // everything already reported above.
                    crate::card_events::trigger_claypit_owner_for_new_improvements(
                        player,
                        &mut players,
                        e156_interrupt_before,
                    )?;
                    if let Transition::Paused(p) = transition {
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
                            resume.optional_tail_next,
                            resume.optional_tail_eligible.clone(),
                        );
                    }
                    // C146, C153 and D161 owner choices are offered at the end of
                    // the actor's scans. The answered-owner state travels in
                    // the pending context, so the current choice is suppressed
                    // without hiding an independent sibling choice.
                    let owner_choice =
                        crate::card_events::dispatch_other_player_renovation_owner_choice(
                            &card_set,
                            player,
                            &completion.previous_player,
                            &cards,
                            &mut players,
                            &mut next.public.card_storage,
                            &mut event_budget,
                            true,
                            &owner_choice_suppressed,
                            Some(&completion.action),
                        )?;
                    if let Transition::Paused(p) = owner_choice {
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
                            resume.optional_tail_next,
                            resume.optional_tail_eligible.clone(),
                        );
                    }
                }
                crate::pending::ChainStep::AfterWorker => {
                    let placement = completion.placement.as_ref();
                    // The resume commits a first-segment placement before this
                    // scan. Keep the same transient owner history if a legacy
                    // saved continuation still has an unapplied placement.
                    let owner_history_available =
                        crate::card_events::set_e131_owner_history_snapshot(
                            &mut all_players,
                            &next.public.used_by_player,
                            Some(&next.public.round_placement_history),
                            player,
                            (!resume.space_applied).then_some(completion.action.space),
                            placement.map_or(0, |placement| placement.ordinal),
                        );
                    let mut ctx = crate::card_events::DispatchContext {
                        card_set: &card_set,
                        player: &mut players[player],
                        card_accumulations: &mut next.public.card_accumulations,
                        cards: &mut cards,
                        card_stacks: Some(&next.public.card_stacks),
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
                            | Space::ResourceMarket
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
                        worker_is_last: owner_history_available
                            && placement.is_some_and(|p| {
                                next.public
                                    .work_quota
                                    .get(player)
                                    .is_some_and(|quota| p.ordinal == *quota)
                            }),
                        d074_wood_paid: next.public.players[player]
                            .special_ops
                            .d074_wood_paid_this_turn,
                        d074_qualifying: next.public.players[player]
                            .special_ops
                            .d074_qualifying_this_turn,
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
                            resume.optional_tail_next,
                            resume.optional_tail_eligible.clone(),
                        );
                    }
                    // A pause in the actor's After phase stopped the original
                    // dispatcher before the all-owner scan. Run that exact
                    // tail once when After finishes, never again on a resumed
                    // Interrupt. Earlier-step continuations use their existing
                    // path; this repair is for an actual AfterWorker pause.
                    if is_paused_step && resume.phase == crate::card_events::TriggerPhase::After {
                        crate::card_events::dispatch_after_worker_cross_player_tail(
                            &card_set,
                            player,
                            completion.action.space,
                            &mut players,
                            &mut event_budget,
                            &mut card_uses,
                            &card_use_limits,
                            &trigger,
                            placement.map(|p| &p.accumulations),
                            placement.map(|p| &p.animal_accumulations),
                            true,
                            round,
                            &mut next.public.card_accumulations,
                            &mut card_uses_game,
                            &mut next.public.card_stacks,
                        )?;
                    }
                    let mut ctx = crate::card_events::DispatchContext {
                        card_set: &card_set,
                        player: &mut players[player],
                        card_accumulations: &mut next.public.card_accumulations,
                        cards: &mut cards,
                        card_stacks: Some(&next.public.card_stacks),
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
                            resume.optional_tail_next,
                            resume.optional_tail_eligible.clone(),
                        );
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
        crate::a144_milestone::settle(&mut next, &crate::a144_milestone::snapshot(self));
        crate::card_events::settle_family_growth(
            &mut next,
            player,
            self.public.players[player].family,
        )?;

        // Canonical after-worker optional tail (E148, A142, C152, A150,
        // E095, A159, A156, A154, A158, C167, D149): continue from the
        // cursor stamped
        // when the previous offer opened, re-evaluating each scan against
        // the current state. This replaces the per-card re-offers that used
        // to live further down this tail (only E148/Cord Maker/Miller were
        // re-offered there; C152/A159/A156/A154 were silently dropped once
        // any earlier pause opened). Runs before the FinishPlacement offers
        // and regardless of `resume.step`, so an older FinishPlacement-step
        // pause cannot swallow the remaining scans. `miller_resumed` keeps
        // the legacy Miller guard for saves paused before the cursor
        // existed (a Miller pause that already charged WorkerPlaced).
        let miller_resumed = resume.step == crate::pending::ChainStep::AfterWorker
            && resume.phase == crate::card_events::TriggerPhase::Interrupt
            && resume.after.card_index == next.public.players[player].played_cards.len()
            && next.public.card_uses.contains_key("E095:WorkerPlaced");
        let optional_tail_cursor = crate::pending::OPTIONAL_TAIL_DONE;
        if next.pending.is_none() {
            if let Some((offer, next_cursor, tail_eligible)) =
                crate::card_events::dispatch_optional_tail_from(
                    &next.card_set,
                    player,
                    space,
                    &mut next.public.players,
                    &mut next.cards,
                    &mut next.event_budget,
                    &mut next.public.card_uses,
                    &next.card_use_limits,
                    next.public.round,
                    &next.public.used,
                    completion.placement.as_ref().map(|p| &p.accumulations),
                    resume.optional_tail_next,
                    resume.optional_tail_eligible.clone(),
                    miller_resumed,
                )?
            {
                return self.commit_second_pause(
                    next,
                    &offer,
                    player,
                    crate::pending::ChainStep::AfterWorker,
                    &completion,
                    next_cursor,
                    Some(tail_eligible),
                );
            }
        }

        // B092 belongs after the same actor/optional-tail scan as the
        // uninterrupted path. The original Sheep Market placement was
        // already recorded above, before this and any later resume segment.
        // Match its pre-commit index so a FinishPlacement pause cannot grow
        // the same worker twice, even if a prior worker was retrieved home.
        if space == Space::SheepMarket && next.pending.is_none() {
            let sequence = if relocated {
                Some(next.public.round_placement_history.records.len())
            } else {
                next.public
                    .round_placement_history
                    .records
                    .iter()
                    .rev()
                    .find(|record| record.player == player && record.space == space)
                    .map(|record| usize::from(record.turn_seq))
            };
            if let (Some(sequence), Some(placement)) = (sequence, completion.placement.as_ref()) {
                next.apply_b092_sheep_market_growth(player, space, placement.ordinal, sequence)?;
            }
        }

        let e082_resumed = resume.step == crate::pending::ChainStep::AfterWorker
            && resume.after.card_index == usize::MAX;
        if resume.step != crate::pending::ChainStep::FinishPlacement && next.pending.is_none() {
            // E082 不当利得: when an earlier AfterWorker choice paused the
            // Day Laborer action, offer the owner's building-resource exchange
            // after that choice resolves. Resolving E082 itself resumes with
            // the sentinel cursor, so this guard skips only the second offer
            // while the remaining FinishPlacement tail still runs.
            if !e082_resumed {
                if let Some(offer) = next.e082_post_day_laborer_offer(player, space) {
                    return self.commit_second_pause(
                        next,
                        &offer,
                        player,
                        crate::pending::ChainStep::AfterWorker,
                        &completion,
                        optional_tail_cursor,
                        resume.optional_tail_eligible.clone(),
                    );
                }
            }
            // E148 / Cord Maker / Miller used to be re-offered here; they are
            // now indices 0/1/4 of the canonical optional tail above, which
            // runs before this FinishPlacement block and stamps the cursor
            // on every open, so they can neither be lost nor re-offered.
            if let Some(offer) = crate::card_events::wares_salesman_work_offer(
                &next.card_set,
                &next.public.players,
                player,
                &completion.previous_player,
                &completion.action,
            ) {
                return self.commit_second_pause(
                    next,
                    &offer,
                    player,
                    crate::pending::ChainStep::FinishPlacement,
                    &completion,
                    optional_tail_cursor,
                    resume.optional_tail_eligible.clone(),
                );
            }
            // A092 養父母: a child offer granted by the placement (for example
            // A093's accepted family growth) can create a newborn after an
            // earlier pause. Re-offer on the resumed tail with the same
            // pre-placement snapshot so the newborn can still act this round.
            if let Some(offer) = next.a092_adopt_newborn_offer(player, &completion.previous_player)
            {
                return self.commit_second_pause(
                    next,
                    &offer,
                    player,
                    crate::pending::ChainStep::FinishPlacement,
                    &completion,
                    optional_tail_cursor,
                    resume.optional_tail_eligible.clone(),
                );
            }
            // E053 ボアスピア: the conversion offer rides the same
            // FinishPlacement tail as the wares salesman offer above, so an
            // action that paused at an earlier chain step still offers the
            // optional conversion of the boars gained by this action.
            if let Some(offer) = next.e053_boar_spear_offer(player) {
                return self.commit_second_pause(
                    next,
                    &offer,
                    player,
                    crate::pending::ChainStep::FinishPlacement,
                    &completion,
                    optional_tail_cursor,
                    resume.optional_tail_eligible.clone(),
                );
            }
            // E103 Wolf: the top-good take rides the same FinishPlacement
            // tail as the E053 offer above, so an action that paused at an
            // earlier chain step still offers the take for a good gained by
            // this action. The pre-action snapshot is the completion's
            // previous player state.
            if let Some(offer) = crate::cards::per_card_generated::e103::wolf_offer(
                &next.public.players[player],
                &completion.previous_player,
                &next.public.card_stacks,
            ) {
                return self.commit_second_pause(
                    next,
                    &offer,
                    player,
                    crate::pending::ChainStep::FinishPlacement,
                    &completion,
                    optional_tail_cursor,
                    resume.optional_tail_eligible.clone(),
                );
            }
        }

        // B085 作手 (Farm Hand): the centre-stable offer is the last
        // FinishPlacement offer, so an earlier offer (for example D093) can
        // resolve first and still reach it on the resumed tail. The marker
        // records that this action already presented the offer, so resolving
        // B085 itself (accept or decline) cannot reopen it.
        if next.pending.is_none() {
            let b085_marker = format!("B085:center_stable_offer:{player}");
            if !next.public.card_uses.contains_key(&b085_marker) {
                if let Some(offer) = next.b085_center_stable_offer(player, &completion.action) {
                    next.public.card_uses.insert(b085_marker, 1);
                    return self.commit_second_pause(
                        next,
                        &offer,
                        player,
                        crate::pending::ChainStep::FinishPlacement,
                        &completion,
                        optional_tail_cursor,
                        resume.optional_tail_eligible.clone(),
                    );
                }
            }
        }

        // C080 may have become eligible only after an earlier field choice
        // (e.g. B091 Day Laborer) resolved. Keep the previously supported
        // higher-priority FinishPlacement choices ahead of it. The
        // FinishPlacement guard prevents a declined/accepted purchase from
        // reopening on its own second resume.
        if resume.step != crate::pending::ChainStep::FinishPlacement
            && next.pending.is_none()
            && (will_harvest || next.stock_protector_offer(player, space, true).is_none())
            && if relocated {
                completion.placement.as_ref().is_some_and(|placement| {
                    next.full_peasant_offer_for_ordinal(player, space, placement.ordinal)
                        .is_none()
                })
            } else {
                next.full_peasant_offer(player, space).is_none()
            }
            && next.junior_artist_offer(player, space).is_none()
        {
            use crate::cards::per_card_generated::c080;
            if let Some(offer) =
                c080::plow_purchase_offer(&next.public.players[player], &completion.previous_player)
            {
                return self.commit_second_pause(
                    next,
                    &offer,
                    player,
                    crate::pending::ChainStep::FinishPlacement,
                    &completion,
                    optional_tail_cursor,
                    resume.optional_tail_eligible.clone(),
                );
            }
        }

        if !relocated
            && stop_before_harvest.is_none()
            && resume.step != crate::pending::ChainStep::FinishPlacement
            && !will_harvest
            && next.pending.is_none()
        {
            if let Some(offer) = next.stock_protector_offer(player, space, true) {
                return self.commit_second_pause(
                    next,
                    &offer,
                    player,
                    crate::pending::ChainStep::FinishPlacement,
                    &completion,
                    optional_tail_cursor,
                    resume.optional_tail_eligible.clone(),
                );
            }
        }
        // Other-player action-space reactions (e.g. E160 Kelp Gatherer) run
        // once all post-work pauses finish, matching apply_post_work_card_effects.
        // Non-relocated resumes already committed workers_placed[player] above, so
        // subtract 1 to preserve the placement's 0-based turn index and action_uid.
        if next.pending.is_none() {
            let reaction_turn_index = if relocated {
                next.public.workers_placed[player]
            } else {
                next.public.workers_placed[player].saturating_sub(1)
            };
            next.apply_post_worker_space_reactions_at(
                player,
                &completion.action,
                &completion.previous_player,
                reaction_turn_index,
            );
        }

        // A moved worker belongs to the suspended home queue. Only that
        // queue may advance the round once the work chain is exhausted.
        if relocated {
            *self = next;
            return Ok(Transition::Completed);
        }

        if let Some(expected_space) = stop_before_harvest {
            if !will_harvest || space != expected_space {
                return Err("expected the specified final worker before harvest".into());
            }
            *self = next;
            return Ok(Transition::Completed);
        }

        if keep_fencing_actor {
            if will_harvest || next.pending.is_some() {
                return Err("cannot continue this fencing turn".into());
            }
            next.public.active_player = player;
            next.free_actions_this_turn = 0;
            next.card_uses_turn.clear();
            next.public.players[player]
                .special_ops
                .c053_cooking_goods_this_turn = 0;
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
            preview.project_prepared_harvest_feeding(feeding)?;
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
        if orig_space_applied {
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
    #[allow(clippy::too_many_arguments)]
    fn commit_second_pause(
        &mut self,
        mut next: Game,
        p: &crate::pending::PendingDecision,
        player: usize,
        step: crate::pending::ChainStep,
        completion: &crate::pending::WorkCompletion,
        optional_tail_next: u8,
        optional_tail_eligible: Option<crate::pending::OptionalTailEligibility>,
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
        crate::a144_milestone::settle(&mut next, &crate::a144_milestone::snapshot(self));
        let logged_before = next.state_hash();
        // Match commit_pause_decision: the resume contract re-derives trigger
        // order, so the bypass marker does not survive this boundary.
        let mut p = p.clone();
        crate::cards::per_card_generated::d151::populate_targets(&next, &mut p);
        if let Some(context) = p.context.as_object_mut() {
            context.remove(crate::card_events::BYPASSED_TRIGGER_ORDER);
        }
        // Assign the decision id exactly once here: the manual offer sites
        // used to pre-stamp it, and the pauses bubbling up from the phase
        // scan carry no id at all. Single-stamping keeps every second pause
        // unique without double-bumping the counter.
        let fresh_id = next.next_decision_id;
        next.next_decision_id = fresh_id.checked_add(1).ok_or("decision ID overflow")?;
        let new_resume = crate::pending::PostWorkResume {
            step,
            phase,
            after: after_pos,
            space_applied: true,
            optional_tail_next,
            optional_tail_eligible,
        };
        let continuation = crate::pending::Continuation::PostWork {
            player,
            resume: new_resume,
            completion: Box::new(completion.clone()),
        };
        let new_pending = crate::pending::PendingDecision {
            id: fresh_id,
            // A cross-player choice can belong to another seat. The worker
            // stays in Continuation::PostWork and still finishes this action.
            player: if p.wares_salesman_options().is_some()
                || p.is_optional_tail_offer()
                || p.is_cord_maker_offer()
                || matches!(
                    &p.kind,
                    crate::pending::PendingKind::PlaceTriggeredReservedStable { .. }
                )
                // C146 工房の助手: the pair claim belongs to the card owner
                // (another seat), not to the renovating actor. Without this
                // preservation the manual re-offer in `resume_post_work`
                // (scan-pause path) would stamp the actor as decider and
                // the claim could never move a pair out of the owner's
                // storage.
                || p.is_c146_claim_offer()
                || p.c153_pattern_maker_offer().is_some()
                || p.d161_cabbage_buyer_offer().is_some()
                || matches!(&p.kind, crate::pending::PendingKind::BakeBread { source_card, .. } if source_card == "E095")
            {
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
}

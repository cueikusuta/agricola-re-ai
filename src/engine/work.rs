//! Worker-space execution, round-space delivery, and cost-substitution work flow.
//! Split from `src/engine.rs` with no behavior changes.

use super::*;

// Keep the existing sparse save format. A legacy bonus is an offer only.
const OFFER: u8 = 1;
const DECLARED: u8 = 2;
const MARKET_FIRST: u8 = 3;
const OTHER_FIRST: u8 = 4;
const MARKET_REQUIRED: u8 = 5;

// D024 simultaneous-pair stages (the `Player::special_ops` extension slot
// `simultaneous_placement_stage`). The numeric values mirror the B024
// offer/declaration encoding above but live apart from it, so the two pair
// constraints (B024's livestock-market requirement, D024's same-space
// re-entry) never overwrite each other when one seat holds both cards.
const SIMULTANEOUS_OFFER: u8 = 1;
const SIMULTANEOUS_DECLARED: u8 = 2;
const SIMULTANEOUS_FIRST_PLACED: u8 = 3;
const SIMULTANEOUS_SECOND: u8 = 4;

fn livestock_market(space: Space) -> bool {
    matches!(
        space,
        Space::SheepMarket | Space::PigMarket | Space::CattleMarket
    )
}

impl Game {
    /// D025 魔女の踊り場 may be returned as a no-effect Fireplace when
    /// building a Cooking Hearth. Remove it from the played area and its
    /// virtual card field, and park the physical card in the undealt zone.
    fn take_d025_for_exchange(
        &mut self,
        player: usize,
        improvement: Improvement,
        mode: PurchaseMode,
    ) -> Result<()> {
        if !matches!(mode, PurchaseMode::ExchangeD025) {
            return Ok(());
        }
        if !matches!(improvement, Improvement::Hearth4 | Improvement::Hearth5) {
            return Err("D025 can only be exchanged for a Cooking Hearth".into());
        }
        let p = self
            .public
            .players
            .get_mut(player)
            .ok_or_else(|| format!("invalid player id {player}"))?;
        let index = p
            .played_cards
            .iter()
            .position(|id| id == "D025")
            .ok_or("D025 is not in play")?;
        p.played_cards.remove(index);
        p.card_fields.retain(|field| field.spec.card_id != "D025");
        self.cards.undealt.push("D025".to_owned());
        Ok(())
    }
    /// Resolve one already-removed reservation. The caller snapshots the game,
    /// so a rejected choice rolls back the removal and any resource changes.
    /// Card-stacking vocabulary: create the on-play token stacks a played
    /// card declares (`CardEffect::CardStackLoad`). Called from every play
    /// executor arm once the card sits in the played zone, so the full game
    /// state — including the registry keyed by (player, card_id) — is
    /// available. Stacks are created non-empty: the effect always lists its
    /// tokens, and an empty declaration would register an entry the state
    /// validator rejects. Replaying a play reconstructs the identical stack.
    /// `pub(crate)`: the "Major or Minor Improvement" pending-resume play path
    /// (`model.rs::apply_pending_resolution`) is a play executor arm too.
    pub(crate) fn load_played_card_stacks(&mut self, player: usize, card_id: &str) {
        if !self.card_set.enabled() {
            return;
        }
        let Some(card) = self.card_set.definition(card_id) else {
            return;
        };
        for effect in &card.effects {
            if let crate::cards::CardEffect::CardStackLoad { tokens }
            | crate::cards::CardEffect::CardStackLoadMultiset { tokens } = effect
            {
                if tokens.is_empty() {
                    continue;
                }
                let key = CardStackKey {
                    player,
                    card_id: card_id.to_string(),
                };
                // C081 資源拠点 loads an unordered multiset (counts per kind);
                // the LIFO sibling keeps its bottom-to-top order.
                let stack = match effect {
                    crate::cards::CardEffect::CardStackLoadMultiset { .. } => {
                        let mut counts = std::collections::BTreeMap::new();
                        for token in tokens {
                            *counts.entry(token.clone()).or_insert(0) += 1;
                        }
                        CardStack::new_multiset(counts)
                    }
                    _ => CardStack::new_stack(tokens.clone()),
                };
                self.public.card_stacks.insert(key, stack);
            }
        }
    }
    pub(crate) fn execute_round_space_delivery(
        &mut self,
        player: usize,
        delivery: crate::model::RoundSpaceDelivery,
        detail: Option<&Detail>,
    ) -> Result<()> {
        use crate::model::{RoundSpaceAction, RoundSpaceGrantedAction, RoundSpacePayload};
        let prepaid_payload =
            delivery.action.is_some() && matches!(delivery.card_id.as_str(), "B093" | "B096");
        let action = delivery.action.ok_or("reservation has no action")?;
        if delivery.card_id == "E096" {
            // The printed offer is for E096 itself, never a generic free
            // occupation from the owner's hand. Enforce this in the engine
            // as well as the Web presenter, including forged replay answers.
            if self.public.round != 1
                || self.public.workers_placed.iter().any(|&n| n != 0)
                || !self.cards.hands[player].iter().any(|id| id == "E096")
                || !matches!(&delivery.payload, RoundSpacePayload::Marker)
                || !matches!(&action, RoundSpaceAction::ChooseAction { options }
                    if options.as_slice() == [RoundSpaceGrantedAction::FreeOccupation])
                || detail.is_some_and(|detail| {
                    !matches!(detail, Detail::PlayOccupation { card_id } if card_id == "E096")
                })
            {
                return Err("E096 only offers its own free occupation at round-one work start".into());
            }
        }
        if let RoundSpaceAction::BuildRoom {
            required_house: Some(house),
        } = &action
        {
            if self.public.players[player].house != *house {
                return if detail.is_none() {
                    Ok(())
                } else {
                    Err("reservation condition not met".into())
                };
            }
        }
        if !matches!(&action, RoundSpaceAction::BuyPayload { .. }) && !prepaid_payload {
            match delivery.payload {
                RoundSpacePayload::Good { good, amount } => {
                    let supply = &mut self.public.players[player].supply;
                    let total = supply
                        .get(good)
                        .checked_add(amount)
                        .ok_or("resource overflow")?;
                    supply.set(good, total);
                    if good == Good::Grain {
                        crate::card_events::settle_grain_receipt(
                            &mut self.public.players[player],
                            &mut self.public.card_accumulations,
                            &mut self.public.card_uses_game,
                            self.public.round,
                            amount,
                            crate::trigger_phase::GainSource::Other,
                        )?;
                    }
                }
                RoundSpacePayload::Animal { animal, amount } => {
                    let plan = crate::card_events::auto_animal_plan(
                        &self.public.players[player],
                        animal,
                        amount,
                    );
                    place_animals(
                        &mut self.public.players[player],
                        &plan,
                        amount,
                        &self.card_set.definitions,
                    )?;
                }
                _ => {}
            }
        }
        let Some(detail) = detail else { return Ok(()) };
        if delivery.card_id == "B097" {
            if self.public.players[player].house != crate::model::House::Stone {
                return Err("B097 offer requires a stone house".into());
            }
            if matches!(detail, Detail::PlayOccupation { .. })
                && self.public.players[player].supply.food < 1
            {
                return Err("B097 occupation requires 1 food".into());
            }
        }
        if delivery.card_id == "E152" {
            // Pending resolution is transactional: a rejected minor also
            // rolls back the deposit and leaves the reservation available.
            crate::cards::per_card_generated::e152::deposit(self, player)?;
        }
        match (&action, detail) {
            (RoundSpaceAction::BuildStable, Detail::Build { rooms, stables })
                if rooms.is_empty() && stables.len() == 1 =>
            {
                build_stable_with_wood(&mut self.public.players[player], stables[0], 0)
            }
            (RoundSpaceAction::BuildRoom { .. }, Detail::Build { rooms, stables })
                if rooms.len() == 1 && stables.is_empty() =>
            {
                let p = &mut self.public.players[player];
                let i = rooms[0];
                if i >= FARM_CELLS
                    || !matches!(p.farm[i].tile, Tile::Empty)
                    || p.farm[i].stable
                    || !neighbors(i)
                        .iter()
                        .any(|&j| matches!(p.farm[j].tile, Tile::Room))
                {
                    return Err("room location illegal".into());
                }
                p.farm[i].tile = Tile::Room;
                Ok(())
            }
            (RoundSpaceAction::Plow { food_cost }, Detail::Plow { cell }) => {
                let p = &mut self.public.players[player];
                p.supply.pay(Good::Food, *food_cost)?;
                plow(p, *cell)
            }
            // `Some(Detail::None)` confirms the purchase; omitting the detail
            // above already returned the deterministic decline.
            (RoundSpaceAction::BuyPayload { food_cost }, Detail::None) => {
                let p = &mut self.public.players[player];
                p.supply.pay(Good::Food, *food_cost)?;
                match delivery.payload {
                    RoundSpacePayload::Good { good, amount } => {
                        let total = p
                            .supply
                            .get(good)
                            .checked_add(amount)
                            .ok_or("resource overflow")?;
                        p.supply.set(good, total);
                        if good == Good::Grain {
                            crate::card_events::settle_grain_receipt(
                                p,
                                &mut self.public.card_accumulations,
                                &mut self.public.card_uses_game,
                                self.public.round,
                                amount,
                                crate::trigger_phase::GainSource::Other,
                            )?;
                        }
                        Ok(())
                    }
                    _ => Err("paid round-space purchase requires a good payload".into()),
                }
            }
            (RoundSpaceAction::ChooseAction { options }, detail) => {
                let effective_detail = match detail {
                    Detail::WithCostSubstitution { detail: inner, .. } => {
                        if matches!(inner.as_ref(), Detail::WithCostSubstitution { .. }) {
                            return Err("nested cost substitution details are not allowed".into());
                        }
                        inner.as_ref()
                    }
                    other => other,
                };
                let (required, space) = match effective_detail {
                    Detail::Sow { bake: 0, .. } => {
                        (RoundSpaceGrantedAction::Sow, Space::GrainUtilization)
                    }
                    Detail::SowDetailed { baking, .. } if baking.is_empty() => {
                        (RoundSpaceGrantedAction::Sow, Space::GrainUtilization)
                    }
                    Detail::Fence { .. } | Detail::FenceDetailed { .. } => {
                        (RoundSpaceGrantedAction::Fence, Space::Fencing)
                    }
                    Detail::PlayMinor { card_id }
                        if delivery.card_id != "E152"
                            && options.contains(&RoundSpaceGrantedAction::MinorImprovement) =>
                    {
                        self.check_night_loot_prereqs(card_id)?;
                        self.pay_for_card_play(
                            player,
                            card_id,
                            crate::cards::CardKind::MinorImprovement,
                            0,
                            None,
                        )?;
                        let mut ctx = CardMoveCtx {
                            cards: &mut self.cards,
                            players: &mut self.public.players,
                            improvement_market: &mut self.public.improvement_market,
                        };
                        play_from_hand_in_round(&mut ctx, player, card_id, self.public.round)?;
                        self.load_played_card_stacks(player, card_id);
                        dispatch_play_with_accumulations_and_space(
                            &self.card_set,
                            player,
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
                                player,
                                card_id,
                                None,
                            ),
                            &mut self.event_budget,
                            &mut self.public.card_uses,
                            &self.card_use_limits,
                            &mut self.pending,
                            false, // is_improvement_action: Minor-only grant, not Major or Minor
                            None,
                            &self.public.accumulations,
                            &mut self.public.card_stacks,
                            &mut self.public.card_uses_game,
                        )?;
                        self.apply_night_loot_effects(player, card_id, None)?;
                        return Ok(());
                    }
                    Detail::PlayMinor { .. }
                    | Detail::PlayMinorRoundSpaceOrder { .. }
                    | Detail::PlayMinorChoice { .. }
                    | Detail::PlayMinorWithPlow { .. }
                    | Detail::PlayMinorWithRoundSpaces { .. }
                    | Detail::PlayMinorCostOption { .. } => (
                        RoundSpaceGrantedAction::MinorImprovement,
                        Space::MajorImprovement,
                    ),
                    Detail::PlayOccupationWithRoundSpaces { card_id, rounds }
                        if options.contains(&RoundSpaceGrantedAction::FreeOccupation) =>
                    {
                        let temporary = selected_round_space_card_set(
                            &self.card_set,
                            card_id,
                            self.public.round,
                            rounds,
                        )?;
                        let original = self.replace_card_set(temporary);
                        let nested = crate::model::RoundSpaceDelivery {
                            card_id: delivery.card_id.clone(),
                            payload: RoundSpacePayload::Marker,
                            action: Some(action.clone()),
                        };
                        let result = self.execute_round_space_delivery(
                            player,
                            nested,
                            Some(&Detail::PlayOccupation {
                                card_id: card_id.clone(),
                            }),
                        );
                        self.card_set = original;
                        return result;
                    }
                    Detail::PlayOccupationChoice { card_id, option }
                        if options.contains(&RoundSpaceGrantedAction::FreeOccupation) =>
                    {
                        if matches!(card_id.as_str(), "B113" | "B141" | "E125") {
                            return self.play_occupation_with_fee(
                                player,
                                card_id,
                                Some(*option),
                                0,
                                None,
                                None,
                            );
                        }
                        let card = self.card_set.definition(card_id).ok_or("unknown card")?;
                        let double_spec: Option<(u8, Vec<Good>)> =
                            card.effects.iter().find_map(|e| {
                                match e {
                                crate::cards::CardEffect::OnPlayDoubleChosenSupplyIfRoundAtMost {
                                    max_round,
                                    goods,
                                } => Some((*max_round, goods.clone())),
                                _ => None,
                            }
                            });
                        let (max_round, goods) =
                            double_spec.ok_or("card does not offer an occupation choice")?;
                        if *option >= goods.len() {
                            return Err("occupation choice index out of range".into());
                        }
                        self.pay_for_card_play(
                            player,
                            card_id,
                            crate::cards::CardKind::Occupation,
                            0,
                            None,
                        )?;
                        let mut ctx = CardMoveCtx {
                            cards: &mut self.cards,
                            players: &mut self.public.players,
                            improvement_market: &mut self.public.improvement_market,
                        };
                        play_from_hand_in_round(&mut ctx, player, card_id, self.public.round)?;
                        self.load_played_card_stacks(player, card_id);
                        // Free occupation plays register declared card action
                        // spaces exactly like the Lessons path does (C162 森林所有者).
                        self.register_card_action_spaces(player, card_id);
                        dispatch_play_with_accumulations(
                            &self.card_set,
                            player,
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
                                player,
                                card_id,
                                None,
                            ),
                            &mut self.event_budget,
                            &mut self.public.card_uses,
                            &self.card_use_limits,
                            &mut self.pending,
                            false,
                        )?;
                        if self.public.round <= max_round {
                            let good = goods[*option];
                            let cur = self.public.players[player].supply.get(good);
                            self.public.players[player].supply.gain(good, cur);
                        }
                        return Ok(());
                    }
                    Detail::PlayOccupation { card_id }
                        if options.contains(&RoundSpaceGrantedAction::FreeOccupation) =>
                    {
                        // E125 遅れてきた旅人 carries a mandatory on-play
                        // resource choice; the plain occupation detail cannot
                        // express it (see `play_occupation_with_fee_impl`).
                        if card_id == "E125" {
                            return Err(
                                "card requires a choice: use PlayOccupationChoice with the chosen option"
                                    .into(),
                            );
                        }
                        self.pay_for_card_play(
                            player,
                            card_id,
                            crate::cards::CardKind::Occupation,
                            if delivery.card_id == "B097" { 1 } else { 0 },
                            None,
                        )?;
                        let mut ctx = CardMoveCtx {
                            cards: &mut self.cards,
                            players: &mut self.public.players,
                            improvement_market: &mut self.public.improvement_market,
                        };
                        play_from_hand_in_round(&mut ctx, player, card_id, self.public.round)?;
                        self.load_played_card_stacks(player, card_id);
                        // Free occupation plays register declared card action
                        // spaces exactly like the Lessons path does (C162 森林所有者).
                        self.register_card_action_spaces(player, card_id);
                        dispatch_play_with_accumulations(
                            &self.card_set,
                            player,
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
                                player,
                                card_id,
                                None,
                            ),
                            &mut self.event_budget,
                            &mut self.public.card_uses,
                            &self.card_use_limits,
                            &mut self.pending,
                            false,
                        )?;
                        return Ok(());
                    }
                    Detail::BakeWithSources { baking }
                        if options.contains(&RoundSpaceGrantedAction::MinorImprovement) =>
                    {
                        self.apply_c140_typed_substitute_bake_bread(player, baking)?;
                        return Ok(());
                    }
                    Detail::SubstituteBakeBread
                        if options.contains(&RoundSpaceGrantedAction::MinorImprovement) =>
                    {
                        self.apply_c140_substitute_bake_bread(player)?;
                        return Ok(());
                    }
                    _ => return Err("detail does not match a granted action".into()),
                };
                if !options.contains(&required) {
                    return Err("action not granted by reservation".into());
                }
                self.execute_work_with_action_flag(
                    player,
                    &Action {
                        space,
                        detail: detail.clone(),
                    },
                    required != RoundSpaceGrantedAction::MinorImprovement,
                )?;
                if required == RoundSpaceGrantedAction::Sow {
                    self.dispatch_granted_sow_effects(player, detail)?;
                }
                Ok(())
            }
            _ => Err("detail does not match reservation".into()),
        }
    }

    fn dispatch_granted_sow_effects(&mut self, player: usize, detail: &Detail) -> Result<()> {
        // Rich-payload effects remain post-sow. A065's seed grant is applied
        // directly at the sow payment boundary in `execute_work_with_substitution`.
        let mut sow_cards = self.card_set.card_set().clone();
        for card in &mut sow_cards.definitions {
            card.effects.retain(|effect| {
                matches!(
                    effect,
                    crate::cards::CardEffect::AfterSowGainPerDistinctCrop { .. }
                    | crate::cards::CardEffect::AfterSowGainPerDistinctCropIncludingGrants { .. }
                )
            });
        }
        crate::card_events::dispatch_after_worker_with_accumulations(
            &sow_cards,
            player,
            Space::GrainUtilization,
            Some(detail.clone()),
            &mut self.cards,
            &mut self.public.players,
            &mut self.public.card_accumulations,
            &mut self.public.improvement_market,
            &mut self.delayed_well,
            self.public.round,
            self.public.start_player,
            &self.public.used,
            &mut self.public.accumulations,
            &self.public.animal_accumulations,
            &mut self.event_budget,
            &mut self.public.card_uses,
            &mut self.public.card_uses_game,
            &self.card_use_limits,
            &mut self.pending,
            false,
            &mut self.public.well_food_schedule,
        )?;
        Ok(())
    }

    /// D134 牡蠣食べ (Oyster Eater) consumes one pending skip when the owner
    /// would take their next work turn, then continues the clockwise search.
    /// The skipped person is not spent and remains available later this round.
    fn next_active_player_with_skips(&mut self, current: usize) -> usize {
        let n = self.public.players.len();
        let mut cursor = current;
        loop {
            let next = expected_active_player(
                cursor,
                &self.public.workers_placed,
                &self.public.work_quota,
            );
            if next >= n {
                return n;
            }
            let skips = &mut self.public.players[next]
                .special_ops
                .d134_skip_next_placements;
            if *skips > 0 {
                *skips -= 1;
                cursor = next;
                continue;
            }
            return next;
        }
    }

    pub(crate) fn next_worker_or_round(
        &mut self,
        feeding: Option<&[FeedingPlan]>,
        breeding: Option<&[BreedingPlan]>,
    ) -> Result<()> {
        let n = self.public.players.len();
        let current = self.public.active_player;
        let turn_state = &mut self.public.players[current].special_ops;
        turn_state.free_action_stables_this_turn = 0;
        let stage = self.lasso_stage(current);
        let repeat = matches!(stage, MARKET_FIRST | OTHER_FIRST)
            && self.public.workers_placed[current] < self.public.work_quota[current];
        if let Some(slot) = self.public.consecutive_bonus_remaining.get_mut(current) {
            *slot = if repeat && stage == OTHER_FIRST {
                MARKET_REQUIRED
            } else {
                0
            };
        }
        // D024: the first of the simultaneous pair (the 3rd person) was just
        // placed, so the same seat keeps the turn for the 4th person — no
        // other player is interleaved between the pair, which is how this
        // engine expresses the printed simultaneous placement.
        let simultaneous_stage = self.d024_stage(current);
        let simultaneous_repeat = simultaneous_stage == SIMULTANEOUS_FIRST_PLACED
            && self.public.workers_placed[current] < self.public.work_quota[current];
        self.public.players[current]
            .special_ops
            .simultaneous_placement_stage = if simultaneous_repeat {
            SIMULTANEOUS_SECOND
        } else {
            0
        };
        // A094 怠惰な種まき (Lazy Sowman): a declined unconditional Sow owes one
        // follow-up placement, which the printed 「すぐに」 makes the owner's
        // next turn — no other player is interleaved, the same shape B024's
        // consecutive placement uses. Opening the stage also lets that next
        // placement enter an occupied action space (`occupancy_ignore_allowed`).
        let a094_declined = self.a094_stage(current) == A094_STAGE_DECLINED;
        let a094_repeat =
            a094_declined && self.public.workers_placed[current] < self.public.work_quota[current];
        if a094_repeat {
            self.set_a094_stage(current, A094_STAGE_PLACING);
        } else if a094_declined {
            // Defensive: an owed placement with no person left cannot happen
            // (the decline required two unplaced persons), but a stale stage
            // must never leak into the next round's turns.
            self.set_a094_stage(current, A094_STAGE_IDLE);
        }
        // A094 starts a new turn even though the same seat acts again.
        if !repeat && !simultaneous_repeat {
            crate::cards::per_card_generated::d074::close_turn(&mut self.public);
        }
        if repeat || simultaneous_repeat || a094_repeat {
            self.free_actions_this_turn = 0;
            self.card_uses_turn.clear();
            self.public.players[current].cookery_lesson_turn =
                crate::model::CookeryLessonTurnActivity::default();
            self.public.players[current]
                .special_ops
                .c053_cooking_goods_this_turn = 0;
            return Ok(());
        }

        if let Some(extra_player) = self.immediate_extra_worker_player.take() {
            if extra_player < n
                && self.public.workers_placed[extra_player] < self.public.work_quota[extra_player]
            {
                self.public.active_player = extra_player;
                return Ok(());
            }
        }
        let next = self.next_active_player_with_skips(self.public.active_player);
        if next < n {
            self.public.active_player = next;
            self.free_actions_this_turn = 0;
            self.card_uses_turn.clear();
            // B029 料理教室: the next player's work turn begins here, so the
            // printed 「同じ手番中に」 pair can never span two turns.
            self.public.players[next].cookery_lesson_turn =
                crate::model::CookeryLessonTurnActivity::default();
            self.public.players[next]
                .special_ops
                .c053_cooking_goods_this_turn = 0;
            // B024 投げ縄: when the owner's work turn starts, grant a
            // consecutive-placement bonus if they hold the card, have at
            // least two unplaced workers, and a livestock market space is
            // available.
            self.grant_b024_consecutive_bonus(next);
            // D024 兄弟愛: at the owner's 3rd-person turn start, offer the
            // simultaneous 3rd+4th placement when they hold the card and
            // have exactly 4 family members with 2 workers remaining.
            self.grant_d024_simultaneous_offer(next);
            return Ok(());
        }
        self.prepare_pre_harvest()?;
        if HARVEST_ROUNDS.contains(&self.public.round) {
            self.harvest(
                feeding.ok_or("missing feeding decisions")?,
                breeding.ok_or("missing breeding decisions")?,
            )?;
            if self.pending.is_some() {
                return Ok(());
            }
        }
        // A029 ビールベンチ: a card-declared optional payment at the RoundEnd
        // stage pauses here (same early-return contract as the harvest pause
        // above); the caller surfaces the stored decision and the resolution
        // finishes the round tail via `finish_round_end_after_pause`.
        let round_end = self.run_post_harvest_round_end_stage()?;
        if matches!(round_end, crate::pending::Transition::Paused(_)) {
            return Ok(());
        }
        self.finish_round_end_after_pause()
    }

    fn lasso_stage(&self, player: usize) -> u8 {
        self.public
            .consecutive_bonus_remaining
            .get(player)
            .copied()
            .unwrap_or(0)
    }

    fn lasso_eligible(&self, player: usize) -> bool {
        let quota = self.public.work_quota[player];
        let remaining = quota.saturating_sub(self.public.workers_placed[player]);
        self.public.players[player]
            .played_cards
            .iter()
            .any(|id| id == "B024")
            && remaining >= 2
            && self
                .available_spaces_for_resume()
                .into_iter()
                .any(livestock_market)
    }

    // Only ordinary turn starts offer the choice. Placing without declaring
    // consumes the offer, including when the placement plays another card.
    pub(crate) fn grant_b024_consecutive_bonus(&mut self, player: usize) {
        if self.lasso_eligible(player) {
            let slots = &mut self.public.consecutive_bonus_remaining;
            if slots.len() <= player {
                slots.resize(player + 1, 0);
            }
            slots[player] = OFFER;
        }
    }

    pub(super) fn can_declare_lasso(&self, player: usize) -> bool {
        self.lasso_stage(player) == OFFER
            && self.current_action_window(player) == ActionWindow::OwnTurnBeforeWork
            && self.lasso_eligible(player)
    }

    pub(crate) fn lasso_declared(&self, player: usize) -> bool {
        self.lasso_stage(player) == DECLARED
    }

    pub(super) fn declare_lasso(&mut self, player: usize) -> Result<()> {
        if !self.can_declare_lasso(player) {
            return Err("B024 unavailable".into());
        }
        self.public.consecutive_bonus_remaining[player] = DECLARED;
        Ok(())
    }

    pub(super) fn record_lasso_first(&mut self, player: usize, space: Option<Space>) {
        if self.lasso_declared(player) {
            let stage = if space.is_some_and(livestock_market) {
                MARKET_FIRST
            } else {
                OTHER_FIRST
            };
            self.public.consecutive_bonus_remaining[player] = stage;
        }
    }

    pub(super) fn lasso_allows(&self, player: usize, space: Option<Space>) -> bool {
        self.lasso_stage(player) != MARKET_REQUIRED || space.is_some_and(livestock_market)
    }

    fn d024_stage(&self, player: usize) -> u8 {
        self.public.players[player]
            .special_ops
            .simultaneous_placement_stage
    }

    /// D024 兄弟愛 (Brotherly Love) eligibility, checked at the owner's
    /// 3rd-person turn start: the card is in the played area, the owner
    /// has exactly 4 family members (the printed 「ちょうど人物4人」 —
    /// inactive at 2, 3, or 5), 2 of them are already placed this round,
    /// and exactly those 2 remain in the round quota. Playing D024 is an
    /// ordinary turn and never creates this offer by itself.
    fn d024_eligible(&self, player: usize) -> bool {
        let remaining =
            self.public.work_quota[player].saturating_sub(self.public.workers_placed[player]);
        self.public.players[player]
            .played_cards
            .iter()
            .any(|id| id == "D024")
            && self.public.players[player].family == 4
            && self.public.workers_placed[player] == 2
            && remaining == 2
    }

    pub(crate) fn grant_d024_simultaneous_offer(&mut self, player: usize) {
        if self.d024_eligible(player) {
            self.public.players[player]
                .special_ops
                .simultaneous_placement_stage = SIMULTANEOUS_OFFER;
        }
    }

    /// D053 Tea House (Issue #3460): the owner may skip placing their
    /// second person of the round to gain 1 food; the skipped person
    /// stays unplaced and is placed on a later turn in the same round
    /// (official appendix p.5 "Skipping" reading in
    /// docs/rule-decisions.md). Offered only at an ordinary
    /// OwnTurnBeforeWork turn start with exactly one worker placed, the
    /// once-per-round cap unused, and another player still holding an
    /// unplaced person so the turn genuinely passes. Declaring records
    /// the cap in public.card_uses (cleared at round start) and passes
    /// the turn via the next_worker_or_round tail - which runs the
    /// post-placement turn-start grants (B024/D024) for the next seat.
    fn d053_skip_eligible(&self, player: usize) -> bool {
        let n = self.public.players.len();
        self.public.players[player]
            .played_cards
            .iter()
            .any(|id| id == "D053")
            && self.public.workers_placed[player] == 1
            && self.public.work_quota[player] > 1
            && !self.public.card_uses.contains_key("D053")
            && (0..n).any(|seat| {
                seat != player && self.public.workers_placed[seat] < self.public.work_quota[seat]
            })
    }

    pub(crate) fn can_declare_d053(&self, player: usize) -> bool {
        self.current_action_window(player) == ActionWindow::OwnTurnBeforeWork
            && self.d053_skip_eligible(player)
    }

    pub(super) fn declare_d053(&mut self, player: usize) -> Result<()> {
        if !self.can_declare_d053(player) {
            return Err("D053 skip unavailable".into());
        }
        self.public.card_uses.insert("D053".to_owned(), 1);
        self.public.players[player]
            .supply
            .gain(crate::model::Good::Food, 1);
        self.next_worker_or_round(None, None)
    }

    /// E062 発酵生地 (Sour Dough): once per round, before placing a person,
    /// when every player still holds at least one unplaced person, the owner
    /// may skip the placement without consuming a person and take a Bake
    /// Bread action instead. Wired by played-card id (D053 pattern).
    fn e062_eligible(&self, player: usize) -> bool {
        self.public.players[player]
            .played_cards
            .iter()
            .any(|id| id == "E062")
            && !self.public.card_uses.contains_key("E062")
            && (0..self.public.players.len())
                .all(|seat| self.public.workers_placed[seat] < self.public.work_quota[seat])
            && crate::engine::can_bake_registered(&self.card_set, &self.public.players[player])
    }

    pub(crate) fn can_declare_e062(&self, player: usize) -> bool {
        self.current_action_window(player) == ActionWindow::OwnTurnBeforeWork
            && self.e062_eligible(player)
    }

    pub(super) fn declare_e062(&mut self, player: usize) -> Result<()> {
        if !self.can_declare_e062(player) {
            return Err("E062 skip unavailable".into());
        }
        self.public.card_uses.insert("E062".to_owned(), 1);
        crate::engine::bake_registered_max(&self.card_set, &mut self.public.players[player])?;
        self.next_worker_or_round(None, None)
    }

    /// Explicit E062 bake allocation, using the existing canonical granted
    /// Bake Bread pipeline rather than spending all of the owner's grain.
    /// The legacy Simple action remains a deterministic headless choice.
    pub(super) fn declare_e062_with_baking(
        &mut self,
        player: usize,
        baking: &[crate::baking_capability::BakingSourceAllocation],
    ) -> Result<()> {
        if !self.can_declare_e062(player) || baking.is_empty() {
            return Err("E062 skip or bake allocation unavailable".into());
        }
        self.execute_granted_action(
            player,
            crate::turn_flow_ops::GrantedActionKind::BakeBread,
            Some(&Detail::BakeWithSources {
                baking: baking.to_vec(),
            }),
            None,
            None,
        )?;
        self.public.card_uses.insert("E062".to_owned(), 1);
        self.next_worker_or_round(None, None)
    }

    /// E093 牽引役 (Motivator): on the owner's first work turn of each round,
    /// when every farmyard space is used and a person token is still in the
    /// general supply, the owner may place one person from supply that round
    /// (paraphrase of the ledger row E093 `card_text`; the in-repo ruling is
    /// `docs/rule-decisions.md` 2026-12-24).
    ///
    /// The person is not a family member: `docs/rule-decisions.md`
    /// (2026-12-24) records that it acts for that round only and goes back to
    /// the supply in the returning-home phase. The engine therefore expresses
    /// it as ONE extra placement in this round's quota — `work_quota[player]
    /// += 1` plus a `PublicState::temporary_workers` entry with
    /// `TemporaryWorkerReturnPolicy::ReturnToSupply` — and not as family
    /// growth: `Player::family`, harvest feeding and family-size scoring stay
    /// untouched, and the round boundary rebuilds the quota from `family` and
    /// clears the temporary ledger, which is exactly the printed return to
    /// supply. `validate_player_state_with_granted_persons` is the invariant
    /// side of the same rule (`work_quota ≤ family + granted persons`).
    ///
    /// Timing: [`Game::start_round`] evaluates the condition for every seat
    /// when the round opens. That is the start player's first turn exactly,
    /// and for the other seats it is still before their first turn of the
    /// round — a seat cannot change its own farmyard before that turn (its
    /// first farmyard write IS that turn), and the harvest that decides
    /// unused spaces already settled at the round boundary. Evaluating once
    /// per round also keeps the quota stable inside the round, so the
    /// incremental validator's `work_quota` freeze stays intact.
    pub(crate) fn grant_e093_extra_person(&mut self, player: usize) {
        use crate::worker_placement_ops::{
            grant_temporary_worker_to_seat, TemporaryWorkerReturnPolicy,
        };
        // E093 needs a person that is still in the supply: with all five
        // person tokens in the family nothing is left to place.
        let eligible = self.public.players.get(player).is_some_and(|owner| {
            owner.played_cards.iter().any(|id| id == "E093")
                && owner.family < crate::worker_placement_t3_ops::MAX_FAMILY_MEMBERS
                && crate::worker_placement_t3_ops::e093_has_no_unused_farm_spaces(owner)
        });
        if !eligible {
            return;
        }
        // One granted person per round: the round boundary clears the ledger,
        // and only an entry this card wrote counts — another card's temporary
        // worker (A022, B024, E125) must not suppress the grant.
        if self
            .public
            .temporary_workers
            .get(&player)
            .is_some_and(|granted| granted.iter().any(|(source, _)| source == "E093"))
        {
            return;
        }
        if let Some(quota) = self.public.work_quota.get_mut(player) {
            *quota = (*quota).saturating_add(1);
        }
        grant_temporary_worker_to_seat(
            &mut self.public,
            player,
            "E093",
            TemporaryWorkerReturnPolicy::ReturnToSupply,
        );
    }

    /// E125 遅れてきた旅人 (Delayed Wayfarer): in the round the card is
    /// played, the owner may place one person from the personal supply
    /// (paraphrase of the ledger row E125 `card_text`; the in-repo ruling is
    /// `docs/rule-decisions.md` 2026-12-25).
    ///
    /// The person is not a family member, exactly like E093's: the engine
    /// expresses it as ONE extra placement in the played round's quota —
    /// `work_quota[player] += 1` plus a `PublicState::temporary_workers`
    /// entry with `TemporaryWorkerReturnPolicy::ReturnToSupply`. The round
    /// boundary rebuilds the quota from `Player::family` and clears the
    /// temporary ledger, which is exactly the printed "this round only":
    /// the card never grants again in later rounds, `Player::family`,
    /// harvest feeding and family-size scoring stay untouched, and with all
    /// five persons in the family nothing is left in the supply to place.
    ///
    /// Timing: the printed placement happens after every player has placed
    /// all their people, at the end of the work phase. The quota model has
    /// no post-phase trigger, so the grant is applied at play time and is
    /// usable from the owner's next turn of the same round — still before
    /// the returning-home phase, and never into the next round. The stricter
    /// end-of-work-phase trigger remains future vocabulary work (see
    /// `docs/rule-decisions.md` 2026-12-25).
    pub(crate) fn grant_e125_extra_person(&mut self, player: usize) {
        use crate::worker_placement_ops::{
            grant_temporary_worker_to_seat, TemporaryWorkerReturnPolicy,
        };
        // E125 needs a person that is still in the personal supply: with all
        // five person tokens in the family nothing is left to place.
        let eligible = self.public.players.get(player).is_some_and(|owner| {
            owner.played_cards.iter().any(|id| id == "E125")
                && owner.family < crate::worker_placement_t3_ops::MAX_FAMILY_MEMBERS
        });
        if !eligible {
            return;
        }
        // One granted person per play: the round boundary clears the ledger,
        // and only an entry this card wrote counts.
        if self
            .public
            .temporary_workers
            .get(&player)
            .is_some_and(|granted| granted.iter().any(|(source, _)| source == "E125"))
        {
            return;
        }
        if let Some(quota) = self.public.work_quota.get_mut(player) {
            *quota = (*quota).saturating_add(1);
        }
        grant_temporary_worker_to_seat(
            &mut self.public,
            player,
            "E125",
            TemporaryWorkerReturnPolicy::ReturnToSupply,
        );
    }

    /// B022 Walking Boots: on play, gain is handled by OnPlayGain; here grant
    /// 1 temporary worker from supply usable this round only. Recorded with
    /// RemoveFromGame so it never joins family/feeding/scoring. The round
    /// boundary clears the ledger (removed from game). Guard: B022 in played
    /// area, family < 5 (a person left in supply), no existing B022 grant.
    pub(crate) fn grant_b022_extra_person(&mut self, player: usize) {
        use crate::worker_placement_ops::{
            grant_temporary_worker_to_seat, TemporaryWorkerReturnPolicy,
        };
        let eligible = self.public.players.get(player).is_some_and(|owner| {
            owner.played_cards.iter().any(|id| id == "B022")
                && owner.family < crate::worker_placement_t3_ops::MAX_FAMILY_MEMBERS
        });
        if !eligible {
            return;
        }
        if self
            .public
            .temporary_workers
            .get(&player)
            .is_some_and(|g| g.iter().any(|(s, _)| s == "B022"))
        {
            return;
        }
        if let Some(q) = self.public.work_quota.get_mut(player) {
            *q = (*q).saturating_add(1);
        }
        grant_temporary_worker_to_seat(
            &mut self.public,
            player,
            "B022",
            TemporaryWorkerReturnPolicy::RemoveFromGame,
        );
    }

    pub(crate) fn can_declare_d024(&self, player: usize) -> bool {
        self.d024_stage(player) == SIMULTANEOUS_OFFER
            && self.current_action_window(player) == ActionWindow::OwnTurnBeforeWork
            && self.d024_eligible(player)
    }

    pub(crate) fn d024_declared(&self, player: usize) -> bool {
        self.d024_stage(player) == SIMULTANEOUS_DECLARED
    }

    pub(super) fn declare_d024(&mut self, player: usize) -> Result<()> {
        if !self.can_declare_d024(player) {
            return Err("D024 unavailable".into());
        }
        self.public.players[player]
            .special_ops
            .simultaneous_placement_stage = SIMULTANEOUS_DECLARED;
        Ok(())
    }

    /// Called from every worker-placement commit site BEFORE the placed
    /// counter increments, mirroring `record_lasso_first`. A declared pair
    /// advances when its first (3rd) person lands; placing the 3rd person
    /// without declaring consumes the offer, and committing the 4th person
    /// closes the pair.
    pub(super) fn record_d024_first(&mut self, player: usize) {
        let before = self.public.workers_placed[player];
        let slot = &mut self.public.players[player]
            .special_ops
            .simultaneous_placement_stage;
        *slot = match *slot {
            SIMULTANEOUS_DECLARED if before == 2 => SIMULTANEOUS_FIRST_PLACED,
            SIMULTANEOUS_DECLARED => 0,
            SIMULTANEOUS_SECOND => 0,
            SIMULTANEOUS_OFFER if before == 2 => 0,
            other => other,
        };
    }

    /// The board space the 3rd person was just placed on, while the 4th
    /// person of a declared D024 pair is pending. Only that space may be
    /// re-entered out of turn — a 3rd person placed on a card action space
    /// has no board record, so no same-space re-entry is derived from it.
    pub(crate) fn d024_second_placement_space(&self, player: usize) -> Option<Space> {
        if self.d024_stage(player) != SIMULTANEOUS_SECOND {
            return None;
        }
        self.public
            .round_placement_history
            .player_nth_space(player, 3)
    }

    /// Regular, resumed and harvest-preview work share this boundary. A
    /// reservation calls execute_work directly: its decision owns the delta.
    pub(crate) fn execute_worker_with_field_gains(
        &mut self,
        before: &Player,
        action: &Action,
    ) -> Result<()> {
        self.execute_worker_with_field_gains_impl(before, action, false, true)
    }

    /// Execute a room-requiring Wish placement after E151 has authorized the
    /// no-room exception.  The permission is passed only through this action's
    /// execution chain; it is not a persistent or globally visible game flag.
    pub(crate) fn execute_worker_with_field_gains_with_delivery_nurse(
        &mut self,
        before: &Player,
        action: &Action,
    ) -> Result<()> {
        self.execute_worker_with_field_gains_impl(before, action, true, true)
    }

    pub(crate) fn execute_relocated_worker_with_field_gains(
        &mut self,
        before: &Player,
        action: &Action,
    ) -> Result<()> {
        self.execute_worker_with_field_gains_impl(before, action, false, false)
    }

    fn execute_worker_with_field_gains_impl(
        &mut self,
        before: &Player,
        action: &Action,
        delivery_nurse: bool,
        physical_placement: bool,
    ) -> Result<()> {
        let first = action.swagman_step(action.space);
        let action = first.as_ref().unwrap_or(action);
        use crate::field_sow_occ_ops::{settle_field_gains, FieldGainSource};
        let space =
            (!matches!(action.detail, Detail::UseCardActionSpace { .. })).then_some(action.space);
        if physical_placement {
            crate::card_events::grant_placement_income(
                &self.card_set,
                &mut self.public,
                before.id,
                space,
                &mut self.event_budget,
                &self.card_use_limits,
            )?;
        } else {
            crate::card_events::grant_placement_income_with_origin(
                &self.card_set,
                &mut self.public,
                before.id,
                space,
                &mut self.event_budget,
                &self.card_use_limits,
                false,
            )?;
        }
        if delivery_nurse {
            self.execute_work_with_delivery_nurse(before.id, action)?;
        } else {
            self.execute_work(before.id, action)?;
        }
        crate::card_events::settle_family_growth(self, before.id, before.family)?;
        let source = match action.space {
            Space::Farmland | Space::Cultivation => FieldGainSource::PlowAction,
            _ => FieldGainSource::CardPlow,
        };
        let chosen = action.detail.chosen_field_order().unwrap_or_default();
        settle_field_gains(self, before, source, chosen)
    }

    /// Pay, move and dispatch one occupation without committing a worker placement.
    /// The action space is optional so a granted play can retain its real timing.
    pub(crate) fn play_occupation_with_fee(
        &mut self,
        id: usize,
        card_id: &str,
        chosen_option: Option<usize>,
        fee: u32,
        substitution_plan: Option<&crate::model::CostSubstitutionPlan>,
        played_on_space: Option<Space>,
    ) -> Result<()> {
        self.play_occupation_with_fee_impl(
            id,
            card_id,
            chosen_option,
            fee,
            substitution_plan,
            played_on_space,
            false,
            None,
            None,
            false,
            false,
        )
    }

    /// A152 is optional; if B109 alone makes the fee affordable, declining
    /// Paper Maker must cancel the selected occupation rather than strand it.
    pub(crate) fn play_night_school_occupation_with_fee(
        &mut self,
        id: usize,
        card_id: &str,
        chosen_option: Option<usize>,
        fee: u32,
    ) -> Result<()> {
        self.play_occupation_with_fee_impl(
            id,
            card_id,
            chosen_option,
            fee,
            None,
            None,
            false,
            None,
            None,
            false,
            fee > 0,
        )
    }

    /// Play an occupation while treating `in_flight_space` as the current
    /// worker placement for validation and on-play effects. This is used by
    /// E131, whose AfterWorker decision is resolved before the engine commits
    /// the placement. The space is only an overlay; it is not committed here.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn play_occupation_with_fee_and_in_flight(
        &mut self,
        id: usize,
        card_id: &str,
        chosen_option: Option<usize>,
        fee: u32,
        substitution_plan: Option<&crate::model::CostSubstitutionPlan>,
        played_on_space: Option<Space>,
        in_flight_space: Option<Space>,
        owner_spaces: std::collections::BTreeSet<Space>,
    ) -> Result<()> {
        self.play_occupation_with_fee_impl(
            id,
            card_id,
            chosen_option,
            fee,
            substitution_plan,
            played_on_space,
            false,
            in_flight_space,
            Some(owner_spaces),
            false,
            false,
        )
    }

    /// Play an occupation for a fixed food occupation cost. D028 uses this
    /// entry point because 「職業コストとして食料2」 replaces the chosen
    /// occupation's printed base cost (the B003/Moonshine precedent), rather
    /// than adding food 2 to that cost. The selected card definition stays
    /// unchanged for the zone move and event dispatch.
    pub(crate) fn play_occupation_with_replacement_food_cost(
        &mut self,
        id: usize,
        card_id: &str,
        chosen_option: Option<usize>,
        food_cost: u32,
        played_on_space: Option<Space>,
    ) -> Result<()> {
        self.play_occupation_with_fee_impl(
            id,
            card_id,
            chosen_option,
            food_cost,
            None,
            played_on_space,
            true,
            None,
            None,
            false,
            false,
        )
    }

    pub(crate) fn resume_occupation_after_b109(
        &mut self,
        deferred: &serde_json::Value,
    ) -> Result<()> {
        let player = deferred["player"]
            .as_u64()
            .and_then(|n| usize::try_from(n).ok())
            .ok_or("missing deferred occupation player")?;
        let card_id = deferred["card_id"]
            .as_str()
            .ok_or("missing deferred occupation card")?
            .to_owned();
        let chosen_option = deferred["chosen_option"]
            .as_u64()
            .and_then(|n| usize::try_from(n).ok());
        let fee = deferred["fee"]
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .ok_or("missing deferred occupation fee")?;
        let substitution_plan: Option<crate::model::CostSubstitutionPlan> =
            serde_json::from_value(deferred["substitution_plan"].clone())
                .map_err(|e| format!("invalid deferred substitution plan: {e}"))?;
        let played_on_space: Option<Space> =
            serde_json::from_value(deferred["played_on_space"].clone())
                .map_err(|e| format!("invalid deferred played space: {e}"))?;
        let replace_printed_cost = deferred["replace_printed_cost"].as_bool().unwrap_or(false);
        let in_flight_space: Option<Space> =
            serde_json::from_value(deferred["in_flight_space"].clone())
                .map_err(|e| format!("invalid deferred in-flight space: {e}"))?;
        let owner_spaces: Option<std::collections::BTreeSet<Space>> =
            serde_json::from_value(deferred["owner_spaces"].clone())
                .map_err(|e| format!("invalid deferred owner spaces: {e}"))?;
        self.play_occupation_with_fee_impl(
            player,
            &card_id,
            chosen_option,
            fee,
            substitution_plan.as_ref(),
            played_on_space,
            replace_printed_cost,
            in_flight_space,
            owner_spaces,
            true,
            false,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn play_occupation_with_fee_impl(
        &mut self,
        id: usize,
        card_id: &str,
        chosen_option: Option<usize>,
        fee: u32,
        substitution_plan: Option<&crate::model::CostSubstitutionPlan>,
        played_on_space: Option<Space>,
        replace_printed_cost: bool,
        in_flight_space: Option<Space>,
        owner_spaces: Option<std::collections::BTreeSet<Space>>,
        suppress_b109_pre_offer: bool,
        allow_a152_b109_funded_play: bool,
    ) -> Result<()> {
        if let Some(card) = self.card_set.definition(card_id) {
            let double_spec: Option<(u8, Vec<Good>)> = card.effects.iter().find_map(|e| match e {
                crate::cards::CardEffect::OnPlayDoubleChosenSupplyIfRoundAtMost {
                    max_round,
                    goods,
                } => Some((*max_round, goods.clone())),
                _ => None,
            });
            if let Some((max_round, goods)) = double_spec {
                if let Some(opt) = chosen_option {
                    if opt >= goods.len() {
                        return Err("occupation choice index out of range".into());
                    }
                } else if self.public.round <= max_round {
                    return Err(
                        "card requires a choice: use PlayOccupationChoice with the chosen option"
                            .into(),
                    );
                }
            } else if chosen_option.is_some()
                && !matches!(card_id, "B113" | "B141" | "E125" | "C085")
            {
                return Err("card does not offer an occupation choice".into());
            }
            // E125 遅れてきた旅人: the building-resource choice is mandatory
            // on play (unlike B113/B141, where the plain play declines), so
            // it must travel as PlayOccupationChoice action data.
            if card_id == "E125" {
                match chosen_option {
                    None => {
                        return Err(
                            "card requires a choice: use PlayOccupationChoice with the chosen option"
                                .into(),
                        );
                    }
                    Some(option) => {
                        let options_len = card
                            .effects
                            .iter()
                            .find_map(|e| match e {
                                crate::cards::CardEffect::OnPlayChoiceGain { options } => {
                                    Some(options.len())
                                }
                                _ => None,
                            })
                            .unwrap_or(0);
                        if option >= options_len {
                            return Err("occupation choice index out of range".into());
                        }
                    }
                }
            }
        }
        if !suppress_b109_pre_offer && self.pending.is_none() && played_on_space.is_none() {
            let b109_terms = self.public.players[id]
                .played_cards
                .iter()
                .find_map(|played| {
                    let def = self.card_set.definition(played)?;
                    def.effects.iter().find_map(|effect| match effect {
                        crate::cards::CardEffect::AfterOccupationPlayOptionalPayForFoodPerOccupation {
                            give,
                            give_amount,
                            food_per_occupation,
                        } => Some((played.clone(), *give, *give_amount, *food_per_occupation)),
                        _ => None,
                    })
                });
            let occ_before = self.public.players[id]
                .played_cards
                .iter()
                .filter(|played| {
                    self.card_set
                        .definition(played)
                        .is_some_and(|def| def.kind == crate::cards::CardKind::Occupation)
                })
                .count() as u32;
            if let Some((b109_id, give, give_amount, food_per_occupation)) = b109_terms {
                let food_gain = occ_before.saturating_mul(food_per_occupation);
                if food_gain > 0 && self.public.players[id].supply.get(give) >= give_amount {
                    let legal = |mut probe: Game, funded: bool| {
                        if funded {
                            let supply = &mut probe.public.players[id].supply;
                            if supply.pay(give, give_amount).is_err() {
                                return false;
                            }
                            supply.gain(Good::Food, food_gain);
                        }
                        probe
                            .play_occupation_with_fee_impl(
                                id,
                                card_id,
                                chosen_option,
                                fee,
                                substitution_plan,
                                played_on_space,
                                replace_printed_cost,
                                in_flight_space,
                                owner_spaces.clone(),
                                true,
                                false,
                            )
                            .is_ok()
                    };
                    let legal_without = legal(self.clone(), false);
                    let funded_only =
                        !legal_without && allow_a152_b109_funded_play && legal(self.clone(), true);
                    if !legal_without && !funded_only {
                        return Err("illegal occupation play cannot offer B109".into());
                    }
                    let deferred = serde_json::json!({
                        "player": id,
                        "card_id": card_id,
                        "chosen_option": chosen_option,
                        "fee": fee,
                        "substitution_plan": substitution_plan,
                        "played_on_space": played_on_space,
                        "replace_printed_cost": replace_printed_cost,
                        "in_flight_space": in_flight_space,
                        "owner_spaces": owner_spaces,
                    });
                    let mut payload = serde_json::json!({
                        "type": "after_worker_optional",
                        "card": "B109",
                        "action": "optional_food_per_occupation",
                        "cost_good": give,
                        "cost_amount": give_amount,
                        "food_gain": food_gain,
                        "b109_pre_play": true,
                        "b109_deferred": deferred,
                    });
                    if funded_only {
                        payload["a152_decline_cancels_play"] = serde_json::Value::Bool(true);
                    }
                    self.pending = Some(crate::pending::PendingDecision::new(
                        0,
                        id,
                        crate::pending::PendingKind::Custom {
                            source_card: b109_id,
                            payload: payload.clone(),
                        },
                        String::new(),
                        payload,
                    ));
                    return Ok(());
                }
            }
        }
        let mut remaining_fee = fee;
        let mut board_space_paid = Vec::new();
        if !replace_printed_cost
            && fee > 0
            && !self.public.players[id]
                .board_space_occ_payment_rules
                .is_empty()
            && substitution_plan.is_none_or(|p| p.is_empty())
        {
            let mut avail_accum = self.public.accumulations.clone();
            crate::field_sow_occ_ops::spend_board_space_food(
                &self.public.players[id].board_space_occ_payment_rules,
                &mut avail_accum,
                &mut remaining_fee,
                &mut board_space_paid,
            );
        }
        // D028's replacement cost is paid by the dedicated validator. The
        // original card set remains in place for the canonical zone move and
        // event dispatch; ordinary occupation plays retain their original path.
        if replace_printed_cost {
            self.pay_for_replacement_food_cost(id, card_id, remaining_fee)?;
        } else if owner_spaces.is_some() || in_flight_space.is_some() {
            self.pay_for_card_play_with_cost_option_and_in_flight(
                id,
                card_id,
                crate::cards::CardKind::Occupation,
                remaining_fee,
                substitution_plan,
                None,
                in_flight_space,
                owner_spaces.as_ref(),
            )?;
        } else {
            self.pay_for_card_play(
                id,
                card_id,
                crate::cards::CardKind::Occupation,
                remaining_fee,
                substitution_plan,
            )?;
        }
        for &(pay_space, amount) in &board_space_paid {
            if let Some(entry) = self.public.accumulations.get_mut(&pay_space) {
                *entry = entry.saturating_sub(amount);
            }
        }
        if card_id == "B141" {
            use crate::scoring_and_pair_ops::apply_b141_field_caretaker_on_play;

            let tier = match chosen_option {
                None => None,
                Some(index) => Some(
                    *crate::cards::B141_TIERS
                        .get(index)
                        .ok_or("occupation choice index out of range")?,
                ),
            };
            apply_b141_field_caretaker_on_play(tier, &mut self.public.players[id].supply)?;
        }
        // Charge the optional purchase after Lessons, before any play triggers.
        if card_id == "B113" {
            use crate::threshold_and_cache_ops::{
                apply_b113_seedbed_caretaker_on_play, SeedbedCaretakerChoice,
            };
            let choice = match chosen_option {
                Some(0) => SeedbedCaretakerChoice::BuyGrainFor1Food,
                Some(1) => SeedbedCaretakerChoice::BuyVegetableFor3Food,
                None | Some(2) => SeedbedCaretakerChoice::Skip,
                _ => return Err("occupation choice index out of range".into()),
            };
            apply_b113_seedbed_caretaker_on_play(choice, &mut self.public.players[id].supply)?;
        }
        // C085 ねぐら作り (Den Builder): option 0 pays 1 grain + 2 food in a
        // Clay/Stone house to latch card housing (+1 person capacity); option 1,
        // plain play (`None`), and a Wood house make no payment and add no
        // housing. Resolved here as play action data (like B113) because a
        // Before-phase on-play pause is not supported.
        if card_id == "C085" {
            crate::cards::per_card_generated::c085::apply_c085_den_builder_on_play(
                &mut self.public.players[id],
                chosen_option,
            )?;
        }
        // Canonical zone move: hand -> played (2016 Lookout p.6)
        let mut ctx = CardMoveCtx {
            cards: &mut self.cards,
            players: &mut self.public.players,
            improvement_market: &mut self.public.improvement_market,
        };
        play_from_hand_in_round(&mut ctx, id, card_id, self.public.round)?;
        self.load_played_card_stacks(id, card_id);
        // Dispatch Replace/Before phases for the new card only. Detach the
        // transient set before mutable card-play dispatch so no borrow of
        // `PublicState` crosses that call. E131's overlay is never committed.
        let mut placements = crate::model::owned_card_play_spaces(
            &self.public.used_by_player,
            &self.public.space_occupancy_ledger,
            id,
            card_id,
            in_flight_space,
        );
        if let Some(space) = in_flight_space {
            // B004's count already includes this worker above. This overlay
            // only adds set visibility and preserves the existing accumulation
            // and Paper Knife metadata.
            placements = placements.with_in_flight_space(space);
        }
        let placements = placements.into_owned();
        // Occupations that declare `CardEffect::CardActionSpace` (C162 森林所有者)
        // open their typed space here: the improvement path registers such
        // spaces in `apply_post_play_engine_effects`, but occupation plays have
        // no post-play engine hook, so the declared space would never register.
        self.register_card_action_spaces(id, card_id);
        // Lessons/ExtraLessons + PlayOccupation is an occupation action → NOT improvement action path
        crate::card_events::dispatch_play_with_board_spaces(
            &self.card_set,
            id,
            card_id,
            fee,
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
            false, // is_improvement_action
            played_on_space,
            &self.public.accumulations,
            &mut self.public.card_stacks,
            &mut self.public.card_uses_game,
            Some(&mut self.public.animal_accumulations),
            Some(&mut self.public.space_extra_goods),
        )?;
        if let Some(opt) = chosen_option {
            if let Some(card) = self.card_set.definition(card_id) {
                if let Some((max_round, goods)) = card.effects.iter().find_map(|e| match e {
                    crate::cards::CardEffect::OnPlayDoubleChosenSupplyIfRoundAtMost {
                        max_round,
                        goods,
                    } => Some((*max_round, goods)),
                    _ => None,
                }) {
                    if self.public.round <= max_round {
                        let good = goods[opt];
                        let cur = self.public.players[id].supply.get(good);
                        self.public.players[id].supply.gain(good, cur);
                    }
                }
            }
        }
        // E125 遅れてきた旅人: gain the chosen building resource, then grant
        // the round-only extra person (see `grant_e125_extra_person`). The
        // mandatory choice was validated at the top of this function.
        if card_id == "E125" {
            if let Some(card) = self.card_set.definition(card_id).cloned() {
                if let Some(options) = card.effects.iter().find_map(|effect| match effect {
                    crate::cards::CardEffect::OnPlayChoiceGain { options } => Some(options.clone()),
                    _ => None,
                }) {
                    crate::cards::apply_choice_gain(
                        &mut self.public.players[id],
                        &options,
                        chosen_option.unwrap_or(0),
                    )?;
                }
            }
            self.grant_e125_extra_person(id);
        }
        Ok(())
    }

    /// B103 畑の取引人: whether the seat owns the played card. The decline
    /// grant must stay a pure function of LOG_VERSION=5 hash-visible state:
    /// `special_ops` is excluded from `state_hash` (`card_special_ops.rs`
    /// design), so gating a hash-visible supply gain on the registered rule
    /// lets a recorded work event replay to a different poststate than the
    /// one committed (the paired-eval draft replay failure on #2691/#2715).
    /// `played_cards` is part of `PlayerHashMaterialV5`, so the replay's
    /// prestate hash check proves it identical before the grant runs.
    fn b103_owner(&self, id: usize) -> bool {
        self.public.players[id]
            .played_cards
            .iter()
            .any(|card| card == "B103")
    }

    /// B103 畑の取引人: the owner declined an improvement action slot.
    /// Re-derives the registered decline rule idempotently from the
    /// hash-visible ownership fact, then grants the printed compensation
    /// (Minor-only slot -> 1 food, Major-or-Minor slot -> 1 vegetable) via
    /// the registered rule. No-op unless the seat has played B103.
    fn apply_b103_decline(
        &mut self,
        id: usize,
        tier: crate::card_special_ops::ImprovementActionTier,
    ) -> Result<()> {
        if !self.b103_owner(id) {
            return Ok(());
        }
        crate::card_special_ops::register_played_card_special_ops(
            &mut self.public.players[id],
            "B103",
        );
        self.apply_decline_improvement_grants(
            id,
            &crate::card_special_ops::DeclineImprovementChoice {
                tier,
                declined: true,
                activate_card_ids: Some(vec!["B103".to_string()]),
            },
        )?;
        Ok(())
    }

    /// Execute a card-provided action space.
    fn execute_card_action_space(
        &mut self,
        actor_seat: usize,
        card_id: &str,
        choice: Option<usize>,
    ) -> Result<()> {
        use crate::card_action_space_ops::BoardOccupancySnapshot;

        // Build the board occupancy snapshot for A162's conditional availability.
        let board = BoardOccupancySnapshot {
            forest_occupied: self.public.used.contains(&Space::Forest),
            clay_pit_occupied: self.public.used.contains(&Space::ClayPit),
        };

        // The registry API works on seat-indexed supply/bonus slices, which
        // cannot be projected out of `Vec<Player>` directly. Snapshot the
        // seat-indexed values, let `use_space` mutate the snapshot, then
        // write the whole snapshot back (use_space only touches the actor
        // and, for non-owner tolls, the owner seat).
        let mut supplies: Vec<crate::model::Supply> = self
            .public
            .players
            .iter()
            .map(|p| p.supply.clone())
            .collect();
        let mut bonus_points: Vec<i32> =
            self.public.players.iter().map(|p| p.bonus_points).collect();

        let typed_space = self
            .public
            .card_action_spaces
            .space_for_card(card_id)
            .filter(|space| space.is_card_action_space());
        if let Some(space) = typed_space {
            if self.public.used.contains(&space)
                || self
                    .public
                    .space_occupants
                    .get(&space)
                    .copied()
                    .unwrap_or(0)
                    > 0
            {
                return Err("card action space is already occupied".into());
            }
        }

        // Typed spaces resolve payment/reward now and mark occupancy at the
        // ordinary worker commit. Legacy registry-only spaces keep use_space's
        // original immediate-occupancy behavior.
        let outcome = if typed_space.is_some() {
            self.public.card_action_spaces.resolve_space_with_choice(
                card_id,
                actor_seat,
                &mut supplies,
                &mut bonus_points,
                &board,
                choice,
            )
        } else {
            self.public.card_action_spaces.use_space(
                card_id,
                actor_seat,
                &mut supplies,
                &mut bonus_points,
                &board,
            )
        };
        let outcome = outcome.map_err(|e| format!("{e:?}"))?;

        for (player, supply) in self.public.players.iter_mut().zip(supplies) {
            player.supply = supply;
        }
        for (player, bonus) in self.public.players.iter_mut().zip(bonus_points) {
            player.bonus_points = bonus;
        }
        if let Some(mask) = outcome.collector_mask {
            let player = &mut self.public.players[actor_seat];
            for animal in crate::cards::per_card_generated::c104::collect(player, mask) {
                let plan = crate::card_events::auto_animal_plan(player, animal, 1);
                place_animals(player, &plan, 1, &self.card_set.definitions)?;
                crate::card_events::award_animal_acquisition_bonuses(&self.card_set, player)?;
            }
        }

        Ok(())
    }

    fn apply_c140_substitute_bake_bread(&mut self, player: usize) -> Result<()> {
        if !self.public.players[player]
            .played_cards
            .iter()
            .any(|id| id == "C140")
        {
            return Err("C140 is not in play".into());
        }
        let option = crate::alt_action_access::legal_alternative_actions(
            &self.public.players[player],
            crate::alt_action_access::ActionSourceKind::MinorImprovement,
        )
        .into_iter()
        .find(|option| {
            option.card_id == "C140"
                && option.replacement == crate::alt_action_access::ActionSourceKind::BakeBread
        })
        .ok_or("C140 substitute Bake Bread is not available")?;
        self.apply_before_bake_gains_for(player)?;
        let outcome = crate::alt_action_access::execute_alternative_action(
            &mut self.public.players[player],
            crate::alt_action_access::ActionSourceKind::MinorImprovement,
            Some(option.rule_index),
        )?;
        match outcome {
            crate::alt_action_access::AlternativeActionOutcome::BakedBread { .. } => Ok(()),
            _ => Err("C140 substitute action did not bake bread".into()),
        }
    }

    fn apply_c140_typed_substitute_bake_bread(
        &mut self,
        player: usize,
        baking: &[crate::baking_capability::BakingSourceAllocation],
    ) -> Result<()> {
        if baking.is_empty()
            || !crate::alt_action_access::c140_registered_substitute_available(
                self.card_set.card_set(),
                &self.public.players[player],
            )
        {
            return Err("C140 substitute Bake Bread is not available".into());
        }
        self.apply_before_bake_gains_for(player)?;
        baking::bake_registered_sources(
            self.card_set.card_set(),
            &mut self.public.players[player],
            baking,
        )
    }

    pub(crate) fn execute_work(&mut self, id: usize, act: &Action) -> Result<()> {
        self.execute_work_with_action_flag(id, act, true)
    }

    /// Same as [`Self::execute_work`], but the current Basic/Modest Wish
    /// placement has already been authorized to ignore its room requirement
    /// by E151.  Keeping this as a separate entry point prevents a used E151
    /// or a nested card effect from accidentally receiving the permission.
    fn execute_work_with_delivery_nurse(&mut self, id: usize, act: &Action) -> Result<()> {
        let space = act.space;
        let detail = &act.detail;
        if let Detail::WithCostSubstitution {
            detail: inner,
            plan,
        } = detail
        {
            if matches!(inner.as_ref(), Detail::WithCostSubstitution { .. }) {
                return Err("nested cost substitution details are not allowed".into());
            }
            return self.execute_work_with_substitution_impl(
                id,
                space,
                inner,
                Some(plan),
                true,
                true,
            );
        }
        self.execute_work_with_substitution_impl(id, space, detail, None, true, true)
    }

    /// Play a minor improvement from the active player's hand after a House
    /// Redevelopment renovation. This is a "Major or Minor Improvement"
    /// action, so `is_improvement_action` is `true` and A109 小商人 fires.
    /// The market-purchase path (`bonus_improvement`) intentionally does not
    /// fire A109 because buying from the supply board is not playing from
    /// hand (Issue #390 decision in docs/rule-decisions.md).
    fn play_minor_after_renovation(
        &mut self,
        id: usize,
        card_id: &str,
        space: Option<Space>,
        substitution_plan: Option<&crate::model::CostSubstitutionPlan>,
    ) -> Result<()> {
        // Fail closed: choice-requiring cards must be played through a choice
        // detail, never auto-resolved here.
        if let Some(card) = self.card_set.definition(card_id) {
            let choice_effects =
                card.effects
                    .iter()
                    .filter(|e| {
                        matches!(
                        e,
                        crate::cards::CardEffect::OnPlayChoiceGain { .. }
                            | crate::cards::CardEffect::OnPlayChoiceAndBonusGain {
                                ..
                            }
                            | crate::cards::CardEffect::OnPlayPlaceAlternatingPayloads { .. }
                            | crate::cards::CardEffect::OnPlayReturnStablesForGood { .. }
                            | crate::cards::CardEffect::OnPlayPayAlternativeCost { .. }
                            | crate::cards::CardEffect::OnPlayBuyAnimalWithFood { .. }
                            | crate::cards::CardEffect::OnPlayExchangeUpTo { .. }
                            | crate::cards::CardEffect::OnPlayBarterBuildingResourcesForAnimals {
                                ..
                            }
                        )
                    })
                    .count();
            if choice_effects > 0 {
                return Err(
                    "card requires a choice: use PlayMinorChoice with the chosen option".into(),
                );
            }
        }
        // Validate and pay costs (the minor's cost is paid before A109 grants
        // its reward, so the reward cannot subsidize its own cost).
        self.pay_for_card_play_with_cost_option(
            id,
            card_id,
            crate::cards::CardKind::MinorImprovement,
            0,
            substitution_plan,
            None,
        )?;
        // Move card from hand to played.
        let mut ctx = CardMoveCtx {
            cards: &mut self.cards,
            players: &mut self.public.players,
            improvement_market: &mut self.public.improvement_market,
        };
        play_from_hand_in_round(&mut ctx, id, card_id, self.public.round)?;
        self.load_played_card_stacks(id, card_id);
        // Dispatch Replace/Before phases. This is a "Major or Minor
        // Improvement" action, so Phase 4b fires A109.
        dispatch_play_with_accumulations_and_space(
            &self.card_set,
            id,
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
                id,
                card_id,
                None,
            ),
            &mut self.event_budget,
            &mut self.public.card_uses,
            &self.card_use_limits,
            &mut self.pending,
            true, // is_improvement_action
            space,
            &self.public.accumulations,
            &mut self.public.card_stacks,
            &mut self.public.card_uses_game,
        )?;
        self.apply_post_play_engine_effects(id, card_id, space)?;
        Ok(())
    }

    fn execute_work_with_action_flag(
        &mut self,
        id: usize,
        act: &Action,
        major_or_minor_action: bool,
    ) -> Result<()> {
        let space = act.space;
        let detail = &act.detail;
        if let Detail::WithCostSubstitution {
            detail: inner,
            plan,
        } = detail
        {
            if matches!(inner.as_ref(), Detail::WithCostSubstitution { .. }) {
                return Err("nested cost substitution details are not allowed".into());
            }
            return self.execute_work_with_substitution(
                id,
                space,
                inner,
                Some(plan),
                major_or_minor_action,
            );
        }
        self.execute_work_with_substitution(id, space, detail, None, major_or_minor_action)
    }

    /// Pay only D028's fixed replacement food occupation cost. Prerequisites,
    /// occupation restrictions, pre-cost income/credits, and play executability
    /// are validated by the card-cost module; the selected card's own printed
    /// and special costs are intentionally not resolved.
    fn pay_for_replacement_food_cost(
        &mut self,
        player: usize,
        card_id: &str,
        food_cost: u32,
    ) -> Result<()> {
        let context = crate::cards::CardPlayContext::with_worker_spaces(
            self.public.round,
            self.public.used_by_player.get(player),
        )
        .with_card_counters(self.public.card_accumulations.get(&player))
        .with_max_cards_in_front(Some(crate::cards::max_cards_in_front_any_player(
            &self.card_set.definitions,
            &self.public.players,
        )));
        crate::cards::pay_replacement_food_cost(
            &self.card_set,
            &mut self.cards.hands[player],
            &mut self.public.players[player],
            card_id,
            context,
            food_cost,
        )
    }

    fn pay_for_card_play(
        &mut self,
        player: usize,
        card_id: &str,
        kind: crate::cards::CardKind,
        extra_food: u32,
        substitution_plan: Option<&crate::model::CostSubstitutionPlan>,
    ) -> Result<()> {
        self.pay_for_card_play_with_cost_option(
            player,
            card_id,
            kind,
            extra_food,
            substitution_plan,
            None,
        )
    }

    fn pay_for_card_play_with_cost_option(
        &mut self,
        player: usize,
        card_id: &str,
        kind: crate::cards::CardKind,
        extra_food: u32,
        substitution_plan: Option<&crate::model::CostSubstitutionPlan>,
        cost_option: Option<usize>,
    ) -> Result<()> {
        let unplaced_people = self
            .public
            .work_quota
            .get(player)
            .copied()
            .unwrap_or(0)
            .saturating_sub(self.public.workers_placed.get(player).copied().unwrap_or(0))
            .saturating_sub(1);
        let context = crate::cards::CardPlayContext::with_worker_spaces(
            self.public.round,
            self.public.used_by_player.get(player),
        )
        .with_card_counters(self.public.card_accumulations.get(&player))
        .with_max_cards_in_front(Some(crate::cards::max_cards_in_front_any_player(
            &self.card_set.definitions,
            &self.public.players,
        )))
        .with_unplaced_people(Some(unplaced_people));
        crate::cards::play_validate_pay_with_plan(crate::cards::PlayValidatePayArgs {
            set: &self.card_set,
            hand: &mut self.cards.hands[player],
            player: &mut self.public.players[player],
            id: card_id,
            kind,
            context,
            extra_food,
            substitution_plan,
            cost_option,
            e123_stacks: Some(&mut self.public.card_stacks),
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn pay_for_card_play_with_cost_option_and_in_flight(
        &mut self,
        player: usize,
        card_id: &str,
        kind: crate::cards::CardKind,
        extra_food: u32,
        substitution_plan: Option<&crate::model::CostSubstitutionPlan>,
        cost_option: Option<usize>,
        in_flight_space: Option<Space>,
        owner_spaces: Option<&std::collections::BTreeSet<Space>>,
    ) -> Result<()> {
        let mut worker_spaces =
            owner_spaces.cloned().or_else(|| {
                self.public.used_by_player.get(player).cloned().or_else(|| {
                    in_flight_space.map(|space| std::collections::BTreeSet::from([space]))
                })
            });
        if let (Some(spaces), Some(space)) = (worker_spaces.as_mut(), in_flight_space) {
            spaces.insert(space);
        }
        let unplaced_people = self
            .public
            .work_quota
            .get(player)
            .copied()
            .unwrap_or(0)
            .saturating_sub(self.public.workers_placed.get(player).copied().unwrap_or(0))
            .saturating_sub(1);
        let context = crate::cards::CardPlayContext::with_worker_spaces(
            self.public.round,
            worker_spaces.as_ref(),
        )
        .with_card_counters(self.public.card_accumulations.get(&player))
        .with_max_cards_in_front(Some(crate::cards::max_cards_in_front_any_player(
            &self.card_set.definitions,
            &self.public.players,
        )))
        .with_unplaced_people(Some(unplaced_people));
        crate::cards::play_validate_pay_with_plan(crate::cards::PlayValidatePayArgs {
            set: &self.card_set,
            hand: &mut self.cards.hands[player],
            player: &mut self.public.players[player],
            id: card_id,
            kind,
            context,
            extra_food,
            substitution_plan,
            cost_option,
            e123_stacks: Some(&mut self.public.card_stacks),
        })
    }

    fn execute_work_with_substitution(
        &mut self,
        id: usize,
        space: Space,
        detail: &Detail,
        substitution_plan: Option<&crate::model::CostSubstitutionPlan>,
        major_or_minor_action: bool,
    ) -> Result<()> {
        self.execute_work_with_substitution_impl(
            id,
            space,
            detail,
            substitution_plan,
            major_or_minor_action,
            false,
        )
    }

    fn execute_work_with_substitution_impl(
        &mut self,
        id: usize,
        space: Space,
        detail: &Detail,
        substitution_plan: Option<&crate::model::CostSubstitutionPlan>,
        major_or_minor_action: bool,
        delivery_nurse: bool,
    ) -> Result<()> {
        // Keep the old 1:1 payment wrapper independent: on redevelopment it
        // pays only for the improvement/fences after the renovation.
        let (
            detail,
            wood_sites,
            wood_renovation,
            renovation_target,
            c056_choice,
            clay_supports_sites,
            frame_builder_renovation,
        ) = match detail {
            Detail::WithConstructionPayment { detail, payment } => {
                match (space, detail.as_ref(), payment) {
                    (
                        Space::FarmExpansion,
                        Detail::Build { rooms, .. },
                        ConstructionPayment::Rooms { wood_sites },
                    ) => {
                        check_wood_sites(rooms, wood_sites)?;
                        (
                            detail.as_ref(),
                            wood_sites.as_slice(),
                            false,
                            None,
                            None,
                            &[][..],
                            false,
                        )
                    }
                    (
                        Space::FarmExpansion,
                        Detail::Build { rooms, .. },
                        ConstructionPayment::RoomsWithTenders {
                            wood_sites,
                            clay_supports_sites,
                        },
                    ) => {
                        if wood_sites.is_empty() && clay_supports_sites.is_empty() {
                            return Err("room payment requires a chosen tender".into());
                        }
                        if !wood_sites.is_empty() {
                            check_wood_sites(rooms, wood_sites)?;
                        }
                        if !clay_supports_sites.is_empty() {
                            check_clay_supports_sites(
                                &self.public.players[id],
                                rooms,
                                clay_supports_sites,
                            )?;
                        }
                        (
                            detail.as_ref(),
                            wood_sites.as_slice(),
                            false,
                            None,
                            None,
                            clay_supports_sites.as_slice(),
                            false,
                        )
                    }
                    (
                        Space::FarmExpansion,
                        Detail::Build { stables, .. },
                        ConstructionPayment::C056StablePayment { use_clay },
                    ) if !stables.is_empty() => {
                        if !self.public.players[id]
                            .played_cards
                            .iter()
                            .any(|id| id == "C056")
                        {
                            return Err("C056 requires the played Feed Fence".into());
                        }
                        if *use_clay && self.public.players[id].supply.clay < 1 {
                            return Err("C056 clay payment requires 1 clay".into());
                        }
                        (
                            detail.as_ref(),
                            &[][..],
                            false,
                            None,
                            Some(*use_clay),
                            &[][..],
                            false,
                        )
                    }
                    (
                        Space::HouseRedevelopment
                        | Space::FarmRedevelopment
                        | Space::PioneeringSpirit,
                        Detail::Renovate { .. } | Detail::RenovateDetailed { .. },
                        ConstructionPayment::Renovation,
                    )
                    | (
                        Space::HouseRedevelopment,
                        Detail::SubstituteBakeBread | Detail::BakeWithSources { .. },
                        ConstructionPayment::Renovation,
                    ) => (detail.as_ref(), &[][..], true, None, None, &[][..], false),
                    (
                        Space::HouseRedevelopment
                        | Space::FarmRedevelopment
                        | Space::PioneeringSpirit,
                        Detail::Renovate { .. } | Detail::RenovateDetailed { .. },
                        ConstructionPayment::RenovationTo { target, with_wood },
                    )
                    | (
                        Space::HouseRedevelopment,
                        Detail::SubstituteBakeBread | Detail::BakeWithSources { .. },
                        ConstructionPayment::RenovationTo { target, with_wood },
                    ) => (
                        detail.as_ref(),
                        &[][..],
                        *with_wood,
                        Some(*target),
                        None,
                        &[][..],
                        false,
                    ),
                    (
                        Space::HouseRedevelopment | Space::FarmRedevelopment,
                        Detail::Renovate { .. } | Detail::RenovateDetailed { .. },
                        ConstructionPayment::RenovationFrameBuilder,
                    ) => (detail.as_ref(), &[][..], false, None, None, &[][..], true),
                    (
                        Space::HouseRedevelopment | Space::FarmRedevelopment,
                        Detail::Renovate { .. } | Detail::RenovateDetailed { .. },
                        ConstructionPayment::RenovationToFrameBuilder { target },
                    ) => (
                        detail.as_ref(),
                        &[][..],
                        false,
                        Some(*target),
                        None,
                        &[][..],
                        true,
                    ),
                    _ => return Err("construction payment is not valid for this action".into()),
                }
            }
            _ => (detail, &[][..], false, None, None, &[][..], false),
        };
        if detail.card_space_choice().is_some() && !space.is_card_action_space() {
            return Err("exchange requires a card space".into());
        }
        // Handle card action spaces before space-specific logic. A typed space
        // never falls through to an unrelated board-space implementation.
        if let Detail::UseCardActionSpace { card_id } = detail {
            if let Some(registered) = self
                .public
                .card_action_spaces
                .space_for_card(card_id)
                .filter(|space| space.is_card_action_space())
            {
                if space != Space::MeetingPlace && space != registered {
                    return Err(format!(
                        "card action space {card_id} requires {registered:?}, not {space:?}"
                    ));
                }
            }
            return self.execute_card_action_space(id, card_id, None);
        }
        if space.is_card_action_space() {
            let card_id = match detail {
                Detail::None | Detail::CardActionSpaceChoice { .. } => space
                    .card_action_space_id()
                    .expect("typed card space has a card ID"),
                _ => return Err("invalid card space detail".into()),
            };
            return self.execute_card_action_space(id, card_id, detail.card_space_choice());
        }
        if matches!(detail, Detail::DayLaborerGain(_)) && space != Space::DayLaborer {
            return Err("worker gain requires Day Laborer".into());
        }
        if let Detail::PlayMinorWithPlow { card_id, cells } = detail {
            let ordinary = match space {
                Space::MeetingPlace | Space::MajorImprovement => Detail::PlayMinor {
                    card_id: card_id.clone(),
                },
                Space::FamilyGrowthWithRoom | Space::ModestFamilyGrowth => Detail::GrowWithMinor {
                    card_id: card_id.clone(),
                },
                _ => return Err("field choice is not valid at this action".into()),
            };
            let mut temporary = self.card_set.card_set().clone();
            let card = temporary
                .definitions
                .iter_mut()
                .find(|c| c.id == *card_id)
                .ok_or("unknown card")?;
            let (maximum, chosen) = card
                .effects
                .iter_mut()
                .find_map(|effect| match effect {
                    crate::cards::CardEffect::OnPlayPlowUpTo { maximum, sites } => {
                        Some((*maximum, sites))
                    }
                    _ => None,
                })
                .ok_or("card does not offer field placement")?;
            if cells.len() > usize::from(maximum) {
                return Err("too many fields chosen".into());
            }
            *chosen = Some(cells.clone());
            let original = self.replace_card_set(temporary);
            let result = self.execute_work_with_substitution_impl(
                id,
                space,
                &ordinary,
                substitution_plan,
                major_or_minor_action,
                delivery_nurse,
            );
            self.card_set = original;
            return result;
        }
        // B065 小麦貯蔵庫: the placement depends on which alternative-cost
        // branch the PlayMinorChoice option pays, and play dispatch runs
        // before that payment is applied, so materialize the concrete
        // NextN placement from the chosen option first (B041 pattern) and
        // re-dispatch the same choice detail. Only the Meeting Place /
        // Major Improvement actions carry a PlayMinorChoice arm that pays
        // the alternative cost through `apply_minor_choice`; other entry
        // points (family growth, renovation bonus) keep failing closed for
        // choice cards, as they do for the other alternative-cost cards.
        if let Detail::PlayMinorChoice { card_id, option } = detail {
            if matches!(space, Space::MeetingPlace | Space::MajorImprovement)
                && self.card_set.definition(card_id).is_some_and(|card| {
                    card.effects.iter().any(|effect| {
                        matches!(
                            effect,
                            crate::cards::CardEffect::OnPlayPlaceGrainByPaidMaterial { .. }
                        )
                    })
                })
            {
                let temporary =
                    selected_paid_material_round_space_card_set(&self.card_set, card_id, *option)?;
                let original = self.replace_card_set(temporary);
                let result = self.execute_work_with_substitution_impl(
                    id,
                    space,
                    detail,
                    substitution_plan,
                    major_or_minor_action,
                    delivery_nurse,
                );
                self.card_set = original;
                return result;
            }
        }
        if let Detail::PlayMinorRoundSpaceOrder {
            card_id,
            first_payload,
        } = detail
        {
            if !matches!(space, Space::MeetingPlace | Space::MajorImprovement) {
                return Err("round-space order choice is not valid at this action".into());
            }
            let temporary =
                selected_round_space_order_card_set(&self.card_set, card_id, *first_payload)?;
            let original = self.replace_card_set(temporary);
            let ordinary = Detail::PlayMinor {
                card_id: card_id.clone(),
            };
            let result = self.execute_work_with_substitution_impl(
                id,
                space,
                &ordinary,
                substitution_plan,
                major_or_minor_action,
                delivery_nurse,
            );
            self.card_set = original;
            return result;
        }
        if let Detail::PlayMinorWithRoundSpaces { card_id, rounds }
        | Detail::PlayOccupationWithRoundSpaces { card_id, rounds } = detail
        {
            let ordinary = match detail {
                Detail::PlayMinorWithRoundSpaces { .. }
                    if matches!(space, Space::MeetingPlace | Space::MajorImprovement) =>
                {
                    Detail::PlayMinor {
                        card_id: card_id.clone(),
                    }
                }
                Detail::PlayOccupationWithRoundSpaces { .. }
                    if matches!(space, Space::Lessons | Space::ExtraLessons) =>
                {
                    Detail::PlayOccupation {
                        card_id: card_id.clone(),
                    }
                }
                _ => return Err("round-space card selection is not valid at this action".into()),
            };
            let temporary =
                selected_round_space_card_set(&self.card_set, card_id, self.public.round, rounds)?;
            let original = self.replace_card_set(temporary);
            let result = self.execute_work_with_substitution_impl(
                id,
                space,
                &ordinary,
                substitution_plan,
                major_or_minor_action,
                delivery_nurse,
            );
            self.card_set = original;
            return result;
        }
        if substitution_plan.is_some_and(|plan| !plan.is_empty()) {
            let supports_substitution = matches!(
                (space, detail),
                (
                    Space::MeetingPlace,
                    Detail::PlayMinor { .. }
                        | Detail::PlayMinorChoice { .. }
                        | Detail::PlayMinorCostOption { .. }
                        | Detail::Buy { .. }
                        | Detail::BuyDetailed { .. }
                        | Detail::BuyWithMode { .. }
                ) | (
                    Space::Lessons | Space::ExtraLessons,
                    Detail::PlayOccupation { .. } | Detail::PlayOccupationChoice { .. }
                ) | (
                    Space::Fencing,
                    Detail::Fence { .. } | Detail::FenceDetailed { .. }
                ) | (Space::GrainUtilization, Detail::AgrarianFences { .. })
                    | (
                        Space::FamilyGrowthWithRoom | Space::ModestFamilyGrowth,
                        Detail::GrowWithMinor { .. }
                            | Detail::PlayMinorChoice { .. }
                            | Detail::PlayMinorCostOption { .. }
                    )
                    | (
                        Space::MajorImprovement,
                        Detail::PlayMinor { .. }
                            | Detail::PlayMinorChoice { .. }
                            | Detail::PlayMinorCostOption { .. }
                            | Detail::Buy { .. }
                            | Detail::BuyDetailed { .. }
                            | Detail::BuyWithMode { .. }
                            | Detail::BuyPair { .. }
                    )
                    | (
                        Space::HouseRedevelopment,
                        Detail::Renovate {
                            bonus_improvement: Some(_),
                            ..
                        } | Detail::RenovateDetailed {
                            bonus_improvement: Some(_),
                            ..
                        }
                    )
            ) || matches!(
                (space, detail),
                (
                    Space::FarmRedevelopment,
                    Detail::Renovate { pastures, .. } | Detail::RenovateDetailed { pastures, .. }
                ) if !pastures.is_empty()
            );
            if !supports_substitution {
                return Err("cost substitution is not supported for this action".into());
            }
        }
        if space == Space::ForestClayGap
            && (!self.card_set.enabled()
                || !(crate::card_action_space_ops::a162_gap_open(&self.public, id)
                    || self.a162_bassinet_share_allowed(id)))
        {
            return Err("Forest Tallyman gap is not available".into());
        }
        if space == Space::HardworkingMan && !self.can_use_hardworking_man(id) {
            return Err("Hardworking Man (D127) condition not met".into());
        }
        if space == Space::PioneeringSpirit && !self.can_use_pioneering_spirit(id) {
            return Err("Pioneering Spirit (D023) is not available".into());
        }
        if let Detail::BuyWithMode {
            improvement, mode, ..
        } = detail
        {
            self.take_d025_for_exchange(id, *improvement, *mode)?;
        }
        let p = &mut self.public.players[id];
        match space {
            Space::Chapel
            | Space::ForestInn
            | Space::Archway
            | Space::AlchemistsLab
            | Space::Collector
            | Space::ForestOwner
            | Space::TreeInspector
            | Space::ElderBaker => {
                unreachable!("typed card spaces returned before board-space execution")
            }
            Space::PioneeringSpirit => {
                use crate::d023_pioneering_spirit_ops::PioneeringSpiritEffect;
                let construction = (wood_renovation
                    || renovation_target.is_some()
                    || matches!(
                        detail,
                        Detail::Renovate { .. } | Detail::RenovateDetailed { .. }
                    ))
                .then_some((wood_renovation, renovation_target));
                let effect = crate::d023_pioneering_spirit_ops::resolve_effect(
                    self.public.round,
                    detail,
                    construction,
                )?;
                match effect {
                    PioneeringSpiritEffect::Renovate {
                        with_wood,
                        requested,
                    } => {
                        // Shared Renovation path: normal material cost, card
                        // discounts, and downstream renovation triggers all
                        // apply identically to the House Redevelopment action.
                        renovate_for_action_with_e123_stack(
                            p,
                            &self.card_set,
                            with_wood,
                            requested,
                            &mut self.public.card_stacks,
                        )?;
                    }
                    gain @ (PioneeringSpiritEffect::Vegetable
                    | PioneeringSpiritEffect::Animal(_)) => {
                        let gained_animal = matches!(gain, PioneeringSpiritEffect::Animal(_));
                        crate::d023_pioneering_spirit_ops::apply_gain(p, &self.card_set, gain)?;
                        if gained_animal {
                            crate::card_events::award_animal_acquisition_bonuses(
                                &self.card_set,
                                p,
                            )?;
                        }
                    }
                }
            }
            Space::ForestClayGap => {
                require_none(detail)?;
                for (good, amount) in crate::card_action_space_ops::A162_REWARD {
                    let total = p
                        .supply
                        .get(good)
                        .checked_add(amount)
                        .ok_or("resource overflow")?;
                    p.supply.set(good, total);
                }
            }
            Space::Forest
            | Space::ClayPit
            | Space::ReedBank
            | Space::Fishing
            | Space::WesternQuarry
            | Space::EasternQuarry
            | Space::Copse
            | Space::Grove
            | Space::Hollow
            | Space::TravelingPlayers => {
                require_none(detail)?;
                // B138 森の守護者 (Forest Guardian): before another player takes
                // 5 or more wood from a wood accumulation space (Forest / Copse /
                // Grove), they must pay 1 food to each other player who owns B138.
                crate::cards::per_card_generated::b138::collect_tax_before_taking(
                    &self.card_set,
                    &mut self.public,
                    self.config.players,
                    id,
                    space,
                )?;
                // C051 漁網: another player pays the owner 1 food before using Fishing.
                crate::cards::per_card_generated::c051::collect_toll_before_using(
                    &self.card_set,
                    &mut self.public,
                    id,
                    space,
                )?;
                let n = self.public.accumulations.remove(&space).unwrap_or(0);
                let (kind, _) = space
                    .accumulation_for(self.config.players)
                    .ok_or("not an accumulation space")?;
                self.public.players[id].supply.gain(kind, n);
            }
            Space::MeetingPlace => {
                // Handle card play first (before borrowing p for the rest).
                // PlayMinor is valid even when the card set is disabled: the
                // legacy main-branch semantics accept the detail and rely on
                // cards::play to reject plays when no set exists.
                match detail {
                    Detail::SubstituteBakeBread => {
                        self.apply_c140_substitute_bake_bread(id)?;
                    }
                    Detail::BakeWithSources { baking } => {
                        self.apply_c140_typed_substitute_bake_bread(id, baking)?;
                    }
                    Detail::None => {
                        // B103: declining the Meeting Place (Minor-only) action.
                        self.apply_b103_decline(
                            id,
                            crate::card_special_ops::ImprovementActionTier::MinorOnly,
                        )?;
                    }
                    Detail::FamilyGrowthInsteadOfMinor => {
                        // D021 男児希望 (Recruitment): the owner takes a Family
                        // Growth action in place of the Minor Improvement.
                        // The permission is derived live from the owner's
                        // played cards (the D026/E024 `AllowMajorViaMinor`
                        // treatment): a copy that is only in hand never
                        // enables it, and no `Player` field is stored. The
                        // printed 「家に空き部屋があるなら」 clause is the
                        // family-growth gate's own empty-room test, which
                        // rejects a full house before any state changes; the
                        // Meeting Place keeps granting the start-player token
                        // below, as it does for a played improvement.
                        let played = self.public.players[id].played_cards.clone();
                        if !crate::cards::minor_action_family_growth_substitute(
                            &self.card_set,
                            &played,
                        ) {
                            return Err(
                                "Meeting Place family growth requires a played D021-style permission"
                                    .into(),
                            );
                        }
                        let round = self.public.round;
                        let extra_residence_slots =
                            self.d085_residence_slots(&self.public.players[id]);
                        grow_with_extra_capacity(
                            &mut self.public.players[id],
                            true,
                            round,
                            extra_residence_slots,
                        )?;
                    }
                    Detail::PlayMinor { card_id } | Detail::PlayMinorCostOption { card_id, .. }
                        if self.card_set.enabled() =>
                    {
                        let cost_option = match detail {
                            Detail::PlayMinorCostOption { cost_option, .. } => Some(*cost_option),
                            _ => None,
                        };
                        // Fail closed (same rule as the MajorImprovement arm).
                        if let Some(card) = self.card_set.definition(card_id) {
                            let choice_effects = card
                                .effects
                                .iter()
                                .filter(|e| {
                                    matches!(
                                        e,
                                        crate::cards::CardEffect::OnPlayChoiceGain { .. }
                                            | crate::cards::CardEffect::OnPlayChoiceAndBonusGain {
                                                ..
                                            }
                                            | crate::cards::CardEffect::OnPlayPlaceAlternatingPayloads {
                                                ..
                                            }
                                            | crate::cards::CardEffect::OnPlayReturnStablesForGood {
                                                ..
                                            }
                                            | crate::cards::CardEffect::OnPlayPayAlternativeCost {
                                                ..
                                            }
                                            | crate::cards::CardEffect::OnPlayBuyAnimalWithFood {
                                                ..
                                            }
                                            | crate::cards::CardEffect::OnPlayExchangeUpTo { .. }
                                            | crate::cards::CardEffect::OnPlayBarterBuildingResourcesForAnimals {
                                                ..
                                            }
                                    )
                                })
                                .count();
                            if choice_effects > 0 {
                                return Err(
                                    "card requires a choice: use PlayMinorChoice with the chosen option"
                                        .into(),
                                );
                            }
                        }
                        // Validate and pay costs
                        self.pay_for_card_play_with_cost_option(
                            id,
                            card_id,
                            crate::cards::CardKind::MinorImprovement,
                            0,
                            substitution_plan,
                            cost_option,
                        )?;
                        // Canonical zone move: hand -> played (2016 Lookout p.6)
                        let mut ctx = CardMoveCtx {
                            cards: &mut self.cards,
                            players: &mut self.public.players,
                            improvement_market: &mut self.public.improvement_market,
                        };
                        play_from_hand_in_round(&mut ctx, id, card_id, self.public.round)?;
                        self.load_played_card_stacks(id, card_id);
                        // Dispatch Replace/Before phases for the new card only
                        // MeetingPlace grants "Minor Improvement" only (not
                        // "Major or Minor Improvement"), so A109 does not fire
                        // (Issue #390 decision in docs/rule-decisions.md).
                        dispatch_play_with_accumulations_and_space(
                            &self.card_set,
                            id,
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
                                id,
                                card_id,
                                None,
                            ),
                            &mut self.event_budget,
                            &mut self.public.card_uses,
                            &self.card_use_limits,
                            &mut self.pending,
                            false, // is_improvement_action
                            Some(space),
                            &self.public.accumulations,
                            &mut self.public.card_stacks,
                            &mut self.public.card_uses_game,
                        )?;
                        self.apply_post_play_engine_effects(id, card_id, Some(space))?;
                    }
                    Detail::PlayMinorChoice { card_id, option } if self.card_set.enabled() => {
                        // Same chain as the MajorImprovement arm: option
                        // index is action data (validated against the card's
                        // OnPlayChoiceGain option list), applied after the
                        // dispatcher's Before scan.
                        let card = self.card_set.definition(card_id).ok_or("unknown card")?;
                        let choice_options: Option<Vec<crate::cards::ChoiceGainOption>> =
                            card.effects.iter().find_map(|e| match e {
                                crate::cards::CardEffect::OnPlayChoiceGain { options } => {
                                    Some(options.clone())
                                }
                                _ => None,
                            });
                        let return_stables_spec: Option<(u32, Good, u32)> =
                            card.effects.iter().find_map(|e| match e {
                                crate::cards::CardEffect::OnPlayReturnStablesForGood {
                                    max_stables,
                                    good,
                                    amount_per_stable,
                                } => Some((*max_stables, *good, *amount_per_stable)),
                                _ => None,
                            });
                        if let Some(ref options) = choice_options {
                            if options.is_empty() {
                                return Err("card does not offer an on-play choice".into());
                            }
                            if *option >= options.len() {
                                return Err("on-play choice index out of range".into());
                            }
                        } else if let Some((max_stables, _, _)) = return_stables_spec {
                            if *option > max_stables as usize {
                                return Err("on-play choice index out of range".into());
                            }
                            if *option > self.public.players[id].occupied_stables() {
                                return Err("not enough stables on farm to return".into());
                            }
                        } else if crate::cards::has_minor_choice(card) {
                            // Validate the explicit alternative where the payment
                            // applies it: after the normal pre-cost income has been
                            // credited and the base cost paid, so that B075's wood
                            // can fund B043's choice branch. The detail policies
                            // pick the option against this same projection.
                            if !matches!(card_id.as_str(), "A064" | "C044") {
                                crate::cards::validate_minor_choice_in_context(
                                    &self.card_set.definitions,
                                    card,
                                    &self.public.players[id],
                                    crate::cards::CardPlayContext::with_worker_spaces(
                                        self.public.round,
                                        self.public.used_by_player.get(id),
                                    )
                                    .with_card_counters(self.public.card_accumulations.get(&id)),
                                    substitution_plan,
                                    *option,
                                )?;
                            }
                        } else {
                            return Err("card does not offer an on-play choice".into());
                        }
                        self.pay_for_card_play(
                            id,
                            card_id,
                            crate::cards::CardKind::MinorImprovement,
                            0,
                            substitution_plan,
                        )?;
                        let mut ctx = CardMoveCtx {
                            cards: &mut self.cards,
                            players: &mut self.public.players,
                            improvement_market: &mut self.public.improvement_market,
                        };
                        play_from_hand_in_round(&mut ctx, id, card_id, self.public.round)?;
                        self.load_played_card_stacks(id, card_id);
                        dispatch_play_with_accumulations_and_space(
                            &self.card_set,
                            id,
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
                                id,
                                card_id,
                                None,
                            ),
                            &mut self.event_budget,
                            &mut self.public.card_uses,
                            &self.card_use_limits,
                            &mut self.pending,
                            false,
                            Some(space),
                            &self.public.accumulations,
                            &mut self.public.card_stacks,
                            &mut self.public.card_uses_game,
                        )?;
                        // Points were applied centrally by dispatch_play; do not
                        // apply them a second time on this choice-play path.
                        // An explicit alternative payment rides the same option
                        // index as the chosen gain (C040 ズタ袋 pairs
                        // OnPlayPayAlternativeCost with OnPlayChoiceGain), so
                        // settle the payment before the gain. Cards carrying
                        // only one of the two effects behave as before.
                        if let Some(card) = self.card_set.definition(card_id).cloned() {
                            if crate::cards::has_minor_choice(&card) {
                                crate::cards::apply_minor_choice(
                                    &self.card_set.definitions,
                                    &card,
                                    &mut self.public.players[id],
                                    *option,
                                )?;
                            }
                        }
                        if let Some(ref options) = choice_options {
                            crate::cards::apply_choice_gain(
                                &mut self.public.players[id],
                                options,
                                *option,
                            )?;
                        } else if let Some((max_stables, good, amount_per_stable)) =
                            return_stables_spec
                        {
                            crate::cards::apply_return_stables_for_good(
                                &mut self.public.players[id],
                                max_stables,
                                good,
                                amount_per_stable,
                                *option,
                            )?;
                        }
                    }
                    Detail::Buy {
                        improvement,
                        instant_bake,
                    } => {
                        if !crate::cards::major_via_minor_allowed(
                            &self.card_set,
                            &p.played_cards,
                            *improvement,
                        ) && !crate::alt_action_access::major_access_rule_allows(
                            p,
                            *improvement,
                            crate::alt_action_access::ActionSourceKind::MinorImprovement,
                        ) {
                            return Err(format!(
                                "{improvement:?} is not allowed on MeetingPlace without a matching played passive"
                            ));
                        }
                        if *instant_bake > 0 {
                            self.apply_before_bake_gains_for(id)?;
                        }
                        let p = &mut self.public.players[id];
                        buy_improvement_with_e123_stack(
                            p,
                            &mut self.public.improvement_market,
                            &mut self.delayed_well,
                            &mut self.public.well_food_schedule,
                            self.public.round,
                            *improvement,
                            PurchaseArgs {
                                instant_bake: *instant_bake,
                                allocation: None,
                                mode: PurchaseMode::Auto,
                                substitution_plan,
                                card_defs: &self.card_set.definitions,
                                via_minor: true,
                            },
                            None,
                            &mut self.public.card_stacks,
                        )?;
                        crate::card_events::trigger_wares_salesman_for_building_resources(
                            &mut self.public.players,
                            &self.card_set,
                            crate::card_events::building_resources_converted_to_food_by_improvement(
                                *improvement,
                            ),
                            None,
                        );
                        // E156 粘土坑所有者: the built improvement is a 「建設」
                        // event for other players' Claypit Owner (printed cost).
                        crate::card_events::trigger_claypit_owner_improvement(
                            id,
                            &mut self.public.players,
                            &improvement.cost(),
                        )?;
                        // C137 炭焼き: a baking major build is a 「建設」 event for every
                        // seat holding the card; the builder's own seat fires too.
                        crate::card_events::trigger_charcoal_burner_for_major(
                            &mut self.public.players,
                            *improvement,
                        )?;
                    }
                    Detail::BuyDetailed {
                        improvement,
                        instant_baking,
                    } => {
                        if !crate::cards::major_via_minor_allowed(
                            &self.card_set,
                            &p.played_cards,
                            *improvement,
                        ) {
                            return Err(format!(
                                "{improvement:?} is not allowed on MeetingPlace without a matching played passive"
                            ));
                        }
                        buy_improvement_with_e123_stack(
                            p,
                            &mut self.public.improvement_market,
                            &mut self.delayed_well,
                            &mut self.public.well_food_schedule,
                            self.public.round,
                            *improvement,
                            PurchaseArgs {
                                instant_bake: 0,
                                allocation: Some(instant_baking),
                                mode: PurchaseMode::Auto,
                                substitution_plan,
                                card_defs: &self.card_set.definitions,
                                via_minor: true,
                            },
                            None,
                            &mut self.public.card_stacks,
                        )?;
                        crate::card_events::trigger_wares_salesman_for_building_resources(
                            &mut self.public.players,
                            &self.card_set,
                            crate::card_events::building_resources_converted_to_food_by_improvement(
                                *improvement,
                            ),
                            None,
                        );
                        // E156 粘土坑所有者: the built improvement is a 「建設」
                        // event for other players' Claypit Owner (printed cost).
                        crate::card_events::trigger_claypit_owner_improvement(
                            id,
                            &mut self.public.players,
                            &improvement.cost(),
                        )?;
                        // C137 炭焼き: a baking major build is a 「建設」 event for every
                        // seat holding the card; the builder's own seat fires too.
                        crate::card_events::trigger_charcoal_burner_for_major(
                            &mut self.public.players,
                            *improvement,
                        )?;
                    }
                    Detail::BuyWithMode {
                        improvement,
                        instant_baking,
                        mode,
                    } => {
                        if !crate::cards::major_via_minor_allowed(
                            &self.card_set,
                            &p.played_cards,
                            *improvement,
                        ) {
                            return Err(format!(
                                "{improvement:?} is not allowed on MeetingPlace without a matching played passive"
                            ));
                        }
                        buy_improvement_with_e123_stack(
                            p,
                            &mut self.public.improvement_market,
                            &mut self.delayed_well,
                            &mut self.public.well_food_schedule,
                            self.public.round,
                            *improvement,
                            PurchaseArgs {
                                instant_bake: 0,
                                allocation: Some(instant_baking),
                                mode: *mode,
                                substitution_plan,
                                card_defs: &self.card_set.definitions,
                                via_minor: true,
                            },
                            None,
                            &mut self.public.card_stacks,
                        )?;
                        crate::card_events::trigger_wares_salesman_for_building_resources(
                            &mut self.public.players,
                            &self.card_set,
                            crate::card_events::building_resources_converted_to_food_by_improvement(
                                *improvement,
                            ),
                            None,
                        );
                        // E156 粘土坑所有者: the built improvement is a 「建設」
                        // event for other players' Claypit Owner (printed cost).
                        crate::card_events::trigger_claypit_owner_improvement(
                            id,
                            &mut self.public.players,
                            &improvement.cost(),
                        )?;
                        // C137 炭焼き: a baking major build is a 「建設」 event for every
                        // seat holding the card; the builder's own seat fires too.
                        crate::card_events::trigger_charcoal_burner_for_major(
                            &mut self.public.players,
                            *improvement,
                        )?;
                    }
                    _ => return Err("invalid starting-player details".into()),
                }
                // Now handle the rest of the action
                let n = self.public.accumulations.remove(&space).unwrap_or(0);
                self.public.players[id].supply.food += n;
                self.public.start_player = id;
            }
            Space::Lessons | Space::ExtraLessons => {
                // Occupation play: Lessons requires an occupation selection.
                // (2016 Lookout p.8: multiple card effects → active player's
                // chosen order; here the play IS the selection.)
                let (card_id, chosen_option) = match detail {
                    Detail::PlayOccupation { card_id } => (card_id, None),
                    Detail::PlayOccupationChoice { card_id, option } => (card_id, Some(*option)),
                    _ => return Err("occupation selection required".into()),
                };
                let count = self.public.players[id]
                    .played_cards
                    .iter()
                    .filter(|pid| {
                        self.card_set
                            .definition(pid)
                            .is_some_and(|c| c.kind == crate::cards::CardKind::Occupation)
                    })
                    .count();
                let fee = if space == Space::Lessons {
                    u32::from(count > 0)
                } else if self.config.players == 3 || count >= 2 {
                    2
                } else {
                    1
                };
                self.play_occupation_with_fee(
                    id,
                    card_id,
                    chosen_option,
                    fee,
                    substitution_plan,
                    Some(space),
                )?;
            }
            Space::HardworkingMan => match detail {
                Detail::None => {
                    p.supply.food += 2;
                }
                Detail::HardworkingMan {
                    rooms,
                    improvement,
                    instant_bake,
                    mode,
                } => {
                    if improvement.is_none() && *instant_bake > 0 {
                        return Err("instant_bake requires a major improvement".into());
                    }
                    // Room-build counter cards (E052): rooms built through
                    // D127's Build Room sub-action count as room builds.
                    let room_counter_cards: Vec<(String, Good, u32)> = p
                        .played_cards
                        .iter()
                        .filter_map(|card_id| {
                            self.card_set.definition(card_id).and_then(|def| {
                                def.effects.iter().find_map(|effect| match effect {
                                    crate::cards::CardEffect::AfterRoomBuildPlaceOnCard {
                                        good,
                                        amount,
                                    } => Some((card_id.clone(), *good, *amount)),
                                    _ => None,
                                })
                            })
                        })
                        .collect();
                    // 1. Day Laborer (+2 food; does not trigger Space::DayLaborer
                    //    combos because the used space is Space::HardworkingMan).
                    p.supply.food += 2;
                    // 2. Build Room (optional; 0 or more rooms). The rooms
                    // follow the ordinary Farm Expansion rules: the
                    // round-based cost (including C128 木の家増築士 staircase)
                    // and A123 batch planning apply. D127 grants no stables,
                    // so no wood is reserved for them.
                    for (idx, &cell) in rooms.iter().enumerate() {
                        build_room_for_batch(
                            p,
                            cell,
                            rooms.len() - idx,
                            0,
                            Some(self.public.round),
                        )?;
                    }
                    if !rooms.is_empty() {
                        for (card_id, good, amount) in room_counter_cards {
                            crate::card_events::apply_room_build_counter(
                                &mut self.public.card_accumulations,
                                id,
                                &card_id,
                                good,
                                amount,
                                rooms.len() as u32,
                            )?;
                        }
                    }
                    // 3. Major Improvement (optional; major only, not minor).
                    // The purchase follows the ordinary Major Improvement buy
                    // path: B067 手押し台車 fires its mandatory before-bake
                    // gains BEFORE the purchase (the gained grain can fund the
                    // instant bake), and E144 セールスマン fires after it.
                    if let Some(imp) = improvement {
                        if *instant_bake > 0 {
                            self.apply_before_bake_gains_for(id)?;
                        }
                        let p = &mut self.public.players[id];
                        buy_improvement_with_e123_stack(
                            p,
                            &mut self.public.improvement_market,
                            &mut self.delayed_well,
                            &mut self.public.well_food_schedule,
                            self.public.round,
                            *imp,
                            PurchaseArgs {
                                instant_bake: *instant_bake,
                                allocation: None,
                                mode: *mode,
                                substitution_plan,
                                card_defs: &self.card_set.definitions,
                                via_minor: false,
                            },
                            None,
                            &mut self.public.card_stacks,
                        )?;
                        crate::card_events::trigger_wares_salesman_for_building_resources(
                            &mut self.public.players,
                            &self.card_set,
                            crate::card_events::building_resources_converted_to_food_by_improvement(
                                *imp,
                            ),
                            None,
                        );
                        // E156 粘土坑所有者: the built improvement is a 「建設」
                        // event for other players' Claypit Owner (printed cost).
                        crate::card_events::trigger_claypit_owner_improvement(
                            id,
                            &mut self.public.players,
                            &imp.cost(),
                        )?;
                        // C137 炭焼き: a baking major build is a 「建設」 event for every
                        // seat holding the card; the builder's own seat fires too.
                        crate::card_events::trigger_charcoal_burner_for_major(
                            &mut self.public.players,
                            *imp,
                        )?;
                    }
                }
                _ => return Err("Hardworking Man (D127) rejects this detail".into()),
            },
            Space::DayLaborer => {
                if let Detail::DayLaborerGain(good) = detail {
                    // Validate against actual played cards before changing the
                    // supply. The normal After phase grants the reward once,
                    // including when the player first chooses a trigger order.
                    let allowed = p.played_cards.iter().any(|id| {
                        self.card_set.definition(id).is_some_and(|card| {
                            card.effects.iter().any(|effect| {
                                matches!(
                                    effect,
                                    crate::cards::CardEffect::AfterWorkerRoundGatedGain { rule }
                                        if &rule.card_id == id
                                            && rule.selected_gain(space, self.public.round, Some(*good)).is_some()
                                )
                            })
                        })
                    });
                    if !allowed {
                        return Err("worker gain not available for this player and round".into());
                    }
                } else {
                    require_none(detail)?;
                }
                p.supply.food += 2;
            }
            Space::GrainSeeds => {
                require_none(detail)?;
                p.supply.gain(Good::Grain, 1);
                if crate::card_events::react_to_stock_receipt(
                    p,
                    &mut self.public.card_accumulations,
                    &mut self.public.card_uses_game,
                    crate::trigger_phase::PhaseEvent::AfterGoodGain {
                        good: Good::Grain,
                        amount: 1,
                        source: crate::trigger_phase::GainSource::ActionSpace,
                    },
                )? {
                    let _ = grow(p, false, self.public.round);
                }
            }
            Space::VegetableSeeds => {
                require_none(detail)?;
                p.supply.vegetable += 1;
            }
            Space::ResourceMarket => {
                match (self.config.players, detail) {
                    (2, Detail::None) => p.supply.gain(Good::Stone, 1),
                    (3, Detail::MarketChoice(Good::Reed)) => p.supply.gain(Good::Reed, 1),
                    (3, Detail::MarketChoice(Good::Stone)) => p.supply.gain(Good::Stone, 1),
                    (4, Detail::None) => {
                        p.supply.gain(Good::Reed, 1);
                        p.supply.gain(Good::Stone, 1);
                    }
                    _ => return Err("incorrect resource market selection".into()),
                }
                p.supply.food += 1;
            }
            Space::Farmland => match detail {
                Detail::Plow { cell } => plow(p, *cell)?,
                Detail::PlowTwo { cells } if may_plow_two(p, &self.card_set.definitions) => {
                    for &cell in cells {
                        plow(p, cell)?;
                    }
                }
                _ => return Err("plow details required".into()),
            },
            Space::FarmExpansion => {
                if let Detail::Build { rooms, stables } = detail {
                    if rooms.is_empty() && stables.is_empty() {
                        return Err("build at least one item".into());
                    }
                    use crate::cards::per_card_generated::d074;
                    let wood_before = d074::expansion_wood(p, &self.public.card_stacks);
                    let clay_stable_planned = c056_choice == Some(true);
                    let wood_stable_count =
                        (stables.len() as u32).saturating_sub(u32::from(clay_stable_planned));
                    let reserved_wood = wood_stable_count.saturating_mul(2);
                    if rooms.len() >= 2 && p.played_cards.iter().any(|id| id == "A014") {
                        build_room_bundle_with_clay_supports(
                            p,
                            rooms,
                            wood_sites,
                            clay_supports_sites,
                            0,
                            Some(&self.card_set),
                            Some(self.public.round),
                            true,
                        )?;
                    } else {
                        for (idx, &i) in rooms.iter().enumerate() {
                            if clay_supports_sites.contains(&i) {
                                build_room_clay_supports_at_round(p, i, Some(self.public.round))?;
                            } else if wood_sites.contains(&i) {
                                build_room_paid_at_round(
                                    p,
                                    i,
                                    Some(&self.card_set),
                                    Some(self.public.round),
                                )?;
                            } else {
                                build_room_for_batch_with_e123_stack(
                                    p,
                                    i,
                                    rooms.len() - idx,
                                    reserved_wood,
                                    Some(self.public.round),
                                    &mut self.public.card_stacks,
                                )?;
                            }
                        }
                    }
                    let has_c056 = p.played_cards.iter().any(|id| id == "C056");
                    let mut clay_stable_used = false;
                    for (idx, &i) in stables.iter().enumerate() {
                        let remaining_stables = (stables.len() - idx) as u32;
                        let use_clay = match c056_choice {
                            Some(use_clay) => use_clay && !clay_stable_used,
                            None => {
                                has_c056
                                    && !clay_stable_used
                                    && p.supply.clay >= 1
                                    && p.supply.wood < 2 * remaining_stables
                            }
                        };
                        if use_clay && has_c056 && p.supply.clay >= 1 {
                            build_stable_with_clay(p, i, 1)?;
                            clay_stable_used = true;
                        } else {
                            build_stable(p, i)?;
                        }
                    }
                    let remaining = d074::expansion_wood(p, &self.public.card_stacks);
                    d074::record_payment(p, wood_before.saturating_sub(remaining));
                } else {
                    return Err("build details required".into());
                }
            }
            Space::Fencing => match detail {
                Detail::Fence { pastures } => {
                    build_pastures_with_plan(p, pastures, None, substitution_plan)?
                }
                Detail::FenceDetailed {
                    pastures,
                    occupancy,
                } => build_pastures_with_plan(p, pastures, Some(occupancy), substitution_plan)?,
                _ => return Err("pasture details required".into()),
            },
            Space::FamilyGrowthWithRoom | Space::ModestFamilyGrowth => {
                // Round gate for ModestFamilyGrowth must be checked BEFORE any card play
                // (legacy semantics: gate error before paying costs)
                if space == Space::ModestFamilyGrowth && self.public.round < 5 {
                    return Err("modest family growth is only available from round 5".into());
                }
                // Get player reference first for grow check
                let round = self.public.round;
                let extra_residence_slots = self.d085_residence_slots(&self.public.players[id]);
                let p = &mut self.public.players[id];
                // Family growth condition check BEFORE card play (2016 Lookout rules:
                // "family growth first, then minor improvement").
                // The card's own housing space (e.g., B010) must NOT count for this action's room check.
                grow_with_extra_capacity(p, !delivery_nurse, round, extra_residence_slots)?;
                // Growth offers the same explicit alternatives as a normal minor purchase.
                let growth_minor = match detail {
                    Detail::GrowWithMinor { card_id }
                        if matches!(
                            card_id.as_str(),
                            "A064" | "B044" | "B046" | "C044" | "C040" | "C065" | "D006" | "E052"
                        ) =>
                    {
                        return Err(format!("{card_id} requires a selected payment"));
                    }
                    Detail::GrowWithMinor { card_id } => Some((card_id, None, None)),
                    Detail::PlayMinorChoice { card_id, option }
                        if matches!(
                            card_id.as_str(),
                            "A064" | "B044" | "B046" | "C044" | "C040" | "C065" | "D006" | "E052"
                        ) =>
                    {
                        Some((card_id, Some(*option), None))
                    }
                    Detail::PlayMinorCostOption {
                        card_id,
                        cost_option,
                    } if matches!(card_id.as_str(), "B048" | "D080") => {
                        Some((card_id, None, Some(*cost_option)))
                    }
                    _ => None,
                };
                if let Some((card_id, payment, cost_option)) = growth_minor {
                    if !self.card_set.enabled() {
                        return Err("card set not enabled for GrowWithMinor".into());
                    }
                    // D006's explicit 0..=3 exchange uses the same validation
                    // as an ordinary minor purchase, before the growth commits.
                    if card_id == "D006" {
                        let option = payment.ok_or("D006 requires a selected payment")?;
                        let card = self.card_set.definition(card_id).ok_or("unknown card")?;
                        crate::cards::validate_minor_choice_in_context(
                            &self.card_set.definitions,
                            card,
                            &self.public.players[id],
                            crate::cards::CardPlayContext::with_worker_spaces(
                                self.public.round,
                                self.public.used_by_player.get(id),
                            )
                            .with_card_counters(self.public.card_accumulations.get(&id)),
                            substitution_plan,
                            option,
                        )?;
                    }
                    // Validate and pay costs
                    self.pay_for_card_play_with_cost_option(
                        id,
                        card_id,
                        crate::cards::CardKind::MinorImprovement,
                        0,
                        substitution_plan,
                        cost_option,
                    )?;
                    if let Some(option) = payment {
                        let card = self.card_set.definition(card_id).ok_or("unknown card")?;
                        crate::cards::apply_minor_choice(
                            &self.card_set.definitions,
                            card,
                            &mut self.public.players[id],
                            option,
                        )?;
                        let choice_options: Option<Vec<crate::cards::ChoiceGainOption>> =
                            card.effects.iter().find_map(|effect| match effect {
                                crate::cards::CardEffect::OnPlayChoiceGain { options } => {
                                    Some(options.clone())
                                }
                                _ => None,
                            });
                        if let Some(options) = choice_options {
                            if options.is_empty() {
                                return Err("card does not offer an on-play choice".into());
                            }
                            if option >= options.len() {
                                return Err("on-play choice index out of range".into());
                            }
                            crate::cards::apply_choice_gain(
                                &mut self.public.players[id],
                                &options,
                                option,
                            )?;
                        }
                    }
                    // Move card from hand to played
                    let mut ctx = CardMoveCtx {
                        cards: &mut self.cards,
                        players: &mut self.public.players,
                        improvement_market: &mut self.public.improvement_market,
                    };
                    play_from_hand_in_round(&mut ctx, id, card_id, self.public.round)?;
                    self.load_played_card_stacks(id, card_id);
                    // Dispatch Replace/Before phases
                    // FamilyGrowthWithRoom/ModestFamilyGrowth + GrowWithMinor is a family growth action → NOT improvement action path
                    dispatch_play_with_accumulations_and_space(
                        &self.card_set,
                        id,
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
                            id,
                            card_id,
                            None,
                        ),
                        &mut self.event_budget,
                        &mut self.public.card_uses,
                        &self.card_use_limits,
                        &mut self.pending,
                        false, // is_improvement_action
                        Some(space),
                        &self.public.accumulations,
                        &mut self.public.card_stacks,
                        &mut self.public.card_uses_game,
                    )?;
                    self.apply_post_play_engine_effects(id, card_id, Some(space))?;
                } else if !matches!(detail, Detail::None) {
                    return Err("invalid growth details".into());
                }
            }
            Space::FamilyGrowthNoRoom => {
                let round = self.public.round;
                let p = &mut self.public.players[id];
                require_none(detail)?;
                grow(p, false, round)?;
            }
            Space::GrainUtilization => match detail {
                Detail::AgrarianFences {
                    pastures,
                    occupancy,
                    plantings,
                    baking,
                    fence_first,
                } => {
                    if !p.played_cards.iter().any(|id| id == "B026") {
                        return Err("Agrarian Fences must be in play".into());
                    }
                    if !plantings.is_empty() && !baking.is_empty() {
                        return Err("fencing replaces one of sowing or baking".into());
                    }
                    let fence = |p: &mut crate::model::Player| {
                        build_pastures_with_plan(
                            p,
                            pastures,
                            occupancy.as_deref(),
                            substitution_plan,
                        )
                    };
                    if *fence_first {
                        fence(p)?;
                    }
                    if !plantings.is_empty() || !baking.is_empty() {
                        self.execute_work_with_substitution_impl(
                            id,
                            space,
                            &Detail::SowDetailed {
                                plantings: plantings.clone(),
                                baking: baking.clone(),
                            },
                            None,
                            major_or_minor_action,
                            delivery_nurse,
                        )?;
                    }
                    if !*fence_first {
                        fence(&mut self.public.players[id])?;
                    }
                }
                Detail::Sow { plantings, bake } => {
                    if plantings.is_empty() && *bake == 0 {
                        return Err("must sow or bake".into());
                    }
                    let sowed = !plantings.is_empty();
                    crate::sow_hooks::apply_before_sow_gains(
                        &self.card_set,
                        p,
                        &Action {
                            space,
                            detail: detail.clone(),
                        },
                    )?;
                    sow(p, plantings)?;
                    let payload = sowed.then(|| {
                        crate::sow_hooks::SowPayload::from_plantings(
                            p,
                            Some(Space::GrainUtilization),
                            true,
                            plantings,
                            &[],
                        )
                    });
                    if *bake > 0 {
                        self.apply_before_bake_gains_for(id)?;
                    }
                    bake_bread(&mut self.public.players[id], *bake)?;
                    // After-sow trigger fires once the sow resolved (official timing:
                    // after each Sow). An action that only baked never sowed and never fires it.
                    if let Some(payload) = payload {
                        self.dispatch_after_sow_with_payload(id, payload)?;
                    }
                }
                Detail::SowDetailed { plantings, baking } => {
                    if plantings.is_empty() && baking.is_empty() {
                        return Err("must sow or bake".into());
                    }
                    let sowed = !plantings.is_empty();
                    crate::sow_hooks::apply_before_sow_gains(
                        &self.card_set,
                        p,
                        &Action {
                            space,
                            detail: detail.clone(),
                        },
                    )?;
                    sow(p, plantings)?;
                    let payload = sowed.then(|| {
                        crate::sow_hooks::SowPayload::from_plantings(
                            p,
                            Some(Space::GrainUtilization),
                            true,
                            plantings,
                            &[],
                        )
                    });
                    if !baking.is_empty() {
                        self.apply_before_bake_gains_for(id)?;
                    }
                    bake_allocated(&mut self.public.players[id], baking)?;
                    if let Some(payload) = payload {
                        self.dispatch_after_sow_with_payload(id, payload)?;
                    }
                }
                Detail::BakeWithSources { baking } => {
                    if baking.is_empty() {
                        return Err("must bake at least one grain".into());
                    }
                    self.apply_before_bake_gains_for(id)?;
                    baking::bake_registered_sources(
                        self.card_set.card_set(),
                        &mut self.public.players[id],
                        baking,
                    )?;
                }
                _ => return Err("sow/bake details required".into()),
            },
            Space::Cultivation => {
                let (newly_plowed, plantings) = match detail {
                    Detail::Cultivate {
                        plow: cell,
                        plantings,
                    } => (cell.as_slice(), plantings),
                    Detail::CultivateTwo { cells, plantings }
                        if may_plow_two(p, &self.card_set.definitions) =>
                    {
                        (cells.as_slice(), plantings)
                    }
                    _ => return Err("cultivation details required".into()),
                };
                if newly_plowed.is_empty() && plantings.is_empty() {
                    return Err("must cultivate".into());
                }
                {
                    for &cell in newly_plowed {
                        plow(p, cell)?;
                    }
                    let sowed = !plantings.is_empty();
                    crate::sow_hooks::apply_before_sow_gains(
                        &self.card_set,
                        p,
                        &Action {
                            space,
                            detail: detail.clone(),
                        },
                    )?;
                    sow(p, plantings)?;
                    let payload = sowed.then(|| {
                        crate::sow_hooks::SowPayload::from_plantings(
                            p,
                            Some(Space::Cultivation),
                            true,
                            plantings,
                            newly_plowed,
                        )
                    });
                    // Cultivation's plow half is not a sow; the trigger needs
                    // at least one planting.
                    if let Some(payload) = payload {
                        self.dispatch_after_sow_with_payload(id, payload)?;
                    }
                }
            }
            Space::MajorImprovement => match detail {
                Detail::SubstituteBakeBread => {
                    self.apply_c140_substitute_bake_bread(id)?;
                }
                Detail::BakeWithSources { baking } => {
                    self.apply_c140_typed_substitute_bake_bread(id, baking)?;
                }
                // Handle card play first (before borrowing p for the rest)
                Detail::PlayMinor { card_id } | Detail::PlayMinorCostOption { card_id, .. }
                    if self.card_set.enabled() =>
                {
                    let cost_option = match detail {
                        Detail::PlayMinorCostOption { cost_option, .. } => Some(*cost_option),
                        _ => None,
                    };
                    // Fail closed: choice-requiring OnPlayChoiceGain cards
                    // (C007 刈り鋏) must be played through PlayMinorChoice so
                    // the chosen option is action data, never auto-resolved.
                    if let Some(card) = self.card_set.definition(card_id) {
                        let choice_effects =
                            card.effects
                                .iter()
                                .filter(|e| {
                                    matches!(
                                    e,
                                    crate::cards::CardEffect::OnPlayChoiceGain { .. }
                                        | crate::cards::CardEffect::OnPlayChoiceAndBonusGain {
                                            ..
                                        }
                                        | crate::cards::CardEffect::OnPlayPlaceAlternatingPayloads {
                                            ..
                                        }
                                        | crate::cards::CardEffect::OnPlayReturnStablesForGood {
                                            ..
                                        }
                                        | crate::cards::CardEffect::OnPlayPayAlternativeCost {
                                            ..
                                        }
                                        | crate::cards::CardEffect::OnPlayBuyAnimalWithFood {
                                            ..
                                        }
                                        | crate::cards::CardEffect::OnPlayExchangeUpTo { .. }
                                        | crate::cards::CardEffect::OnPlayBarterBuildingResourcesForAnimals {
                                            ..
                                        }
                                )
                                })
                                .count();
                        if choice_effects > 0 {
                            return Err(
                                "card requires a choice: use PlayMinorChoice with the chosen option"
                                    .into(),
                            );
                        }
                    }
                    // Validate and pay costs (use internal fn; cards::play does full legacy for direct callers)
                    self.pay_for_card_play_with_cost_option(
                        id,
                        card_id,
                        crate::cards::CardKind::MinorImprovement,
                        0,
                        substitution_plan,
                        cost_option,
                    )?;
                    // Move card from hand to played
                    let mut ctx = CardMoveCtx {
                        cards: &mut self.cards,
                        players: &mut self.public.players,
                        improvement_market: &mut self.public.improvement_market,
                    };
                    play_from_hand_in_round(&mut ctx, id, card_id, self.public.round)?;
                    self.load_played_card_stacks(id, card_id);
                    // Dispatch Replace/Before phases
                    // MajorImprovement space is a "Major or Minor Improvement"
                    // action; delegated Minor-only grants pass false.
                    dispatch_play_with_accumulations_and_space(
                        &self.card_set,
                        id,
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
                            id,
                            card_id,
                            None,
                        ),
                        &mut self.event_budget,
                        &mut self.public.card_uses,
                        &self.card_use_limits,
                        &mut self.pending,
                        major_or_minor_action, // is_improvement_action
                        Some(space),
                        &self.public.accumulations,
                        &mut self.public.card_stacks,
                        &mut self.public.card_uses_game,
                    )?;
                    self.apply_post_play_engine_effects(id, card_id, Some(space))?;
                }
                Detail::PlayMinorChoice { card_id, option } if self.card_set.enabled() => {
                    // Choice-requiring cards (C007 刈り鋏): validate the option
                    // index against the card's OnPlayChoiceGain options first,
                    // then run the same play chain; the chosen option is
                    // applied after the dispatcher's Before scan (which is a
                    // no-op for OnPlayChoiceGain).
                    let card = self.card_set.definition(card_id).ok_or("unknown card")?;
                    let choice_options: Option<Vec<crate::cards::ChoiceGainOption>> =
                        card.effects.iter().find_map(|e| match e {
                            crate::cards::CardEffect::OnPlayChoiceGain { options } => {
                                Some(options.clone())
                            }
                            _ => None,
                        });
                    let return_stables_spec: Option<(u32, Good, u32)> =
                        card.effects.iter().find_map(|e| match e {
                            crate::cards::CardEffect::OnPlayReturnStablesForGood {
                                max_stables,
                                good,
                                amount_per_stable,
                            } => Some((*max_stables, *good, *amount_per_stable)),
                            _ => None,
                        });
                    if let Some(ref options) = choice_options {
                        if options.is_empty() {
                            return Err("card does not offer an on-play choice".into());
                        }
                        if *option >= options.len() {
                            return Err("on-play choice index out of range".into());
                        }
                    } else if let Some((max_stables, _, _)) = return_stables_spec {
                        if *option > max_stables as usize {
                            return Err("on-play choice index out of range".into());
                        }
                        if *option > self.public.players[id].occupied_stables() {
                            return Err("not enough stables on farm to return".into());
                        }
                    } else if crate::cards::has_minor_choice(card) {
                        // Validate the explicit alternative where the payment
                        // applies it: after the normal pre-cost income has been
                        // credited and the base cost paid, so that B075's wood can
                        // fund B043's choice branch. The detail policies pick the
                        // option against this same projection.
                        if !matches!(card_id.as_str(), "A064" | "C044") {
                            crate::cards::validate_minor_choice_in_context(
                                &self.card_set.definitions,
                                card,
                                &self.public.players[id],
                                crate::cards::CardPlayContext::with_worker_spaces(
                                    self.public.round,
                                    self.public.used_by_player.get(id),
                                )
                                .with_card_counters(self.public.card_accumulations.get(&id)),
                                substitution_plan,
                                *option,
                            )?;
                        }
                    } else {
                        return Err("card does not offer an on-play choice".into());
                    }
                    // Validate and pay costs
                    self.pay_for_card_play(
                        id,
                        card_id,
                        crate::cards::CardKind::MinorImprovement,
                        0,
                        substitution_plan,
                    )?;
                    // Move card from hand to played
                    let mut ctx = CardMoveCtx {
                        cards: &mut self.cards,
                        players: &mut self.public.players,
                        improvement_market: &mut self.public.improvement_market,
                    };
                    play_from_hand_in_round(&mut ctx, id, card_id, self.public.round)?;
                    self.load_played_card_stacks(id, card_id);
                    // Dispatch Replace/Before phases
                    // MajorImprovement + PlayMinorChoice is a "Major or Minor
                    // Improvement" action; delegated Minor-only grants pass false.
                    dispatch_play_with_accumulations_and_space(
                        &self.card_set,
                        id,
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
                            id,
                            card_id,
                            None,
                        ),
                        &mut self.event_budget,
                        &mut self.public.card_uses,
                        &self.card_use_limits,
                        &mut self.pending,
                        major_or_minor_action, // is_improvement_action
                        Some(space),
                        &self.public.accumulations,
                        &mut self.public.card_stacks,
                        &mut self.public.card_uses_game,
                    )?;
                    // Apply the chosen on-play gain or stable-return option
                    // (C007/E076), after any explicit alternative payment that
                    // rides the same option index (C040 ズタ袋 pairs
                    // OnPlayPayAlternativeCost with OnPlayChoiceGain). Cards
                    // carrying only one of the two effects behave as before.
                    if let Some(card) = self.card_set.definition(card_id).cloned() {
                        if crate::cards::has_minor_choice(&card) {
                            crate::cards::apply_minor_choice(
                                &self.card_set.definitions,
                                &card,
                                &mut self.public.players[id],
                                *option,
                            )?;
                        }
                    }
                    if let Some(ref options) = choice_options {
                        crate::cards::apply_choice_gain(
                            &mut self.public.players[id],
                            options,
                            *option,
                        )?;
                    } else if let Some((max_stables, good, amount_per_stable)) = return_stables_spec
                    {
                        crate::cards::apply_return_stables_for_good(
                            &mut self.public.players[id],
                            max_stables,
                            good,
                            amount_per_stable,
                            *option,
                        )?;
                    }
                    self.apply_post_play_engine_effects(id, card_id, Some(space))?;
                }
                Detail::Buy {
                    improvement,
                    instant_bake,
                } => {
                    if *instant_bake > 0 {
                        self.apply_before_bake_gains_for(id)?;
                    }
                    let p = &mut self.public.players[id];
                    buy_improvement_with_e123_stack(
                        p,
                        &mut self.public.improvement_market,
                        &mut self.delayed_well,
                        &mut self.public.well_food_schedule,
                        self.public.round,
                        *improvement,
                        PurchaseArgs {
                            instant_bake: *instant_bake,
                            allocation: None,
                            mode: PurchaseMode::Auto,
                            substitution_plan,
                            card_defs: &self.card_set.definitions,
                            via_minor: false,
                        },
                        None,
                        &mut self.public.card_stacks,
                    )?;
                    crate::card_events::trigger_wares_salesman_for_building_resources(
                        &mut self.public.players,
                        &self.card_set,
                        crate::card_events::building_resources_converted_to_food_by_improvement(
                            *improvement,
                        ),
                        None,
                    );
                    // E156 粘土坑所有者: the built improvement is a 「建設」
                    // event for other players' Claypit Owner (printed cost).
                    crate::card_events::trigger_claypit_owner_improvement(
                        id,
                        &mut self.public.players,
                        &improvement.cost(),
                    )?;
                    // C137 炭焼き: a baking major build is a 「建設」 event for every
                    // seat holding the card; the builder's own seat fires too.
                    crate::card_events::trigger_charcoal_burner_for_major(
                        &mut self.public.players,
                        *improvement,
                    )?;
                }
                Detail::BuyDetailed {
                    improvement,
                    instant_baking,
                } => {
                    if !instant_baking.is_empty() {
                        self.apply_before_bake_gains_for(id)?;
                    }
                    let p = &mut self.public.players[id];
                    buy_improvement_with_e123_stack(
                        p,
                        &mut self.public.improvement_market,
                        &mut self.delayed_well,
                        &mut self.public.well_food_schedule,
                        self.public.round,
                        *improvement,
                        PurchaseArgs {
                            instant_bake: 0,
                            allocation: Some(instant_baking),
                            mode: PurchaseMode::Auto,
                            substitution_plan,
                            card_defs: &self.card_set.definitions,
                            via_minor: false,
                        },
                        None,
                        &mut self.public.card_stacks,
                    )?;
                    crate::card_events::trigger_wares_salesman_for_building_resources(
                        &mut self.public.players,
                        &self.card_set,
                        crate::card_events::building_resources_converted_to_food_by_improvement(
                            *improvement,
                        ),
                        None,
                    );
                    // E156 粘土坑所有者: the built improvement is a 「建設」
                    // event for other players' Claypit Owner (printed cost).
                    crate::card_events::trigger_claypit_owner_improvement(
                        id,
                        &mut self.public.players,
                        &improvement.cost(),
                    )?;
                    // C137 炭焼き: a baking major build is a 「建設」 event for every
                    // seat holding the card; the builder's own seat fires too.
                    crate::card_events::trigger_charcoal_burner_for_major(
                        &mut self.public.players,
                        *improvement,
                    )?;
                }
                Detail::BuyWithMode {
                    improvement,
                    instant_baking,
                    mode,
                } => {
                    if !instant_baking.is_empty() {
                        self.apply_before_bake_gains_for(id)?;
                    }
                    let p = &mut self.public.players[id];
                    buy_improvement_with_e123_stack(
                        p,
                        &mut self.public.improvement_market,
                        &mut self.delayed_well,
                        &mut self.public.well_food_schedule,
                        self.public.round,
                        *improvement,
                        PurchaseArgs {
                            instant_bake: 0,
                            allocation: Some(instant_baking),
                            mode: *mode,
                            substitution_plan,
                            card_defs: &self.card_set.definitions,
                            via_minor: false,
                        },
                        None,
                        &mut self.public.card_stacks,
                    )?;
                    crate::card_events::trigger_wares_salesman_for_building_resources(
                        &mut self.public.players,
                        &self.card_set,
                        crate::card_events::building_resources_converted_to_food_by_improvement(
                            *improvement,
                        ),
                        None,
                    );
                    // E156 粘土坑所有者: the built improvement is a 「建設」
                    // event for other players' Claypit Owner (printed cost).
                    crate::card_events::trigger_claypit_owner_improvement(
                        id,
                        &mut self.public.players,
                        &improvement.cost(),
                    )?;
                    // C137 炭焼き: a baking major build is a 「建設」 event for every
                    // seat holding the card; the builder's own seat fires too.
                    crate::card_events::trigger_charcoal_burner_for_major(
                        &mut self.public.players,
                        *improvement,
                    )?;
                }
                Detail::BuyPair { improvements } => {
                    if !crate::cards::major_pair_build_allowed(
                        &self.card_set,
                        &self.public.players[id].played_cards,
                        *improvements,
                    ) {
                        return Err(
                            "building Joinery and Well together requires a played D026 大工の敷地"
                                .into(),
                        );
                    }
                    let p = &mut self.public.players[id];
                    buy_major_pair(
                        p,
                        &mut self.public.improvement_market,
                        &mut self.delayed_well,
                        &mut self.public.well_food_schedule,
                        self.public.round,
                        *improvements,
                        substitution_plan,
                        &self.card_set.definitions,
                        &mut self.public.card_stacks,
                    )?;
                    for &improvement in improvements.iter() {
                        crate::card_events::trigger_wares_salesman_for_building_resources(
                            &mut self.public.players,
                            &self.card_set,
                            crate::card_events::building_resources_converted_to_food_by_improvement(
                                improvement,
                            ),
                            None,
                        );
                        crate::card_events::trigger_claypit_owner_improvement(
                            id,
                            &mut self.public.players,
                            &improvement.cost(),
                        )?;
                        crate::card_events::trigger_charcoal_burner_for_major(
                            &mut self.public.players,
                            improvement,
                        )?;
                    }
                }
                // B103: declining the Major Improvement (Major-or-Minor) action.
                Detail::None if self.b103_owner(id) => {
                    self.apply_b103_decline(
                        id,
                        crate::card_special_ops::ImprovementActionTier::MajorOrMinor,
                    )?;
                }
                _ => return Err("improvement required".into()),
            },
            Space::HouseRedevelopment => match detail {
                Detail::BakeWithSources { baking } => {
                    if frame_builder_renovation {
                        renovate_for_action_with_frame_builder(
                            p,
                            &self.card_set,
                            wood_renovation,
                            renovation_target,
                            &mut self.public.card_stacks,
                        )?;
                    } else {
                        renovate_for_action_with_e123_stack(
                            p,
                            &self.card_set,
                            wood_renovation,
                            renovation_target,
                            &mut self.public.card_stacks,
                        )?;
                    }
                    self.apply_c140_typed_substitute_bake_bread(id, baking)?;
                }
                Detail::SubstituteBakeBread => {
                    if frame_builder_renovation {
                        renovate_for_action_with_frame_builder(
                            p,
                            &self.card_set,
                            wood_renovation,
                            renovation_target,
                            &mut self.public.card_stacks,
                        )?;
                    } else {
                        renovate_for_action_with_e123_stack(
                            p,
                            &self.card_set,
                            wood_renovation,
                            renovation_target,
                            &mut self.public.card_stacks,
                        )?;
                    }
                    self.apply_c140_substitute_bake_bread(id)?;
                }
                Detail::Renovate {
                    bonus_improvement,
                    instant_bake,
                    pastures,
                } => {
                    if !pastures.is_empty() {
                        return Err("no fences on house redevelopment".into());
                    }
                    if frame_builder_renovation {
                        renovate_for_action_with_frame_builder(
                            p,
                            &self.card_set,
                            wood_renovation,
                            renovation_target,
                            &mut self.public.card_stacks,
                        )?;
                    } else {
                        renovate_for_action_with_e123_stack(
                            p,
                            &self.card_set,
                            wood_renovation,
                            renovation_target,
                            &mut self.public.card_stacks,
                        )?;
                    }
                    if let Some(i) = bonus_improvement {
                        if *instant_bake > 0 {
                            self.apply_before_bake_gains_for(id)?;
                        }
                        let p = &mut self.public.players[id];
                        buy_improvement_on_space_with_e123_stack(
                            p,
                            &mut self.public.improvement_market,
                            &mut self.delayed_well,
                            &mut self.public.well_food_schedule,
                            self.public.round,
                            *i,
                            PurchaseArgs {
                                instant_bake: *instant_bake,
                                allocation: None,
                                mode: PurchaseMode::Auto,
                                substitution_plan,
                                card_defs: &self.card_set.definitions,
                                via_minor: false,
                            },
                            Some(Space::HouseRedevelopment),
                            &mut self.public.card_stacks,
                        )?;
                        crate::card_events::trigger_wares_salesman_for_building_resources(
                            &mut self.public.players,
                            &self.card_set,
                            crate::card_events::building_resources_converted_to_food_by_improvement(
                                *i,
                            ),
                            None,
                        );
                        // E156 粘土坑所有者: the built improvement is a 「建設」
                        // event for other players' Claypit Owner (printed cost).
                        crate::card_events::trigger_claypit_owner_improvement(
                            id,
                            &mut self.public.players,
                            &i.cost(),
                        )?;
                        // C137 炭焼き: a baking major build is a 「建設」 event for every
                        // seat holding the card; the builder's own seat fires too.
                        crate::card_events::trigger_charcoal_burner_for_major(
                            &mut self.public.players,
                            *i,
                        )?;
                    } else if *instant_bake > 0 {
                        return Err("instant bake without oven".into());
                    }
                }
                Detail::RenovateAndPlayMinor { card_id, pastures } => {
                    if !pastures.is_empty() {
                        return Err("no fences on house redevelopment".into());
                    }
                    if frame_builder_renovation {
                        renovate_for_action_with_frame_builder(
                            p,
                            &self.card_set,
                            wood_renovation,
                            renovation_target,
                            &mut self.public.card_stacks,
                        )?;
                    } else {
                        renovate_for_action_with_e123_stack(
                            p,
                            &self.card_set,
                            wood_renovation,
                            renovation_target,
                            &mut self.public.card_stacks,
                        )?;
                    }
                    // Playing a hand minor after the renovation is a "Major or
                    // Minor Improvement" action, so A109 fires (Issue #390).
                    self.play_minor_after_renovation(
                        id,
                        card_id,
                        Some(Space::HouseRedevelopment),
                        substitution_plan,
                    )?;
                }
                Detail::RenovateDetailed {
                    bonus_improvement,
                    instant_baking,
                    purchase_mode,
                    pastures,
                    occupancy,
                } => {
                    if !pastures.is_empty() || occupancy.is_some() {
                        return Err("fencing is not allowed on house redevelopment".into());
                    }
                    if frame_builder_renovation {
                        renovate_for_action_with_frame_builder(
                            p,
                            &self.card_set,
                            wood_renovation,
                            renovation_target,
                            &mut self.public.card_stacks,
                        )?;
                    } else {
                        renovate_for_action_with_e123_stack(
                            p,
                            &self.card_set,
                            wood_renovation,
                            renovation_target,
                            &mut self.public.card_stacks,
                        )?;
                    }
                    if let Some(improvement) = bonus_improvement {
                        if !instant_baking.is_empty() {
                            self.apply_before_bake_gains_for(id)?;
                        }
                        let p = &mut self.public.players[id];
                        buy_improvement_on_space_with_e123_stack(
                            p,
                            &mut self.public.improvement_market,
                            &mut self.delayed_well,
                            &mut self.public.well_food_schedule,
                            self.public.round,
                            *improvement,
                            PurchaseArgs {
                                instant_bake: 0,
                                allocation: Some(instant_baking),
                                mode: *purchase_mode,
                                substitution_plan,
                                card_defs: &self.card_set.definitions,
                                via_minor: false,
                            },
                            Some(Space::HouseRedevelopment),
                            &mut self.public.card_stacks,
                        )?;
                        crate::card_events::trigger_wares_salesman_for_building_resources(
                            &mut self.public.players,
                            &self.card_set,
                            crate::card_events::building_resources_converted_to_food_by_improvement(
                                *improvement,
                            ),
                            None,
                        );
                        // E156 粘土坑所有者: the built improvement is a 「建設」
                        // event for other players' Claypit Owner (printed cost).
                        crate::card_events::trigger_claypit_owner_improvement(
                            id,
                            &mut self.public.players,
                            &improvement.cost(),
                        )?;
                        // C137 炭焼き: a baking major build is a 「建設」 event for every
                        // seat holding the card; the builder's own seat fires too.
                        crate::card_events::trigger_charcoal_burner_for_major(
                            &mut self.public.players,
                            *improvement,
                        )?;
                    } else if !instant_baking.is_empty() || *purchase_mode != PurchaseMode::Auto {
                        return Err(
                            "improvement detail supplied without a bonus improvement".into()
                        );
                    }
                }
                _ => return Err("renovation details required".into()),
            },
            Space::FarmRedevelopment => match detail {
                Detail::Renovate {
                    bonus_improvement,
                    instant_bake,
                    pastures,
                } => {
                    if bonus_improvement.is_some() || *instant_bake > 0 {
                        return Err("no improvement on farm redevelopment".into());
                    }
                    if frame_builder_renovation {
                        renovate_for_action_with_frame_builder(
                            p,
                            &self.card_set,
                            wood_renovation,
                            renovation_target,
                            &mut self.public.card_stacks,
                        )?;
                    } else {
                        renovate_for_action_with_e123_stack(
                            p,
                            &self.card_set,
                            wood_renovation,
                            renovation_target,
                            &mut self.public.card_stacks,
                        )?;
                    }
                    if !pastures.is_empty() {
                        build_pastures_with_plan_on_space(
                            p,
                            pastures,
                            None,
                            substitution_plan,
                            Some(Space::FarmRedevelopment),
                        )?;
                    }
                }
                Detail::RenovateDetailed {
                    bonus_improvement,
                    instant_baking,
                    purchase_mode,
                    pastures,
                    occupancy,
                } => {
                    if bonus_improvement.is_some()
                        || !instant_baking.is_empty()
                        || *purchase_mode != PurchaseMode::Auto
                        || (pastures.is_empty() && occupancy.is_some())
                    {
                        return Err("only fencing follows farm redevelopment".into());
                    }
                    if frame_builder_renovation {
                        renovate_for_action_with_frame_builder(
                            p,
                            &self.card_set,
                            wood_renovation,
                            renovation_target,
                            &mut self.public.card_stacks,
                        )?;
                    } else {
                        renovate_for_action_with_e123_stack(
                            p,
                            &self.card_set,
                            wood_renovation,
                            renovation_target,
                            &mut self.public.card_stacks,
                        )?;
                    }
                    if !pastures.is_empty() {
                        build_pastures_with_plan_on_space(
                            p,
                            pastures,
                            occupancy.as_deref(),
                            substitution_plan,
                            Some(Space::FarmRedevelopment),
                        )?;
                    }
                }
                _ => return Err("renovation details required".into()),
            },
            Space::SheepMarket | Space::PigMarket | Space::CattleMarket | Space::AnimalMarket => {
                if let Detail::Animals(plan) = detail {
                    let species = match space {
                        Space::SheepMarket => Some(Animal::Sheep),
                        Space::PigMarket => Some(Animal::Boar),
                        Space::CattleMarket => Some(Animal::Cattle),
                        _ => None,
                    };
                    if let Some(kind) = species {
                        if plan.animal != kind {
                            return Err("wrong species".into());
                        }
                    }
                    let quantity = if space == Space::AnimalMarket {
                        if plan.animal == Animal::Cattle {
                            p.supply.pay(Good::Food, 1)?;
                        } else if plan.animal == Animal::Sheep {
                            p.supply.food += 1;
                        }
                        1
                    } else {
                        self.public.animal_accumulations.remove(&space).unwrap_or(0)
                    };
                    place_animals(p, plan, quantity, &self.card_set.definitions)?;
                    // A153/B154: market/accumulation acquisition completed —
                    // the spec trigger `after_animal_acquisition` evaluates
                    // after every acquisition route.
                    crate::card_events::award_animal_acquisition_bonuses(&self.card_set, p)?;
                } else {
                    return Err("animal placement required".into());
                }
            }
        }
        // Collect any heterogeneous / bonus goods placed on this action space
        // (Issue #794: e.g. C093, C114, C130, D101, E015). Fast-paths when
        // `space_extra_goods` is empty.
        crate::accum_hetero_ops::collect_space_extra_goods(&mut self.public, id, space);
        // End of a worker action: a space that shrank during the action (a
        // field sown on under A011, grain spent under C086, a pasture removed
        // under B011/C012) has already returned its surplus animals to the
        // general supply.
        crate::card_animal_hold::enforce_capacity(
            &mut self.public.players[id],
            &self.card_set.definitions,
        );
        Ok(())
    }
}

#[cfg(test)]
mod b024_tests {
    use super::*;
    use crate::cards::{card_definition, verified_basic_card_set, CardKind};

    fn ready() -> Game {
        let mut set = verified_basic_card_set(2).unwrap();
        if set.definition("B024").is_none() {
            set.definitions.push(card_definition("B024").unwrap());
        }
        let ids = |kind| {
            set.definitions
                .iter()
                .filter(move |c| c.kind == kind && c.id != "B024")
                .map(|c| c.id.clone())
        };
        let mut occ = ids(CardKind::Occupation);
        let mut minor = std::iter::once("B024".to_owned()).chain(ids(CardKind::MinorImprovement));
        let hands = (0..2)
            .map(|_| occ.by_ref().take(7).chain(minor.by_ref().take(7)).collect())
            .collect();
        let mut g = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 2,
                additional_action_space_enabled: true,
            },
            set,
            hands,
            0,
        )
        .unwrap();
        use Space::*;
        for space in [
            ReedBank,
            GrainSeeds,
            MeetingPlace,
            Fishing,
            Forest,
            GrainSeeds,
            DayLaborer,
            Fishing,
        ] {
            let detail = if space == MeetingPlace {
                Detail::PlayMinor {
                    card_id: "B024".into(),
                }
            } else {
                Detail::None
            };
            g.apply(Action { space, detail }).unwrap();
        }
        assert!(g.public.players[0].played_cards.iter().any(|c| c == "B024"));
        assert_eq!(g.public.active_player, 0);
        assert_eq!(g.public.animal_accumulations.get(&SheepMarket), Some(&1));
        g
    }

    fn sheep() -> Action {
        let mut plan = AnimalPlan::discard_all(Animal::Sheep, 0);
        plan.pet = true;
        Action {
            space: Space::SheepMarket,
            detail: Detail::Animals(plan),
        }
    }

    fn declare(g: &mut Game) {
        let action = FreeAction::CardAnytime {
            card_id: "B024".into(),
            effect_index: 0,
            payload: AnytimePayload::Simple,
        };
        assert!(g.legal_anytime_actions(0).contains(&action));
        g.apply_free(0, action.clone()).unwrap();
        assert!(g.apply_free(0, action).is_err());
    }

    fn forest() -> Action {
        Action {
            space: Space::Forest,
            detail: Detail::None,
        }
    }

    #[test]
    fn optional_and_market_first() {
        let mut g = ready();
        let mut decline = g.clone();
        decline.apply(forest()).unwrap();
        assert_eq!(decline.public.active_player, 1);
        declare(&mut g);
        g.apply(sheep()).unwrap();
        assert_eq!(g.public.active_player, 0);
        g.apply(forest()).unwrap();
        assert_eq!(g.public.active_player, 1);
    }

    #[test]
    fn market_second_survives_replay_and_blocks_sharing() {
        let mut g = ready();
        declare(&mut g);
        g.apply(forest()).unwrap();
        let mut g = Game::load_json(&g.save_json().unwrap()).unwrap();
        assert_eq!(g.available_spaces(), vec![Space::SheepMarket]);
        let mut shared = g.clone();
        if shared.card_set.definition("B151").is_none() {
            let mut set = shared.card_set.card_set().clone();
            set.definitions.push(card_definition("B151").unwrap());
            shared.replace_card_set(set);
        }
        shared.public.players[0].played_cards.push("B151".into());
        assert!(shared.little_peasant_active(0));
        assert!(!shared.legal_spaces().contains(&Space::Forest));
        assert!(shared.apply(forest()).is_err());
        g.apply(sheep()).unwrap();
        assert_eq!(g.public.active_player, 1);
    }
}

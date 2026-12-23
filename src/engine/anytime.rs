//! Anytime (`FreeAction`) validation, legality, and execution.
//! Split from `src/engine.rs` with no behavior changes.

use super::*;
use crate::pending::{PendingDecision, PendingKind};

impl Game {
    /// Read-only legality probe for free actions. Reuse the *same* transactional
    /// path as `apply_free`, including its invariant checks, so the probe
    /// cannot disagree with the committed rule engine. No events or state are
    /// added to `self` (only to the discarded clone).
    pub fn validate_free(&self, player: usize, free: &FreeAction) -> Result<()> {
        let mut probe = self.search_clone();
        probe.apply_free(player, free.clone())
    }

    /// Current V10 action window for `player`.
    ///
    /// Deterministic and observation-independent: depends only on public phase,
    /// active player, and pending state.
    ///
    /// Design basis (同種の仕組みを持つ著名なOSS公式資料との比較):
    /// - boardgame.io（オープンソースのターン制ゲームエンジン）: 手番プレイヤー
    ///   (`ctx.currentPlayer` / `turn.activePlayer`) のみが移動を発行でき、フェーズ
    ///   (`turn.phase`) で許可される動きを段階付けする（https://boardgame.io/,
    ///   https://github.com/boardgameio/boardgame.io）。
    ///   取り入れる点: アクション窓を「手番プレイヤー」と「フェーズ」でゲートし、
    ///   他プレイヤーの任意介入を閉じる。本実装では非アクティブプレイヤーに
    ///   常に `Closed` を返す。
    ///   取り入れない点: boardgame.io には「保留中の決定が無制限の自由アクション窓を
    ///   開く」モデルはなく、移動はターン単位で発行される。アグリコラの V10
    ///   いつでもアクションはカード所有者に帰属し窓に限定されるため、優先パス
    ///   や同時処理モデルは採用しない。
    /// Key design:
    /// - When a pending decision exists, only the active player may have an open window.
    /// - Non-active players always get `Closed` to prevent arbitrary intervention.
    /// - `FeedingPhase` and `RoundBoundary` are determined from the game state,
    ///   not stubbed as always-`Closed`.
    pub fn current_action_window(&self, player: usize) -> ActionWindow {
        if self.public.finished || player >= self.public.players.len() {
            return ActionWindow::Closed;
        }
        // Non-active players: always Closed when pending to prevent intervention.
        // Active player: determine window from game state.
        if self.public.active_player != player {
            return ActionWindow::Closed;
        }
        // Active player's turn: determine window from phase/pending state.
        if self.pending.is_some() {
            // Active player with pending: still have window open for legitimate actions.
            // Determine phase-based window.
            return self.action_window_from_pending();
        }
        // No pending: normal turn-based window.
        ActionWindow::OwnTurnBeforeWork
    }

    /// Determine the action window when a pending decision is active,
    /// based on the current game phase.
    fn action_window_from_pending(&self) -> ActionWindow {
        // Check if we're in the feeding phase (after a harvest, before round start).
        // In Agricola, the feeding phase occurs after each harvest when animals need to be fed.
        // We determine this from the round state and harvest status.
        if self.is_in_feeding_phase() {
            return ActionWindow::FeedingPhase { player: player };
        }
        // Check if we're at a round boundary.
        if self.is_at_round_boundary() {
            return ActionWindow::RoundBoundary { player: player };
        }
        // Default to OwnTurnBeforeWork for active player during pending.
        ActionWindow::OwnTurnBeforeWork
    }

    /// Check if the game is in the feeding phase.
    ///
    /// The feeding phase occurs after a harvest, before the round starts, when
    /// players must confirm how to feed their animals. In the engine this is
    /// signaled exactly by a pending [`PendingKind::HarvestFeedingPlans`]
    /// decision, so the window is derived from the pending decision rather than
    /// a round/animals heuristic.
    fn is_in_feeding_phase(&self) -> bool {
        matches!(
            self.pending,
            Some(PendingDecision {
                kind: PendingKind::HarvestFeedingPlans { .. },
                ..
            })
        )
    }

    /// Check if the game is at a round boundary.
    ///
    /// A round boundary occurs between rounds, when round-boundary offers
    /// (e.g. `B070`, `E102`) are resolved before the next round's work begins.
    /// In the engine this is signaled exactly by a pending
    /// [`PendingKind::RoundBoundary`] continuation.
    fn is_at_round_boundary(&self) -> bool {
        matches!(
            self.pending,
            Some(PendingDecision {
                kind: PendingKind::RoundBoundary(..),
                ..
            })
        )
    }

    /// Whether executing `free` crosses an irreversible hard-commit boundary
    /// (preventing Undo across it).
    pub fn is_hard_commit(&self, free: &FreeAction) -> bool {
        match free {
            FreeAction::CardAnytime {
                card_id,
                effect_index,
                ..
            } => self
                .card_set
                .definition(card_id)
                .and_then(|def| def.effects.get(usize::from(*effect_index)))
                .is_some_and(|eff| {
                    matches!(
                        eff,
                        crate::cards::CardEffect::Anytime(spec)
                            if spec.commit_boundary
                                == crate::cards::CommitBoundary::HardCommitImmediate
                    )
                }),
            _ => false,
        }
    }

    /// Enumerate canonical legal V10 `FreeAction::CardAnytime` moves for
    /// `player` in the current window. Depends strictly on `self.public` and
    /// `self.card_set` (never on hidden hands or undealt decks).
    pub fn legal_anytime_actions(&self, player: usize) -> Vec<FreeAction> {
        let window = self.current_action_window(player);
        if window == ActionWindow::Closed
            || self.free_actions_this_turn >= MAX_FREE_ACTIONS_PER_TURN
        {
            return Vec::new();
        }
        let Some(p) = self.public.players.get(player) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for card_id in &p.played_cards {
            let Some(def) = self.card_set.definition(card_id) else {
                continue;
            };
            for (idx, effect) in def.effects.iter().enumerate() {
                let Ok(effect_index) = u8::try_from(idx) else {
                    continue;
                };
                let crate::cards::CardEffect::Anytime(spec) = effect else {
                    continue;
                };
                if !spec
                    .allowed_windows
                    .iter()
                    .any(|allowed| window.matches_spec(*allowed))
                {
                    continue;
                }
                if !self.anytime_frequency_available(player, card_id, spec.frequency) {
                    continue;
                }
                match &spec.action {
                    crate::cards::AnytimeActionKind::ExchangeFarmAnimal(rule) => {
                        if rule.card_id == *card_id {
                            for choice in rule.legal_choices(p, &self.card_set.definitions) {
                                out.push(FreeAction::CardAnytime {
                                    card_id: card_id.clone(),
                                    effect_index,
                                    payload: AnytimePayload::FarmAnimalExchange(choice),
                                });
                            }
                        }
                    }
                    crate::cards::AnytimeActionKind::Exchange { rates, .. } => {
                        for (rate_idx, rate) in rates.iter().enumerate() {
                            let Ok(rate_idx_u8) = u8::try_from(rate_idx) else {
                                continue;
                            };
                            if rate
                                .cost
                                .iter()
                                .all(|(good, amt)| p.supply.get(*good) >= *amt)
                            {
                                let payload = if rates.len() == 1 {
                                    AnytimePayload::Quantity(1)
                                } else {
                                    AnytimePayload::RateMix(vec![(rate_idx_u8, 1)])
                                };
                                out.push(FreeAction::CardAnytime {
                                    card_id: card_id.clone(),
                                    effect_index,
                                    payload,
                                });
                            }
                        }
                    }
                    crate::cards::AnytimeActionKind::DepositToCard { good, .. } => {
                        if p.supply.get(*good) >= 1 {
                            out.push(FreeAction::CardAnytime {
                                card_id: card_id.clone(),
                                effect_index,
                                payload: AnytimePayload::Quantity(1),
                            });
                        }
                    }
                    crate::cards::AnytimeActionKind::SpendCardCounterForMajorImprovement {
                        cost,
                    } => {
                        let stored = self.card_counter_total(player, card_id);
                        if stored >= *cost {
                            for imp in &self.public.improvement_market {
                                out.push(FreeAction::CardAnytime {
                                    card_id: card_id.clone(),
                                    effect_index,
                                    payload: AnytimePayload::ActionDetail(Box::new(Detail::Buy {
                                        improvement: *imp,
                                        instant_bake: 0,
                                    })),
                                });
                            }
                        }
                    }
                    crate::cards::AnytimeActionKind::PlaceOnFutureRoundSpaces {
                        cost,
                        targets,
                        ..
                    } => {
                        let has_target = targets
                            .resolve(self.public.round, p)
                            .into_iter()
                            .flatten()
                            .any(|r| r <= 14);
                        let can_pay = cost.iter().all(|(good, amt)| p.supply.get(*good) >= *amt);
                        if has_target && can_pay {
                            out.push(FreeAction::CardAnytime {
                                card_id: card_id.clone(),
                                effect_index,
                                payload: AnytimePayload::Simple,
                            });
                        }
                    }
                    crate::cards::AnytimeActionKind::RenovateToStone { extra_cost } => {
                        if p.house != House::Stone {
                            let mut needed: BTreeMap<Good, u32> = BTreeMap::new();
                            *needed.entry(Good::Reed).or_insert(0) += 1;
                            *needed.entry(Good::Stone).or_insert(0) += p.rooms() as u32;
                            for (good, amt) in extra_cost {
                                *needed.entry(*good).or_insert(0) += *amt;
                            }
                            if needed.iter().all(|(good, amt)| p.supply.get(*good) >= *amt) {
                                out.push(FreeAction::CardAnytime {
                                    card_id: card_id.clone(),
                                    effect_index,
                                    payload: AnytimePayload::Simple,
                                });
                            }
                        }
                    }
                    crate::cards::AnytimeActionKind::ClearFieldAndPlow {
                        requires_cultivated_fields,
                        fields_to_clear,
                        plow_amount,
                    } => {
                        let planted = p
                            .farm
                            .iter()
                            .filter(|c| {
                                matches!(
                                    c.tile,
                                    Tile::Field {
                                        crop: Some(_),
                                        remaining
                                    } if remaining >= 1
                                )
                            })
                            .count();
                        if *fields_to_clear == 1
                            && *plow_amount == 1
                            && planted >= usize::from(*requires_cultivated_fields)
                        {
                            for (clear_field, clear_cell) in p.farm.iter().enumerate() {
                                if !matches!(
                                    clear_cell.tile,
                                    Tile::Field {
                                        crop: Some(_),
                                        remaining
                                    } if remaining >= 1
                                ) {
                                    continue;
                                }
                                for (plow_cell, plow_target) in p.farm.iter().enumerate() {
                                    if !matches!(plow_target.tile, Tile::Empty)
                                        || plow_target.stable
                                    {
                                        continue;
                                    }
                                    if crate::cards::future_site_locked(p, plow_cell) {
                                        continue;
                                    }
                                    if p.farm_fields() > 0
                                        && !neighbors(plow_cell)
                                            .iter()
                                            .any(|&j| matches!(p.farm[j].tile, Tile::Field { .. }))
                                    {
                                        continue;
                                    }
                                    out.push(FreeAction::CardAnytime {
                                        card_id: card_id.clone(),
                                        effect_index,
                                        payload: AnytimePayload::FieldClearAndPlow {
                                            clear_field,
                                            plow_cell,
                                        },
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }
        out
    }

    fn anytime_frequency_available(
        &self,
        player: usize,
        card_id: &str,
        frequency: crate::cards::AnytimeFrequency,
    ) -> bool {
        match frequency {
            crate::cards::AnytimeFrequency::Unlimited => true,
            crate::cards::AnytimeFrequency::OncePerTurn => {
                self.card_uses_turn
                    .get(&(player, card_id.to_owned()))
                    .copied()
                    .unwrap_or(0)
                    == 0
            }
            crate::cards::AnytimeFrequency::OncePerRound => {
                self.public.card_uses.get(card_id).copied().unwrap_or(0) == 0
            }
            crate::cards::AnytimeFrequency::OncePerGame => {
                self.public
                    .card_uses_game
                    .get(card_id)
                    .copied()
                    .unwrap_or(0)
                    == 0
            }
        }
    }

    fn card_counter_total(&self, player: usize, card_id: &str) -> u32 {
        self.public
            .card_accumulations
            .get(&player)
            .and_then(|cards| cards.get(card_id))
            .map(|goods| goods.values().copied().sum())
            .unwrap_or(0)
    }

    /// Execute a free action with full transactional rollback and `Transition`
    /// reporting (`docs/vocab-design/anytime-free-actions.md` §6.3).
    pub fn apply_free_with_transition(
        &mut self,
        player: usize,
        free: FreeAction,
    ) -> Result<crate::pending::Transition> {
        if self.public.finished || player >= self.public.players.len() {
            return Err("not an active game/player".into());
        }
        if self.pending.is_some() {
            return Err("pending decision must be resolved before new action".into());
        }
        if self.free_actions_this_turn >= MAX_FREE_ACTIONS_PER_TURN {
            return Err("maximum free actions per turn exceeded".into());
        }
        let mut next = self.clone();
        let record = self.record_events;
        let before = if record {
            self.state_hash()
        } else {
            String::new()
        };
        // Same per-action budget reset as apply_with_plans.
        next.event_budget = crate::model::DEFAULT_EVENT_BUDGET;
        let is_card_anytime = matches!(free, FreeAction::CardAnytime { .. });
        next.execute_free(player, &free)?;
        if is_card_anytime {
            next.dispatch_room_build_rewards(player, &self.public.players[player])?;
        }
        next.free_actions_this_turn = next
            .free_actions_this_turn
            .checked_add(1)
            .ok_or("free action counter overflow")?;
        if is_card_anytime {
            crate::validation::check_card_anytime_or_full(&next, self, player)?;
        } else {
            crate::validation::check_free_action_or_full(&next, self, player)?;
        }
        if record {
            let after = next.state_hash();
            next.log.events.push(Event {
                player: Some(player),
                kind: "free".into(),
                payload: serde_json::to_value(RecordedAction::Free {
                    player,
                    action: free,
                })
                .map_err(|e| e.to_string())?,
                before,
                after,
            });
        }
        let transition = match next.pending.clone() {
            Some(decision) => crate::pending::Transition::Paused(Box::new(decision)),
            None => crate::pending::Transition::Completed,
        };
        *self = next;
        Ok(transition)
    }

    pub fn apply_free(&mut self, player: usize, free: FreeAction) -> Result<()> {
        self.apply_free_with_transition(player, free).map(|_| ())
    }

    fn execute_free(&mut self, id: usize, act: &FreeAction) -> Result<()> {
        let p = &mut self.public.players[id];
        match act {
            FreeAction::ConvertCrop { good, quantity } => {
                if !matches!(good, Good::Grain | Good::Vegetable) || *quantity == 0 {
                    return Err("invalid crop conversion".into());
                }
                let food_per_good =
                    match good {
                        Good::Grain => 1,
                        Good::Vegetable => {
                            if p.improvements
                                .iter()
                                .any(|i| matches!(i, Improvement::Hearth4 | Improvement::Hearth5))
                            {
                                3
                            } else if p.improvements.iter().any(|i| {
                                matches!(i, Improvement::Fireplace2 | Improvement::Fireplace3)
                            }) {
                                2
                            } else {
                                1
                            }
                        }
                        _ => return Err("only raw grain/vegetables can be converted".into()),
                    };
                p.supply.pay(*good, *quantity)?;
                p.supply.gain(
                    Good::Food,
                    quantity.checked_mul(food_per_good).ok_or("food overflow")?,
                );
            }
            FreeAction::DiscardGood { good, quantity } => {
                if *quantity == 0 {
                    return Err("discard zero".into());
                }
                p.supply.pay(*good, *quantity)?;
            }
            FreeAction::PlaceWoodOnCard { card_id, quantity } => {
                if *quantity == 0 {
                    return Err("place zero wood".into());
                }
                p.supply.pay(Good::Wood, *quantity)?;
                crate::card_animal_hold::store_wood(p, card_id, *quantity)?;
            }
            FreeAction::CookAnimal {
                animal,
                source,
                quantity,
            } => {
                if *quantity == 0 {
                    return Err("cook zero".into());
                }
                let worth = cook_value(p, *animal).ok_or("no cooking improvement")?;
                take_animals(p, *animal, source, *quantity)?;
                p.supply.food += quantity * worth;
                if *animal == Animal::Sheep {
                    // D036 品種登録 (Breed Registry): converting sheep to food
                    // forfeits its bonus.
                    p.sheep_converted_to_food = true;
                }
                // D056 屠畜場 (Fatstock Stretcher): each cooking conversion of
                // a sheep or wild boar gains 1 additional food.
                crate::d_round_and_cooking_ops::apply_slaughterhouse_bonus(p, *animal, *quantity);
            }
            FreeAction::DiscardAnimal {
                animal,
                source,
                quantity,
            } => {
                if *quantity == 0 {
                    return Err("discard zero".into());
                }
                take_animals(p, *animal, source, *quantity)?;
            }
            FreeAction::RearrangeAnimals {
                pasture,
                stables,
                stable_extras,
                pet,
                cards,
            } => {
                rearrange_animals(
                    p,
                    pasture,
                    stables,
                    stable_extras,
                    *pet,
                    cards,
                    &self.card_set.definitions,
                )?;
                // A shrinking space (a field that was sown on, grain that was
                // spent, a pasture that was removed) returns its surplus
                // animals to the general supply immediately.
                crate::card_animal_hold::enforce_capacity(p, &self.card_set.definitions);
            }
            FreeAction::CardAnytime {
                card_id,
                effect_index,
                payload,
            } => {
                self.execute_card_anytime(id, card_id, *effect_index, payload)?;
            }
        }
        // Same end-of-transaction guarantee as execute_work: any capacity that
        // shrank in this free action (spent grain, removed pasture) has
        // already returned its surplus animals.
        crate::card_animal_hold::enforce_capacity(
            &mut self.public.players[id],
            &self.card_set.definitions,
        );
        Ok(())
    }

    fn execute_card_anytime(
        &mut self,
        id: usize,
        card_id: &str,
        effect_index: u8,
        payload: &AnytimePayload,
    ) -> Result<()> {
        let window = self.current_action_window(id);
        if window == ActionWindow::Closed {
            return Err("anytime free action window is closed for this player".into());
        }
        if !self.public.players[id]
            .played_cards
            .iter()
            .any(|c| c == card_id)
        {
            return Err(format!("player {id} does not own played card {card_id}"));
        }
        let spec = self
            .card_set
            .definition(card_id)
            .and_then(|def| def.effects.get(usize::from(effect_index)))
            .and_then(|eff| match eff {
                crate::cards::CardEffect::Anytime(spec) => Some(spec.clone()),
                _ => None,
            })
            .ok_or_else(|| {
                format!("card {card_id} effect {effect_index} is not an anytime action")
            })?;
        if !spec
            .allowed_windows
            .iter()
            .any(|allowed| window.matches_spec(*allowed))
        {
            return Err("anytime card effect is not allowed in current action window".into());
        }
        if !self.anytime_frequency_available(id, card_id, spec.frequency) {
            return Err(format!("anytime card {card_id} frequency limit reached"));
        }

        match &spec.action {
            crate::cards::AnytimeActionKind::ExchangeFarmAnimal(rule) => {
                let AnytimePayload::FarmAnimalExchange(choice) = payload else {
                    return Err("expected farm animal exchange choice".into());
                };
                if rule.card_id != card_id {
                    return Err("farm animal exchange card mismatch".into());
                }
                rule.apply_choice(
                    &mut self.public.players[id],
                    choice,
                    &self.card_set.definitions,
                )?;
            }
            crate::cards::AnytimeActionKind::Exchange {
                rates,
                allow_batch_quantity,
            } => {
                if rates.is_empty() {
                    return Err("anytime exchange has no configured rates".into());
                }
                let selections: Vec<(usize, u32)> = match payload {
                    AnytimePayload::Simple => vec![(0, 1)],
                    AnytimePayload::Quantity(q) => {
                        if *q == 0 {
                            return Err("anytime exchange quantity must be positive".into());
                        }
                        if *q > 1 && !allow_batch_quantity {
                            return Err(
                                "batch quantity not allowed for this anytime exchange".into()
                            );
                        }
                        vec![(0, *q)]
                    }
                    AnytimePayload::RateMix(entries) => {
                        if entries.is_empty() {
                            return Err("anytime exchange rate_mix must not be empty".into());
                        }
                        let mut seen = BTreeSet::new();
                        let mut total_count: u32 = 0;
                        let mut parsed = Vec::with_capacity(entries.len());
                        for &(rate_idx, count) in entries {
                            if count == 0 {
                                return Err("anytime exchange rate count must be positive".into());
                            }
                            if !seen.insert(rate_idx) {
                                return Err("duplicate rate index in anytime rate_mix".into());
                            }
                            let idx = usize::from(rate_idx);
                            if idx >= rates.len() {
                                return Err("rate index out of range for anytime exchange".into());
                            }
                            total_count = total_count
                                .checked_add(count)
                                .ok_or("anytime exchange count overflow")?;
                            parsed.push((idx, count));
                        }
                        if total_count > 1 && !allow_batch_quantity {
                            return Err(
                                "batch rate_mix not allowed for this anytime exchange".into()
                            );
                        }
                        parsed
                    }
                    _ => return Err("unsupported payload for anytime exchange".into()),
                };
                let mut total_cost: BTreeMap<Good, u32> = BTreeMap::new();
                let mut total_gain: BTreeMap<Good, u32> = BTreeMap::new();
                for (rate_idx, count) in selections {
                    let rate = &rates[rate_idx];
                    for &(good, amt) in &rate.cost {
                        let scaled = amt.checked_mul(count).ok_or("cost overflow")?;
                        let entry = total_cost.entry(good).or_insert(0);
                        *entry = entry.checked_add(scaled).ok_or("cost overflow")?;
                    }
                    for &(good, amt) in &rate.gain {
                        let scaled = amt.checked_mul(count).ok_or("gain overflow")?;
                        let entry = total_gain.entry(good).or_insert(0);
                        *entry = entry.checked_add(scaled).ok_or("gain overflow")?;
                    }
                }
                let p = &mut self.public.players[id];
                for (&good, &amt) in &total_cost {
                    if p.supply.get(good) < amt {
                        return Err(format!("insufficient {good:?} for anytime exchange"));
                    }
                }
                for (good, amt) in total_cost {
                    p.supply.pay(good, amt)?;
                }
                for (good, amt) in total_gain {
                    p.supply.gain(good, amt);
                }
            }
            crate::cards::AnytimeActionKind::DepositToCard {
                good,
                allow_batch_quantity,
            } => {
                let qty = match payload {
                    AnytimePayload::Simple => 1,
                    AnytimePayload::Quantity(q) => {
                        if *q == 0 {
                            return Err("deposit quantity must be positive".into());
                        }
                        if *q > 1 && !allow_batch_quantity {
                            return Err("batch deposit not allowed for this card".into());
                        }
                        *q
                    }
                    _ => return Err("unsupported payload for anytime deposit".into()),
                };
                self.public.players[id].supply.pay(*good, qty)?;
                let entry = self
                    .public
                    .card_accumulations
                    .entry(id)
                    .or_default()
                    .entry(card_id.to_owned())
                    .or_default()
                    .entry(*good)
                    .or_insert(0);
                *entry = entry.checked_add(qty).ok_or("card counter overflow")?;
            }
            crate::cards::AnytimeActionKind::SpendCardCounterForMajorImprovement { cost } => {
                let imp = match payload {
                    AnytimePayload::ActionDetail(detail) => match detail.as_ref() {
                        Detail::Buy { improvement, .. } => *improvement,
                        _ => {
                            return Err(
                                "expected Detail::Buy for major improvement anytime action".into()
                            )
                        }
                    },
                    _ => {
                        return Err(
                            "expected ActionDetail payload for major improvement anytime action"
                                .into(),
                        )
                    }
                };
                let market_pos = self
                    .public
                    .improvement_market
                    .iter()
                    .position(|m| *m == imp)
                    .ok_or("requested major improvement is not in the market")?;
                let stored = self.card_counter_total(id, card_id);
                if stored < *cost {
                    return Err("insufficient goods stored on card".into());
                }
                let mut remaining = *cost;
                if let Some(player_cards) = self.public.card_accumulations.get_mut(&id) {
                    if let Some(goods) = player_cards.get_mut(card_id) {
                        for amt in goods.values_mut() {
                            if remaining == 0 {
                                break;
                            }
                            let take = (*amt).min(remaining);
                            *amt -= take;
                            remaining -= take;
                        }
                        goods.retain(|_, v| *v > 0);
                    }
                    if player_cards.get(card_id).is_some_and(BTreeMap::is_empty) {
                        player_cards.remove(card_id);
                    }
                    if player_cards.is_empty() {
                        self.public.card_accumulations.remove(&id);
                    }
                }
                self.public.improvement_market.remove(market_pos);
                self.public.players[id].improvements.push(imp);
                schedule_after_major_improvement(
                    &mut self.public.players[id],
                    &self.card_set.definitions,
                    self.public.round,
                );
                grant_animals_after_major_improvement(
                    &mut self.public.players[id],
                    &self.card_set.definitions,
                )?;
                if imp == Improvement::Well {
                    for delta in 1..=5u8 {
                        let target = self.public.round + delta;
                        if target <= 14 {
                            self.delayed_well.entry(target).or_default().push(id);
                            self.public
                                .well_food_schedule
                                .entry(target)
                                .or_default()
                                .push(id);
                        }
                    }
                }
                // Spending card counters for a major improvement (E027 貯金箱's
                // anytime free-build window) is a "build" event for E144.
                crate::card_events::trigger_wares_salesman_for_building_resources(
                    &mut self.public.players,
                    &self.card_set,
                    crate::card_events::building_resources_converted_to_food_by_improvement(imp),
                    None,
                );
            }
            crate::cards::AnytimeActionKind::PlaceOnFutureRoundSpaces {
                cost,
                payload: rs_payload,
                targets,
                allow_batch_quantity,
            } => {
                let qty = match payload {
                    AnytimePayload::Simple => 1,
                    AnytimePayload::Quantity(q) => {
                        if *q == 0 {
                            return Err("placement quantity must be positive".into());
                        }
                        if *q > 1 && !allow_batch_quantity {
                            return Err("batch placement not allowed for this card".into());
                        }
                        *q
                    }
                    _ => return Err("unsupported payload for anytime round-space placement".into()),
                };
                let rounds: Vec<u8> = targets
                    .resolve(self.public.round, &self.public.players[id])
                    .into_iter()
                    .flatten()
                    .filter(|&r| r <= 14)
                    .collect();
                if rounds.is_empty() {
                    return Err("no remaining future round spaces to place on".into());
                }
                let mut total_cost: BTreeMap<Good, u32> = BTreeMap::new();
                for &(good, amt) in cost {
                    let scaled = amt.checked_mul(qty).ok_or("cost overflow")?;
                    let entry = total_cost.entry(good).or_insert(0);
                    *entry = entry.checked_add(scaled).ok_or("cost overflow")?;
                }
                let p = &mut self.public.players[id];
                for (&good, &amt) in &total_cost {
                    if p.supply.get(good) < amt {
                        return Err(format!("insufficient {good:?} for round-space placement"));
                    }
                }
                for (good, amt) in total_cost {
                    p.supply.pay(good, amt)?;
                }
                for round in rounds {
                    match *rs_payload {
                        crate::model::RoundSpacePayload::Good { good, amount } => {
                            let scaled = amount.checked_mul(qty).ok_or("payload overflow")?;
                            p.schedule_round_space_delivery(
                                round,
                                card_id,
                                crate::model::RoundSpacePayload::Good {
                                    good,
                                    amount: scaled,
                                },
                            );
                        }
                        crate::model::RoundSpacePayload::Animal { animal, amount } => {
                            let scaled = amount.checked_mul(qty).ok_or("payload overflow")?;
                            p.schedule_round_space_delivery(
                                round,
                                card_id,
                                crate::model::RoundSpacePayload::Animal {
                                    animal,
                                    amount: scaled,
                                },
                            );
                        }
                        other => {
                            for _ in 0..qty {
                                p.schedule_round_space_delivery(round, card_id, other);
                            }
                        }
                    }
                }
            }
            crate::cards::AnytimeActionKind::ClearFieldAndPlow {
                requires_cultivated_fields,
                fields_to_clear,
                plow_amount,
            } => {
                let AnytimePayload::FieldClearAndPlow {
                    clear_field,
                    plow_cell,
                } = payload
                else {
                    return Err("expected field clear and plow payload".into());
                };
                if *fields_to_clear != 1
                    || *plow_amount != 1
                    || usize::from(*requires_cultivated_fields) != 3
                {
                    return Err("unsupported field clear and plow parameters".into());
                }
                let p = &mut self.public.players[id];
                if *plow_cell >= FARM_CELLS
                    || !matches!(p.farm[*plow_cell].tile, Tile::Empty)
                    || p.farm[*plow_cell].stable
                {
                    return Err("field needs empty tile".into());
                }
                if p.farm_fields() > 0
                    && !neighbors(*plow_cell)
                        .iter()
                        .any(|&j| matches!(p.farm[j].tile, Tile::Field { .. }))
                {
                    return Err("field must touch existing field".into());
                }
                if crate::cards::future_site_locked(p, *plow_cell) {
                    return Err("future building site locks this space".into());
                }
                crate::field_crop_batch2_ops::apply_c018_turnplow(
                    &mut p.farm,
                    *clear_field,
                    *plow_cell,
                    true,
                    crate::field_crop_batch2_ops::AnytimeFieldActionPolicy::AnytimeFreeAction,
                )?;
                take_clay_from_cells(p, &[*plow_cell]);
            }
            crate::cards::AnytimeActionKind::RenovateToStone { extra_cost } => {
                if !matches!(payload, AnytimePayload::Simple) {
                    return Err("expected Simple payload for anytime renovation".into());
                }
                let p = &mut self.public.players[id];
                if p.house == House::Stone {
                    return Err("house is already Stone".into());
                }
                let mut total_cost: BTreeMap<Good, u32> = BTreeMap::new();
                *total_cost.entry(Good::Reed).or_insert(0) += 1;
                *total_cost.entry(Good::Stone).or_insert(0) += p.rooms() as u32;
                for &(good, amt) in extra_cost {
                    let entry = total_cost.entry(good).or_insert(0);
                    *entry = entry.checked_add(amt).ok_or("renovation cost overflow")?;
                }
                for (&good, &amt) in &total_cost {
                    if p.supply.get(good) < amt {
                        return Err(format!("insufficient {good:?} for anytime renovation"));
                    }
                }
                for (good, amt) in total_cost {
                    p.supply.pay(good, amt)?;
                }
                p.house = House::Stone;
            }
        }

        match spec.frequency {
            crate::cards::AnytimeFrequency::Unlimited => {}
            crate::cards::AnytimeFrequency::OncePerTurn => {
                *self
                    .card_uses_turn
                    .entry((id, card_id.to_owned()))
                    .or_insert(0) += 1;
            }
            crate::cards::AnytimeFrequency::OncePerRound => {
                *self.public.card_uses.entry(card_id.to_owned()).or_insert(0) += 1;
            }
            crate::cards::AnytimeFrequency::OncePerGame => {
                *self
                    .public
                    .card_uses_game
                    .entry(card_id.to_owned())
                    .or_insert(0) += 1;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::ActionWindow;
    use crate::model::{Config, Game};
    use crate::pending::{PendingDecision, PendingKind};
    use crate::round_boundary::{RoundBoundaryContinuation, RoundBoundaryStage};

    fn fresh_game() -> Game {
        let mut game = Game::new(Config::default());
        game.public.start_player = 0;
        game.public.active_player = 0;
        game
    }

    fn with_pending(game: &mut Game, player: usize, kind: PendingKind) {
        game.pending = Some(PendingDecision::new(
            1,
            player,
            kind,
            game.state_hash(),
            serde_json::Value::Null,
        ));
    }

    /// 手番プレイヤーに pending がない場合は OwnTurnBeforeWork、
    /// 他プレイヤーは Closed（任意介入を許可しない）.
    #[test]
    fn current_action_window_active_player_without_pending_is_own_turn_before_work() {
        let game = fresh_game();
        assert_eq!(
            game.current_action_window(0),
            ActionWindow::OwnTurnBeforeWork
        );
        assert_eq!(game.current_action_window(1), ActionWindow::Closed);
    }

    /// HarvestFeedingPlans の pending 中は FeedingPhase 窓が開き、
    /// 他プレイヤーは介入できない（pending 中でも正当な窓が開く）.
    #[test]
    fn current_action_window_feeding_phase_pending_opens_feeding_window() {
        let mut game = fresh_game();
        with_pending(
            &mut game,
            0,
            PendingKind::HarvestFeedingPlans { plans: vec![] },
        );
        assert_eq!(
            game.current_action_window(0),
            ActionWindow::FeedingPhase { player: 0 }
        );
        assert_eq!(game.current_action_window(1), ActionWindow::Closed);
    }

    /// RoundBoundary の pending 中は RoundBoundary 窓が開き、
    /// 他プレイヤーは介入できない.
    #[test]
    fn current_action_window_round_boundary_pending_opens_round_boundary_window() {
        let mut game = fresh_game();
        with_pending(
            &mut game,
            0,
            PendingKind::RoundBoundary(Box::new(RoundBoundaryContinuation {
                round: game.public.round,
                current_stage: RoundBoundaryStage::BeforeRoundStart,
                remaining: vec![],
                next_decision_id: game.next_decision_id,
            })),
        );
        assert_eq!(
            game.current_action_window(0),
            ActionWindow::RoundBoundary { player: 0 }
        );
        assert_eq!(game.current_action_window(1), ActionWindow::Closed);
    }

    /// それ以外の pending（ChooseGain 等）中は OwnTurnBeforeWork のまま
    /// にし、RoundBoundary/FeedingPhase に誤って分類しない.
    #[test]
    fn current_action_window_other_pending_keeps_own_turn_before_work() {
        let mut game = fresh_game();
        with_pending(
            &mut game,
            0,
            PendingKind::ChooseGain {
                source_card: "TEST".into(),
                options: vec![],
            },
        );
        assert_eq!(
            game.current_action_window(0),
            ActionWindow::OwnTurnBeforeWork
        );
        assert_eq!(game.current_action_window(1), ActionWindow::Closed);
    }
}

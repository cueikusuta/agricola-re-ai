//! Anytime (`FreeAction`) validation, legality, and execution.
//! Split from `src/engine.rs` with no behavior changes.

use super::*;
use crate::cards::per_card_generated::c050;
use crate::cards::per_card_generated::c101;
use crate::cards::{AnytimeActionKind, AnytimeExchange};
use crate::pending::{Continuation, PendingDecision, PendingKind};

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
    /// - Non-active players always get `Closed` to prevent arbitrary intervention.
    /// - When a pending decision exists, `FeedingPhase` and `RoundBoundary` are
    ///   determined from the pending decision rather than stubbed as `Closed`;
    ///   any other pending keeps `Closed`. These two windows only report the
    ///   real phase: no `AnytimeWindowKind` matches them yet, and
    ///   `apply_free` still refuses every free action while a decision is
    ///   pending (the harvest sub-windows stay closed, #2636).
    /// - An ordinary turn starts before work even when rotation skips players
    ///   who have no people left and returns to the same seat. Only an explicit
    ///   continuation of the just-committed placement opens the after-work window.
    ///   This does not add new placement stops or harvest windows (#2636).
    pub fn current_action_window(&self, player: usize) -> ActionWindow {
        if self.public.finished || player >= self.public.players.len() {
            return ActionWindow::Closed;
        }
        // Non-active players: always Closed to prevent arbitrary intervention.
        if self.public.active_player != player {
            return ActionWindow::Closed;
        }
        // Active player's turn: determine window from phase/pending state.
        if self.pending.is_some() {
            if self.is_in_feeding_phase() {
                return ActionWindow::FeedingPhase { player };
            }
            if self.is_in_breeding_phase() {
                return ActionWindow::HarvestBeforeBreeding { player };
            }
            if self.is_at_round_boundary() {
                return ActionWindow::RoundBoundary { player };
            }
            return ActionWindow::Closed;
        }
        if self.public.round_placement_history.retained_work_turn_for == Some(player) {
            ActionWindow::OwnTurnAfterWork
        } else {
            ActionWindow::OwnTurnBeforeWork
        }
    }

    /// V10 timing window for one card's anytime effect. Outside any pending
    /// decision, a non-active player gets the `OtherPlayerTurn` window; the
    /// card's own `allowed_windows` still decides whether a printed "anytime"
    /// effect may use it (C094's confirmed ruling and the printed anytime
    /// cards), while own-turn-only effects stay closed.
    pub(crate) fn anytime_window_for(&self, player: usize, _card_id: &str) -> ActionWindow {
        let window = self.current_action_window(player);
        if window != ActionWindow::Closed {
            return window;
        }
        if !self.public.finished
            && self.pending.is_none()
            && player < self.public.players.len()
            && self.public.active_player != player
        {
            return ActionWindow::OtherPlayerTurn { player };
        }
        ActionWindow::Closed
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
                kind: PendingKind::HarvestFeedingPlans,
                ..
            })
        )
    }

    /// Check if the game is in the harvest breeding phase.
    ///
    /// Signaled by the [`PendingKind::HarvestBreedingPlans`] decision, so the
    /// `HarvestBeforeBreeding` window is reported only for that pending kind.
    fn is_in_breeding_phase(&self) -> bool {
        matches!(
            self.pending,
            Some(PendingDecision {
                kind: PendingKind::HarvestBreedingPlans,
                ..
            })
        )
    }

    /// Check if the game is at a round boundary.
    ///
    /// A round boundary occurs between rounds, when round-boundary offers
    /// (e.g. `B070`, `E102`) are resolved before the next round's work begins.
    /// In the engine this is signaled exactly by a pending
    /// [`Continuation::RoundBoundary`] continuation.
    fn is_at_round_boundary(&self) -> bool {
        matches!(
            self.pending,
            Some(PendingDecision {
                continuation: Continuation::RoundBoundary(..),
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
        // While a decision is pending only the phase windows that can match a
        // card's `allowed_windows` stay open (`FeedingPhase` / `RoundBoundary`
        // / `HarvestBeforeBreeding`); every other pending keeps the probe empty
        // (probe/executor agreement).
        let pending_open = self.pending.is_some();
        if pending_open {
            let window = self.current_action_window(player);
            if !matches!(
                window,
                ActionWindow::FeedingPhase { .. }
                    | ActionWindow::RoundBoundary { .. }
                    | ActionWindow::HarvestBeforeBreeding { .. }
            ) {
                return Vec::new();
            }
        }
        if self.free_actions_this_turn >= MAX_FREE_ACTIONS_PER_TURN {
            return Vec::new();
        }
        let Some(p) = self.public.players.get(player) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        if !pending_open && self.can_declare_lasso(player) {
            out.push(FreeAction::CardAnytime {
                card_id: "B024".into(),
                effect_index: 0,
                payload: AnytimePayload::Simple,
            });
        }
        if !pending_open && self.can_declare_d024(player) {
            out.push(FreeAction::CardAnytime {
                card_id: "D024".into(),
                effect_index: 0,
                payload: AnytimePayload::Simple,
            });
        }
        if !pending_open && self.can_declare_d053(player) {
            out.push(FreeAction::CardAnytime {
                card_id: "D053".into(),
                effect_index: 0,
                payload: AnytimePayload::Simple,
            });
        }
        if !pending_open && self.can_declare_e062(player) {
            out.push(FreeAction::CardAnytime {
                card_id: "E062".into(),
                effect_index: 0,
                payload: AnytimePayload::Simple,
            });
        }
        if !pending_open && self.can_declare_d159(player) {
            out.push(FreeAction::CardAnytime {
                card_id: "D159".into(),
                effect_index: 1,
                payload: AnytimePayload::Simple,
            });
        }
        for card_id in &p.played_cards {
            let Some(def) = self.card_set.definition(card_id) else {
                continue;
            };
            let card_window = self.anytime_window_for(player, card_id);
            if card_window == ActionWindow::Closed {
                continue;
            }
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
                    .any(|allowed| card_window.matches_spec(*allowed))
                {
                    continue;
                }
                if !self.anytime_frequency_available(player, card_id, spec.frequency) {
                    continue;
                }
                match &spec.action {
                    crate::cards::AnytimeActionKind::BuildRoomWithoutPerson {
                        minimum_rooms,
                        stone_only,
                    } => {
                        if p.rooms() >= usize::from(*minimum_rooms)
                            && (!*stone_only || p.house == House::Stone)
                        {
                            for site in 0..FARM_CELLS {
                                if room_build_site_available(p, site) {
                                    out.push(FreeAction::CardAnytime {
                                        card_id: card_id.clone(),
                                        effect_index,
                                        payload: AnytimePayload::FarmCells(vec![site]),
                                    });
                                }
                            }
                        }
                    }
                    AnytimeActionKind::FarmExchange(exchange) => {
                        let choices = match exchange {
                            AnytimeExchange::StableYard { receive_animals } => {
                                c050::choices(p, receive_animals, &self.card_set.definitions)
                            }
                            AnytimeExchange::StallHolder => {
                                if p.supply.grain >= 2 {
                                    vec![AnytimePayload::Simple]
                                } else {
                                    Vec::new()
                                }
                            }
                        };
                        for payload in choices {
                            out.push(FreeAction::CardAnytime {
                                card_id: card_id.clone(),
                                effect_index,
                                payload,
                            });
                        }
                    }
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
                    // D159's Exchange is enumerated only via can_declare_d159
                    // above; the generic enumeration would bypass the buyout.
                    crate::cards::AnytimeActionKind::Exchange { rates, .. } => {
                        if card_id == "D159" {
                            continue;
                        }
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
                    crate::cards::AnytimeActionKind::ExchangeWithPoints { rates, .. } => {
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
                    // E022 ゲストルーム: offer the discard only while the card
                    // still holds the food AND a person token is left in the
                    // personal supply (`family < 5`, the E093/E125 bound).
                    crate::cards::AnytimeActionKind::SpendCardCounterForTemporaryWorker {
                        good,
                        cost,
                    } => {
                        if self.card_counter_amount(player, card_id, *good) >= *cost
                            && p.family < crate::worker_placement_t3_ops::MAX_FAMILY_MEMBERS
                        {
                            out.push(FreeAction::CardAnytime {
                                card_id: card_id.clone(),
                                effect_index,
                                payload: AnytimePayload::Simple,
                            });
                        }
                    }
                    // C115 種まき人 (Sower): take 1 stored reed back to supply
                    // only while the card holds one.
                    crate::cards::AnytimeActionKind::TakeCardCounterToSupply { good } => {
                        if self.card_counter_amount(player, card_id, *good) >= 1 {
                            out.push(FreeAction::CardAnytime {
                                card_id: card_id.clone(),
                                effect_index,
                                payload: AnytimePayload::Simple,
                            });
                        }
                    }
                    // C115 種まき人 (Sower): exchange stored reeds for a Sow
                    // action; offered only when the counter covers the cost and
                    // the owner can actually sow (same gate as E115).
                    crate::cards::AnytimeActionKind::GrantCardCounterForSow { good, cost } => {
                        if self.card_counter_amount(player, card_id, *good) >= *cost
                            && crate::engine::can_sow(p)
                        {
                            out.push(FreeAction::CardAnytime {
                                card_id: card_id.clone(),
                                effect_index,
                                payload: AnytimePayload::Simple,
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
                        // C046 still scores and D106 still allows payment
                        // when no future round remains.
                        if (has_target || matches!(card_id.as_str(), "D106" | "C046")) && can_pay {
                            out.push(FreeAction::CardAnytime {
                                card_id: card_id.clone(),
                                effect_index,
                                payload: AnytimePayload::Simple,
                            });
                        }
                    }
                    crate::cards::AnytimeActionKind::PlaceOnFutureRoundSpacesAnimalCost {
                        animal_choices,
                        targets,
                        ..
                    } => {
                        let has_target = targets
                            .resolve(self.public.round, p)
                            .into_iter()
                            .flatten()
                            .any(|r| r <= 14);
                        let can_pay = animal_choices
                            .iter()
                            .any(|animal| p.animal_count(*animal) >= 1);
                        if has_target && can_pay {
                            for animal in animal_choices {
                                if p.animal_count(*animal) >= 1 {
                                    out.push(FreeAction::CardAnytime {
                                        card_id: card_id.clone(),
                                        effect_index,
                                        payload:
                                            AnytimePayload::PlaceOnFutureRoundSpacesAnimalCost {
                                                animal: *animal,
                                            },
                                    });
                                }
                            }
                        }
                    }
                    crate::cards::AnytimeActionKind::RenovateClayToStone => {
                        let action = FreeAction::CardAnytime {
                            card_id: card_id.clone(),
                            effect_index,
                            payload: AnytimePayload::Simple,
                        };
                        if p.house == House::Clay && self.validate_free(player, &action).is_ok() {
                            out.push(action);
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
                    crate::cards::AnytimeActionKind::RenovateToStoneByMaterial {
                        wood_per_room,
                        clay_per_room,
                    } => {
                        let cost = material_renovation_cost(p, wood_per_room, clay_per_room);
                        if let Ok(needed) = cost {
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
                    crate::cards::AnytimeActionKind::MoveCropBetweenFields { min_source_crops } => {
                        for (from_field, from_cell) in p.farm.iter().enumerate() {
                            if !matches!(
                                from_cell.tile,
                                Tile::Field {
                                    crop: Some(_),
                                    remaining
                                } if remaining >= *min_source_crops
                            ) {
                                continue;
                            }
                            for (to_field, to_cell) in p.farm.iter().enumerate() {
                                if to_field == from_field {
                                    continue;
                                }
                                if !matches!(
                                    to_cell.tile,
                                    Tile::Field {
                                        crop: None,
                                        remaining: 0
                                    }
                                ) {
                                    continue;
                                }
                                out.push(FreeAction::CardAnytime {
                                    card_id: card_id.clone(),
                                    effect_index,
                                    payload: AnytimePayload::MoveCrop {
                                        from_field,
                                        to_field,
                                    },
                                });
                            }
                        }
                    }
                    crate::cards::AnytimeActionKind::ReplaceFieldGrainWithVegetable {
                        grain_cost,
                        vegetable_gain,
                    } => {
                        if *grain_cost == 3 && *vegetable_gain == 1 {
                            for (field, cell) in p.farm.iter().enumerate() {
                                if matches!(
                                    cell.tile,
                                    Tile::Field {
                                        crop: Some(Crop::Grain),
                                        remaining
                                    } if remaining == *grain_cost
                                ) {
                                    out.push(FreeAction::CardAnytime {
                                        card_id: card_id.clone(),
                                        effect_index,
                                        payload: AnytimePayload::FieldGrainToVegetable { field },
                                    });
                                }
                            }
                        }
                    }
                    crate::cards::AnytimeActionKind::DiscardTopFieldVegetable {
                        min_stack,
                        food_gain,
                    } => {
                        // C057 Crudite prints exactly min_stack 2 / food_gain 4;
                        // any other parameters stay fail-closed (no legal move
                        // is enumerated), mirroring the C069 replacement arm.
                        if *min_stack == 2 && *food_gain == 4 {
                            for (field, cell) in p.farm.iter().enumerate() {
                                if matches!(
                                    cell.tile,
                                    Tile::Field {
                                        crop: Some(Crop::Vegetable),
                                        remaining
                                    } if remaining >= *min_stack
                                ) {
                                    out.push(FreeAction::CardAnytime {
                                        card_id: card_id.clone(),
                                        effect_index,
                                        payload: AnytimePayload::FieldVegetableDiscard { field },
                                    });
                                }
                            }
                            for card_field in &p.card_fields {
                                for (slot, planting) in card_field.slots.iter().enumerate() {
                                    if planting.as_ref().is_some_and(|s| {
                                        s.crop.as_crop() == Some(Crop::Vegetable)
                                            && s.remaining >= *min_stack
                                    }) {
                                        out.push(FreeAction::CardAnytime {
                                            card_id: card_id.clone(),
                                            effect_index,
                                            payload: AnytimePayload::CardFieldVegetableDiscard {
                                                card_id: card_field.spec.card_id.clone(),
                                                slot,
                                            },
                                        });
                                    }
                                }
                            }
                        }
                    }
                    crate::cards::AnytimeActionKind::BuildStablesWithoutPerson {
                        cost_per_stable,
                        max_stables_per_use,
                    } => {
                        let max_stables = usize::from(*max_stables_per_use);
                        let p = &self.public.players[player];
                        let sites: Vec<usize> = (0..FARM_CELLS)
                            .filter(|&i| stable_site_available(p, i))
                            .collect();
                        let n = sites.len();
                        // A batch of `k` stables is affordable iff the supply covers
                        // `k` times the per-stable cost and the 4-stable farm limit
                        // still holds. Cost depends only on `k`, not on the sites.
                        let affordable_count = (1..=max_stables.min(n))
                            .rev()
                            .find(|&k| {
                                p.stables_budget_used().saturating_add(k) <= 4
                                    && cost_per_stable.iter().all(|(good, amt)| {
                                        p.supply.get(*good) >= amt.saturating_mul(k as u32)
                                    })
                            })
                            .unwrap_or(0);
                        for mask in 1usize..(1usize << n) {
                            let k = mask.count_ones() as usize;
                            if k > max_stables || k > affordable_count {
                                continue;
                            }
                            let mut cells = Vec::with_capacity(k);
                            for (idx, &site) in sites.iter().enumerate() {
                                if (mask >> idx) & 1 == 1 {
                                    cells.push(site);
                                }
                            }
                            out.push(FreeAction::CardAnytime {
                                card_id: card_id.clone(),
                                effect_index,
                                payload: AnytimePayload::BuildStables {
                                    count: k as u8,
                                    cells,
                                },
                            });
                        }
                    }
                    crate::cards::AnytimeActionKind::GrantBuildRoomWithoutPerson { condition } => {
                        match condition {
                            crate::cards::GrantBuildRoomCondition::AllOtherPlayersMoreFamily => {
                                if crate::action_timing_ops::can_use_anytime_room_build(
                                    self, player,
                                ) {
                                    if card_id == "E014" {
                                        for site in 0..FARM_CELLS {
                                            if room_build_site_available(p, site) {
                                                out.push(FreeAction::CardAnytime {
                                                    card_id: card_id.clone(),
                                                    effect_index,
                                                    payload: AnytimePayload::FarmCells(vec![site]),
                                                });
                                            }
                                        }
                                    } else {
                                        out.push(FreeAction::CardAnytime {
                                            card_id: card_id.clone(),
                                            effect_index,
                                            payload: AnytimePayload::Simple,
                                        });
                                    }
                                }
                            }
                        }
                    }
                    crate::cards::AnytimeActionKind::BuyFromCardCounter { rates } => {
                        // One canonical free action per purchasable rate: the
                        // rate's cost must fit the supply and its single gain
                        // good must still be stocked on the card's counter.
                        for (rate_idx, rate) in rates.iter().enumerate() {
                            let Ok(rate_idx_u8) = u8::try_from(rate_idx) else {
                                continue;
                            };
                            let [gain] = rate.gain.as_slice() else {
                                continue;
                            };
                            let stored = self
                                .public
                                .card_accumulations
                                .get(&player)
                                .and_then(|cards| cards.get(card_id))
                                .and_then(|goods| goods.get(&gain.0))
                                .copied()
                                .unwrap_or(0);
                            if gain.1 == 1
                                && stored >= 1
                                && rate
                                    .cost
                                    .iter()
                                    .all(|(good, amt)| p.supply.get(*good) >= *amt)
                            {
                                out.push(FreeAction::CardAnytime {
                                    card_id: card_id.clone(),
                                    effect_index,
                                    payload: AnytimePayload::RateMix(vec![(rate_idx_u8, 1)]),
                                });
                            }
                        }
                    }
                    crate::cards::AnytimeActionKind::TakeTopFromCardStack { cost } => {
                        // B083 泥溜り: the stack order fixes the item, so there is
                        // exactly one canonical action per card. The printed cost
                        // must be affordable and the top item receivable: a good
                        // always is, an animal only while the farm can house it
                        // without discarding (same helper the executor uses).
                        if !cost.iter().all(|(good, amt)| p.supply.get(*good) >= *amt) {
                            continue;
                        }
                        let Some(top) = self.card_stack_top(player, card_id) else {
                            continue;
                        };
                        let can_receive = match &top {
                            crate::card_stack::CardStackToken::Good(_) => true,
                            crate::card_stack::CardStackToken::Animal(animal) => {
                                crate::card_events::auto_animal_plan(p, *animal, 1).discard == 0
                            }
                            // A marker is a placeholder token, never a takeable
                            // good: no stacked card offers one through this arm.
                            crate::card_stack::CardStackToken::Marker => false,
                        };
                        if can_receive {
                            out.push(FreeAction::CardAnytime {
                                card_id: card_id.clone(),
                                effect_index,
                                payload: AnytimePayload::Simple,
                            });
                        }
                    }
                    crate::cards::AnytimeActionKind::MultiAnimalExchange {
                        payments,
                        receive_animal,
                        receive_amount,
                    } => {
                        // Multi-species payment: expand `payments` into one
                        // required slot per unit, then offer every choice of
                        // payment location per slot plus a receive destination
                        // iff the whole trade succeeds on a projection.
                        let mut slots: Vec<Animal> = Vec::new();
                        for &(animal, amount) in payments {
                            for _ in 0..amount {
                                slots.push(animal);
                            }
                        }
                        if !slots.is_empty() && *receive_amount > 0 {
                            let mut combos: Vec<Vec<AnimalLocation>> = vec![Vec::new()];
                            for slot_animal in &slots {
                                let locations: Vec<AnimalLocation> =
                                    crate::hints::animal_locations(p, *slot_animal)
                                        .iter()
                                        .map(|(loc, _)| loc.clone())
                                        .collect();
                                let mut next_combos = Vec::new();
                                for combo in &combos {
                                    for loc in &locations {
                                        let mut extended = combo.clone();
                                        extended.push(loc.clone());
                                        next_combos.push(extended);
                                    }
                                }
                                combos = next_combos;
                                if combos.is_empty() {
                                    break;
                                }
                            }
                            for payment_locations in combos {
                                let mut projected = p.clone();
                                let mut feasible = true;
                                for (slot_animal, loc) in slots.iter().zip(&payment_locations) {
                                    if crate::action_timing_ops::remove_farm_animal_at(
                                        &mut projected,
                                        *slot_animal,
                                        Some(loc),
                                    )
                                    .is_err()
                                    {
                                        feasible = false;
                                        break;
                                    }
                                }
                                if !feasible {
                                    continue;
                                }
                                for destination in
                                    multi_animal_receive_destinations(&projected, *receive_amount)
                                {
                                    if multi_animal_apply(
                                        &mut p.clone(),
                                        *receive_animal,
                                        *receive_amount,
                                        &payment_locations,
                                        &slots,
                                        &destination,
                                        &self.card_set.definitions,
                                    )
                                    .is_ok()
                                    {
                                        out.push(FreeAction::CardAnytime {
                                            card_id: card_id.clone(),
                                            effect_index,
                                            payload: AnytimePayload::MultiAnimalExchange {
                                                payment_locations: payment_locations.clone(),
                                                receive_destination: destination,
                                            },
                                        });
                                    }
                                }
                            }
                        }
                    }
                    crate::cards::AnytimeActionKind::ExchangeStoredDistinctForPoints { tiers } => {
                        let distinct = self
                            .public
                            .card_storage(player, card_id)
                            .map(|s| {
                                let mut seen = std::collections::BTreeSet::new();
                                for it in &s.stack {
                                    seen.insert(*it);
                                }
                                seen.len() as u32
                            })
                            .unwrap_or(0);
                        if tiers.iter().any(|(n, _)| *n == distinct) {
                            out.push(FreeAction::CardAnytime {
                                card_id: card_id.clone(),
                                effect_index,
                                payload: AnytimePayload::Simple,
                            });
                        }
                    }
                    crate::cards::AnytimeActionKind::PlaceUniqueGoodOnCardForGain {
                        allowed_goods,
                        ..
                    } => {
                        // D124 密使 (Emissary): offer one canonical free action
                        // per distinct eligible personal-supply good that is
                        // currently affordable and not yet placed on this card.
                        let mut seen = BTreeSet::new();
                        let storage = self.public.card_storage(player, card_id);
                        for &good in allowed_goods {
                            if !seen.insert(good) {
                                continue;
                            }
                            let item = crate::card_storage::CardStorageItem::Good(good);
                            let already_placed = storage.is_some_and(|s| s.contains_unique(item));
                            if already_placed || p.supply.get(good) == 0 {
                                continue;
                            }
                            out.push(FreeAction::CardAnytime {
                                card_id: card_id.clone(),
                                effect_index,
                                payload: AnytimePayload::PlaceGoodOnCard { good },
                            });
                        }
                    }
                }
            }
        }
        out
    }

    /// The top item of `card_id`'s own ordered stack for `player`, or `None` when
    /// the card has no stack, holds a foreign (multiset) stack, or is empty.
    /// Shared by the probe and the executor of
    /// [`crate::cards::AnytimeActionKind::TakeTopFromCardStack`] (B083 泥溜り) so
    /// the two legality readings cannot drift apart.
    fn card_stack_top(
        &self,
        player: usize,
        card_id: &str,
    ) -> Option<crate::card_stack::CardStackToken> {
        let stacks = &self.public.card_stacks;
        let key = crate::card_stack::CardStackKey {
            player,
            card_id: card_id.to_string(),
        };
        let stack = stacks.get(&key)?;
        if stack.mode() != crate::card_stack::CardStackMode::Stack {
            return None;
        }
        stack.peek().ok().cloned()
    }

    fn anytime_frequency_available(
        &self,
        player: usize,
        card_id: &str,
        frequency: crate::cards::AnytimeFrequency,
    ) -> bool {
        // C143's recurring purchase starts in the round after it entered play.
        if card_id == "C143"
            && self.public.players[player]
                .played_card_rounds
                .get(card_id)
                .is_none_or(|&round| round >= self.public.round)
        {
            return false;
        }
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

    /// Units of one `good` held on `card_id`'s own counter for `player`
    /// (E022 ゲストルーム's stored food reads exactly this).
    fn card_counter_amount(&self, player: usize, card_id: &str, good: Good) -> u32 {
        self.public
            .card_accumulations
            .get(&player)
            .and_then(|cards| cards.get(card_id))
            .and_then(|goods| goods.get(&good))
            .copied()
            .unwrap_or(0)
    }

    /// Discard `amount` units of `good` from `card_id`'s own counter for
    /// `player`, pruning empty maps so validators never see a zero counter.
    fn remove_card_counter(
        &mut self,
        player: usize,
        card_id: &str,
        good: Good,
        amount: u32,
    ) -> Result<()> {
        if self.card_counter_amount(player, card_id, good) < amount {
            return Err(format!("not enough {good:?} stored on {card_id}"));
        }
        let mut empty_player = false;
        if let Some(cards) = self.public.card_accumulations.get_mut(&player) {
            if let Some(goods) = cards.get_mut(card_id) {
                if let Some(entry) = goods.get_mut(&good) {
                    *entry = entry.saturating_sub(amount);
                    if *entry == 0 {
                        goods.remove(&good);
                    }
                }
            }
            if cards.get(card_id).is_some_and(BTreeMap::is_empty) {
                cards.remove(card_id);
            }
            empty_player = cards.is_empty();
        }
        if empty_player {
            self.public.card_accumulations.remove(&player);
        }
        Ok(())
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
            let window = self.current_action_window(player);
            let phase_window = matches!(
                window,
                ActionWindow::FeedingPhase { .. }
                    | ActionWindow::RoundBoundary { .. }
                    | ActionWindow::HarvestBeforeBreeding { .. }
            );
            let card_anytime = matches!(free, FreeAction::CardAnytime { .. });
            if !phase_window || !card_anytime {
                return Err("pending decision must be resolved before new action".into());
            }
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
        let triggers_renovation_downstream = match &free {
            FreeAction::CardAnytime {
                card_id,
                effect_index,
                ..
            } => next
                .card_set
                .definition(card_id)
                .and_then(|card| card.effects.get(usize::from(*effect_index)))
                .is_some_and(|effect| {
                    let crate::cards::CardEffect::Anytime(spec) = effect else {
                        return false;
                    };
                    match &spec.action {
                        crate::cards::AnytimeActionKind::RenovateClayToStone => true,
                        crate::cards::AnytimeActionKind::RenovateToStoneByMaterial { .. } => {
                            spec.triggers_downstream
                        }
                        _ => false,
                    }
                }),
            _ => false,
        };
        let a144_before = crate::a144_milestone::snapshot(self);
        next.execute_free(player, &free)?;
        // Free actions can cross the physical-field threshold (C018).
        crate::a144_milestone::settle(&mut next, &a144_before);
        if is_card_anytime {
            crate::card_events::settle_family_growth(
                &mut next,
                player,
                self.public.players[player].family,
            )?;
            next.dispatch_room_build_rewards(player, &self.public.players[player])?;
            next.dispatch_stable_build_rewards(player, &self.public.players[player])?;
        }
        next.free_actions_this_turn = next
            .free_actions_this_turn
            .checked_add(1)
            .ok_or("free action counter overflow")?;
        if triggers_renovation_downstream {
            next.advance_free_renovation(
                player,
                &self.public.players[player],
                crate::card_effect_meta::TriggerPhase::After,
                crate::card_events::RenovationOwnerChoiceSuppression::default(),
            )?;
        }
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

    pub(crate) fn advance_free_renovation(
        &mut self,
        player: usize,
        previous: &Player,
        phase: crate::card_effect_meta::TriggerPhase,
        owner_choice_suppressed: crate::card_events::RenovationOwnerChoiceSuppression,
    ) -> Result<crate::pending::Transition> {
        self.advance_free_renovation_with_parent(
            player,
            previous,
            phase,
            owner_choice_suppressed,
            None,
        )
    }

    /// B087: same canonical phases, but the paused child carries the Day
    /// Laborer PostWork parent in its context so the work step resumes
    /// exactly once after the phases finish.
    pub(crate) fn advance_free_renovation_with_parent(
        &mut self,
        player: usize,
        previous: &Player,
        phase: crate::card_effect_meta::TriggerPhase,
        owner_choice_suppressed: crate::card_events::RenovationOwnerChoiceSuppression,
        b087_parent: Option<crate::pending::Continuation>,
    ) -> Result<crate::pending::Transition> {
        use crate::pending::{Continuation, PendingKind, Transition};
        let transition = if owner_choice_suppressed.owner_choice_only {
            // The actor's Interrupt scan already completed when this mode was
            // stamped. Resume only the remaining independent owner choices;
            // never replay renovation costs or mandatory card rewards.
            crate::card_events::dispatch_other_player_renovation_owner_choice(
                &self.card_set,
                player,
                previous,
                &self.cards,
                &mut self.public.players,
                &mut self.public.card_storage,
                &mut self.event_budget,
                true,
                &owner_choice_suppressed,
                None,
            )?
        } else {
            crate::card_events::dispatch_clay_construction_phases(
                &self.card_set,
                player,
                previous,
                None,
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
                true,
                Some(phase),
                owner_choice_suppressed.clone(),
                None,
            )?
        };
        let Transition::Paused(mut child) = transition else {
            return Ok(transition);
        };
        let is_owner_choice = child.is_c146_claim_offer()
            || child.c153_pattern_maker_offer().is_some()
            || child.d161_cabbage_buyer_offer().is_some();
        let can_resume = match &child.kind {
            PendingKind::RenovationExchange { .. }
            | PendingKind::AfterRenovationBuildStable { .. } => true,
            // C146, C153 and D161 belong to the card owner, then the free
            // renovation resumes under the acting player's continuation.
            _ if child.is_c146_claim_offer()
                || child.c153_pattern_maker_offer().is_some()
                || child.d161_cabbage_buyer_offer().is_some() =>
            {
                true
            }
            // The canonical ordered resolver handles ordinary non-pausing
            // renovation effects and rejects an unsupported actual child
            // without committing the order. Do not restrict the effect list
            // to particular cards: stock refills and round deliveries are
            // valid siblings of the player's optional stable decision.
            PendingKind::ChooseTriggerOrder {
                site: crate::registry::EventKind::ClayConstruction,
                triggers,
                ..
            } => !triggers.is_empty(),
            _ => false,
        };
        let wrong_player = child.player != player && !is_owner_choice;
        if wrong_player || self.pending.is_some() || !can_resume {
            return Err("unsupported non-worker renovation decision".into());
        }
        // Owner choices are dispatched only after both actor scans have
        // completed. Whether the original pass was After or Interrupt, the
        // answer must continue only with the remaining owner choices; running
        // the ordinary phase dispatcher again would replay renovation effects.
        if is_owner_choice {
            child.context["free_renovation_owner_choice_only"] = serde_json::json!(true);
        }
        let resume_interrupt =
            !is_owner_choice && child.context["free_renovation_next_phase"] == true;
        if let Some(parent) = &b087_parent {
            child.context["b087_parent_continuation"] =
                serde_json::to_value(parent).map_err(|e| e.to_string())?;
        }
        child.id = self.next_decision_id;
        self.next_decision_id = child.id.checked_add(1).ok_or("decision ID overflow")?;
        child.state_hash_before = self.state_hash();
        child.continuation = Continuation::FreeRenovation {
            player,
            previous: Box::new(previous.clone()),
            resume_interrupt,
            parent: b087_parent.clone().map(Box::new),
        };
        self.pending = Some((*child).clone());
        Ok(Transition::Paused(child))
    }

    pub fn apply_free(&mut self, player: usize, free: FreeAction) -> Result<()> {
        self.apply_free_with_transition(player, free).map(|_| ())
    }

    /// The source of a restriction on discarding goods from personal supply.
    ///
    /// Use this only for voluntary discard, never for costs, exchanges or a
    /// mandatory loss. Card-granted voluntary discard can share this guard
    /// once that pathway is specified.
    fn voluntary_discard_restriction(
        player: &crate::model::Player,
        good: Good,
    ) -> Option<&'static str> {
        const RESTRICTIONS: &[(&str, &[Good])] = &[("E124", &[Good::Wood, Good::Stone])];
        RESTRICTIONS
            .iter()
            .find(|(card, goods)| {
                goods.contains(&good) && player.played_cards.iter().any(|id| id.as_str() == *card)
            })
            .map(|&(card, _)| card)
    }

    fn execute_free(&mut self, id: usize, act: &FreeAction) -> Result<()> {
        // B029 料理教室: computed before the `p` borrow so the arm below can
        // scope the pot-improvement record to the owner's own work turn.
        let own_work_turn_window = matches!(
            self.current_action_window(id),
            ActionWindow::OwnTurnBeforeWork | ActionWindow::OwnTurnAfterWork
        );
        let p = &mut self.public.players[id];
        match act {
            FreeAction::Sow { plantings } => {
                let Some(idx) = p.granted_actions.iter().position(|a| a.kind == "sow") else {
                    return Err("no granted sow action available".into());
                };
                if plantings.is_empty() || !can_sow(p) {
                    return Err("cannot sow".into());
                }
                let before = p.farmyard_goods_count().0;
                sow(p, plantings)?;
                if own_work_turn_window {
                    // A granted Sow is a separate free action, so no ordinary
                    // worker commit will count its new physical crop slots.
                    // Card fields are excluded from farmyard_goods_count.
                    let placed = p.farmyard_goods_count().0.saturating_sub(before);
                    p.work_phase_farmyard_goods_placed =
                        p.work_phase_farmyard_goods_placed.saturating_add(placed);
                }
                let consumed = p.granted_actions.remove(idx);
                if consumed.source_card == "C151" {
                    p.granted_sow_actions = p.granted_sow_actions.saturating_sub(1);
                }
                let payload =
                    crate::sow_hooks::SowPayload::from_plantings(p, None, false, plantings, &[]);
                self.dispatch_after_sow_with_payload(id, payload)?;
            }
            FreeAction::ConvertCrop { good, quantity }
            | FreeAction::ConvertRawCrop { good, quantity } => {
                if !matches!(good, Good::Grain | Good::Vegetable) || *quantity == 0 {
                    return Err("invalid crop conversion".into());
                }
                let food_per_good = if matches!(act, FreeAction::ConvertRawCrop { .. }) {
                    1
                } else {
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
                    }
                };
                p.supply.pay(*good, *quantity)?;
                p.supply.gain(
                    Good::Food,
                    quantity.checked_mul(food_per_good).ok_or("food overflow")?,
                );
                // B029 料理教室: converting vegetables at a rate above 1 is a
                // cooking conversion THROUGH the fireplace/hearth (raw
                // vegetables convert 1:1 without one), so it is the
                // pot-improvement half of the printed same-turn pair (the
                // printed 「…家畜を食料にする、パンを焼くなど」 lists cooking
                // conversions; C053 調理上手's recorded reading treats goods
                // conversions on cooking improvements the same way). Grain
                // always converts 1:1, so it can never count. Same own-turn
                // scoping as the animal cook above.
                if *good == Good::Vegetable && food_per_good > 1 && own_work_turn_window {
                    crate::special_rule_cards_ops::cookery_lesson_note_pot_improvement_use(p);
                }
                // C053 三つ足やかん (Gypsy's Crock): converting 2+ vegetables
                // through the fireplace/hearth in this one use gains 1
                // additional food per pair converted at the same time (raw
                // 1:1 conversions never count, because no cooking
                // improvement was used).
                if *good == Good::Vegetable && food_per_good > 1 {
                    crate::d_round_and_cooking_ops::apply_gypsy_crock_bonus(p, *quantity);
                }
            }
            FreeAction::DiscardGood { good, quantity } => {
                if *quantity == 0 {
                    return Err("discard zero".into());
                }
                if let Some(card) = Self::voluntary_discard_restriction(p, *good) {
                    return Err(format!("{card} forbids voluntarily discarding this good"));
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
                // C053 三つ足やかん (Gypsy's Crock): the animals cooked in
                // this one use of the cooking improvement form one
                // simultaneous batch (1 additional food per pair).
                crate::d_round_and_cooking_ops::apply_gypsy_crock_bonus(p, *quantity);
                // E085 皮なめし職人 (Master Tanner): each cooked boar/cattle
                // lets the owner place 1 of that food on the card (best-effort
                // from the yield that just landed in the supply).
                crate::d_round_and_cooking_ops::place_e085_food_from_supply(p, *animal, *quantity);
                // B029 料理教室: cooking an animal with a cooking improvement
                // is the pot-improvement half of the printed same-turn pair.
                // Scoped to the owner's own work-turn window so an
                // out-of-turn cook (validation permits actor != active_player)
                // can never complete the pair outside 「同じ手番中に」.
                if own_work_turn_window {
                    crate::special_rule_cards_ops::cookery_lesson_note_pot_improvement_use(p);
                }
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

    /// D159 葦売り (Reed Seller): declare the printed exchange. With no other
    /// player able to pay the 2-food buyout, the 1 reed -> 3 food conversion
    /// resolves immediately. Otherwise a Custom decision queue pauses the
    /// free action: the owner is asked whether to offer the reed, each
    /// other player who can pay is asked in clockwise order whether to
    /// volunteer, and -- when several volunteer -- the owner chooses the
    /// buyer (Compendium v4.1, secondary). Resolution lives in
    /// `model::pending_resume::apply_d159_reed_seller` (E167 queue shape).
    // D159 legality probe for legal_anytime_actions: the dedicated
    // Simple declaration below (not the generic Exchange Quantity(1)
    // enumeration, which would bypass the buyout queue).
    pub(crate) fn can_declare_d159(&self, player: usize) -> bool {
        self.current_action_window(player) != crate::engine::ActionWindow::Closed
            && self.public.players.get(player).is_some_and(|owner| {
                owner.played_cards.iter().any(|c| c == "D159")
                    && owner.supply.get(crate::model::Good::Reed) >= 1
            })
    }

    pub(super) fn declare_d159(&mut self, player: usize) -> Result<()> {
        if crate::engine::ActionWindow::Closed == self.current_action_window(player) {
            return Err("D159 anytime window is closed for this player".into());
        }
        if player >= self.public.players.len()
            || !self.public.players[player]
                .played_cards
                .iter()
                .any(|c| c == "D159")
        {
            return Err(format!("player {player} does not own played card D159"));
        }
        if self.public.players[player]
            .supply
            .get(crate::model::Good::Reed)
            < 1
        {
            return Err("D159 requires 1 reed".into());
        }
        let n = self.public.players.len();
        let candidates: Vec<usize> = (1..n)
            .map(|step| (player + step) % n)
            .filter(|&seat| {
                self.public.players[seat]
                    .supply
                    .get(crate::model::Good::Food)
                    >= 2
            })
            .collect();
        if candidates.is_empty() {
            let owner = &mut self.public.players[player];
            owner.supply.pay(crate::model::Good::Reed, 1)?;
            owner.supply.gain(crate::model::Good::Food, 3);
            return Ok(());
        }
        let (next_player, rest) = candidates
            .split_first()
            .expect("candidates checked non-empty");
        let context = serde_json::json!({
            "type": "d159_reed_seller",
            "phase": "offer_reed",
            "owner": player,
            "first_candidate": *next_player,
            "remaining_players": rest,
            "volunteers": [],
        });
        let mut child = PendingDecision::new(
            self.next_decision_id,
            player,
            PendingKind::Custom {
                source_card: "D159".to_owned(),
                payload: serde_json::json!({
                    "action": "offer_reed",
                    "cost_reed": 1,
                    "gain_food": 3,
                    "buyout_food": 2,
                }),
            },
            String::new(),
            context.clone(),
        );
        self.next_decision_id = self
            .next_decision_id
            .checked_add(1)
            .ok_or("decision ID overflow")?;
        child.state_hash_before = self.state_hash();
        self.pending = Some(child);
        Ok(())
    }

    fn execute_card_anytime(
        &mut self,
        id: usize,
        card_id: &str,
        effect_index: u8,
        payload: &AnytimePayload,
    ) -> Result<()> {
        if card_id == "B024" && effect_index == 0 && matches!(payload, AnytimePayload::Simple) {
            return self.declare_lasso(id);
        }
        if card_id == "D024" && effect_index == 0 && matches!(payload, AnytimePayload::Simple) {
            return self.declare_d024(id);
        }
        if card_id == "D053" && effect_index == 0 && matches!(payload, AnytimePayload::Simple) {
            return self.declare_d053(id);
        }
        if card_id == "E062" && effect_index == 0 {
            match payload {
                AnytimePayload::Simple => return self.declare_e062(id),
                AnytimePayload::ActionDetail(detail) => {
                    if let Detail::BakeWithSources { baking } = detail.as_ref() {
                        return self.declare_e062_with_baking(id, baking);
                    }
                }
                _ => {}
            }
            return Err("E062 requires a registered baking source allocation".into());
        }
        let window = self.anytime_window_for(id, card_id);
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
        // Every accepted D159 declaration has to traverse the same buyer
        // consent queue. Generic Exchange transports must never skip it.
        if card_id == "D159" && effect_index == 1 {
            if !matches!(
                payload,
                AnytimePayload::Simple | AnytimePayload::Quantity(1)
            ) {
                return Err("D159 must offer one reed at a time".into());
            }
            return self.declare_d159(id);
        }

        match &spec.action {
            crate::cards::AnytimeActionKind::BuildRoomWithoutPerson {
                minimum_rooms,
                stone_only,
            } => {
                let AnytimePayload::FarmCells(cells) = payload else {
                    return Err("expected room site".into());
                };
                let [site] = cells.as_slice() else {
                    return Err("expected one free room".into());
                };
                let p = &mut self.public.players[id];
                if p.rooms() < usize::from(*minimum_rooms)
                    || (*stone_only && p.house != House::Stone)
                {
                    return Err("room condition not satisfied".into());
                }
                if !room_build_site_available(p, *site) {
                    return Err("illegal room site".into());
                }
                p.farm[*site].tile = Tile::Room;
                take_clay_from_cells(p, cells);
            }
            AnytimeActionKind::FarmExchange(exchange) => {
                let p = &mut self.public.players[id];
                match (exchange, payload) {
                    (AnytimeExchange::StableYard { receive_animals }, _) => {
                        c050::apply(p, receive_animals, payload, &self.card_set.definitions)?;
                        if matches!(
                            window,
                            ActionWindow::OwnTurnBeforeWork | ActionWindow::OwnTurnAfterWork
                        ) && matches!(
                            payload,
                            AnytimePayload::StableYard {
                                sheep_trade: crate::action_timing_ops::FarmAnimalExchangeChoice {
                                    destination: Some(
                                        AnimalLocation::Pet
                                            | AnimalLocation::Stable(_)
                                            | AnimalLocation::Pasture(_)
                                    ),
                                    ..
                                },
                                ..
                            }
                        ) {
                            // C050 paid two farm animals before placing one new cattle.
                            p.work_phase_farmyard_goods_placed =
                                p.work_phase_farmyard_goods_placed.saturating_add(1);
                        }
                    }
                    (AnytimeExchange::StallHolder, AnytimePayload::Simple) => {
                        c101::apply(p)?;
                    }
                    (AnytimeExchange::StallHolder, _) => {
                        return Err("invalid farm exchange payload".into());
                    }
                }
            }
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
                if matches!(
                    window,
                    ActionWindow::OwnTurnBeforeWork | ActionWindow::OwnTurnAfterWork
                ) && matches!(
                    &choice.destination,
                    Some(
                        AnimalLocation::Pet
                            | AnimalLocation::Stable(_)
                            | AnimalLocation::Pasture(_)
                    )
                ) {
                    // The successful native exchange placed exactly one new
                    // animal from supply at this explicit physical destination.
                    // The paid animal makes a net-count receipt insufficient.
                    let p = &mut self.public.players[id];
                    p.work_phase_farmyard_goods_placed =
                        p.work_phase_farmyard_goods_placed.saturating_add(1);
                }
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
                let grain = total_gain.get(&Good::Grain).copied().unwrap_or(0);
                for (good, amt) in total_gain {
                    p.supply.gain(good, amt);
                }
                crate::card_events::settle_grain_receipt(
                    p,
                    &mut self.public.card_accumulations,
                    &mut self.public.card_uses_game,
                    self.public.round,
                    grain,
                    crate::trigger_phase::GainSource::CardEffect,
                )?;
            }
            crate::cards::AnytimeActionKind::ExchangeWithPoints {
                rates,
                allow_batch_quantity,
            } => {
                if rates.is_empty() {
                    return Err("anytime exchange with points has no configured rates".into());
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
                let mut total_points: u32 = 0;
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
                    let scaled_points = rate
                        .points
                        .checked_mul(count)
                        .ok_or("bonus points overflow")?;
                    total_points = total_points
                        .checked_add(scaled_points)
                        .ok_or("bonus points overflow")?;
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
                let points = i32::try_from(total_points).map_err(|_| "bonus points overflow")?;
                p.bonus_points = p
                    .bonus_points
                    .checked_add(points)
                    .ok_or("bonus points overflow")?;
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
            // E022 ゲストルーム (Guest Room): discard `cost` units of the stored
            // `good` from this card's own counter and place one person from the
            // personal supply in the current round. The grant keeps the E093 /
            // E125 shape exactly — `work_quota += 1` plus a ReturnToSupply
            // ledger entry — so the round boundary rebuilds the quota from
            // `Player::family` and nothing has to be undone at the harvest.
            crate::cards::AnytimeActionKind::SpendCardCounterForTemporaryWorker { good, cost } => {
                if !matches!(payload, AnytimePayload::Simple) {
                    return Err("unexpected payload for a temporary worker placement".into());
                }
                if *cost == 0 {
                    return Err("temporary worker cost must be positive".into());
                }
                let family = self.public.players[id].family;
                let stored = self.card_counter_amount(id, card_id, *good);
                if stored < *cost {
                    return Err(format!("not enough {good:?} stored on {card_id}"));
                }
                if family >= crate::worker_placement_t3_ops::MAX_FAMILY_MEMBERS {
                    return Err("no person left in the personal supply".into());
                }
                // Discard the stored units; the empty maps are pruned so the
                // validators never see a zero-amount counter.
                let mut empty_player = false;
                if let Some(cards) = self.public.card_accumulations.get_mut(&id) {
                    let goods = cards.entry(card_id.to_owned()).or_default();
                    let entry = goods.entry(*good).or_insert(0);
                    *entry = entry.saturating_sub(*cost);
                    if *entry == 0 {
                        goods.remove(good);
                    }
                    if goods.is_empty() {
                        cards.remove(card_id);
                    }
                    empty_player = cards.is_empty();
                }
                if empty_player {
                    self.public.card_accumulations.remove(&id);
                }
                // One round-only person: quota + 1 and the ledger entry the
                // round boundary clears (E093/E125 `grant_*_extra_person`).
                if let Some(quota) = self.public.work_quota.get_mut(id) {
                    *quota = (*quota).saturating_add(1);
                }
                crate::worker_placement_ops::grant_temporary_worker_to_seat(
                    &mut self.public,
                    id,
                    card_id,
                    crate::worker_placement_ops::TemporaryWorkerReturnPolicy::ReturnToSupply,
                );
            }
            // C115 種まき人 (Sower): take 1 stored unit of `good` from this
            // card's own counter into the owner's supply.
            crate::cards::AnytimeActionKind::TakeCardCounterToSupply { good } => {
                if !matches!(payload, AnytimePayload::Simple) {
                    return Err("unexpected payload for a card-counter take".into());
                }
                if self.card_counter_amount(id, card_id, *good) < 1 {
                    return Err(format!("card {card_id} stores no {good:?} to take"));
                }
                self.remove_card_counter(id, card_id, *good, 1)?;
                let p = &mut self.public.players[id];
                p.supply.gain(*good, 1);
                if *good == Good::Grain {
                    crate::card_events::settle_grain_receipt(
                        p,
                        &mut self.public.card_accumulations,
                        &mut self.public.card_uses_game,
                        self.public.round,
                        1,
                        crate::trigger_phase::GainSource::CardEffect,
                    )?;
                }
            }
            // C115 種まき人 (Sower): spend `cost` stored units of `good` to
            // gain a granted Sow action (`p.granted_actions`, consumed by the
            // free-action list as `FreeAction::Sow`, mirroring D112/C151).
            crate::cards::AnytimeActionKind::GrantCardCounterForSow { good, cost } => {
                if !matches!(payload, AnytimePayload::Simple) {
                    return Err("unexpected payload for a card-counter sow grant".into());
                }
                if *cost == 0 {
                    return Err("card-counter sow cost must be positive".into());
                }
                if self.card_counter_amount(id, card_id, *good) < *cost {
                    return Err(format!("not enough {good:?} stored on {card_id}"));
                }
                if !crate::engine::can_sow(&self.public.players[id]) {
                    return Err("no legal sow available for the granted action".into());
                }
                self.remove_card_counter(id, card_id, *good, *cost)?;
                self.public.players[id]
                    .granted_actions
                    .push(crate::model::GrantedAction {
                        kind: "sow".to_string(),
                        source_card: card_id.to_string(),
                    });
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
                grant_after_improvement_printed_cost_gain(
                    &mut self.public.players[id],
                    &self.card_set.definitions,
                    &imp.cost(),
                )?;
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
                // E156 粘土坑所有者: an anytime free build is a 「建設」
                // for other players' Claypit Owner (printed cost).
                crate::card_events::trigger_claypit_owner_improvement(
                    id,
                    &mut self.public.players,
                    &imp.cost(),
                )?;
                // C137 炭焼き: a baking major build is a 「建設」 event for every
                // seat holding the card; the builder's own seat fires too.
                crate::card_events::trigger_charcoal_burner_for_major(
                    &mut self.public.players,
                    imp,
                )?;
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
                // C046 and D106 discard placements past round 14 (never clamps),
                // so an empty target list still pays the printed cost.
                if rounds.is_empty() && !matches!(card_id, "D106" | "C046") {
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
                if card_id == "C046" {
                    p.bonus_points = p
                        .bonus_points
                        .checked_add(1)
                        .ok_or("bonus points overflow")?;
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
            crate::cards::AnytimeActionKind::PlaceOnFutureRoundSpacesAnimalCost {
                animal_choices,
                payload: rs_payload,
                targets,
                allow_batch_quantity,
            } => {
                let (animal, qty) = match payload {
                    AnytimePayload::PlaceOnFutureRoundSpacesAnimalCost { animal } => (*animal, 1),
                    AnytimePayload::Simple => {
                        return Err("expected PlaceOnFutureRoundSpacesAnimalCost payload".into())
                    }
                    AnytimePayload::Quantity(q) if *q == 0 => {
                        return Err("placement quantity must be positive".into())
                    }
                    AnytimePayload::Quantity(q) if *q > 1 && !allow_batch_quantity => {
                        return Err("batch placement not allowed for this card".into())
                    }
                    AnytimePayload::Quantity(_) => {
                        return Err(
                            "unsupported Quantity payload for anytime round-space placement with animal cost"
                                .into(),
                        )
                    }
                    _ => {
                        return Err(
                            "unsupported payload for anytime round-space placement with animal cost"
                                .into(),
                        )
                    }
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
                // Verify the animal is in the allowed choices
                if !animal_choices.contains(&animal) {
                    return Err("chosen animal not in allowed choices".into());
                }
                let p = &mut self.public.players[id];
                // Check and pay the animal cost (1 animal)
                if p.animal_count(animal) < qty {
                    return Err(format!(
                        "insufficient {:?} on farm for round-space placement",
                        animal
                    ));
                }
                for _ in 0..qty {
                    // Remove animal from farm (pastures, stables, pet)
                    crate::action_timing_ops::remove_one_animal_from_farm(p, animal)?;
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
            crate::cards::AnytimeActionKind::MoveCropBetweenFields { min_source_crops } => {
                let AnytimePayload::MoveCrop {
                    from_field,
                    to_field,
                } = payload
                else {
                    return Err("expected move crop payload".into());
                };
                if *from_field >= FARM_CELLS || *to_field >= FARM_CELLS {
                    return Err("field index out of range for crop move".into());
                }
                let p = &mut self.public.players[id];
                crate::field_crop_ops::move_crop(
                    &mut p.farm,
                    *from_field,
                    *to_field,
                    *min_source_crops,
                )?;
            }
            crate::cards::AnytimeActionKind::ReplaceFieldGrainWithVegetable {
                grain_cost,
                vegetable_gain,
            } => {
                let AnytimePayload::FieldGrainToVegetable { field } = payload else {
                    return Err("expected field grain to vegetable payload".into());
                };
                if *grain_cost != 3 || *vegetable_gain != 1 {
                    return Err("unsupported grain-to-vegetable replacement parameters".into());
                }
                if *field >= FARM_CELLS {
                    return Err("field index out of range for grain replacement".into());
                }
                let is_own_turn = self.public.active_player == id;
                let p = &mut self.public.players[id];
                crate::field_crop_batch2_ops::apply_c069_land_consolidation(
                    &mut p.farm,
                    *field,
                    is_own_turn,
                    crate::field_crop_batch2_ops::AnytimeFieldActionPolicy::AnytimeFreeAction,
                )?;
                // C069 replaces grain with a new vegetable from outside the
                // farm, rather than moving an existing farm good. Net field
                // occupancy and total crop count cannot represent this receipt.
                if matches!(
                    window,
                    ActionWindow::OwnTurnBeforeWork | ActionWindow::OwnTurnAfterWork
                ) {
                    p.work_phase_farmyard_goods_placed =
                        p.work_phase_farmyard_goods_placed.saturating_add(1);
                }
            }
            crate::cards::AnytimeActionKind::DiscardTopFieldVegetable {
                min_stack,
                food_gain,
            } => {
                // C057 Crudite prints exactly min_stack 2 / food_gain 4; any
                // other parameters are refused before any state changes.
                if *min_stack != 2 || *food_gain != 4 {
                    return Err("unsupported crudite discard parameters".into());
                }
                match payload {
                    AnytimePayload::FieldVegetableDiscard { field } => {
                        if *field >= FARM_CELLS {
                            return Err("field index out of range for vegetable discard".into());
                        }
                        let p = &mut self.public.players[id];
                        let mut count =
                            match p.farm[*field].tile {
                                Tile::Field {
                                    crop: Some(Crop::Vegetable),
                                    remaining,
                                } if remaining >= *min_stack => u32::from(remaining),
                                _ => return Err(
                                    "C057 Crudite requires a vegetable field stack of at least 2"
                                        .into(),
                                ),
                            };
                        crate::anytime_free_action_ops::apply_crudite_field_discard(
                            &mut p.supply,
                            &mut count,
                        )?;
                        let remaining = u8::try_from(count)
                            .map_err(|_| "vegetable stack overflow".to_string())?;
                        p.farm[*field].tile = Tile::Field {
                            crop: Some(Crop::Vegetable),
                            remaining,
                        };
                    }
                    AnytimePayload::CardFieldVegetableDiscard {
                        card_id: field_card_id,
                        slot,
                    } => {
                        let p = &mut self.public.players[id];
                        let eligible = p.card_fields.iter().any(|card_field| {
                            card_field.spec.card_id == *field_card_id
                                && card_field.slots.get(*slot).is_some_and(|planting| {
                                    planting.as_ref().is_some_and(|s| {
                                        s.crop.as_crop() == Some(Crop::Vegetable)
                                            && s.remaining >= *min_stack
                                    })
                                })
                        });
                        if !eligible {
                            return Err(
                                "C057 Crudite requires a vegetable card-field stack of at least 2"
                                    .into(),
                            );
                        }
                        crate::card_field::remove_from_card_field(
                            p,
                            field_card_id,
                            *slot,
                            1,
                            crate::card_field::CardFieldRemovalCause::CardEffect,
                        )?;
                        p.supply.set(
                            Good::Food,
                            p.supply.get(Good::Food).saturating_add(*food_gain),
                        );
                    }
                    _ => return Err("expected crudite field vegetable discard payload".into()),
                }
            }
            crate::cards::AnytimeActionKind::GrantBuildRoomWithoutPerson { condition } => {
                let explicit_site = card_id == "E014";
                let cell = match payload {
                    AnytimePayload::Simple => None,
                    AnytimePayload::FarmCells(cells) if explicit_site && cells.len() == 1 => {
                        Some(cells[0])
                    }
                    _ if explicit_site => {
                        return Err("expected exactly one site for granted build room".into());
                    }
                    _ => return Err("expected Simple payload for granted build room".into()),
                };
                match condition {
                    crate::cards::GrantBuildRoomCondition::AllOtherPlayersMoreFamily => {
                        crate::action_timing_ops::apply_anytime_room_build(self, id, cell)?;
                    }
                }
            }
            crate::cards::AnytimeActionKind::RenovateClayToStone => {
                if !matches!(payload, AnytimePayload::Simple) {
                    return Err(
                        "expected Simple payload for anytime clay-to-stone renovation".into(),
                    );
                }
                let player = &mut self.public.players[id];
                if player.house != House::Clay {
                    return Err("anytime stone renovation requires a clay house".into());
                }
                crate::engine::renovate_with_cost(
                    player,
                    crate::cards::RenovateCost::Normal,
                    Some(House::Stone),
                )?;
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
            crate::cards::AnytimeActionKind::RenovateToStoneByMaterial {
                wood_per_room,
                clay_per_room,
            } => {
                if !matches!(payload, AnytimePayload::Simple) {
                    return Err("expected Simple payload for anytime renovation".into());
                }
                let p = &mut self.public.players[id];
                let total_cost = material_renovation_cost(p, wood_per_room, clay_per_room)?;
                for (&good, &amt) in &total_cost {
                    if p.supply.get(good) < amt {
                        return Err(format!("insufficient {good:?} for anytime renovation"));
                    }
                }
                for (good, amt) in total_cost {
                    if amt > 0 {
                        p.supply.pay(good, amt)?;
                    }
                }
                finish_anytime_stone_renovation(p);
            }
            crate::cards::AnytimeActionKind::BuildStablesWithoutPerson {
                cost_per_stable,
                max_stables_per_use,
            } => {
                let AnytimePayload::BuildStables { count, cells } = payload else {
                    return Err("expected build stables payload for C094".into());
                };
                let count = usize::from(*count);
                if count == 0 || count > usize::from(*max_stables_per_use) {
                    return Err("stable count out of range for C094".into());
                }
                let p = &self.public.players[id];
                if cells.len() != count {
                    return Err("stable cell count does not match requested count".into());
                }
                // Validate every site and distinctness before mutating anything,
                // so an illegal location rejects the whole batch atomically.
                let mut seen = std::collections::HashSet::new();
                for &cell in cells {
                    if cell >= FARM_CELLS || !stable_site_available(p, cell) || !seen.insert(cell) {
                        return Err("stable location illegal for C094".into());
                    }
                }
                // The 4-stable farm limit must hold for the whole batch too.
                if p.stables_budget_used().saturating_add(count) > 4usize {
                    return Err("not enough stables in personal stock for C094".into());
                }
                let mut total_cost: BTreeMap<Good, u32> = BTreeMap::new();
                for &(good, amt) in cost_per_stable {
                    let scaled = amt.checked_mul(count as u32).ok_or("cost overflow")?;
                    let entry = total_cost.entry(good).or_insert(0);
                    *entry = entry.checked_add(scaled).ok_or("cost overflow")?;
                }
                for (&good, &amt) in &total_cost {
                    if p.supply.get(good) < amt {
                        return Err(format!("insufficient {good:?} for C094 stable building"));
                    }
                }
                let p = &mut self.public.players[id];
                for (good, amt) in total_cost {
                    p.supply.pay(good, amt)?;
                }
                // The card cost is already paid, so each site goes through the
                // ordinary stable builder at 0 wood (site rules, A040 clay).
                for &cell in cells {
                    build_stable_with_wood(p, cell, 0)?;
                }
                let built = &mut p.special_ops.free_action_stables_this_turn;
                *built = built.saturating_add(count as u8);
            }
            crate::cards::AnytimeActionKind::BuyFromCardCounter { rates } => {
                // D114 種商人 (Seed Trader): exactly one unit per use, chosen
                // by a single-entry `RateMix`; the unlimited frequency covers
                // repeated purchases.
                let AnytimePayload::RateMix(entries) = payload else {
                    return Err("expected RateMix payload for a card-counter purchase".into());
                };
                if entries.len() != 1 || entries[0].1 != 1 {
                    return Err("a card-counter purchase buys exactly one unit per use".into());
                }
                let rate = rates
                    .get(usize::from(entries[0].0))
                    .ok_or("rate index out of range for a card-counter purchase")?;
                let [gain] = rate.gain.as_slice() else {
                    return Err("expected exactly one purchasable good".into());
                };
                if gain.1 != 1 {
                    return Err("a card-counter purchase buys exactly one unit".into());
                }
                let p = &mut self.public.players[id];
                for &(good, amt) in &rate.cost {
                    if p.supply.get(good) < amt {
                        return Err(format!("insufficient {good:?} for a card-counter purchase"));
                    }
                }
                let stored = self
                    .public
                    .card_accumulations
                    .get(&id)
                    .and_then(|cards| cards.get(card_id))
                    .and_then(|goods| goods.get(&gain.0))
                    .copied()
                    .unwrap_or(0);
                if stored < 1 {
                    return Err(format!("card {card_id} stores no {:?} to buy", gain.0));
                }
                for &(good, amt) in &rate.cost {
                    p.supply.pay(good, amt)?;
                }
                // Move the bought unit from the card counter into the supply,
                // pruning emptied counter entries (E027 spending pattern).
                if let Some(player_cards) = self.public.card_accumulations.get_mut(&id) {
                    if let Some(goods) = player_cards.get_mut(card_id) {
                        let entry = goods.entry(gain.0).or_insert(0);
                        *entry = entry.checked_sub(1).ok_or("card counter underflow")?;
                        if *entry == 0 {
                            goods.remove(&gain.0);
                        }
                    }
                    if player_cards.get(card_id).is_some_and(BTreeMap::is_empty) {
                        player_cards.remove(card_id);
                    }
                    if player_cards.is_empty() {
                        self.public.card_accumulations.remove(&id);
                    }
                }
                p.supply.gain(gain.0, 1);
                // A purchased grain entering the supply is a card-effect grain
                // receipt, same as the anytime Exchange gains above.
                if gain.0 == Good::Grain {
                    crate::card_events::settle_grain_receipt(
                        p,
                        &mut self.public.card_accumulations,
                        &mut self.public.card_uses_game,
                        self.public.round,
                        1,
                        crate::trigger_phase::GainSource::CardEffect,
                    )?;
                }
            }
            crate::cards::AnytimeActionKind::TakeTopFromCardStack { cost } => {
                // B083 泥溜り (Muddy Puddles): pay the printed cost, then move the
                // single top item of this card's own LIFO stack to the owner. The
                // payload is `Simple` because the stack order leaves nothing to
                // choose. Every rejection happens before the first mutation, and
                // the caller runs this on a clone, so a refused take never pays.
                if !matches!(payload, AnytimePayload::Simple) {
                    return Err("expected a simple payload for a card-stack take".into());
                }
                let Some(top) = self.card_stack_top(id, card_id) else {
                    return Err(format!("card {card_id} has no stacked item to take"));
                };
                let p = &mut self.public.players[id];
                for &(good, amt) in cost {
                    if p.supply.get(good) < amt {
                        return Err(format!("insufficient {good:?} for a card-stack take"));
                    }
                }
                // An animal needs a home. `auto_animal_plan` fills an existing
                // pasture of that species, then an empty unfenced stable, then the
                // pet slot, and counts the rest as discarded: a discard means the
                // farm cannot hold the item, so the take is refused rather than
                // silently burning the printed cost.
                if let crate::card_stack::CardStackToken::Animal(animal) = &top {
                    let plan = crate::card_events::auto_animal_plan(p, *animal, 1);
                    if plan.discard != 0 {
                        return Err(format!("the farm has no room for the stacked {animal:?}"));
                    }
                }
                for &(good, amt) in cost {
                    p.supply.pay(good, amt)?;
                }
                let key = crate::card_stack::CardStackKey {
                    player: id,
                    card_id: card_id.to_string(),
                };
                let popped = self
                    .public
                    .card_stacks
                    .get_mut(&key)
                    .and_then(|stack| stack.pop().ok());
                if popped.as_ref() != Some(&top) {
                    return Err("card-stack take found no matching top item".into());
                }
                // The state validator rejects empty `card_stacks` entries, so the
                // last item removes the registry entry (the C081 multiset pattern).
                let stack = self.public.card_stacks.get(&key);
                let emptied = stack.is_some_and(|stack| stack.is_empty());
                if emptied {
                    self.public.card_stacks.remove(&key);
                }
                match top {
                    crate::card_stack::CardStackToken::Good(good) => {
                        p.supply.gain(good, 1);
                        // A102 小売人 (Grocer) stacks grain among its goods: a
                        // bought grain entering the supply is a card-effect
                        // grain receipt, same as the anytime counter purchase
                        // above.
                        if good == Good::Grain {
                            crate::card_events::settle_grain_receipt(
                                p,
                                &mut self.public.card_accumulations,
                                &mut self.public.card_uses_game,
                                self.public.round,
                                1,
                                crate::trigger_phase::GainSource::CardEffect,
                            )?;
                        }
                    }
                    crate::card_stack::CardStackToken::Animal(animal) => {
                        let before = p.farmyard_goods_count().1;
                        let plan = crate::card_events::auto_animal_plan(p, animal, 1);
                        place_animals(p, &plan, 1, &self.card_set.definitions)?;
                        if matches!(
                            window,
                            ActionWindow::OwnTurnBeforeWork | ActionWindow::OwnTurnAfterWork
                        ) {
                            // The card's pile is outside the physical farmyard.
                            // Only an actual kept animal from this successful
                            // purchase counts, never the adjacent stored food.
                            let placed = p.farmyard_goods_count().1.saturating_sub(before);
                            p.work_phase_farmyard_goods_placed =
                                p.work_phase_farmyard_goods_placed.saturating_add(placed);
                        }
                    }
                    crate::card_stack::CardStackToken::Marker => {
                        return Err("a card-stack marker cannot be taken".into());
                    }
                }
            }
            crate::cards::AnytimeActionKind::ExchangeStoredDistinctForPoints { tiers } => {
                if !matches!(payload, AnytimePayload::Simple) {
                    return Err("expected Simple payload for E134 exchange".into());
                }
                let storage = self
                    .public
                    .card_storage(id, card_id)
                    .cloned()
                    .unwrap_or_default();
                let mut distinct_items: Vec<crate::card_storage::CardStorageItem> = Vec::new();
                for it in &storage.stack {
                    if !distinct_items.contains(it) {
                        distinct_items.push(*it);
                    }
                }
                let count = distinct_items.len() as u32;
                let Some(&(_, points)) = tiers.iter().find(|(n, _)| *n == count) else {
                    return Err("e134 exchange requires 2..=5 distinct stored types".into());
                };
                let mut next_storage = storage.clone();
                for it in &distinct_items {
                    if let Some(pos) = next_storage.stack.iter().position(|x| x == it) {
                        next_storage.stack.remove(pos);
                    }
                }
                let next_points = self.public.players[id]
                    .bonus_points
                    .checked_add(points)
                    .ok_or("e134 bonus overflow")?;
                self.public.players[id].bonus_points = next_points;
                *self.public.card_storage_mut(id, card_id) = next_storage;
                self.public.prune_empty_card_storage(id, card_id);
            }
            crate::cards::AnytimeActionKind::PlaceUniqueGoodOnCardForGain {
                allowed_goods,
                gain,
            } => {
                // D124 密使 (Emissary): place 1 distinct personal-supply good
                // onto this card's V07 `unique_types` set (irretrievable,
                // excluded from supply and scoring) and gain `gain` into the
                // owner's supply. All validation and overflow checks run on
                // cloned supply/storage state before committing.
                let AnytimePayload::PlaceGoodOnCard { good } = payload else {
                    return Err("expected PlaceGoodOnCard payload for card good placement".into());
                };
                if !allowed_goods.contains(good) {
                    return Err(format!("good {good:?} is not eligible for card {card_id}"));
                }
                let mut next_player = self.public.players[id].clone();
                let existing_storage = self.public.card_storage(id, card_id);
                let mut candidate_storage = existing_storage.cloned().unwrap_or_default();
                candidate_storage.insert_unique_from_owner(&mut next_player, *good)?;
                let mut merged_gain: BTreeMap<Good, u32> = BTreeMap::new();
                for &(gain_good, gain_amount) in gain {
                    if gain_amount == 0 {
                        return Err("anytime card gain amount must be positive".into());
                    }
                    let entry = merged_gain.entry(gain_good).or_insert(0);
                    let updated = entry.checked_add(gain_amount).ok_or("gain overflow")?;
                    *entry = updated;
                }
                for (&gain_good, &gain_amount) in &merged_gain {
                    let current = next_player.supply.get(gain_good);
                    let next_amount = current.checked_add(gain_amount).ok_or("supply overflow")?;
                    next_player.supply.set(gain_good, next_amount);
                }
                self.public.players[id].supply = next_player.supply;
                *self.public.card_storage_mut(id, card_id) = candidate_storage;
            }
            crate::cards::AnytimeActionKind::MultiAnimalExchange {
                payments,
                receive_animal,
                receive_amount,
            } => {
                // Multi-species farm exchange: the payload fixes one located
                // payment per payment unit (in `payments` order) and the
                // receive destination. Payable/resolvable state is checked on
                // a clone first, so a failure changes nothing.
                let AnytimePayload::MultiAnimalExchange {
                    payment_locations,
                    receive_destination,
                } = payload
                else {
                    return Err("expected MultiAnimalExchange payload".into());
                };
                let mut slots: Vec<Animal> = Vec::new();
                let mut total: u32 = 0;
                for &(animal, amount) in payments {
                    if amount == 0 {
                        return Err("multi-animal payment amount must be positive".into());
                    }
                    total = total.checked_add(amount).ok_or("payment overflow")?;
                    for _ in 0..amount {
                        slots.push(animal);
                    }
                }
                if slots.is_empty() || *receive_amount == 0 {
                    return Err("multi-animal exchange configuration is empty".into());
                }
                if payment_locations.len() != slots.len() {
                    return Err("multi-animal payment locations do not match payments".into());
                }
                let mut next = self.public.players[id].clone();
                multi_animal_apply(
                    &mut next,
                    *receive_animal,
                    *receive_amount,
                    payment_locations,
                    &slots,
                    receive_destination,
                    &self.card_set.definitions,
                )?;
                self.public.players[id] = next;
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

/// Animal locations that can receive `amount` of `receive_animal` on `p`:
/// the pet slot for a single animal, an empty stable cell (for one animal),
/// a pasture holding the same species or an empty pasture (expanded to
/// per-unit `AnimalPlan` destinations by the caller), and single-animal
/// card holding spaces. Mirrors the destination enumeration of
/// `FarmAnimalExchangeRule::legal_choices`.
fn multi_animal_receive_destinations(
    p: &Player,
    amount: u32,
) -> Vec<crate::engine::AnimalLocation> {
    use crate::engine::AnimalLocation;
    let mut out = Vec::new();
    if amount == 1 {
        if !p.forbids_house_animals() {
            out.push(AnimalLocation::Pet);
        }
        for (i, cell) in p.farm.iter().enumerate() {
            if cell.stable && cell.stable_animal.is_none() {
                out.push(AnimalLocation::Stable(i));
            }
        }
        for h in &p.card_animal_holdings {
            out.push(AnimalLocation::Card(h.card_id.clone()));
        }
    }
    for pasture in &p.pastures {
        out.push(AnimalLocation::Pasture(pasture.id));
    }
    out
}

/// Applies a multi-species farm exchange on `p`: remove one located payment
/// per slot, then place the received animals at `receive_destination`.
/// Returns `Err` (leaving removals in place for the caller's clone to
/// discard) when any payment or placement is illegal.
fn multi_animal_apply(
    p: &mut Player,
    receive_animal: Animal,
    receive_amount: u32,
    payment_locations: &[crate::engine::AnimalLocation],
    slots: &[Animal],
    receive_destination: &crate::engine::AnimalLocation,
    definitions: &[crate::cards::CardDefinition],
) -> std::result::Result<(), String> {
    use crate::engine::AnimalLocation;
    for (slot_animal, loc) in slots.iter().zip(payment_locations) {
        crate::action_timing_ops::remove_farm_animal_at(p, *slot_animal, Some(loc))?;
    }
    let mut plan = AnimalPlan::discard_all(receive_animal, 0);
    match receive_destination {
        AnimalLocation::Pet => plan.pet = true,
        AnimalLocation::Stable(i) => plan.to_stables.push(*i),
        AnimalLocation::Pasture(id) => plan.to_pastures.push((*id, receive_amount)),
        AnimalLocation::Card(card_id) => {
            plan.to_cards.push(CardAnimalMove {
                card_id: card_id.clone(),
                quantity: receive_amount,
            });
        }
    }
    place_animals(p, &plan, receive_amount, definitions).map_err(|e| e.to_string())
}

fn material_renovation_cost(
    p: &Player,
    wood_per_room: &[(Good, u32)],
    clay_per_room: &[(Good, u32)],
) -> Result<BTreeMap<Good, u32>> {
    if p.renovation_forbidden || crate::persistent_effects::is_renovation_forbidden(p) {
        return Err("renovation is forbidden by a played card".into());
    }
    if p.house == House::Stone {
        return Err("house is already Stone".into());
    }
    let rooms = u32::try_from(p.rooms()).map_err(|_| "room count overflow")?;
    if rooms == 0 {
        return Err("renovation requires at least one room".into());
    }
    let per_room = match p.house {
        House::Wood => wood_per_room,
        House::Clay => clay_per_room,
        House::Stone => return Err("house is already Stone".into()),
    };
    let mut total_cost: BTreeMap<Good, u32> = BTreeMap::new();
    for &(good, amt) in per_room {
        let room_cost = amt.checked_mul(rooms).ok_or("renovation cost overflow")?;
        let entry = total_cost.entry(good).or_insert(0);
        *entry = entry
            .checked_add(room_cost)
            .ok_or("renovation cost overflow")?;
    }
    Ok(total_cost)
}

fn finish_anytime_stone_renovation(p: &mut Player) {
    p.house = House::Stone;
    if p.timber_shingle_maker {
        let supply = &mut p.supply;
        for cell in &mut p.farm {
            if matches!(cell.tile, Tile::Room)
                && cell.wood_on_room == 0
                && supply.get(Good::Wood) > 0
            {
                let _ = supply.pay(Good::Wood, 1);
                cell.wood_on_room = 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::cards::{
        verified_basic_card_set, AnytimeActionKind, AnytimeFrequency, AnytimeSpec,
        AnytimeWindowKind, CardDefinition, CardEffect, CardKind, PostPlayDestination,
    };
    use crate::engine::{ActionWindow, FreeAction};
    use crate::model::{Animal, Config, Game};
    use crate::pending::{Continuation, PendingDecision, PendingKind};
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
        with_pending(&mut game, 0, PendingKind::HarvestFeedingPlans);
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
            PendingKind::ChooseGain {
                source_card: "TEST".into(),
                options: vec![],
            },
        );
        game.pending.as_mut().unwrap().continuation =
            Continuation::RoundBoundary(Box::new(RoundBoundaryContinuation {
                round: game.public.round,
                current_stage: RoundBoundaryStage::BeforeRoundStart,
                remaining: vec![],
                next_decision_id: game.next_decision_id,
            }));
        assert_eq!(
            game.current_action_window(0),
            ActionWindow::RoundBoundary { player: 0 }
        );
        assert_eq!(game.current_action_window(1), ActionWindow::Closed);
    }

    /// それ以外の pending（ChooseGain、B094 の手番保持提案等）中は
    /// Closed のままにし、RoundBoundary/FeedingPhase に誤って分類しない.
    /// 判定中の pending は apply_free も拒否するため、窓も閉じている.
    // Issue #2282: multi-species anytime exchange (sheep + boar -> cattle).
    const MULTI_CARD: &str = "TEST2282";

    fn multi_animal_game() -> Game {
        let mut def = CardDefinition {
            id: MULTI_CARD.into(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::Anytime(AnytimeSpec {
                allowed_windows: vec![
                    AnytimeWindowKind::OwnTurnBeforeWork,
                    AnytimeWindowKind::OwnTurnAfterWork,
                ],
                frequency: AnytimeFrequency::Unlimited,
                commit_boundary: crate::cards::CommitBoundary::ReversibleUntilBarrier,
                triggers_downstream: false,
                action: AnytimeActionKind::MultiAnimalExchange {
                    payments: vec![(Animal::Sheep, 1), (Animal::Boar, 1)],
                    receive_animal: Animal::Cattle,
                    receive_amount: 1,
                },
            })],
            use_limit: None,
            post_play: PostPlayDestination::PlayedArea,
        };
        def.id = MULTI_CARD.into();
        let mut set = verified_basic_card_set(2).expect("two-player base set");
        set.definitions.push(def);
        let mut game = Game::with_cards(
            Config {
                players: 2,
                seed: 2282,
                additional_action_space_enabled: false,
            },
            set,
        )
        .expect("game setup");
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != MULTI_CARD);
        }
        game.cards.undealt.retain(|id| id != MULTI_CARD);
        game.public.active_player = 0;
        game.public.players[0].played_cards.push(MULTI_CARD.into());
        game
    }

    fn multi_payload() -> crate::engine::AnytimePayload {
        crate::engine::AnytimePayload::MultiAnimalExchange {
            payment_locations: vec![
                crate::engine::AnimalLocation::Stable(1),
                crate::engine::AnimalLocation::Stable(2),
            ],
            receive_destination: crate::engine::AnimalLocation::Pet,
        }
    }

    fn multi_action() -> FreeAction {
        FreeAction::CardAnytime {
            card_id: MULTI_CARD.into(),
            effect_index: 0,
            payload: multi_payload(),
        }
    }

    #[test]
    fn multi_animal_exchange_applies_when_both_species_are_held() {
        let mut game = multi_animal_game();
        let p = &mut game.public.players[0];
        p.farm[1].stable = true;
        p.farm[1].stable_animal = Some(Animal::Sheep);
        p.farm[2].stable = true;
        p.farm[2].stable_animal = Some(Animal::Boar);
        assert_eq!(
            game.current_action_window(0),
            ActionWindow::OwnTurnBeforeWork
        );
        let legal = game.legal_anytime_actions(0);
        assert!(
            legal.contains(&multi_action()),
            "sheep+boar must offer the multi-animal exchange: {legal:?}"
        );
        game.apply_free(0, multi_action()).unwrap();
        let p = &game.public.players[0];
        assert_eq!(p.animal_count(Animal::Sheep), 0);
        assert_eq!(p.animal_count(Animal::Boar), 0);
        assert_eq!(p.animal_count(Animal::Cattle), 1);
    }

    #[test]
    fn multi_animal_exchange_stays_unavailable_without_either_species() {
        // Sheep only: the boar half of the payment is missing.
        let mut game = multi_animal_game();
        game.public.players[0].farm[1].stable = true;
        game.public.players[0].farm[1].stable_animal = Some(Animal::Sheep);
        assert!(!game.legal_anytime_actions(0).contains(&multi_action()));
        let hash = game.state_hash();
        assert!(game.apply_free(0, multi_action()).is_err());
        assert_eq!(game.state_hash(), hash);

        // Boar only: the sheep half of the payment is missing.
        let mut game = multi_animal_game();
        game.public.players[0].farm[2].stable = true;
        game.public.players[0].farm[2].stable_animal = Some(Animal::Boar);
        assert!(!game.legal_anytime_actions(0).contains(&multi_action()));
        let hash = game.state_hash();
        assert!(game.apply_free(0, multi_action()).is_err());
        assert_eq!(game.state_hash(), hash);

        // Already holding cattle does not substitute for the missing pair.
        let mut game = multi_animal_game();
        game.public.players[0].farm[1].stable = true;
        game.public.players[0].farm[1].stable_animal = Some(Animal::Cattle);
        assert!(!game.legal_anytime_actions(0).contains(&multi_action()));
        assert!(game.apply_free(0, multi_action()).is_err());
    }

    #[test]
    fn current_action_window_other_pending_stays_closed() {
        let mut game = fresh_game();
        with_pending(
            &mut game,
            0,
            PendingKind::ChooseGain {
                source_card: "TEST".into(),
                options: vec![],
            },
        );
        assert_eq!(game.current_action_window(0), ActionWindow::Closed);
        assert_eq!(game.current_action_window(1), ActionWindow::Closed);
    }
}

#[cfg(test)]
mod raw_crop_conversion_tests {
    use super::*;

    #[test]
    fn raw_crop_is_one_food_even_with_fireplace_and_during_other_seats_work() {
        let mut game = Game::new(Config {
            seed: 61,
            players: 2,
            additional_action_space_enabled: false,
        });
        let owner = game.public.active_player;
        let mut fireplace = false;
        loop {
            if fireplace && game.legal_spaces().contains(&Space::VegetableSeeds) {
                break;
            }
            let first = if !fireplace
                && game.legal_spaces().contains(&Space::MajorImprovement)
                && game.public.players[owner].supply.clay >= 2
            {
                fireplace = true;
                Action {
                    space: Space::MajorImprovement,
                    detail: Detail::Buy {
                        improvement: Improvement::Fireplace2,
                        instant_bake: 0,
                    },
                }
            } else {
                Action {
                    space: Space::ClayPit,
                    detail: Detail::None,
                }
            };
            game.apply(first).unwrap();
            for space in [Space::Forest, Space::GrainSeeds, Space::Fishing] {
                game.apply(Action {
                    space,
                    detail: Detail::None,
                })
                .unwrap();
            }
            assert!(game.public.round <= 10);
        }
        game.apply(Action {
            space: Space::VegetableSeeds,
            detail: Detail::None,
        })
        .unwrap();
        assert_ne!(game.public.active_player, owner);
        let before = game.public.players[owner].supply.clone();
        let active = game.public.active_player;
        let workers = game.public.workers_placed.clone();
        let raw = FreeAction::ConvertRawCrop {
            good: Good::Vegetable,
            quantity: 1,
        };
        let mut cooked = game.clone();
        cooked
            .apply_free(
                owner,
                FreeAction::ConvertCrop {
                    good: Good::Vegetable,
                    quantity: 1,
                },
            )
            .unwrap();
        assert_eq!(cooked.public.players[owner].supply.food, before.food + 2);
        assert!(game.validate_free(owner, &raw).is_ok());
        game.apply_free(owner, raw).unwrap();
        assert_eq!(game.public.players[owner].supply.food, before.food + 1);
        assert_eq!(
            game.public.players[owner].supply.vegetable,
            before.vegetable - 1
        );
        assert_eq!(game.public.active_player, active);
        assert_eq!(game.public.workers_placed, workers);
        let saved = game.save_json().unwrap();
        assert!(game
            .apply_free(
                owner,
                FreeAction::ConvertRawCrop {
                    good: Good::Wood,
                    quantity: 1
                }
            )
            .is_err());
        assert_eq!(game.save_json().unwrap(), saved);
        assert_eq!(
            Game::load_json(&saved).unwrap().state_hash(),
            game.state_hash()
        );
    }
}

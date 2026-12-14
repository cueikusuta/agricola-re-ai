//! Issue #594: Cross-player optional interrupt, trade, steal, and grant queue
//! foundation.
//!
//! Allows temporarily transferring decision authority from the active turn
//! player (`saved_active_player`) to one or more other players in official
//! clockwise seat order, executing validated optional trades/purchases/claims,
//! and cleanly restoring `PublicState::active_player` once all queued
//! interrupts resolve.
//!
//! Pure additive module — preserves `LOG_VERSION=5` `state_hash()`.

use crate::model::{Good, Player, PublicState};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// Payload describing what a non-active (or active) player may decide during
/// a cross-player interrupt.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum InterruptKind {
    /// Bilateral trade between `decider` and `counterparty` (`D159, D161, E095`).
    OptionalTrade {
        give: Vec<(Good, u32)>,
        receive: Vec<(Good, u32)>,
        counterparty: usize,
    },
    /// Decider buys up to `max_amount` units of `good` from `seller` by paying
    /// `unit_payment` per unit (`D161, E167`).
    OptionalBuyFromActor {
        unit_payment: Vec<(Good, u32)>,
        good: Good,
        max_amount: u32,
        seller: usize,
    },
    /// Decider claims `amount` of `good` from `victim`, optionally paying
    /// `compensation` back to `victim`.
    OptionalStealOrClaim {
        good: Good,
        amount: u32,
        victim: usize,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        compensation: Vec<(Good, u32)>,
    },
    /// Decider may execute a triggered bonus action (`D128, D149, E149`).
    OptionalActionGrant {
        action_label: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        cost: Vec<(Good, u32)>,
        /// True for cards like `E149` (Midnight Fencer) that may exceed the
        /// standard 15-fence supply cap when interrupting.
        #[serde(default)]
        bypass_fence_limit: bool,
    },
    /// Isolated stock reservation/claim (`E148` Lazybones).
    StockIsolationClaim { good: Good, amount: u32 },
}

/// One queued cross-player interrupt awaiting resolution.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InterruptRequest {
    pub id: u64,
    pub decider: usize,
    pub triggering_actor: usize,
    pub source_card: String,
    pub play_order: usize,
    pub kind: InterruptKind,
    #[serde(default = "default_true")]
    pub optional: bool,
}

fn default_true() -> bool {
    true
}

/// Candidate passed to `InterruptSession::enqueue_clockwise`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InterruptCandidate {
    pub decider: usize,
    pub source_card: String,
    pub play_order: usize,
    pub kind: InterruptKind,
    pub optional: bool,
}

/// Decision submitted by `request.decider`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "choice", rename_all = "snake_case")]
pub enum InterruptDecision {
    Accept,
    AcceptQuantity { amount: u32 },
    Decline,
}

/// Recorded outcome of a resolved interrupt.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InterruptOutcome {
    pub id: u64,
    pub decider: usize,
    pub source_card: String,
    pub accepted: bool,
    pub quantity: u32,
}

/// Stateful interrupt queue that suspends and restores `PublicState::active_player`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InterruptSession {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub saved_active_player: Option<usize>,
    #[serde(default)]
    pub next_id: u64,
    #[serde(default, skip_serializing_if = "VecDeque::is_empty")]
    pub queue: VecDeque<InterruptRequest>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub resolved: Vec<InterruptOutcome>,
}

fn good_amount(player: &Player, good: Good) -> u32 {
    player.supply.get(good)
}

fn add_good(player: &mut Player, good: Good, delta: u32) {
    match good {
        Good::Wood => player.supply.wood += delta,
        Good::Clay => player.supply.clay += delta,
        Good::Reed => player.supply.reed += delta,
        Good::Stone => player.supply.stone += delta,
        Good::Food => player.supply.food += delta,
        Good::Grain => player.supply.grain += delta,
        Good::Vegetable => player.supply.vegetable += delta,
    }
}

fn sub_good(player: &mut Player, good: Good, delta: u32) {
    match good {
        Good::Wood => player.supply.wood = player.supply.wood.saturating_sub(delta),
        Good::Clay => player.supply.clay = player.supply.clay.saturating_sub(delta),
        Good::Reed => player.supply.reed = player.supply.reed.saturating_sub(delta),
        Good::Stone => player.supply.stone = player.supply.stone.saturating_sub(delta),
        Good::Food => player.supply.food = player.supply.food.saturating_sub(delta),
        Good::Grain => player.supply.grain = player.supply.grain.saturating_sub(delta),
        Good::Vegetable => player.supply.vegetable = player.supply.vegetable.saturating_sub(delta),
    }
}

fn can_afford(player: &Player, bundle: &[(Good, u32)], multiplier: u32) -> bool {
    let mut totals = [0u32; 7];
    for &(good, qty) in bundle {
        let idx = match good {
            Good::Wood => 0,
            Good::Clay => 1,
            Good::Reed => 2,
            Good::Stone => 3,
            Good::Food => 4,
            Good::Grain => 5,
            Good::Vegetable => 6,
        };
        totals[idx] = totals[idx].saturating_add(qty.saturating_mul(multiplier));
    }
    let goods = [
        Good::Wood,
        Good::Clay,
        Good::Reed,
        Good::Stone,
        Good::Food,
        Good::Grain,
        Good::Vegetable,
    ];
    goods
        .iter()
        .enumerate()
        .all(|(i, &g)| good_amount(player, g) >= totals[i])
}

/// Clockwise distance from `start_seat` to `seat` in a table of `player_count`.
pub const fn clockwise_offset(player_count: usize, start_seat: usize, seat: usize) -> usize {
    if player_count == 0 {
        return seat;
    }
    (seat + player_count - (start_seat % player_count)) % player_count
}

impl InterruptSession {
    pub fn is_active(&self) -> bool {
        !self.queue.is_empty()
    }

    pub fn current(&self) -> Option<&InterruptRequest> {
        self.queue.front()
    }

    /// Which player currently holds decision authority (for `Observation` / AI).
    pub fn current_decider(&self) -> Option<usize> {
        self.queue.front().map(|r| r.decider)
    }

    /// Enqueue a batch of interrupt candidates in official clockwise order
    /// starting from `triggering_actor` (or the next seat clockwise when
    /// `exclude_triggering_actor` is `true`).
    ///
    /// Saves `state.active_player` if not already suspended and switches
    /// `state.active_player` to the first queued decider.
    pub fn enqueue_clockwise(
        &mut self,
        state: &mut PublicState,
        triggering_actor: usize,
        mut candidates: Vec<InterruptCandidate>,
        exclude_triggering_actor: bool,
    ) -> usize {
        let player_count = state.players.len();
        if exclude_triggering_actor {
            candidates.retain(|c| c.decider != triggering_actor);
        }
        candidates.retain(|c| c.decider < player_count);
        if candidates.is_empty() {
            return 0;
        }

        let start_seat = if exclude_triggering_actor && player_count > 0 {
            (triggering_actor + 1) % player_count
        } else {
            triggering_actor
        };

        candidates.sort_by_key(|c| {
            (
                clockwise_offset(player_count, start_seat, c.decider),
                c.play_order,
                c.source_card.clone(),
            )
        });

        if self.saved_active_player.is_none() {
            self.saved_active_player = Some(state.active_player);
        }

        let count = candidates.len();
        for cand in candidates {
            self.next_id += 1;
            self.queue.push_back(InterruptRequest {
                id: self.next_id,
                decider: cand.decider,
                triggering_actor,
                source_card: cand.source_card,
                play_order: cand.play_order,
                kind: cand.kind,
                optional: cand.optional,
            });
        }

        if let Some(front) = self.queue.front() {
            state.active_player = front.decider;
        }
        count
    }

    /// Resolve the front interrupt request, mutating `state` atomically if
    /// accepted and advancing or restoring `state.active_player`.
    pub fn resolve_current(
        &mut self,
        state: &mut PublicState,
        decision: InterruptDecision,
    ) -> Result<InterruptOutcome, String> {
        let req = self
            .queue
            .front()
            .cloned()
            .ok_or_else(|| "no active interrupt to resolve".to_string())?;

        if state.active_player != req.decider {
            return Err(format!(
                "active_player {} does not match interrupt decider {}",
                state.active_player, req.decider
            ));
        }

        if matches!(decision, InterruptDecision::Decline) && !req.optional {
            return Err(format!(
                "interrupt {} ({}) is mandatory and cannot be declined",
                req.id, req.source_card
            ));
        }

        let (accepted, quantity) = match decision {
            InterruptDecision::Decline => (false, 0),
            InterruptDecision::Accept => {
                self.apply_request(state, &req, None)?;
                (true, 1)
            }
            InterruptDecision::AcceptQuantity { amount } => {
                if amount == 0 {
                    if !req.optional {
                        return Err(format!(
                            "mandatory interrupt {} ({}) requires quantity > 0",
                            req.id, req.source_card
                        ));
                    }
                    (false, 0)
                } else {
                    self.apply_request(state, &req, Some(amount))?;
                    (true, amount)
                }
            }
        };

        self.queue.pop_front();
        if let Some(next) = self.queue.front() {
            state.active_player = next.decider;
        } else if let Some(saved) = self.saved_active_player.take() {
            state.active_player = saved;
        }

        let outcome = InterruptOutcome {
            id: req.id,
            decider: req.decider,
            source_card: req.source_card,
            accepted,
            quantity,
        };
        self.resolved.push(outcome.clone());
        Ok(outcome)
    }

    fn apply_request(
        &self,
        state: &mut PublicState,
        req: &InterruptRequest,
        requested_qty: Option<u32>,
    ) -> Result<(), String> {
        let decider = req.decider;
        match &req.kind {
            InterruptKind::OptionalTrade {
                give,
                receive,
                counterparty,
            } => {
                let cp = *counterparty;
                if decider >= state.players.len() || cp >= state.players.len() || decider == cp {
                    return Err("invalid trade participant index".to_string());
                }
                if !can_afford(&state.players[decider], give, 1) {
                    return Err("decider cannot afford trade give bundle".to_string());
                }
                if !can_afford(&state.players[cp], receive, 1) {
                    return Err("counterparty cannot afford trade receive bundle".to_string());
                }
                for &(g, q) in give {
                    sub_good(&mut state.players[decider], g, q);
                    add_good(&mut state.players[cp], g, q);
                }
                for &(g, q) in receive {
                    sub_good(&mut state.players[cp], g, q);
                    add_good(&mut state.players[decider], g, q);
                }
            }
            InterruptKind::OptionalBuyFromActor {
                unit_payment,
                good,
                max_amount,
                seller,
            } => {
                let seller_idx = *seller;
                let qty = requested_qty.unwrap_or(1);
                if qty == 0 || qty > *max_amount {
                    return Err(format!("buy quantity {qty} out of range 1..={max_amount}"));
                }
                if decider >= state.players.len()
                    || seller_idx >= state.players.len()
                    || decider == seller_idx
                {
                    return Err("invalid buy participant index".to_string());
                }
                if !can_afford(&state.players[decider], unit_payment, qty) {
                    return Err("buyer cannot afford total payment".to_string());
                }
                if good_amount(&state.players[seller_idx], *good) < qty {
                    return Err("seller does not have enough stock".to_string());
                }
                for &(g, q) in unit_payment {
                    let total = q.saturating_mul(qty);
                    sub_good(&mut state.players[decider], g, total);
                    add_good(&mut state.players[seller_idx], g, total);
                }
                sub_good(&mut state.players[seller_idx], *good, qty);
                add_good(&mut state.players[decider], *good, qty);
            }
            InterruptKind::OptionalStealOrClaim {
                good,
                amount,
                victim,
                compensation,
            } => {
                let victim_idx = *victim;
                if decider >= state.players.len()
                    || victim_idx >= state.players.len()
                    || decider == victim_idx
                {
                    return Err("invalid steal/claim participant index".to_string());
                }
                if !can_afford(&state.players[decider], compensation, 1) {
                    return Err("decider cannot afford compensation".to_string());
                }
                if good_amount(&state.players[victim_idx], *good) < *amount {
                    return Err("victim does not hold required good".to_string());
                }
                for &(g, q) in compensation {
                    sub_good(&mut state.players[decider], g, q);
                    add_good(&mut state.players[victim_idx], g, q);
                }
                sub_good(&mut state.players[victim_idx], *good, *amount);
                add_good(&mut state.players[decider], *good, *amount);
            }
            InterruptKind::OptionalActionGrant { cost, .. } => {
                if decider >= state.players.len() {
                    return Err("invalid action-grant decider".to_string());
                }
                if !can_afford(&state.players[decider], cost, 1) {
                    return Err("decider cannot afford granted action cost".to_string());
                }
                for &(g, q) in cost {
                    sub_good(&mut state.players[decider], g, q);
                }
            }
            InterruptKind::StockIsolationClaim { good, amount } => {
                if decider >= state.players.len() {
                    return Err("invalid stock-isolation decider".to_string());
                }
                add_good(&mut state.players[decider], *good, *amount);
            }
        }
        Ok(())
    }
}

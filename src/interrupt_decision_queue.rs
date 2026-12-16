//! Shared foundation for out-of-turn interrupt decision queues (#594).
//!
//! Layers a pending decision queue above event notifications so non-active players
//! can receive temporary decision authority (optional trades, steals, or bonus actions)
//! in deterministic clockwise order and cleanly resume the suspended active player's turn.
//! Also provides E148 isolated card stock and E149 fence-cap override primitives.

use crate::model::{Good, Supply};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// Standard per-player fence limit in Agricola Revised Edition.
pub const STANDARD_FENCE_CAP: u8 = 15;

/// Kind of interrupt choice offered to a non-active player.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum InterruptKind {
    OptionalTrade {
        give: Vec<(Good, u32)>,
        receive: Vec<(Good, u32)>,
    },
    OptionalSteal {
        good: Good,
        amount: u32,
    },
    /// E149 (Midnight Fencer): build fences out of turn, optionally exceeding the 15-fence cap.
    OptionalBuildFences {
        allow_exceed_fence_cap: bool,
    },
    /// E148 (Lazybones): deposit into an isolated card stock.
    OptionalIsolatedStockDeposit {
        good: Good,
        amount: u32,
    },
    OptionalCustomTrigger,
}

/// A single pending interrupt prompt awaiting a responder player's choice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InterruptPrompt {
    pub responder_player: usize,
    pub triggering_player: usize,
    pub card_id: String,
    pub kind: InterruptKind,
    pub optional: bool,
}

/// Result returned when the front interrupt prompt is resolved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolvedInterrupt {
    pub prompt: InterruptPrompt,
    pub accepted: bool,
    /// `Some(player_id)` when the queue is now empty and control returns to the suspended turn player.
    pub resumed_active_player: Option<usize>,
}

/// Queue managing suspended active-turn state and clockwise out-of-turn interrupt decisions.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InterruptDecisionQueue {
    suspended_active_player: Option<usize>,
    pending: VecDeque<InterruptPrompt>,
}

impl InterruptDecisionQueue {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_active(&self) -> bool {
        !self.pending.is_empty()
    }

    pub fn suspended_active_player(&self) -> Option<usize> {
        self.suspended_active_player
    }

    pub fn current_prompt(&self) -> Option<&InterruptPrompt> {
        self.pending.front()
    }

    /// Returns the player who currently holds decision authority (for AI observation & UI parity):
    /// the front interrupt responder if an interrupt is active, otherwise `normal_active_player`.
    pub fn current_decision_maker(&self, normal_active_player: usize) -> usize {
        self.pending
            .front()
            .map_or(normal_active_player, |p| p.responder_player)
    }

    /// Suspends `active_player` and enqueues `prompts` sorted clockwise starting from the
    /// player immediately to `active_player`'s left, then deterministically by `card_id`.
    /// Does nothing if `prompts` is empty.
    pub fn begin_interrupt_window(
        &mut self,
        active_player: usize,
        player_count: usize,
        mut prompts: Vec<InterruptPrompt>,
    ) {
        if prompts.is_empty() {
            return;
        }
        if self.suspended_active_player.is_none() {
            self.suspended_active_player = Some(active_player);
        }
        if player_count > 0 {
            let first_after = (active_player + 1) % player_count;
            prompts.sort_by(|a, b| {
                let a_ord = (a.responder_player + player_count - first_after) % player_count;
                let b_ord = (b.responder_player + player_count - first_after) % player_count;
                a_ord.cmp(&b_ord).then_with(|| a.card_id.cmp(&b.card_id))
            });
        } else {
            prompts.sort_by(|a, b| a.card_id.cmp(&b.card_id));
        }
        self.pending.extend(prompts);
    }

    /// Resolves the front interrupt prompt. When the final prompt is resolved, clears
    /// `suspended_active_player` and returns it in `resumed_active_player`.
    pub fn resolve_front(&mut self, accepted: bool) -> Option<ResolvedInterrupt> {
        let prompt = self.pending.pop_front()?;
        let resumed_active_player = if self.pending.is_empty() {
            self.suspended_active_player.take()
        } else {
            None
        };
        Some(ResolvedInterrupt {
            prompt,
            accepted,
            resumed_active_player,
        })
    }
}

/// Isolated stock ledger kept separate from a player's normal `Supply` (e.g. E148 Lazybones).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct IsolatedCardStock {
    pub card_id: String,
    pub stored: Supply,
}

impl IsolatedCardStock {
    pub fn new(card_id: impl Into<String>) -> Self {
        Self {
            card_id: card_id.into(),
            stored: Supply::default(),
        }
    }

    pub fn deposit(&mut self, good: Good, amount: u32) {
        self.stored.gain(good, amount);
    }

    /// Withdraws `amount` of `good` from the isolated stock into `player_supply`.
    pub fn withdraw_to_supply(
        &mut self,
        good: Good,
        amount: u32,
        player_supply: &mut Supply,
    ) -> bool {
        if self.stored.pay(good, amount).is_err() {
            return false;
        }
        player_supply.gain(good, amount);
        true
    }
}

/// Computes the effective fence cap, supporting E149 (Midnight Fencer) exceeding the standard 15-fence cap.
pub const fn effective_fence_cap(extra_fences_from_e149: u8) -> u8 {
    STANDARD_FENCE_CAP.saturating_add(extra_fences_from_e149)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clockwise_interrupt_window_suspends_and_resumes_active_player() {
        let mut queue = InterruptDecisionQueue::new();
        assert_eq!(queue.current_decision_maker(1), 1);

        // Active player is 1 in a 4-player game -> clockwise order is 2, 3, 0.
        let prompts = vec![
            InterruptPrompt {
                responder_player: 0,
                triggering_player: 1,
                card_id: "D161".to_string(),
                kind: InterruptKind::OptionalCustomTrigger,
                optional: true,
            },
            InterruptPrompt {
                responder_player: 3,
                triggering_player: 1,
                card_id: "E095".to_string(),
                kind: InterruptKind::OptionalCustomTrigger,
                optional: true,
            },
            InterruptPrompt {
                responder_player: 2,
                triggering_player: 1,
                card_id: "D159".to_string(),
                kind: InterruptKind::OptionalCustomTrigger,
                optional: true,
            },
        ];

        queue.begin_interrupt_window(1, 4, prompts);
        assert!(queue.is_active());
        assert_eq!(queue.suspended_active_player(), Some(1));

        // First responder: player 2
        assert_eq!(queue.current_decision_maker(1), 2);
        let r1 = queue.resolve_front(true).unwrap();
        assert_eq!(r1.prompt.responder_player, 2);
        assert_eq!(r1.resumed_active_player, None);

        // Second responder: player 3
        assert_eq!(queue.current_decision_maker(1), 3);
        let r2 = queue.resolve_front(false).unwrap();
        assert_eq!(r2.prompt.responder_player, 3);
        assert_eq!(r2.resumed_active_player, None);

        // Final responder: player 0 -> resumes active player 1
        assert_eq!(queue.current_decision_maker(1), 0);
        let r3 = queue.resolve_front(true).unwrap();
        assert_eq!(r3.prompt.responder_player, 0);
        assert_eq!(r3.resumed_active_player, Some(1));
        assert!(!queue.is_active());
        assert_eq!(queue.current_decision_maker(1), 1);
    }

    #[test]
    fn e148_isolated_stock_and_e149_fence_cap_override() {
        let mut isolated = IsolatedCardStock::new("E148");
        let mut normal_supply = Supply::default();
        isolated.deposit(Good::Wood, 3);

        // Normal supply does not see isolated stock until explicitly withdrawn.
        assert_eq!(normal_supply.get(Good::Wood), 0);
        assert_eq!(isolated.stored.get(Good::Wood), 3);

        assert!(!isolated.withdraw_to_supply(Good::Wood, 4, &mut normal_supply));
        assert!(isolated.withdraw_to_supply(Good::Wood, 2, &mut normal_supply));
        assert_eq!(normal_supply.get(Good::Wood), 2);
        assert_eq!(isolated.stored.get(Good::Wood), 1);

        assert_eq!(effective_fence_cap(0), 15);
        assert_eq!(effective_fence_cap(4), 19);
    }
}

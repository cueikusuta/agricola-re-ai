//! #553: Unified other-player / any-player after-worker space reaction primitive
//! (targeting E066, C145, E160, D160, A077 and similar cards).
//!
//! Models space-triggered reactions that fire when another player (or any player)
//! uses a matching action space, using a single composable rule type:
//! - `ReactionActorScope`: `AnyPlayer` | `OtherPlayersOnly`
//! - `ReactionRecipient`: `Owner` | `ActingPlayer` | `AllOtherPlayers`
//! - `ReactionCondition`: `None` | `SiblingOccupied(space_id)` | `ActorFirstPlacement`
//!
//! Provides a dedicated `dispatch_any_player_after_worker` evaluator ordered
//! clockwise from the acting player with once-per-trigger idempotency so
//! post-work and pending-resume paths never double-fire reactions.

use crate::model::{Good, Supply};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Who using the action space can trigger the reaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ReactionActorScope {
    AnyPlayer,
    OtherPlayersOnly,
}

/// Who receives the granted goods when the reaction triggers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ReactionRecipient {
    Owner,
    ActingPlayer,
    AllOtherPlayers,
}

/// Additional guard condition checked at the moment of worker placement.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ReactionCondition {
    None,
    /// Requires a paired/sibling action space to already be occupied.
    SiblingOccupied {
        space_id: String,
    },
    /// Requires this placement to be the acting player's first worker in the round.
    ActorFirstPlacement,
}

/// Single registered after-worker reaction rule owned by a player.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnyPlayerAfterWorkerRule {
    pub owner_seat: usize,
    pub card_id: String,
    pub trigger_space_ids: Vec<String>,
    pub scope: ReactionActorScope,
    pub recipient: ReactionRecipient,
    pub condition: ReactionCondition,
    pub grant_good: Good,
    pub grant_amount: u32,
}

/// Snapshot of a completed worker placement event evaluated once per placement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AfterWorkerEventContext {
    pub event_id: u64,
    pub player_count: usize,
    pub acting_seat: usize,
    pub used_space_id: String,
    pub actor_placement_index_in_round: u8,
    pub occupied_spaces: BTreeSet<String>,
}

/// Concrete resource grant produced by `dispatch_any_player_after_worker`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReactionGrant {
    pub source_card_id: String,
    pub owner_seat: usize,
    pub recipient_seat: usize,
    pub good: Good,
    pub amount: u32,
}

/// Idempotency guard ensuring a given `(event_id, owner_seat, card_id)` fires at
/// most once across direct post-work completion and pending-resume paths.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReactionDispatchLedger {
    fired: BTreeSet<(u64, usize, String)>,
}

impl ReactionDispatchLedger {
    pub fn mark_if_unfired(&mut self, event_id: u64, owner_seat: usize, card_id: &str) -> bool {
        self.fired
            .insert((event_id, owner_seat, card_id.to_string()))
    }
}

fn rule_matches(rule: &AnyPlayerAfterWorkerRule, ctx: &AfterWorkerEventContext) -> bool {
    if rule.grant_amount == 0 {
        return false;
    }
    if !rule
        .trigger_space_ids
        .iter()
        .any(|s| s == &ctx.used_space_id)
    {
        return false;
    }
    match rule.scope {
        ReactionActorScope::AnyPlayer => {}
        ReactionActorScope::OtherPlayersOnly => {
            if rule.owner_seat == ctx.acting_seat {
                return false;
            }
        }
    }
    match &rule.condition {
        ReactionCondition::None => true,
        ReactionCondition::SiblingOccupied { space_id } => ctx.occupied_spaces.contains(space_id),
        ReactionCondition::ActorFirstPlacement => ctx.actor_placement_index_in_round == 1,
    }
}

/// Evaluates all matching `AnyPlayerAfterWorkerRule` entries in deterministic
/// clockwise order starting from `ctx.acting_seat`, returning the exact list of
/// `ReactionGrant` records while enforcing once-per-event idempotency via `ledger`.
pub fn dispatch_any_player_after_worker(
    rules: &[AnyPlayerAfterWorkerRule],
    ctx: &AfterWorkerEventContext,
    ledger: &mut ReactionDispatchLedger,
) -> Vec<ReactionGrant> {
    if ctx.player_count == 0 {
        return Vec::new();
    }

    let mut matched: Vec<&AnyPlayerAfterWorkerRule> = rules
        .iter()
        .filter(|r| r.owner_seat < ctx.player_count && rule_matches(r, ctx))
        .collect();

    matched.sort_by(|a, b| {
        let a_key = (a.owner_seat + ctx.player_count - ctx.acting_seat) % ctx.player_count;
        let b_key = (b.owner_seat + ctx.player_count - ctx.acting_seat) % ctx.player_count;
        a_key.cmp(&b_key).then_with(|| a.card_id.cmp(&b.card_id))
    });

    let mut grants = Vec::new();
    for rule in matched {
        if !ledger.mark_if_unfired(ctx.event_id, rule.owner_seat, &rule.card_id) {
            continue;
        }
        match rule.recipient {
            ReactionRecipient::Owner => {
                grants.push(ReactionGrant {
                    source_card_id: rule.card_id.clone(),
                    owner_seat: rule.owner_seat,
                    recipient_seat: rule.owner_seat,
                    good: rule.grant_good,
                    amount: rule.grant_amount,
                });
            }
            ReactionRecipient::ActingPlayer => {
                grants.push(ReactionGrant {
                    source_card_id: rule.card_id.clone(),
                    owner_seat: rule.owner_seat,
                    recipient_seat: ctx.acting_seat,
                    good: rule.grant_good,
                    amount: rule.grant_amount,
                });
            }
            ReactionRecipient::AllOtherPlayers => {
                for offset in 1..ctx.player_count {
                    let seat = (ctx.acting_seat + offset) % ctx.player_count;
                    grants.push(ReactionGrant {
                        source_card_id: rule.card_id.clone(),
                        owner_seat: rule.owner_seat,
                        recipient_seat: seat,
                        good: rule.grant_good,
                        amount: rule.grant_amount,
                    });
                }
            }
        }
    }

    grants
}

/// Applies computed `ReactionGrant` records directly onto per-seat supplies.
pub fn apply_reaction_grants(grants: &[ReactionGrant], supplies: &mut [Supply]) {
    for g in grants {
        if let Some(s) = supplies.get_mut(g.recipient_seat) {
            let current = s.get(g.good);
            s.set(g.good, current.saturating_add(g.amount));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dispatches_other_player_and_any_player_reactions_with_idempotency() {
        let rules = vec![
            AnyPlayerAfterWorkerRule {
                owner_seat: 2,
                card_id: "E066".to_string(),
                trigger_space_ids: vec!["GrainSeeds".to_string()],
                scope: ReactionActorScope::OtherPlayersOnly,
                recipient: ReactionRecipient::Owner,
                condition: ReactionCondition::None,
                grant_good: Good::Food,
                grant_amount: 1,
            },
            AnyPlayerAfterWorkerRule {
                owner_seat: 0,
                card_id: "C145".to_string(),
                trigger_space_ids: vec!["GrainSeeds".to_string()],
                scope: ReactionActorScope::OtherPlayersOnly,
                recipient: ReactionRecipient::Owner,
                condition: ReactionCondition::None,
                grant_good: Good::Grain,
                grant_amount: 1,
            },
            AnyPlayerAfterWorkerRule {
                owner_seat: 1,
                card_id: "D160".to_string(),
                trigger_space_ids: vec!["GrainSeeds".to_string()],
                scope: ReactionActorScope::AnyPlayer,
                recipient: ReactionRecipient::AllOtherPlayers,
                condition: ReactionCondition::ActorFirstPlacement,
                grant_good: Good::Food,
                grant_amount: 1,
            },
        ];

        let mut occupied = BTreeSet::new();
        occupied.insert("GrainSeeds".to_string());
        let ctx = AfterWorkerEventContext {
            event_id: 101,
            player_count: 3,
            acting_seat: 0,
            used_space_id: "GrainSeeds".to_string(),
            actor_placement_index_in_round: 1,
            occupied_spaces: occupied,
        };

        let mut ledger = ReactionDispatchLedger::default();
        let grants = dispatch_any_player_after_worker(&rules, &ctx, &mut ledger);

        // Seat 0's C145 is OtherPlayersOnly -> does NOT fire for acting_seat 0.
        // Seat 1's D160 (AnyPlayer, AllOtherPlayers) fires first clockwise -> grants to seats 1 & 2.
        // Seat 2's E066 (OtherPlayersOnly, Owner) fires next -> grants to seat 2.
        assert_eq!(grants.len(), 3);
        assert_eq!(grants[0].source_card_id, "D160");
        assert_eq!(grants[0].recipient_seat, 1);
        assert_eq!(grants[1].source_card_id, "D160");
        assert_eq!(grants[1].recipient_seat, 2);
        assert_eq!(grants[2].source_card_id, "E066");
        assert_eq!(grants[2].recipient_seat, 2);

        let mut supplies = vec![Supply::default(); 3];
        apply_reaction_grants(&grants, &mut supplies);
        assert_eq!(supplies[0].get(Good::Food), 0);
        assert_eq!(supplies[1].get(Good::Food), 1);
        assert_eq!(supplies[2].get(Good::Food), 2);

        // Re-running on same event_id (e.g. pending resume) is a strict no-op.
        let second = dispatch_any_player_after_worker(&rules, &ctx, &mut ledger);
        assert!(second.is_empty());
    }

    #[test]
    fn checks_sibling_occupied_condition() {
        let rules = vec![AnyPlayerAfterWorkerRule {
            owner_seat: 1,
            card_id: "E160".to_string(),
            trigger_space_ids: vec!["ClayPit".to_string()],
            scope: ReactionActorScope::AnyPlayer,
            recipient: ReactionRecipient::Owner,
            condition: ReactionCondition::SiblingOccupied {
                space_id: "Forest".to_string(),
            },
            grant_good: Good::Clay,
            grant_amount: 1,
        }];

        let mut ledger = ReactionDispatchLedger::default();
        let mut ctx = AfterWorkerEventContext {
            event_id: 201,
            player_count: 2,
            acting_seat: 0,
            used_space_id: "ClayPit".to_string(),
            actor_placement_index_in_round: 2,
            occupied_spaces: BTreeSet::new(),
        };

        assert!(dispatch_any_player_after_worker(&rules, &ctx, &mut ledger).is_empty());

        ctx.event_id = 202;
        ctx.occupied_spaces.insert("Forest".to_string());
        let grants = dispatch_any_player_after_worker(&rules, &ctx, &mut ledger);
        assert_eq!(grants.len(), 1);
        assert_eq!(grants[0].good, Good::Clay);
    }
}

//! Pre-consumption action-space hook vocabulary (Issue #2300 / 旧Issue #2255 split 1/2).
//!
//! Contract: before an action space's stock is consumed (the worker action's
//! consequence step, e.g. animal markets materialising from the accumulated
//! pile), any additional action recorded by the owner's played cards may be
//! resolved. This module owns the *firing determination* (trigger-time
//! predicate), the *resolution seam* (conditions re-checked at resolution
//! time, MTG Comprehensive Rules 603.4-style) and the *atomic consumption
//! point* that runs exactly once per action space use, after every hook has
//! resolved. It deliberately does not own the C015 card definition or any
//! fencing legality rule — those stay in the card-definition and fencing
//! modules.
//!
//! No re-entry: consumption is atomic and takes no callbacks, so a hook
//! resolution can never initiate another mid-action space consumption.
//!
//! OSS source notes (Issue #2300):
//! - MTG Comprehensive Rules §603 (triggered abilities), esp. 603.4 (checking
//!   the condition at trigger time) and the intervening-"if" re-check at
//!   resolution time (magic.wizards.com/en/rules/comprehensive-rules/).
//!   TAKEN: firing conditions are checked at the trigger seam and again at
//!   the resolution seam; a hook whose conditions expired while pending must
//!   not apply (MTG 603.4-style).
//! - NOT taken: the MTG stack/resume machinery (target selection, state-based
//!   actions, suspended spells). Agricola has no stack; the hook contract is
//!   deliberately a pure, atomic pipeline so the consumption always succeeds
//!   (spiced by the task contract), instead of suspending mid-action.

use crate::model::Space;
use serde::{Deserialize, Serialize};

/// The sub-action a pre-consumption hook may insert before the action space is
/// consumed. Kept deliberately small (C015 猟師の囲い is the first consumer);
/// new variants join the vocabulary as cards move in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PreConsumeSubAction {
    /// Build fences at the normal cost (C015 猟師の囲い).
    BuildFences { normal_cost: bool },
}

/// Context observed when a worker uses an action space, before the stock is
/// consumed. Passed by the caller at both the trigger and the resolution
/// seam; a changed value between the two simulates the world changing while
/// the hook is pending (e.g. the hook condition expiring).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PreConsumeContext {
    /// Seat of the acting worker.
    pub actor: usize,
    /// The action space being used.
    pub space: Space,
    /// Stock accumulated on the space at entry (e.g. boar count).
    pub accumulated_amount: u32,
    /// Current round.
    pub round: u8,
    /// Card IDs the actor owns (hooks only fire for these).
    pub owned_card_ids: Vec<String>,
}

/// A hook emitted by the owner's played cards. Triggers are ordinary engine
/// data: no card definition or engine code is required to register one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionSpacePreConsumeHook {
    /// Owning card ID (e.g. `"C015"`).
    pub card_id: String,
    /// Only fires when the used space matches. `None` fires on any space.
    pub trigger_space: Option<Space>,
    /// When `true`, the owner may decline the sub-action (C015 optional).
    pub optional: bool,
    pub sub_action: PreConsumeSubAction,
}

/// A single fence-build candidate: a chosen fence enclosure region, whether
/// it completes an enclosure (囲いの完成), and whether it is legal right now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FenceCandidate {
    /// Empty cells to fence (the regions the enclosure would enclose).
    pub region: Vec<usize>,
    /// Whether this region completes an enclosure (C015's "囲いの完成").
    pub completes_enclosure: bool,
    /// Whether the candidate is legal under the engine's fence rules now.
    pub legal: bool,
}

/// Fence-building judgment, split into "do it / not" and "which segment is
/// chosen". The judgment point (`decide_build_fences`) is the seam engine,
/// cards, or AI policy use to pick a `BuildFenceChoice`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildFenceChoice {
    /// Whether the owner takes the fence-building sub-action.
    pub do_it: bool,
    /// Chosen enclosure region (empty when declined or no legal candidate).
    pub region: Vec<usize>,
}

/// Default judgment at the decide seam.
///
/// Default policy (per the task contract): fire when any legal candidate
/// exists; prefer a candidate that completes the enclosure; otherwise take
/// the first legal candidate; decline when no legal candidate exists. The
/// owner may still decline an optional action before this seam is called.
pub fn decide_build_fences(candidates: &[FenceCandidate]) -> BuildFenceChoice {
    let legal: Vec<&FenceCandidate> = candidates.iter().filter(|c| c.legal).collect();
    let Some(first) = legal.first() else {
        return BuildFenceChoice {
            do_it: false,
            region: Vec::new(),
        };
    };
    let chosen = legal
        .iter()
        .find(|c| c.completes_enclosure)
        .unwrap_or(first);
    BuildFenceChoice {
        do_it: true,
        region: chosen.region.clone(),
    }
}

/// The outcome of resolving a single pre-consumption hook. Consumption
/// always proceeds: this value records whether the additional action was
/// applied, declined, or never fired.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PreConsumeOutcome {
    /// Trigger did not fire: no additional action.
    NotApplicable,
    /// Owner declined the optional sub-action: space use proceeds.
    Declined { card_id: String },
    /// Conditions no longer held at resolution time (MTG CR 603.4-style):
    /// the additional action is skipped, space use proceeds.
    Expired { card_id: String },
    /// Hook resolved before consumption.
    Resolved {
        card_id: String,
        choice: BuildFenceChoice,
    },
}

/// Trigger-time evaluation: the hook fires only for the owning actor's card,
/// only when the used space matches `trigger_space`.
pub fn evaluate_hook_at_trigger(hook: &ActionSpacePreConsumeHook, ctx: &PreConsumeContext) -> bool {
    if !ctx.owned_card_ids.contains(&hook.card_id) {
        return false;
    }
    match hook.trigger_space {
        Some(space) => ctx.space == space,
        None => true,
    }
}

/// Resolution-time evaluation (MTG Comprehensive Rules 603.4-style): the
/// same conditions are re-checked with the live context right before the
/// space is consumed. A hook whose conditions expired while pending must not
/// apply.
pub fn evaluate_hook_at_resolution(
    hook: &ActionSpacePreConsumeHook,
    ctx: &PreConsumeContext,
) -> bool {
    evaluate_hook_at_trigger(hook, ctx)
}

/// Ordering trace entries recorded by the consumption pipeline.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PreConsumeTrace {
    TriggerFired { card_id: String },
    Resolved { card_id: String },
    Declined { card_id: String },
    Expired { card_id: String },
    Consumed { space: Space, amount: u32 },
}

impl PreConsumeTrace {
    pub fn kind(&self) -> &'static str {
        match self {
            PreConsumeTrace::TriggerFired { .. } => "trigger_fired",
            PreConsumeTrace::Resolved { .. } => "resolved",
            PreConsumeTrace::Declined { .. } => "declined",
            PreConsumeTrace::Expired { .. } => "expired",
            PreConsumeTrace::Consumed { .. } => "consumed",
        }
    }
}

/// Fully resolved hook + consumption record. `consumed_amount` is the stock
/// that the action space actually gave up; the trace is the ordered event
/// log proving the hook resolved before the consumption.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConsumeResolution {
    pub outcome: PreConsumeOutcome,
    pub consumed_amount: u32,
    pub trace: Vec<PreConsumeTrace>,
}

/// Resolve one optional pre-consumption hook against the live context and
/// the owner's fence-build candidates, then deterministically record the
/// trace. The owner's explicit decline (`owner_declines == true`) yields
/// [`PreConsumeOutcome::Declined`]; an optional hook with no legal candidate
/// yields [`PreConsumeOutcome::Declined`] with an empty region.
///
/// `resolution_ctx` is checked at resolution time (conditions may expire);
/// pass the same context for the trivial in-mock case.
pub fn resolve_pre_consume_hook(
    hook: &ActionSpacePreConsumeHook,
    trigger_ctx: &PreConsumeContext,
    resolution_ctx: &PreConsumeContext,
    candidates: &[FenceCandidate],
    owner_declines: bool,
) -> (PreConsumeOutcome, Vec<PreConsumeTrace>) {
    let mut trace = Vec::new();
    if !evaluate_hook_at_trigger(hook, trigger_ctx) {
        return (PreConsumeOutcome::NotApplicable, trace);
    }
    trace.push(PreConsumeTrace::TriggerFired {
        card_id: hook.card_id.clone(),
    });
    if !evaluate_hook_at_resolution(hook, resolution_ctx) {
        trace.push(PreConsumeTrace::Expired {
            card_id: hook.card_id.clone(),
        });
        return (
            PreConsumeOutcome::Expired {
                card_id: hook.card_id.clone(),
            },
            trace,
        );
    }
    if hook.optional && owner_declines {
        trace.push(PreConsumeTrace::Declined {
            card_id: hook.card_id.clone(),
        });
        return (
            PreConsumeOutcome::Declined {
                card_id: hook.card_id.clone(),
            },
            trace,
        );
    }
    let choice = decide_build_fences(candidates);
    if !choice.do_it {
        // No legal additional action: the hook still fired but cannot apply.
        trace.push(PreConsumeTrace::Declined {
            card_id: hook.card_id.clone(),
        });
        return (
            PreConsumeOutcome::Declined {
                card_id: hook.card_id.clone(),
            },
            trace,
        );
    }
    trace.push(PreConsumeTrace::Resolved {
        card_id: hook.card_id.clone(),
    });
    (
        PreConsumeOutcome::Resolved {
            card_id: hook.card_id.clone(),
            choice,
        },
        trace,
    )
}

/// Atomic consumption point: resolve every pending hook first, then consume
/// the stock. Runs exactly once per action space use and never re-enters: a
/// hook resolution cannot initiate another consumption (no callbacks are
/// accepted). The space use always completes — declined, expired, and
/// not-applicable hooks all leave the consumption unchanged, so a space use
/// succeeds even when the additional action was declined or unavailable.
pub fn consume_after_hooks(
    space: Space,
    stock: u32,
    outcomes: Vec<(PreConsumeOutcome, Vec<PreConsumeTrace>)>,
) -> ConsumeResolution {
    let mut trace = Vec::new();
    let mut outcome = PreConsumeOutcome::NotApplicable;
    for (hook_outcome, hook_trace) in outcomes {
        match hook_outcome {
            PreConsumeOutcome::NotApplicable => {
                // No additional action; record nothing.
            }
            PreConsumeOutcome::Declined { .. } | PreConsumeOutcome::Expired { .. } => {
                outcome = hook_outcome;
                trace.extend(hook_trace);
            }
            PreConsumeOutcome::Resolved { .. } => {
                outcome = hook_outcome;
                trace.extend(hook_trace);
            }
        }
    }
    trace.push(PreConsumeTrace::Consumed {
        space,
        amount: stock,
    });
    ConsumeResolution {
        outcome,
        consumed_amount: stock,
        trace,
    }
}

/// Convenience one-shot pipeline for a single hook: trigger check → optional
/// accept → resolution re-check → atomic consumption. Returns the recorded
/// resolution with the full trace, ending in `Consumed`.
pub fn with_pre_consume_hook(
    hook: Option<&ActionSpacePreConsumeHook>,
    space: Space,
    stock: u32,
    trigger_ctx: &PreConsumeContext,
    resolution_ctx: &PreConsumeContext,
    candidates: &[FenceCandidate],
    owner_declines: bool,
) -> ConsumeResolution {
    let outcomes = match hook {
        Some(hook) => {
            let (outcome, trace) = resolve_pre_consume_hook(
                hook,
                trigger_ctx,
                resolution_ctx,
                candidates,
                owner_declines,
            );
            vec![(outcome, trace)]
        }
        None => Vec::new(),
    };
    consume_after_hooks(space, stock, outcomes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx(space: Space, owned: &[&str]) -> PreConsumeContext {
        PreConsumeContext {
            actor: 0,
            space,
            accumulated_amount: 1,
            round: 3,
            owned_card_ids: owned.iter().map(|s| s.to_string()).collect(),
        }
    }

    fn hook(card: &str) -> ActionSpacePreConsumeHook {
        ActionSpacePreConsumeHook {
            card_id: card.to_string(),
            trigger_space: Some(Space::PigMarket),
            optional: true,
            sub_action: PreConsumeSubAction::BuildFences { normal_cost: true },
        }
    }

    fn fence_candidates(completes: &[Vec<usize>]) -> Vec<FenceCandidate> {
        completes
            .iter()
            .enumerate()
            .map(|(i, region)| FenceCandidate {
                region: region.clone(),
                completes_enclosure: i == 0,
                legal: true,
            })
            .collect()
    }

    #[test]
    fn hook_fires_before_consumption_and_consumes_after_resolution() {
        let trigger = ctx(Space::PigMarket, &["C015"]);
        let resolution = ctx(Space::PigMarket, &["C015"]);
        let candidates = fence_candidates(&[vec![0], vec![1, 2]]);
        let res = with_pre_consume_hook(
            Some(&hook("C015")),
            Space::PigMarket,
            2,
            &trigger,
            &resolution,
            &candidates,
            false,
        );
        // Hook resolved before consumption, in order.
        assert_eq!(
            res.trace[0],
            PreConsumeTrace::TriggerFired {
                card_id: "C015".to_string()
            }
        );
        assert_eq!(
            res.trace[1],
            PreConsumeTrace::Resolved {
                card_id: "C015".to_string()
            }
        );
        assert!(matches!(
            res.trace[2],
            PreConsumeTrace::Consumed {
                space: Space::PigMarket,
                amount: 2
            }
        ));
        assert_eq!(res.consumed_amount, 2);
        match &res.outcome {
            PreConsumeOutcome::Resolved { choice, .. } => {
                assert!(choice.do_it);
                assert_eq!(choice.region, vec![0]);
            }
            other => panic!("expected Resolved, got {other:?}"),
        }
    }

    #[test]
    fn space_use_succeeds_when_optional_hook_declined() {
        let trigger = ctx(Space::PigMarket, &["C015"]);
        let resolution = ctx(Space::PigMarket, &["C015"]);
        let res = with_pre_consume_hook(
            Some(&hook("C015")),
            Space::PigMarket,
            3,
            &trigger,
            &resolution,
            &fence_candidates(&[vec![0]]),
            true,
        );
        assert!(matches!(res.outcome, PreConsumeOutcome::Declined { .. }));
        assert_eq!(res.consumed_amount, 3);
        assert!(matches!(
            res.trace.last(),
            Some(PreConsumeTrace::Consumed { amount: 3, .. })
        ));
    }

    #[test]
    fn space_use_succeeds_when_no_legal_additional_action_exists() {
        let trigger = ctx(Space::PigMarket, &["C015"]);
        let resolution = ctx(Space::PigMarket, &["C015"]);
        let candidates = vec![FenceCandidate {
            region: vec![0],
            completes_enclosure: true,
            legal: false,
        }];
        let res = with_pre_consume_hook(
            Some(&hook("C015")),
            Space::PigMarket,
            1,
            &trigger,
            &resolution,
            &candidates,
            false,
        );
        assert!(matches!(res.outcome, PreConsumeOutcome::Declined { .. }));
        assert_eq!(res.consumed_amount, 1);
        assert!(matches!(
            res.trace.last(),
            Some(PreConsumeTrace::Consumed { .. })
        ));
    }

    #[test]
    fn not_applicable_hook_never_fires_and_space_is_consumed() {
        let trigger = ctx(Space::SheepMarket, &["C015"]);
        let resolution = ctx(Space::SheepMarket, &["C015"]);
        let res = with_pre_consume_hook(
            Some(&hook("C015")),
            Space::SheepMarket,
            1,
            &trigger,
            &resolution,
            &fence_candidates(&[vec![0]]),
            false,
        );
        assert!(matches!(res.outcome, PreConsumeOutcome::NotApplicable));
        assert_eq!(res.consumed_amount, 1);
        assert_eq!(res.trace.len(), 1);
        assert!(matches!(res.trace[0], PreConsumeTrace::Consumed { .. }));
    }

    #[test]
    fn hook_expires_at_resolution_when_conditions_fail_late() {
        let trigger = ctx(Space::PigMarket, &["C015"]);
        let resolution = ctx(Space::SheepMarket, &["C015"]);
        let res = with_pre_consume_hook(
            Some(&hook("C015")),
            Space::PigMarket,
            2,
            &trigger,
            &resolution,
            &fence_candidates(&[vec![0]]),
            false,
        );
        assert!(matches!(res.outcome, PreConsumeOutcome::Expired { .. }));
        assert_eq!(res.consumed_amount, 2);
        assert_eq!(res.trace.len(), 3);
        assert!(matches!(res.trace[2], PreConsumeTrace::Consumed { .. }));
    }

    #[test]
    fn default_decide_prefers_completion_contributing_candidate_then_first() {
        let candidates = vec![
            FenceCandidate {
                region: vec![9],
                completes_enclosure: false,
                legal: true,
            },
            FenceCandidate {
                region: vec![0],
                completes_enclosure: true,
                legal: true,
            },
            FenceCandidate {
                region: vec![8],
                completes_enclosure: true,
                legal: false,
            },
        ];
        let choice = decide_build_fences(&candidates);
        assert!(choice.do_it);
        assert_eq!(choice.region, vec![0]);

        let only_legal = vec![FenceCandidate {
            region: vec![4],
            completes_enclosure: false,
            legal: true,
        }];
        let first_only = decide_build_fences(&only_legal);
        assert_eq!(first_only.region, vec![4]);

        let all_illegal = vec![FenceCandidate {
            region: vec![1],
            completes_enclosure: true,
            legal: false,
        }];
        let declined = decide_build_fences(&all_illegal);
        assert!(!declined.do_it);
        assert!(declined.region.is_empty());
    }

    #[test]
    fn no_hook_still_consumes() {
        let trigger = ctx(Space::PigMarket, &["C015"]);
        let resolution = ctx(Space::PigMarket, &["C015"]);
        let res = with_pre_consume_hook(
            None,
            Space::PigMarket,
            5,
            &trigger,
            &resolution,
            &fence_candidates(&[vec![0]]),
            false,
        );
        assert!(matches!(res.outcome, PreConsumeOutcome::NotApplicable));
        assert_eq!(res.consumed_amount, 5);
        assert_eq!(res.trace.len(), 1);
    }
}

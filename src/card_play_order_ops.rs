//! Unified card-play order pipeline, phase-trigger misfire guard, and
//! self-counting exclusion primitives (Issue #623).
//!
//! Enforces the canonical play-order contract:
//! 1. Prerequisites are checked against pre-play board/played counts (so
//!    `MaximumOccupations(0)` passes when playing the first occupation).
//! 2. `OnPlay` count-based gains (e.g. `OnPlayGainPerImprovementPlayed`) use
//!    pre-play counts and never self-count the card being played.
//! 3. `dispatch_play_after` tags its event explicitly as `CardPlayed`, blocking
//!    phase triggers (`StartRound`, `HarvestField`, etc.) from misfiring on
//!    play (such as B050, B057, B107, B118).
//! 4. Parameterizes C116 self-counting policy cleanly without hard-locking
//!    pending rule decisions.

use serde::{Deserialize, Serialize};

/// Canonical execution steps of playing a card (occupation or minor improvement).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CardPlayStep {
    CheckPrerequisites,
    PayCost,
    CommitToPlayedArea,
    EmitCardPlayedEvent,
    DispatchPlayAfter,
}

/// Kind of card being played.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PlayedCardCategory {
    Occupation,
    MinorImprovement,
    MajorImprovement,
}

/// Event tag carried into `dispatch_play_after` so phase triggers cannot misfire.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PlayDispatchEvent {
    CardPlayed,
    RoundStart,
    HarvestField,
    HarvestFeeding,
    HarvestBreeding,
}

/// Trigger classification attached to a card's registered listener.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ListenerTriggerKind {
    OnPlaySelf,
    OnAnyCardPlayed,
    StartRoundGain,
    HarvestFieldGain,
    HarvestFeedingGain,
    HarvestBreedingGain,
}

/// Parameterized policy for C116-style self-count interpretation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SelfCountPolicy {
    /// Count only cards already in play before the current card is committed.
    ExcludeSelf,
    /// Include the card currently being played after it is committed.
    IncludeSelf,
}

/// Pre-play snapshot captured before a card enters `played_cards`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayOrderSnapshot {
    pub player: u8,
    pub round: u8,
    pub card_id: String,
    pub category: PlayedCardCategory,
    pub occupations_before_play: u8,
    pub minor_improvements_before_play: u8,
    pub major_improvements_before_play: u8,
}

impl PlayOrderSnapshot {
    /// Evaluates `MaximumOccupations(max_allowed)` against the pre-play count.
    pub fn satisfies_max_occupations(&self, max_allowed: u8) -> bool {
        self.occupations_before_play <= max_allowed
    }

    /// Total improvements (minor + major) before this card was played.
    pub fn improvements_before_play(&self) -> u8 {
        self.minor_improvements_before_play
            .saturating_add(self.major_improvements_before_play)
    }

    /// Computes improvement count under a parameterized `SelfCountPolicy`.
    pub fn improvement_count_for_effect(&self, policy: SelfCountPolicy) -> u8 {
        let base = self.improvements_before_play();
        match (policy, self.category) {
            (
                SelfCountPolicy::IncludeSelf,
                PlayedCardCategory::MinorImprovement | PlayedCardCategory::MajorImprovement,
            ) => base.saturating_add(1),
            _ => base,
        }
    }

    /// Computes occupation count under a parameterized `SelfCountPolicy`.
    pub fn occupation_count_for_effect(&self, policy: SelfCountPolicy) -> u8 {
        match (policy, self.category) {
            (SelfCountPolicy::IncludeSelf, PlayedCardCategory::Occupation) => {
                self.occupations_before_play.saturating_add(1)
            }
            _ => self.occupations_before_play,
        }
    }

    /// Counts improvements in `played_ids`, explicitly excluding `self.card_id`.
    pub fn count_other_played_ids(&self, played_ids: &[String]) -> usize {
        played_ids
            .iter()
            .filter(|id| id.as_str() != self.card_id)
            .count()
    }
}

/// A registered listener descriptor checked during dispatch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegisteredListener {
    pub card_id: String,
    pub trigger: ListenerTriggerKind,
}

/// Error returned when a card play fails validation or violates canonical ordering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlayOrderError {
    PrerequisiteFailed {
        card_id: String,
        reason: String,
    },
    CostPaymentFailed {
        card_id: String,
        reason: String,
    },
    InvalidStepOrder {
        expected: CardPlayStep,
        actual: CardPlayStep,
    },
}

/// Returns whether a listener with `trigger` is eligible to fire for `event`.
///
/// Crucially, `PlayDispatchEvent::CardPlayed` ONLY allows `OnPlaySelf` and
/// `OnAnyCardPlayed`, preventing `StartRoundGain` / `HarvestFieldGain` (e.g.
/// B050, B057, B107, B118) from misfiring inside `dispatch_play_after`.
pub fn is_listener_eligible(trigger: ListenerTriggerKind, event: PlayDispatchEvent) -> bool {
    matches!(
        (trigger, event),
        (
            ListenerTriggerKind::OnPlaySelf | ListenerTriggerKind::OnAnyCardPlayed,
            PlayDispatchEvent::CardPlayed
        ) | (
            ListenerTriggerKind::StartRoundGain,
            PlayDispatchEvent::RoundStart
        ) | (
            ListenerTriggerKind::HarvestFieldGain,
            PlayDispatchEvent::HarvestField
        ) | (
            ListenerTriggerKind::HarvestFeedingGain,
            PlayDispatchEvent::HarvestFeeding
        ) | (
            ListenerTriggerKind::HarvestBreedingGain,
            PlayDispatchEvent::HarvestBreeding
        )
    )
}

/// Filters `listeners` to only those eligible for `event`, additionally ensuring
/// `OnPlaySelf` fires only for `played_card_id`.
pub fn filter_eligible_listeners<'a>(
    listeners: &'a [RegisteredListener],
    event: PlayDispatchEvent,
    played_card_id: Option<&str>,
) -> Vec<&'a RegisteredListener> {
    listeners
        .iter()
        .filter(|listener| {
            if !is_listener_eligible(listener.trigger, event) {
                return false;
            }
            if listener.trigger == ListenerTriggerKind::OnPlaySelf {
                return played_card_id == Some(listener.card_id.as_str());
            }
            true
        })
        .collect()
}

/// Trace of a completed canonical card-play execution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardPlayTrace {
    pub snapshot: PlayOrderSnapshot,
    pub steps_executed: Vec<CardPlayStep>,
    pub dispatch_event: PlayDispatchEvent,
    pub fired_listener_ids: Vec<String>,
}

/// Executes the canonical 5-step card-play sequence and returns an auditable trace.
pub fn execute_canonical_play_sequence(
    snapshot: PlayOrderSnapshot,
    prereq_ok: bool,
    cost_ok: bool,
    listeners: &[RegisteredListener],
) -> Result<CardPlayTrace, PlayOrderError> {
    let mut steps = Vec::with_capacity(5);

    steps.push(CardPlayStep::CheckPrerequisites);
    if !prereq_ok {
        return Err(PlayOrderError::PrerequisiteFailed {
            card_id: snapshot.card_id,
            reason: "pre-play prerequisite check failed".to_string(),
        });
    }

    steps.push(CardPlayStep::PayCost);
    if !cost_ok {
        return Err(PlayOrderError::CostPaymentFailed {
            card_id: snapshot.card_id,
            reason: "card cost payment failed".to_string(),
        });
    }

    steps.push(CardPlayStep::CommitToPlayedArea);
    steps.push(CardPlayStep::EmitCardPlayedEvent);

    let dispatch_event = PlayDispatchEvent::CardPlayed;
    steps.push(CardPlayStep::DispatchPlayAfter);
    let fired_listener_ids =
        filter_eligible_listeners(listeners, dispatch_event, Some(snapshot.card_id.as_str()))
            .into_iter()
            .map(|l| l.card_id.clone())
            .collect();

    Ok(CardPlayTrace {
        snapshot,
        steps_executed: steps,
        dispatch_event,
        fired_listener_ids,
    })
}

/// Validates that a recorded step sequence matches the canonical 5-step order.
pub fn validate_canonical_step_order(steps: &[CardPlayStep]) -> Result<(), PlayOrderError> {
    const CANONICAL: [CardPlayStep; 5] = [
        CardPlayStep::CheckPrerequisites,
        CardPlayStep::PayCost,
        CardPlayStep::CommitToPlayedArea,
        CardPlayStep::EmitCardPlayedEvent,
        CardPlayStep::DispatchPlayAfter,
    ];
    for (idx, &expected) in CANONICAL.iter().enumerate() {
        match steps.get(idx).copied() {
            Some(actual) if actual == expected => {}
            Some(actual) => {
                return Err(PlayOrderError::InvalidStepOrder { expected, actual });
            }
            None => {
                return Err(PlayOrderError::InvalidStepOrder {
                    expected,
                    actual: CardPlayStep::CheckPrerequisites,
                });
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_occ_snapshot(occs_before: u8) -> PlayOrderSnapshot {
        PlayOrderSnapshot {
            player: 0,
            round: 1,
            card_id: "A085".to_string(),
            category: PlayedCardCategory::Occupation,
            occupations_before_play: occs_before,
            minor_improvements_before_play: 0,
            major_improvements_before_play: 0,
        }
    }

    #[test]
    fn unified_play_pipeline_executes_in_canonical_order() {
        let snap = sample_occ_snapshot(0);
        let listeners = vec![
            RegisteredListener {
                card_id: "A085".to_string(),
                trigger: ListenerTriggerKind::OnPlaySelf,
            },
            RegisteredListener {
                card_id: "B001".to_string(),
                trigger: ListenerTriggerKind::OnAnyCardPlayed,
            },
        ];
        let trace = execute_canonical_play_sequence(snap, true, true, &listeners)
            .expect("play should succeed");
        validate_canonical_step_order(&trace.steps_executed).expect("canonical order");
        assert_eq!(trace.dispatch_event, PlayDispatchEvent::CardPlayed);
        assert_eq!(
            trace.fired_listener_ids,
            vec!["A085".to_string(), "B001".to_string()]
        );
    }

    #[test]
    fn card_played_event_never_fires_start_round_or_harvest_triggers() {
        // Regression guard for Issue #623: B050 (HarvestFieldGain),
        // B057 / B107 / B118 (StartRoundGain) must NOT fire on CardPlayed.
        let listeners = vec![
            RegisteredListener {
                card_id: "B050".to_string(),
                trigger: ListenerTriggerKind::HarvestFieldGain,
            },
            RegisteredListener {
                card_id: "B057".to_string(),
                trigger: ListenerTriggerKind::StartRoundGain,
            },
            RegisteredListener {
                card_id: "B107".to_string(),
                trigger: ListenerTriggerKind::StartRoundGain,
            },
            RegisteredListener {
                card_id: "B118".to_string(),
                trigger: ListenerTriggerKind::StartRoundGain,
            },
            RegisteredListener {
                card_id: "A030".to_string(),
                trigger: ListenerTriggerKind::OnPlaySelf,
            },
        ];

        let snap = PlayOrderSnapshot {
            player: 0,
            round: 2,
            card_id: "A030".to_string(),
            category: PlayedCardCategory::MinorImprovement,
            occupations_before_play: 1,
            minor_improvements_before_play: 0,
            major_improvements_before_play: 0,
        };
        let trace = execute_canonical_play_sequence(snap, true, true, &listeners)
            .expect("play should succeed");
        assert_eq!(trace.fired_listener_ids, vec!["A030".to_string()]);

        // Verify phase triggers still fire on their real phases.
        let round_start =
            filter_eligible_listeners(&listeners, PlayDispatchEvent::RoundStart, None);
        assert_eq!(round_start.len(), 3);
        let harvest_field =
            filter_eligible_listeners(&listeners, PlayDispatchEvent::HarvestField, None);
        assert_eq!(harvest_field.len(), 1);
        assert_eq!(harvest_field[0].card_id, "B050");
    }

    #[test]
    fn max_occupations_zero_succeeds_before_self_commit() {
        let snap = sample_occ_snapshot(0);
        assert!(snap.satisfies_max_occupations(0));

        let snap_after = sample_occ_snapshot(1);
        assert!(!snap_after.satisfies_max_occupations(0));
    }

    #[test]
    fn on_play_improvement_count_excludes_self_card() {
        let snap = PlayOrderSnapshot {
            player: 0,
            round: 4,
            card_id: "C010".to_string(),
            category: PlayedCardCategory::MinorImprovement,
            occupations_before_play: 2,
            minor_improvements_before_play: 1,
            major_improvements_before_play: 1,
        };
        assert_eq!(
            snap.improvement_count_for_effect(SelfCountPolicy::ExcludeSelf),
            2
        );
        assert_eq!(
            snap.improvement_count_for_effect(SelfCountPolicy::IncludeSelf),
            3
        );

        let committed_ids = vec![
            "A001".to_string(),
            "MAJOR_FIREPLACE".to_string(),
            "C010".to_string(),
        ];
        assert_eq!(snap.count_other_played_ids(&committed_ids), 2);
    }

    #[test]
    fn prereq_or_cost_failure_aborts_before_commit_and_dispatch() {
        let snap = sample_occ_snapshot(1);
        let err = execute_canonical_play_sequence(snap.clone(), false, true, &[])
            .expect_err("prereq failure must abort");
        assert!(matches!(err, PlayOrderError::PrerequisiteFailed { .. }));

        let cost_err = execute_canonical_play_sequence(snap, true, false, &[])
            .expect_err("cost failure must abort");
        assert!(matches!(cost_err, PlayOrderError::CostPaymentFailed { .. }));
    }

    #[test]
    fn serde_roundtrip_preserves_play_order_trace() {
        let snap = sample_occ_snapshot(0);
        let trace = execute_canonical_play_sequence(snap, true, true, &[]).expect("ok");
        let json = serde_json::to_string(&trace).expect("serialize");
        let restored: CardPlayTrace = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(restored, trace);
    }
}

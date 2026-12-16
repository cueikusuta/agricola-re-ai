//! Provisional timeout handling and paired-evaluation harness adapter for
//! 10-7 simultaneous drafting (Issue #676).
//!
//! Design notes:
//! - Uses `crate::draft::DraftState` and the replayable timeout action in `src/draft.rs`.
//! - Implements the provisional timeout rule ("continue with a deterministic
//!   legal pick and record the timeout event") per Issue #676. Formal timeout
//!   penalties (forfeit / forced pass) remain explicitly out of scope here.
//! - Produces a `DraftHarnessBlock` carrying `draft`, `draft_state_hash`,
//!   shared `final_hands`, and `timeout_log` so paired-eval arms share one
//!   completed 10-7 draft per block.

use serde::{Deserialize, Serialize};

use crate::draft::{
    replay_draft, DraftCardInfo, DraftMode, DraftObservation, DraftSetup, DraftState,
};

/// Provisional timeout policy for 10-7 draft harness runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DraftTimeoutPolicy {
    /// Pick the lexicographically smallest legal card(s) from the seat's current
    /// offered packet(s), commit cleanly, and log the timeout event.
    ProvisionalFirstLegalPick,
}

/// Audit record emitted whenever a seat times out during a draft round.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DraftTimeoutEvent {
    pub round: u8,
    pub seat: usize,
    pub token: u64,
    pub elapsed_ms: u64,
    pub limit_ms: u64,
    pub picked_occupation: Option<String>,
    pub picked_minor: Option<String>,
    pub policy: DraftTimeoutPolicy,
}

/// Ordered log of draft timeout events for replay and paired-eval reporting.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DraftTimeoutLog {
    pub events: Vec<DraftTimeoutEvent>,
}

impl DraftTimeoutLog {
    pub fn new() -> Self {
        Self { events: Vec::new() }
    }

    pub fn len(&self) -> usize {
        self.events.len()
    }

    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    pub fn count_for_seat(&self, seat: usize) -> usize {
        self.events.iter().filter(|e| e.seat == seat).count()
    }
}

/// Decision returned by a seat controller during a harness-driven 10-7 draft.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SeatPickDecision {
    Normal {
        occupation: Option<String>,
        minor: Option<String>,
        elapsed_ms: u64,
    },
    TimedOut {
        elapsed_ms: u64,
    },
}

/// Shared 10-7 draft outcome consumed by both arms of a paired evaluation block.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DraftHarnessBlock {
    pub draft: String,
    pub seed: u64,
    pub player_count: usize,
    pub draft_state_hash: String,
    pub final_hands: Vec<(Vec<String>, Vec<String>)>,
    pub timeout_log: DraftTimeoutLog,
}

/// Resolves a seat timeout by choosing the deterministic lexicographically first
/// legal occupation and/or minor from `state.observe(seat, token)`, committing it,
/// and appending a `DraftTimeoutEvent` to `log`.
pub fn commit_timeout_pick(
    state: &mut DraftState,
    seat: usize,
    token: u64,
    elapsed_ms: u64,
    limit_ms: u64,
    log: &mut DraftTimeoutLog,
) -> Result<DraftTimeoutEvent, String> {
    if state.ruleset.decision_time_limit_ms != Some(limit_ms) || elapsed_ms <= limit_ms {
        return Err("timeout must exceed the configured draft pick limit".into());
    }
    let round = state.round;
    let pick = state.commit_timeout_pick(seat, token)?;
    let event = DraftTimeoutEvent {
        round,
        seat,
        token,
        elapsed_ms,
        limit_ms,
        picked_occupation: pick.occupation,
        picked_minor: pick.minor,
        policy: DraftTimeoutPolicy::ProvisionalFirstLegalPick,
    };
    log.events.push(event.clone());
    Ok(event)
}

/// Executes a full 10-7 simultaneous draft block for paired evaluation, handling
/// any `SeatPickDecision::TimedOut` via `commit_timeout_pick` and returning a
/// shared `DraftHarnessBlock` with deterministic `draft_state_hash`.
pub fn run_shared_10_7_draft_block<F>(
    setup: &DraftSetup,
    limit_ms: u64,
    seat_picker: F,
) -> Result<DraftHarnessBlock, String>
where
    F: FnMut(&DraftObservation) -> Result<SeatPickDecision, String>,
{
    let mut setup = setup.clone();
    if setup
        .ruleset
        .decision_time_limit_ms
        .is_some_and(|ms| ms != limit_ms)
    {
        return Err("conflicting draft pick limits".into());
    }
    setup.ruleset.decision_time_limit_ms = Some(limit_ms);
    let (state, timeout_log) = run_timed_10_7_draft(&setup, &[], seat_picker)?;
    Ok(DraftHarnessBlock {
        draft: "10_7".to_string(),
        seed: setup.seed,
        player_count: setup.player_count,
        draft_state_hash: state.state_hash(),
        final_hands: state.final_hands(),
        timeout_log,
    })
}

/// Keep the authoritative state for the real game bridge, including the
/// pre-draft start player. Only the timeout projection from DraftState is
/// safe to publish; the detailed log and the hands are private.
pub fn run_timed_10_7_draft<F>(
    setup: &DraftSetup,
    catalog: &[DraftCardInfo],
    mut seat_picker: F,
) -> Result<(DraftState, DraftTimeoutLog), String>
where
    F: FnMut(&DraftObservation) -> Result<SeatPickDecision, String>,
{
    if setup.mode != DraftMode::Draft10_7Simultaneous {
        return Err("timed draft requires Draft10_7Simultaneous".into());
    }
    let limit_ms = setup
        .ruleset
        .decision_time_limit_ms
        .ok_or("untimed draft")?;
    let mut state = setup.start()?;
    let mut timeout_log = DraftTimeoutLog::new();
    for _ in 0..setup.mode.picks_per_kind() {
        let token = state.current_token();
        for seat in 0..setup.player_count {
            let obs = state.observe_with_catalog(seat, token, catalog)?;
            match seat_picker(&obs)? {
                SeatPickDecision::Normal {
                    occupation,
                    minor,
                    elapsed_ms,
                } if elapsed_ms <= limit_ms => {
                    state.commit_pick(seat, token, occupation, minor)?;
                }
                SeatPickDecision::Normal { elapsed_ms, .. }
                | SeatPickDecision::TimedOut { elapsed_ms } => {
                    commit_timeout_pick(
                        &mut state,
                        seat,
                        token,
                        elapsed_ms,
                        limit_ms,
                        &mut timeout_log,
                    )?;
                }
            }
        }
    }
    if !state.is_complete() || replay_draft(setup, &state.actions)? != state {
        return Err("10-7 draft did not complete or replay exactly".into());
    }
    Ok((state, timeout_log))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::draft::{Direction, DraftPool, DraftRuleset};

    fn make_2p_10_7_setup(seed: u64) -> DraftSetup {
        let occs: Vec<String> = (1..=20).map(|i| format!("O{i:03}")).collect();
        let minors: Vec<String> = (1..=20).map(|i| format!("M{i:03}")).collect();
        DraftSetup {
            mode: DraftMode::Draft10_7Simultaneous,
            ruleset: DraftRuleset::explicit(
                "10_7_right_provisional",
                Direction::Right,
                Direction::Right,
                true,
            ),
            pool: DraftPool::new(occs, minors),
            player_count: 2,
            seed,
            deck_version: "verified-test".to_string(),
        }
    }

    #[test]
    fn shared_10_7_draft_produces_unique_7_plus_7_hands_with_3_discarded_each() {
        let setup = make_2p_10_7_setup(2026);
        let block = run_shared_10_7_draft_block(&setup, 10_000, |obs| {
            Ok(SeatPickDecision::Normal {
                occupation: obs.offered_occupation.first().cloned(),
                minor: obs.offered_minor.first().cloned(),
                elapsed_ms: 500,
            })
        })
        .expect("10-7 draft should complete");

        assert_eq!(block.draft, "10_7");
        assert!(block.timeout_log.is_empty());
        assert_eq!(block.final_hands.len(), 2);

        let mut all_occs = BTreeSet::new();
        let mut all_minors = BTreeSet::new();
        for (occs, minors) in &block.final_hands {
            assert_eq!(occs.len(), 7);
            assert_eq!(minors.len(), 7);
            for c in occs {
                assert!(all_occs.insert(c.clone()), "duplicate occupation {c}");
            }
            for c in minors {
                assert!(all_minors.insert(c.clone()), "duplicate minor {c}");
            }
        }
        // 20 dealt - 14 picked = 6 unpicked cards remain discarded privately
        assert_eq!(all_occs.len(), 14);
        assert_eq!(all_minors.len(), 14);
    }

    #[test]
    fn deadline_is_inclusive_and_late_choices_are_discarded_before_commit() {
        let mut setup = make_2p_10_7_setup(779);
        setup.ruleset.decision_time_limit_ms = Some(10);
        let mut expected = vec![Vec::new(); 2];
        let (state, private_log) = run_timed_10_7_draft(&setup, &[], |obs| {
            let late = (obs.viewer, obs.round) == (1, 7);
            let choose = |cards: &[String]| {
                if late {
                    cards.iter().min()
                } else {
                    cards.iter().max()
                }
                .unwrap()
                .clone()
            };
            let occ = choose(&obs.offered_occupation);
            let minor = choose(&obs.offered_minor);
            expected[obs.viewer].extend([occ.clone(), minor.clone()]);
            Ok(SeatPickDecision::Normal {
                occupation: Some(if late { "not offered".into() } else { occ }),
                minor: (!late).then_some(minor),
                elapsed_ms: if late { 11 } else { 10 },
            })
        })
        .unwrap();
        assert_eq!(state.picked, expected);
        assert_eq!(state.discarded.len(), 12);
        assert_eq!(state.actions.len(), 14);
        assert_eq!(private_log.len(), 1);
        let public = serde_json::to_value(state.timeouts().collect::<Vec<_>>()).unwrap();
        assert_eq!(
            public,
            serde_json::json!([{"round":7,"seat":1,"limit_ms":10}])
        );
        let restored = DraftState::from_json_verified(&state.to_json().unwrap()).unwrap();
        assert_eq!(replay_draft(&setup, &restored.actions).unwrap(), state);
        let mut bad = restored;
        let Some(crate::draft::DraftAction::TimeoutPick(event)) = bad.actions.last_mut() else {
            panic!("last pick was not logged as a timeout")
        };
        event.round = 6;
        assert!(replay_draft(&setup, &bad.actions).is_err());
        assert!(bad.validate_invariants().is_err());
    }

    #[test]
    fn timeout_is_atomic_and_disabled_outside_timed_simultaneous_drafts() {
        let mut setup = make_2p_10_7_setup(780);
        let mut untimed = setup.start().unwrap();
        assert!(untimed.commit_timeout_pick(0, 0).is_err());
        assert!(!untimed
            .to_json()
            .unwrap()
            .contains("decision_time_limit_ms"));
        setup.ruleset.decision_time_limit_ms = Some(10);
        let mut state = setup.start().unwrap();
        let before = state.clone();
        state.commit_timeout_pick(0, 0).unwrap();
        assert_eq!(state.packets, before.packets, "wait for the other seat");
        assert_eq!(state.observe(1, 0).unwrap(), before.observe(1, 0).unwrap());
        let saved = DraftState::from_json_verified(&state.to_json().unwrap()).unwrap();
        assert!(state.commit_timeout_pick(0, 0).is_err());
        assert!(state.commit_timeout_pick(1, 1).is_err());
        assert_eq!(state, saved);
        state.commit_timeout_pick(1, 0).unwrap();
        assert_eq!(state.round, 2);
        assert_eq!(replay_draft(&setup, &state.actions).unwrap(), state);
        setup.mode = DraftMode::Choose10_7;
        assert!(setup.start().is_err());
    }

    #[test]
    fn timeout_pick_records_event_and_replays_to_identical_state_hash() {
        let setup = make_2p_10_7_setup(777);
        let run = || {
            run_shared_10_7_draft_block(&setup, 5_000, |obs| {
                if obs.round == 2 && obs.viewer == 1 {
                    Ok(SeatPickDecision::TimedOut { elapsed_ms: 6_200 })
                } else {
                    Ok(SeatPickDecision::Normal {
                        occupation: obs.offered_occupation.iter().min().cloned(),
                        minor: obs.offered_minor.iter().min().cloned(),
                        elapsed_ms: 1_000,
                    })
                }
            })
            .expect("draft with timeout should succeed")
        };

        let b1 = run();
        let b2 = run();

        assert_eq!(b1.timeout_log.len(), 1);
        assert_eq!(b1.timeout_log.count_for_seat(1), 1);
        assert_eq!(b1.timeout_log.count_for_seat(0), 0);
        assert_eq!(b1.timeout_log.events[0].round, 2);
        assert_eq!(b1.timeout_log.events[0].elapsed_ms, 6_200);
        assert_eq!(b1.draft_state_hash, b2.draft_state_hash);
        assert_eq!(b1.final_hands, b2.final_hands);

        let json = serde_json::to_string(&b1).expect("serialize block");
        let parsed: DraftHarnessBlock = serde_json::from_str(&json).expect("deserialize block");
        assert_eq!(parsed, b1);
    }
}

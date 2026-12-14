//! Provisional timeout handling and paired-evaluation harness adapter for
//! 10-7 simultaneous drafting (Issue #676).
//!
//! Design notes:
//! - Wraps `crate::draft::DraftState` without modifying `src/draft.rs` so it
//!   remains decoupled from ongoing draft-mode foundation work.
//! - Implements the provisional timeout rule ("continue with a deterministic
//!   legal pick and record the timeout event") per Issue #676. Formal timeout
//!   penalties (forfeit / forced pass) remain explicitly out of scope here.
//! - Produces a `DraftHarnessBlock` carrying `draft_mode`, `draft_state_hash`,
//!   shared `final_hands`, and `timeout_events` so paired-eval arms share one
//!   completed 10-7 draft per block.

use serde::{Deserialize, Serialize};

use crate::draft::{DraftMode, DraftObservation, DraftSetup, DraftState};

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
    let obs = state.observe(seat, token)?;
    let picked_occupation = obs.offered_occupation.iter().min().cloned();
    let picked_minor = obs.offered_minor.iter().min().cloned();

    if picked_occupation.is_none() && picked_minor.is_none() {
        return Err(format!(
            "no legal offered cards available for timeout pick (seat {seat}, round {})",
            obs.round
        ));
    }

    state.commit_pick(seat, token, picked_occupation.clone(), picked_minor.clone())?;

    let event = DraftTimeoutEvent {
        round: obs.round,
        seat,
        token,
        elapsed_ms,
        limit_ms,
        picked_occupation,
        picked_minor,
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
    mut seat_picker: F,
) -> Result<DraftHarnessBlock, String>
where
    F: FnMut(&DraftObservation) -> Result<SeatPickDecision, String>,
{
    if setup.mode != DraftMode::Draft10_7Simultaneous {
        return Err(format!(
            "run_shared_10_7_draft_block requires Draft10_7Simultaneous, got {:?}",
            setup.mode
        ));
    }

    let mut state = setup.start()?;
    let mut timeout_log = DraftTimeoutLog::new();
    let max_rounds = 16usize;
    let mut safety_rounds = 0usize;

    while !state.is_complete() {
        safety_rounds += 1;
        if safety_rounds > max_rounds {
            return Err("10-7 draft exceeded safety round limit".to_string());
        }
        let token = state.current_token();
        for seat in 0..setup.player_count {
            let obs = state.observe(seat, token)?;
            match seat_picker(&obs)? {
                SeatPickDecision::Normal {
                    occupation,
                    minor,
                    elapsed_ms,
                } => {
                    if elapsed_ms > limit_ms {
                        commit_timeout_pick(
                            &mut state,
                            seat,
                            token,
                            elapsed_ms,
                            limit_ms,
                            &mut timeout_log,
                        )?;
                    } else {
                        state.commit_pick(seat, token, occupation, minor)?;
                    }
                }
                SeatPickDecision::TimedOut { elapsed_ms } => {
                    commit_timeout_pick(
                        &mut state,
                        seat,
                        token,
                        elapsed_ms.max(limit_ms + 1),
                        limit_ms,
                        &mut timeout_log,
                    )?;
                }
            }
        }
    }

    Ok(DraftHarnessBlock {
        draft: "10_7".to_string(),
        seed: setup.seed,
        player_count: setup.player_count,
        draft_state_hash: state.state_hash(),
        final_hands: state.final_hands(),
        timeout_log,
    })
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

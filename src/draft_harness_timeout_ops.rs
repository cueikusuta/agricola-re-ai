//! #676: 10-7 simultaneous draft harness connector with provisional timeout
//! handling ("continue with a legal pick and record telemetry").
//!
//! Aligns with `docs/draft-protocol-m11.md` and Issue #676:
//! - Deals 10 occupations + 10 minor improvements per seat with zero duplication,
//! - Runs 7 simultaneous pick rounds (clockwise pack passing),
//! - Applies provisional `TimeoutPick` (deterministic first legal card in the
//!   seat's current pack) whenever `elapsed_ms > decision_time_limit_ms`,
//! - Discards the remaining 3 occupations + 3 minor improvements privately at
//!   draft completion, yielding 7+7 hands per seat,
//! - Computes a deterministic FNV-1a `draft_state_hash` so `paired_eval --draft 10_7`
//!   can share one draft outcome per block across candidate and baseline arms.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fmt;

/// Provisional timeout policy for 10-7 simultaneous draft in evaluation harnesses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DraftTimeoutConfig {
    /// Per-pick decision time limit in milliseconds (provisional harness rule).
    pub decision_time_limit_ms: u64,
    /// Explicitly records that timeout-continue is provisional pending official rule.
    pub provisional_continue_with_legal_pick: bool,
}

impl Default for DraftTimeoutConfig {
    fn default() -> Self {
        Self {
            decision_time_limit_ms: 10_000,
            provisional_continue_with_legal_pick: true,
        }
    }
}

/// Action committed by one seat during a single simultaneous 10-7 draft round.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum HarnessDraftPick {
    NormalPick {
        occupation_id: String,
        minor_id: String,
        elapsed_ms: u64,
    },
    TimeoutPick {
        occupation_id: String,
        minor_id: String,
        elapsed_ms: u64,
        limit_ms: u64,
    },
}

impl HarnessDraftPick {
    pub fn occupation_id(&self) -> &str {
        match self {
            Self::NormalPick { occupation_id, .. } | Self::TimeoutPick { occupation_id, .. } => {
                occupation_id
            }
        }
    }

    pub fn minor_id(&self) -> &str {
        match self {
            Self::NormalPick { minor_id, .. } | Self::TimeoutPick { minor_id, .. } => minor_id,
        }
    }

    pub fn is_timeout(&self) -> bool {
        matches!(self, Self::TimeoutPick { .. })
    }
}

/// Telemetry record emitted whenever a seat exceeds `decision_time_limit_ms`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DraftTimeoutEvent {
    pub round: u8,
    pub seat: usize,
    pub elapsed_ms: u64,
    pub limit_ms: u64,
    pub fallback_occupation_id: String,
    pub fallback_minor_id: String,
}

/// Errors returned by fail-closed 10-7 draft harness validation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DraftHarnessError {
    InvalidPlayerCount {
        player_count: usize,
    },
    InsufficientPool {
        kind: &'static str,
        required: usize,
        available: usize,
    },
    DuplicateCardInPool {
        card_id: String,
    },
    CardNotInPack {
        seat: usize,
        card_id: String,
    },
    DraftAlreadyComplete,
    DraftNotComplete {
        rounds_completed: u8,
    },
}

impl fmt::Display for DraftHarnessError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPlayerCount { player_count } => {
                write!(f, "player_count must be in 2..=4, got {player_count}")
            }
            Self::InsufficientPool {
                kind,
                required,
                available,
            } => write!(
                f,
                "insufficient {kind} pool: required {required}, available {available}"
            ),
            Self::DuplicateCardInPool { card_id } => {
                write!(f, "duplicate card '{card_id}' in draft pool")
            }
            Self::CardNotInPack { seat, card_id } => {
                write!(f, "card '{card_id}' is not in seat {seat}'s current pack")
            }
            Self::DraftAlreadyComplete => write!(f, "10-7 draft has already completed 7 rounds"),
            Self::DraftNotComplete { rounds_completed } => {
                write!(
                    f,
                    "10-7 draft incomplete: only {rounds_completed}/7 rounds finished"
                )
            }
        }
    }
}

impl std::error::Error for DraftHarnessError {}

/// Completed 10-7 draft handoff shared across paired evaluation arms.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompletedDraftBlock {
    pub draft_mode: String,
    pub draft_state_hash: u64,
    pub player_count: usize,
    pub kept_occupations: Vec<Vec<String>>,
    pub kept_minors: Vec<Vec<String>>,
    /// Count of privately discarded unpicked cards per seat (always 3 occ + 3 minor).
    pub private_discarded_per_seat: Vec<(usize, usize)>,
    pub timeout_events: Vec<DraftTimeoutEvent>,
}

/// Live state machine for a 10-7 simultaneous draft block.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TenSevenDraftSession {
    player_count: usize,
    config: DraftTimeoutConfig,
    rounds_completed: u8,
    occ_packs: Vec<Vec<String>>,
    minor_packs: Vec<Vec<String>>,
    kept_occupations: Vec<Vec<String>>,
    kept_minors: Vec<Vec<String>>,
    timeout_events: Vec<DraftTimeoutEvent>,
}

impl TenSevenDraftSession {
    /// Deals 10 occupations + 10 minor improvements per seat from verified pools,
    /// failing closed on insufficient pool size or duplicate card IDs.
    pub fn start(
        player_count: usize,
        occupation_pool: &[String],
        minor_pool: &[String],
        config: DraftTimeoutConfig,
    ) -> Result<Self, DraftHarnessError> {
        if !(2..=4).contains(&player_count) {
            return Err(DraftHarnessError::InvalidPlayerCount { player_count });
        }
        let needed = player_count * 10;
        if occupation_pool.len() < needed {
            return Err(DraftHarnessError::InsufficientPool {
                kind: "occupation",
                required: needed,
                available: occupation_pool.len(),
            });
        }
        if minor_pool.len() < needed {
            return Err(DraftHarnessError::InsufficientPool {
                kind: "minor",
                required: needed,
                available: minor_pool.len(),
            });
        }

        let mut seen = BTreeSet::new();
        for card in occupation_pool
            .iter()
            .take(needed)
            .chain(minor_pool.iter().take(needed))
        {
            if !seen.insert(card.clone()) {
                return Err(DraftHarnessError::DuplicateCardInPool {
                    card_id: card.clone(),
                });
            }
        }

        let mut occ_packs = Vec::with_capacity(player_count);
        let mut minor_packs = Vec::with_capacity(player_count);
        for seat in 0..player_count {
            let start = seat * 10;
            occ_packs.push(occupation_pool[start..start + 10].to_vec());
            minor_packs.push(minor_pool[start..start + 10].to_vec());
        }

        Ok(Self {
            player_count,
            config,
            rounds_completed: 0,
            occ_packs,
            minor_packs,
            kept_occupations: vec![Vec::with_capacity(7); player_count],
            kept_minors: vec![Vec::with_capacity(7); player_count],
            timeout_events: Vec::new(),
        })
    }

    pub fn rounds_completed(&self) -> u8 {
        self.rounds_completed
    }

    pub fn occ_pack(&self, seat: usize) -> Option<&[String]> {
        self.occ_packs.get(seat).map(Vec::as_slice)
    }

    pub fn minor_pack(&self, seat: usize) -> Option<&[String]> {
        self.minor_packs.get(seat).map(Vec::as_slice)
    }

    /// Resolves a seat's decision into either `NormalPick` or provisional
    /// `TimeoutPick` (deterministic first legal card in pack) if `elapsed_ms > limit`.
    pub fn build_pick_or_timeout(
        &self,
        seat: usize,
        proposed_occ: Option<&str>,
        proposed_minor: Option<&str>,
        elapsed_ms: u64,
    ) -> Result<HarnessDraftPick, DraftHarnessError> {
        let occ_pack = &self.occ_packs[seat];
        let minor_pack = &self.minor_packs[seat];
        let timed_out = elapsed_ms > self.config.decision_time_limit_ms
            || proposed_occ.is_none()
            || proposed_minor.is_none();

        if timed_out {
            Ok(HarnessDraftPick::TimeoutPick {
                occupation_id: occ_pack[0].clone(),
                minor_id: minor_pack[0].clone(),
                elapsed_ms,
                limit_ms: self.config.decision_time_limit_ms,
            })
        } else {
            let occ = proposed_occ.expect("checked some");
            let minor = proposed_minor.expect("checked some");
            if !occ_pack.iter().any(|c| c == occ) {
                return Err(DraftHarnessError::CardNotInPack {
                    seat,
                    card_id: occ.to_string(),
                });
            }
            if !minor_pack.iter().any(|c| c == minor) {
                return Err(DraftHarnessError::CardNotInPack {
                    seat,
                    card_id: minor.to_string(),
                });
            }
            Ok(HarnessDraftPick::NormalPick {
                occupation_id: occ.to_string(),
                minor_id: minor.to_string(),
                elapsed_ms,
            })
        }
    }

    /// Commits one simultaneous round of picks across all seats and passes the
    /// remaining packs clockwise (`seat -> (seat + 1) % player_count`).
    pub fn commit_round(&mut self, picks: &[HarnessDraftPick]) -> Result<(), DraftHarnessError> {
        if self.rounds_completed >= 7 {
            return Err(DraftHarnessError::DraftAlreadyComplete);
        }
        if picks.len() != self.player_count {
            return Err(DraftHarnessError::InvalidPlayerCount {
                player_count: picks.len(),
            });
        }

        let round_num = self.rounds_completed + 1;
        for (seat, pick) in picks.iter().enumerate() {
            let occ = pick.occupation_id();
            let minor = pick.minor_id();
            let occ_pos = self.occ_packs[seat]
                .iter()
                .position(|c| c == occ)
                .ok_or_else(|| DraftHarnessError::CardNotInPack {
                    seat,
                    card_id: occ.to_string(),
                })?;
            let minor_pos = self.minor_packs[seat]
                .iter()
                .position(|c| c == minor)
                .ok_or_else(|| DraftHarnessError::CardNotInPack {
                    seat,
                    card_id: minor.to_string(),
                })?;

            let taken_occ = self.occ_packs[seat].remove(occ_pos);
            let taken_minor = self.minor_packs[seat].remove(minor_pos);
            self.kept_occupations[seat].push(taken_occ);
            self.kept_minors[seat].push(taken_minor);

            if let HarnessDraftPick::TimeoutPick {
                occupation_id,
                minor_id,
                elapsed_ms,
                limit_ms,
            } = pick
            {
                self.timeout_events.push(DraftTimeoutEvent {
                    round: round_num,
                    seat,
                    elapsed_ms: *elapsed_ms,
                    limit_ms: *limit_ms,
                    fallback_occupation_id: occupation_id.clone(),
                    fallback_minor_id: minor_id.clone(),
                });
            }
        }

        // Rotate packs clockwise simultaneously after all seats commit.
        self.occ_packs.rotate_right(1);
        self.minor_packs.rotate_right(1);
        self.rounds_completed += 1;
        Ok(())
    }

    /// Finalizes the 7-round 10-7 draft, privately discarding the remaining 3+3
    /// cards per seat and computing a deterministic `draft_state_hash`.
    pub fn finish(self) -> Result<CompletedDraftBlock, DraftHarnessError> {
        if self.rounds_completed != 7 {
            return Err(DraftHarnessError::DraftNotComplete {
                rounds_completed: self.rounds_completed,
            });
        }

        let private_discarded_per_seat: Vec<(usize, usize)> = self
            .occ_packs
            .iter()
            .zip(&self.minor_packs)
            .map(|(o, m)| (o.len(), m.len()))
            .collect();

        let draft_state_hash = compute_draft_state_hash(
            self.player_count,
            &self.kept_occupations,
            &self.kept_minors,
            &self.timeout_events,
        );

        Ok(CompletedDraftBlock {
            draft_mode: "10_7".to_string(),
            draft_state_hash,
            player_count: self.player_count,
            kept_occupations: self.kept_occupations,
            kept_minors: self.kept_minors,
            private_discarded_per_seat,
            timeout_events: self.timeout_events,
        })
    }
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0000_0100_0000_01B3);
    }
    hash
}

fn compute_draft_state_hash(
    player_count: usize,
    kept_occupations: &[Vec<String>],
    kept_minors: &[Vec<String>],
    timeouts: &[DraftTimeoutEvent],
) -> u64 {
    let mut h: u64 = 0xCBF2_9CE4_8422_2325;
    h = fnv1a_update(h, &(player_count as u64).to_le_bytes());
    for hand in kept_occupations {
        h = fnv1a_update(h, b"|O:");
        for c in hand {
            h = fnv1a_update(h, c.as_bytes());
            h = fnv1a_update(h, b",");
        }
    }
    for hand in kept_minors {
        h = fnv1a_update(h, b"|M:");
        for c in hand {
            h = fnv1a_update(h, c.as_bytes());
            h = fnv1a_update(h, b",");
        }
    }
    for t in timeouts {
        h = fnv1a_update(h, b"|T:");
        h = fnv1a_update(h, &[t.round, t.seat as u8]);
        h = fnv1a_update(h, t.fallback_occupation_id.as_bytes());
        h = fnv1a_update(h, t.fallback_minor_id.as_bytes());
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_pools(player_count: usize) -> (Vec<String>, Vec<String>) {
        let n = player_count * 10;
        let occs = (0..n).map(|i| format!("OCC_{i:02}")).collect();
        let minors = (0..n).map(|i| format!("MIN_{i:02}")).collect();
        (occs, minors)
    }

    #[test]
    fn runs_full_seven_round_ten_seven_draft_with_timeout_recording_and_private_discards() {
        let (occs, minors) = make_pools(2);
        let cfg = DraftTimeoutConfig {
            decision_time_limit_ms: 500,
            provisional_continue_with_legal_pick: true,
        };
        let mut session = TenSevenDraftSession::start(2, &occs, &minors, cfg).expect("start");

        for round in 0..7u8 {
            let p0_elapsed = if round == 2 { 750 } else { 120 };
            let p0 = session
                .build_pick_or_timeout(
                    0,
                    Some(&session.occ_pack(0).unwrap()[0]),
                    Some(&session.minor_pack(0).unwrap()[0]),
                    p0_elapsed,
                )
                .expect("p0 pick");
            let p1 = session
                .build_pick_or_timeout(
                    1,
                    Some(&session.occ_pack(1).unwrap()[0]),
                    Some(&session.minor_pack(1).unwrap()[0]),
                    80,
                )
                .expect("p1 pick");
            assert_eq!(p0.is_timeout(), round == 2);
            assert!(!p1.is_timeout());
            session.commit_round(&[p0, p1]).expect("commit");
        }

        let completed = session.finish().expect("finish");
        assert_eq!(completed.draft_mode, "10_7");
        assert_eq!(completed.kept_occupations[0].len(), 7);
        assert_eq!(completed.kept_minors[0].len(), 7);
        assert_eq!(completed.kept_occupations[1].len(), 7);
        assert_eq!(completed.kept_minors[1].len(), 7);
        assert_eq!(completed.private_discarded_per_seat, vec![(3, 3), (3, 3)]);
        assert_eq!(completed.timeout_events.len(), 1);
        assert_eq!(completed.timeout_events[0].round, 3);
        assert_eq!(completed.timeout_events[0].seat, 0);

        // Zero duplicate cards across both players' final hands.
        let mut unique = BTreeSet::new();
        for c in completed
            .kept_occupations
            .iter()
            .flatten()
            .chain(completed.kept_minors.iter().flatten())
        {
            assert!(unique.insert(c.clone()));
        }
        assert_eq!(unique.len(), 28);
        assert_ne!(completed.draft_state_hash, 0);
    }

    #[test]
    fn rejects_duplicate_cards_in_initial_pool() {
        let (mut occs, minors) = make_pools(2);
        occs[5] = occs[0].clone();
        let err = TenSevenDraftSession::start(2, &occs, &minors, DraftTimeoutConfig::default())
            .unwrap_err();
        assert_eq!(
            err,
            DraftHarnessError::DuplicateCardInPool {
                card_id: "OCC_00".to_string()
            }
        );
    }
}

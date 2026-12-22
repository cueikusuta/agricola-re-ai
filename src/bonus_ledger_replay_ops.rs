//! Event-sourced bonus-point ledger, hash-separation contract, and
//! double-count reconciliation primitives (Issue #689).
//!
//! Preserves `PublicStateHashMaterialV5` / `PlayerHashMaterialV5` / `LOG_VERSION=5`
//! invariance by keeping bonus-ledger state decoupled from v5 `state_hash` while
//! covering every bonus grant deterministically in an integrity digest and
//! replayable event stream.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Which storage channel owns a card's bonus points so `Player::bonus_points`
/// and a dedicated `Game` bonus ledger can never double-count or omit points.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum BonusChannel {
    /// Stored directly on `Player::bonus_points` (legacy / inline scoring field).
    PlayerField,
    /// Stored in the event-sourced `Game` bonus-point ledger.
    GameLedger,
}

/// Hash-coverage policy governing how bonus-ledger mutations affect hashes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BonusHashPolicy {
    /// `LOG_VERSION=5`: v5 `state_hash` ignores the bonus ledger; `integrity_hash` covers it.
    V5IntegrityOnly,
    /// Future `LOG_VERSION>=6`: both `state_hash` and `integrity_hash` cover the ledger.
    V6StateAndIntegrity,
}

/// A single replayable bonus-point grant event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BonusGrantEvent {
    pub seq: u64,
    pub round: u8,
    pub player: u8,
    pub source_card_id: String,
    pub points: i32,
    pub channel: BonusChannel,
    pub reason: String,
}

/// Errors produced by ledger validation, replay verification, or channel arbitration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BonusLedgerError {
    ZeroPointGrant {
        source_card_id: String,
    },
    NonMonotonicSequence {
        expected: u64,
        actual: u64,
    },
    ChannelConflict {
        source_card_id: String,
        registered: BonusChannel,
        attempted: BonusChannel,
    },
    ReplayIntegrityMismatch {
        expected_digest: u64,
        replayed_digest: u64,
    },
    DoubleCountDetected {
        player: u8,
        source_card_id: String,
    },
    SerializationError(String),
}

/// Registry binding each card/source ID to a single authoritative `BonusChannel`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BonusChannelRegistry {
    assignments: BTreeMap<String, BonusChannel>,
}

impl BonusChannelRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a source ID on a specific channel. Re-registering the same
    /// channel is idempotent; registering a conflicting channel fails closed.
    pub fn register(
        &mut self,
        source_card_id: impl Into<String>,
        channel: BonusChannel,
    ) -> Result<(), BonusLedgerError> {
        let id = source_card_id.into();
        if let Some(&existing) = self.assignments.get(&id) {
            if existing != channel {
                return Err(BonusLedgerError::ChannelConflict {
                    source_card_id: id,
                    registered: existing,
                    attempted: channel,
                });
            }
            return Ok(());
        }
        self.assignments.insert(id, channel);
        Ok(())
    }

    pub fn channel_for(&self, source_card_id: &str) -> Option<BonusChannel> {
        self.assignments.get(source_card_id).copied()
    }
}

/// Result of checking hash invariance after a bonus-ledger mutation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HashContractCheck {
    pub policy: BonusHashPolicy,
    pub state_hash_changed: bool,
    pub integrity_hash_changed: bool,
    pub contract_satisfied: bool,
}

/// Event-sourced bonus-point ledger supporting deterministic integrity hashing
/// and lossless save/load replay verification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BonusLedger {
    pub policy: BonusHashPolicy,
    pub events: Vec<BonusGrantEvent>,
    /// Cached per-player totals for `BonusChannel::GameLedger` grants.
    pub ledger_totals: BTreeMap<u8, i32>,
    /// Cached per-player totals for `BonusChannel::PlayerField` grants.
    pub player_field_totals: BTreeMap<u8, i32>,
}

impl Default for BonusLedger {
    fn default() -> Self {
        Self::new(BonusHashPolicy::V5IntegrityOnly)
    }
}

impl BonusLedger {
    pub fn new(policy: BonusHashPolicy) -> Self {
        Self {
            policy,
            events: Vec::new(),
            ledger_totals: BTreeMap::new(),
            player_field_totals: BTreeMap::new(),
        }
    }

    /// Records a bonus-point grant as an event and updates cached totals.
    /// If `registry` is provided, enforces single-channel ownership per source ID.
    #[allow(clippy::too_many_arguments)]
    pub fn grant(
        &mut self,
        round: u8,
        player: u8,
        source_card_id: impl Into<String>,
        points: i32,
        channel: BonusChannel,
        reason: impl Into<String>,
        registry: Option<&mut BonusChannelRegistry>,
    ) -> Result<&BonusGrantEvent, BonusLedgerError> {
        let source_card_id = source_card_id.into();
        if points == 0 {
            return Err(BonusLedgerError::ZeroPointGrant { source_card_id });
        }
        if let Some(reg) = registry {
            reg.register(source_card_id.clone(), channel)?;
        }
        let seq = self.events.len() as u64 + 1;
        let event = BonusGrantEvent {
            seq,
            round,
            player,
            source_card_id,
            points,
            channel,
            reason: reason.into(),
        };
        Self::apply_total(
            &mut self.ledger_totals,
            &mut self.player_field_totals,
            &event,
        );
        self.events.push(event);
        Ok(self.events.last().expect("just pushed bonus grant event"))
    }

    fn apply_total(
        ledger_totals: &mut BTreeMap<u8, i32>,
        player_field_totals: &mut BTreeMap<u8, i32>,
        event: &BonusGrantEvent,
    ) {
        let target = match event.channel {
            BonusChannel::GameLedger => ledger_totals,
            BonusChannel::PlayerField => player_field_totals,
        };
        *target.entry(event.player).or_insert(0) += event.points;
    }

    /// Reconstructs a `BonusLedger` purely from an event stream, checking
    /// monotonic sequence numbers and rejecting zero-point grants.
    pub fn replay_from_events(
        policy: BonusHashPolicy,
        events: &[BonusGrantEvent],
    ) -> Result<Self, BonusLedgerError> {
        let mut ledger = Self::new(policy);
        for (idx, ev) in events.iter().enumerate() {
            let expected = idx as u64 + 1;
            if ev.seq != expected {
                return Err(BonusLedgerError::NonMonotonicSequence {
                    expected,
                    actual: ev.seq,
                });
            }
            if ev.points == 0 {
                return Err(BonusLedgerError::ZeroPointGrant {
                    source_card_id: ev.source_card_id.clone(),
                });
            }
            Self::apply_total(
                &mut ledger.ledger_totals,
                &mut ledger.player_field_totals,
                ev,
            );
            ledger.events.push(ev.clone());
        }
        Ok(ledger)
    }

    /// Deterministic FNV-1a 64-bit digest covering policy, all events, and totals.
    /// Intended to be mixed into `integrity_hash` without altering v5 `state_hash`.
    pub fn integrity_digest(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mix_u8 = |acc: &mut u64, b: u8| {
            *acc ^= u64::from(b);
            *acc = acc.wrapping_mul(0x0000_0100_0000_01b3);
        };
        let mix_bytes = |acc: &mut u64, bytes: &[u8]| {
            for &b in bytes {
                mix_u8(acc, b);
            }
        };

        let policy_tag = match self.policy {
            BonusHashPolicy::V5IntegrityOnly => 5u8,
            BonusHashPolicy::V6StateAndIntegrity => 6u8,
        };
        mix_u8(&mut h, policy_tag);

        for ev in &self.events {
            mix_bytes(&mut h, &ev.seq.to_le_bytes());
            mix_u8(&mut h, ev.round);
            mix_u8(&mut h, ev.player);
            mix_bytes(&mut h, ev.source_card_id.as_bytes());
            mix_u8(&mut h, 0xff);
            mix_bytes(&mut h, &ev.points.to_le_bytes());
            let ch_tag = match ev.channel {
                BonusChannel::PlayerField => 1u8,
                BonusChannel::GameLedger => 2u8,
            };
            mix_u8(&mut h, ch_tag);
            mix_bytes(&mut h, ev.reason.as_bytes());
            mix_u8(&mut h, 0xfe);
        }

        for (&player, &pts) in &self.ledger_totals {
            mix_u8(&mut h, 0xa1);
            mix_u8(&mut h, player);
            mix_bytes(&mut h, &pts.to_le_bytes());
        }
        for (&player, &pts) in &self.player_field_totals {
            mix_u8(&mut h, 0xa2);
            mix_u8(&mut h, player);
            mix_bytes(&mut h, &pts.to_le_bytes());
        }
        h
    }

    /// Combines a base v5 `state_hash` with the ledger digest according to `self.policy`.
    pub fn effective_state_hash(&self, base_v5_state_hash: u64) -> u64 {
        match self.policy {
            BonusHashPolicy::V5IntegrityOnly => base_v5_state_hash,
            BonusHashPolicy::V6StateAndIntegrity => {
                base_v5_state_hash ^ self.integrity_digest().rotate_left(17)
            }
        }
    }

    /// Combines a base `integrity_hash` with the ledger digest (always included).
    pub fn effective_integrity_hash(&self, base_integrity_hash: u64) -> u64 {
        base_integrity_hash ^ self.integrity_digest().rotate_left(7)
    }

    /// Verifies that a state transition obeys the active `BonusHashPolicy`.
    pub fn verify_hash_contract(
        &self,
        before_state_hash: u64,
        after_state_hash: u64,
        before_integrity_hash: u64,
        after_integrity_hash: u64,
    ) -> HashContractCheck {
        let state_hash_changed = before_state_hash != after_state_hash;
        let integrity_hash_changed = before_integrity_hash != after_integrity_hash;
        let contract_satisfied = match self.policy {
            BonusHashPolicy::V5IntegrityOnly => !state_hash_changed && integrity_hash_changed,
            BonusHashPolicy::V6StateAndIntegrity => state_hash_changed && integrity_hash_changed,
        };
        HashContractCheck {
            policy: self.policy,
            state_hash_changed,
            integrity_hash_changed,
            contract_satisfied,
        }
    }

    /// Returns the reconciled bonus total for `player`, ensuring no card ID was
    /// credited on both `PlayerField` and `GameLedger` for the same player.
    pub fn reconciled_player_total(&self, player: u8) -> Result<i32, BonusLedgerError> {
        let mut seen_channel: BTreeMap<&str, BonusChannel> = BTreeMap::new();
        let mut total = 0i32;
        for ev in &self.events {
            if ev.player != player {
                continue;
            }
            if let Some(&prev) = seen_channel.get(ev.source_card_id.as_str()) {
                if prev != ev.channel {
                    return Err(BonusLedgerError::DoubleCountDetected {
                        player,
                        source_card_id: ev.source_card_id.clone(),
                    });
                }
            } else {
                seen_channel.insert(ev.source_card_id.as_str(), ev.channel);
            }
            total += ev.points;
        }
        Ok(total)
    }

    /// Returns per-channel breakdown `(player_field_points, game_ledger_points)`.
    pub fn player_channel_totals(&self, player: u8) -> (i32, i32) {
        (
            self.player_field_totals.get(&player).copied().unwrap_or(0),
            self.ledger_totals.get(&player).copied().unwrap_or(0),
        )
    }

    /// Serializes this ledger to JSON.
    pub fn to_json(&self) -> Result<String, BonusLedgerError> {
        serde_json::to_string(self).map_err(|e| BonusLedgerError::SerializationError(e.to_string()))
    }

    /// Deserializes a saved ledger and verifies that replaying its event stream
    /// reproduces the exact cached totals and integrity digest.
    pub fn from_json_verified(json: &str) -> Result<Self, BonusLedgerError> {
        let loaded: Self = serde_json::from_str(json)
            .map_err(|e| BonusLedgerError::SerializationError(e.to_string()))?;
        let replayed = Self::replay_from_events(loaded.policy, &loaded.events)?;
        let expected_digest = loaded.integrity_digest();
        let replayed_digest = replayed.integrity_digest();
        if expected_digest != replayed_digest {
            return Err(BonusLedgerError::ReplayIntegrityMismatch {
                expected_digest,
                replayed_digest,
            });
        }
        Ok(loaded)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v5_state_hash_invariance_and_integrity_hash_coverage() {
        let mut ledger = BonusLedger::new(BonusHashPolicy::V5IntegrityOnly);
        let base_state = 0x1234_5678_9abc_def0;
        let base_integrity = 0x0fed_cba9_8765_4321;

        let s0 = ledger.effective_state_hash(base_state);
        let i0 = ledger.effective_integrity_hash(base_integrity);

        ledger
            .grant(
                5,
                0,
                "E098",
                2,
                BonusChannel::GameLedger,
                "start_round_bonus",
                None,
            )
            .expect("grant should succeed");

        let s1 = ledger.effective_state_hash(base_state);
        let i1 = ledger.effective_integrity_hash(base_integrity);

        let check = ledger.verify_hash_contract(s0, s1, i0, i1);
        assert!(check.contract_satisfied);
        assert!(!check.state_hash_changed);
        assert!(check.integrity_hash_changed);
    }

    #[test]
    fn v6_policy_updates_both_state_and_integrity_hashes() {
        let mut ledger = BonusLedger::new(BonusHashPolicy::V6StateAndIntegrity);
        let base_state = 0xaaaa_bbbb_cccc_dddd;
        let base_integrity = 0x1111_2222_3333_4444;

        let s0 = ledger.effective_state_hash(base_state);
        let i0 = ledger.effective_integrity_hash(base_integrity);

        ledger
            .grant(
                9,
                1,
                "E101",
                1,
                BonusChannel::GameLedger,
                "start_round_bonus",
                None,
            )
            .expect("grant should succeed");

        let s1 = ledger.effective_state_hash(base_state);
        let i1 = ledger.effective_integrity_hash(base_integrity);

        let check = ledger.verify_hash_contract(s0, s1, i0, i1);
        assert!(check.contract_satisfied);
        assert!(check.state_hash_changed);
        assert!(check.integrity_hash_changed);
    }

    #[test]
    fn event_sourced_grant_and_replay_roundtrip_matches_snapshot() {
        let mut reg = BonusChannelRegistry::new();
        let mut ledger = BonusLedger::default();
        ledger
            .grant(
                3,
                0,
                "E098",
                1,
                BonusChannel::GameLedger,
                "child_prodigy",
                Some(&mut reg),
            )
            .expect("first grant");
        ledger
            .grant(
                7,
                0,
                "E098",
                2,
                BonusChannel::GameLedger,
                "child_prodigy_second",
                Some(&mut reg),
            )
            .expect("second grant same channel");
        ledger
            .grant(
                8,
                1,
                "C098",
                1,
                BonusChannel::PlayerField,
                "dice_carver",
                Some(&mut reg),
            )
            .expect("player 1 grant");

        let json = ledger.to_json().expect("serialize");
        let verified = BonusLedger::from_json_verified(&json).expect("verified roundtrip");
        assert_eq!(verified, ledger);
        assert_eq!(verified.player_channel_totals(0), (0, 3));
        assert_eq!(verified.player_channel_totals(1), (1, 0));
        assert_eq!(verified.reconciled_player_total(0).expect("p0 total"), 3);
        assert_eq!(verified.reconciled_player_total(1).expect("p1 total"), 1);
    }

    #[test]
    fn corrupted_snapshot_detected_on_replay_verification() {
        let mut ledger = BonusLedger::default();
        ledger
            .grant(4, 0, "E100", 2, BonusChannel::GameLedger, "curator", None)
            .expect("grant");
        // Tamper with cached total without recording an event.
        ledger.ledger_totals.insert(0, 99);
        let json = ledger.to_json().expect("serialize");
        let err = BonusLedger::from_json_verified(&json).expect_err("tampering must fail");
        assert!(matches!(
            err,
            BonusLedgerError::ReplayIntegrityMismatch { .. }
        ));
    }

    #[test]
    fn channel_registry_and_reconcile_prevent_double_counting() {
        let mut reg = BonusChannelRegistry::new();
        let mut ledger = BonusLedger::default();
        ledger
            .grant(
                5,
                0,
                "E098",
                1,
                BonusChannel::GameLedger,
                "ledger_grant",
                Some(&mut reg),
            )
            .expect("first channel ok");
        let conflict = ledger.grant(
            5,
            0,
            "E098",
            1,
            BonusChannel::PlayerField,
            "duplicate_on_player_field",
            Some(&mut reg),
        );
        assert_eq!(
            conflict,
            Err(BonusLedgerError::ChannelConflict {
                source_card_id: "E098".to_string(),
                registered: BonusChannel::GameLedger,
                attempted: BonusChannel::PlayerField,
            })
        );

        // Without registry, direct dual-channel grants are still caught at reconciliation.
        ledger
            .grant(
                6,
                0,
                "E098",
                1,
                BonusChannel::PlayerField,
                "bypassed_registry",
                None,
            )
            .expect("unregistered grant");
        assert_eq!(
            ledger.reconciled_player_total(0),
            Err(BonusLedgerError::DoubleCountDetected {
                player: 0,
                source_card_id: "E098".to_string(),
            })
        );
    }

    #[test]
    fn rejects_zero_point_grants_and_non_monotonic_replay_sequences() {
        let mut ledger = BonusLedger::default();
        assert_eq!(
            ledger.grant(1, 0, "E099", 0, BonusChannel::GameLedger, "noop", None),
            Err(BonusLedgerError::ZeroPointGrant {
                source_card_id: "E099".to_string(),
            })
        );

        let bad_events = vec![BonusGrantEvent {
            seq: 2,
            round: 1,
            player: 0,
            source_card_id: "E099".to_string(),
            points: 1,
            channel: BonusChannel::GameLedger,
            reason: "gap".to_string(),
        }];
        assert_eq!(
            BonusLedger::replay_from_events(BonusHashPolicy::V5IntegrityOnly, &bad_events),
            Err(BonusLedgerError::NonMonotonicSequence {
                expected: 1,
                actual: 2,
            })
        );
    }
}

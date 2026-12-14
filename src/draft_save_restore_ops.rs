//! Save/restore envelope and per-seat observation-history reconstruction
//! contract for draft-derived games (Issue #92 follow-up).
//!
//! Enables safe persistence and server-restart recovery for draft-origin games
//! without mutating `LOG_VERSION=5` `state_hash` contracts:
//! - Captures draft origin (seed, initial start player, per-seat post-draft
//!   starting hands, and sealed per-seat pick observations) alongside game log
//!   events.
//! - Verifies schema version, cross-seat card uniqueness, and a deterministic
//!   integrity digest on load (fail-closed on corruption or tampering).
//! - Reconstructs per-seat observation history strictly isolated to the viewer's
//!   own picks and seen packs so opponent hidden cards are never leaked.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Current persistence schema version for draft-derived game envelopes.
pub const DRAFT_SAVE_SCHEMA_VERSION: u32 = 1;

/// One seat's recorded draft pick and the pack visible to that seat at pick time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DraftPickObservation {
    pub pick_seq: u32,
    pub draft_round: u8,
    pub seat: u8,
    pub picked_card_id: String,
    pub seen_pack_card_ids: Vec<String>,
}

/// Complete draft-origin metadata required to restore a draft-derived game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DraftOriginSnapshot {
    pub player_count: u8,
    pub draft_seed: u64,
    pub initial_start_player: u8,
    pub starting_occupations_by_seat: BTreeMap<u8, Vec<String>>,
    pub starting_minors_by_seat: BTreeMap<u8, Vec<String>>,
    pub pick_observations: Vec<DraftPickObservation>,
}

/// Tamper-checked save/restore envelope for a draft-derived game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DraftSaveEnvelope {
    pub schema_version: u32,
    pub origin: DraftOriginSnapshot,
    pub public_game_events: Vec<String>,
    pub integrity_digest: u64,
}

/// Reconstructed observation history for a single viewer seat (zero hidden-info leak).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeatObservationHistory {
    pub viewer_seat: u8,
    pub initial_start_player: u8,
    pub own_starting_occupations: Vec<String>,
    pub own_starting_minors: Vec<String>,
    pub own_pick_observations: Vec<DraftPickObservation>,
    pub public_game_events: Vec<String>,
}

/// Errors returned when building, loading, or projecting a draft save envelope.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DraftSaveError {
    UnsupportedSchemaVersion { expected: u32, actual: u32 },
    InvalidPlayerCount(u8),
    InvalidSeat { seat: u8, player_count: u8 },
    MissingSeatHands { seat: u8 },
    DuplicateCardAcrossSeats(String),
    IntegrityDigestMismatch { expected: u64, actual: u64 },
    SerializationError(String),
}

impl DraftSaveEnvelope {
    /// Constructs and signs a `DraftSaveEnvelope`, validating all invariants.
    pub fn build(
        origin: DraftOriginSnapshot,
        public_game_events: Vec<String>,
    ) -> Result<Self, DraftSaveError> {
        validate_origin(&origin)?;
        let digest =
            compute_envelope_digest(DRAFT_SAVE_SCHEMA_VERSION, &origin, &public_game_events);
        Ok(Self {
            schema_version: DRAFT_SAVE_SCHEMA_VERSION,
            origin,
            public_game_events,
            integrity_digest: digest,
        })
    }

    /// Serializes this envelope to JSON.
    pub fn to_json(&self) -> Result<String, DraftSaveError> {
        serde_json::to_string(self).map_err(|e| DraftSaveError::SerializationError(e.to_string()))
    }

    /// Deserializes a JSON envelope and verifies schema version, invariants,
    /// and integrity digest (fail-closed).
    pub fn from_json_verified(json: &str) -> Result<Self, DraftSaveError> {
        let env: Self = serde_json::from_str(json)
            .map_err(|e| DraftSaveError::SerializationError(e.to_string()))?;
        if env.schema_version != DRAFT_SAVE_SCHEMA_VERSION {
            return Err(DraftSaveError::UnsupportedSchemaVersion {
                expected: DRAFT_SAVE_SCHEMA_VERSION,
                actual: env.schema_version,
            });
        }
        validate_origin(&env.origin)?;
        let recomputed =
            compute_envelope_digest(env.schema_version, &env.origin, &env.public_game_events);
        if recomputed != env.integrity_digest {
            return Err(DraftSaveError::IntegrityDigestMismatch {
                expected: env.integrity_digest,
                actual: recomputed,
            });
        }
        Ok(env)
    }

    /// Projects the restored envelope into a single seat's observation history,
    /// stripping all other seats' starting hands and private pick observations.
    pub fn reconstruct_seat_observation_history(
        &self,
        viewer_seat: u8,
    ) -> Result<SeatObservationHistory, DraftSaveError> {
        if viewer_seat >= self.origin.player_count {
            return Err(DraftSaveError::InvalidSeat {
                seat: viewer_seat,
                player_count: self.origin.player_count,
            });
        }
        let own_starting_occupations = self
            .origin
            .starting_occupations_by_seat
            .get(&viewer_seat)
            .cloned()
            .ok_or(DraftSaveError::MissingSeatHands { seat: viewer_seat })?;
        let own_starting_minors = self
            .origin
            .starting_minors_by_seat
            .get(&viewer_seat)
            .cloned()
            .ok_or(DraftSaveError::MissingSeatHands { seat: viewer_seat })?;
        let own_pick_observations = self
            .origin
            .pick_observations
            .iter()
            .filter(|obs| obs.seat == viewer_seat)
            .cloned()
            .collect();

        Ok(SeatObservationHistory {
            viewer_seat,
            initial_start_player: self.origin.initial_start_player,
            own_starting_occupations,
            own_starting_minors,
            own_pick_observations,
            public_game_events: self.public_game_events.clone(),
        })
    }
}

fn validate_origin(origin: &DraftOriginSnapshot) -> Result<(), DraftSaveError> {
    if !(2..=4).contains(&origin.player_count) {
        return Err(DraftSaveError::InvalidPlayerCount(origin.player_count));
    }
    if origin.initial_start_player >= origin.player_count {
        return Err(DraftSaveError::InvalidSeat {
            seat: origin.initial_start_player,
            player_count: origin.player_count,
        });
    }
    let mut seen_cards = BTreeSet::new();
    for seat in 0..origin.player_count {
        let occs = origin
            .starting_occupations_by_seat
            .get(&seat)
            .ok_or(DraftSaveError::MissingSeatHands { seat })?;
        let minors = origin
            .starting_minors_by_seat
            .get(&seat)
            .ok_or(DraftSaveError::MissingSeatHands { seat })?;
        for id in occs.iter().chain(minors.iter()) {
            if !seen_cards.insert(id.as_str()) {
                return Err(DraftSaveError::DuplicateCardAcrossSeats(id.clone()));
            }
        }
    }
    for obs in &origin.pick_observations {
        if obs.seat >= origin.player_count {
            return Err(DraftSaveError::InvalidSeat {
                seat: obs.seat,
                player_count: origin.player_count,
            });
        }
    }
    Ok(())
}

fn compute_envelope_digest(
    schema_version: u32,
    origin: &DraftOriginSnapshot,
    public_game_events: &[String],
) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mix = |acc: &mut u64, bytes: &[u8]| {
        for &b in bytes {
            *acc ^= u64::from(b);
            *acc = acc.wrapping_mul(0x0000_0100_0000_01b3);
        }
    };

    mix(&mut h, &schema_version.to_le_bytes());
    mix(&mut h, &[origin.player_count, origin.initial_start_player]);
    mix(&mut h, &origin.draft_seed.to_le_bytes());

    for (&seat, cards) in &origin.starting_occupations_by_seat {
        mix(&mut h, &[0xb1, seat]);
        for c in cards {
            mix(&mut h, c.as_bytes());
            mix(&mut h, &[0xff]);
        }
    }
    for (&seat, cards) in &origin.starting_minors_by_seat {
        mix(&mut h, &[0xb2, seat]);
        for c in cards {
            mix(&mut h, c.as_bytes());
            mix(&mut h, &[0xff]);
        }
    }
    for obs in &origin.pick_observations {
        mix(&mut h, &[0xb3, obs.draft_round, obs.seat]);
        mix(&mut h, &obs.pick_seq.to_le_bytes());
        mix(&mut h, obs.picked_card_id.as_bytes());
        mix(&mut h, &[0xfe]);
        for c in &obs.seen_pack_card_ids {
            mix(&mut h, c.as_bytes());
            mix(&mut h, &[0xfd]);
        }
    }
    for ev in public_game_events {
        mix(&mut h, &[0xb4]);
        mix(&mut h, ev.as_bytes());
        mix(&mut h, &[0xfc]);
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_origin() -> DraftOriginSnapshot {
        let mut occs = BTreeMap::new();
        occs.insert(0, vec!["A085".to_string(), "A086".to_string()]);
        occs.insert(1, vec!["B085".to_string(), "B086".to_string()]);

        let mut minors = BTreeMap::new();
        minors.insert(0, vec!["A001".to_string(), "A002".to_string()]);
        minors.insert(1, vec!["B001".to_string(), "B002".to_string()]);

        DraftOriginSnapshot {
            player_count: 2,
            draft_seed: 20261214,
            initial_start_player: 1,
            starting_occupations_by_seat: occs,
            starting_minors_by_seat: minors,
            pick_observations: vec![
                DraftPickObservation {
                    pick_seq: 1,
                    draft_round: 1,
                    seat: 0,
                    picked_card_id: "A085".to_string(),
                    seen_pack_card_ids: vec!["A085".to_string(), "A086".to_string()],
                },
                DraftPickObservation {
                    pick_seq: 2,
                    draft_round: 1,
                    seat: 1,
                    picked_card_id: "B085".to_string(),
                    seen_pack_card_ids: vec!["B085".to_string(), "B086".to_string()],
                },
            ],
        }
    }

    #[test]
    fn save_and_restore_roundtrip_verifies_integrity_digest() {
        let env =
            DraftSaveEnvelope::build(sample_origin(), vec!["round1:seat1:forest".to_string()])
                .expect("build envelope");
        let json = env.to_json().expect("serialize");
        let restored = DraftSaveEnvelope::from_json_verified(&json).expect("verified load");
        assert_eq!(restored, env);
    }

    #[test]
    fn tampered_envelope_rejected_on_load() {
        let mut env =
            DraftSaveEnvelope::build(sample_origin(), vec!["round1:seat1:forest".to_string()])
                .expect("build envelope");
        env.public_game_events.push("tampered_event".to_string());
        let json = env.to_json().expect("serialize");
        let err = DraftSaveEnvelope::from_json_verified(&json).expect_err("tamper must fail");
        assert!(matches!(
            err,
            DraftSaveError::IntegrityDigestMismatch { .. }
        ));
    }

    #[test]
    fn duplicate_card_across_seats_rejected_fail_closed() {
        let mut origin = sample_origin();
        origin
            .starting_occupations_by_seat
            .get_mut(&1)
            .expect("seat 1")
            .push("A085".to_string());
        let err = DraftSaveEnvelope::build(origin, Vec::new()).expect_err("dup must fail");
        assert_eq!(
            err,
            DraftSaveError::DuplicateCardAcrossSeats("A085".to_string())
        );
    }

    #[test]
    fn seat_observation_history_isolates_hidden_opponent_hands() {
        let env =
            DraftSaveEnvelope::build(sample_origin(), vec!["round1:seat1:forest".to_string()])
                .expect("build");

        let s0 = env
            .reconstruct_seat_observation_history(0)
            .expect("seat 0 history");
        assert_eq!(s0.viewer_seat, 0);
        assert_eq!(s0.initial_start_player, 1);
        assert_eq!(
            s0.own_starting_occupations,
            vec!["A085".to_string(), "A086".to_string()]
        );
        assert_eq!(s0.own_pick_observations.len(), 1);
        assert_eq!(s0.own_pick_observations[0].picked_card_id, "A085");

        // Ensure no seat 1 cards leaked into seat 0's history.
        let s0_json = serde_json::to_string(&s0).expect("serialize history");
        assert!(!s0_json.contains("B085"));
        assert!(!s0_json.contains("B001"));
    }
}

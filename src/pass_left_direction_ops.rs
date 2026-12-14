//! #556: Canonical left-neighbor (`post_play: LeftNeighborHand`) seat-direction
//! and card-transfer contract.
//!
//! Resolves P1-1 from the Issue #365 static review (#556), where two pass-left
//! mechanisms disagreed on seat direction in 3+ player games. Establishes a
//! single canonical clockwise turn-order convention:
//! - Left neighbor (next in clockwise turn order) = `(seat + 1) % player_count`
//! - Right neighbor (previous in clockwise turn order) = `(seat + player_count - 1) % player_count`
//!
//! Provides atomic play-area/hand transfer helpers and a regression consistency
//! verifier for 2, 3, and 4 player tables.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Seat neighbor direction relative to clockwise Agricola turn order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NeighborDirection {
    /// Next seat in clockwise turn order (`(seat + 1) % player_count`).
    LeftClockwise,
    /// Previous seat in clockwise turn order (`(seat + player_count - 1) % player_count`).
    RightCounterClockwise,
}

/// Destination of a minor improvement after its play effect resolves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PostPlayDestination {
    KeepInPlayArea,
    PassToLeftNeighborHand,
    PassToRightNeighborHand,
    RemoveFromGame,
}

/// Audit record emitted when a card is routed after play.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PassTransferRecord {
    pub card_id: String,
    pub from_seat: usize,
    pub to_seat: Option<usize>,
    pub destination: PostPlayDestination,
    pub round: u8,
}

/// Fail-closed errors returned by pass-left direction and transfer helpers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PassDirectionError {
    InvalidPlayerCount {
        player_count: usize,
    },
    SeatOutOfRange {
        seat: usize,
        player_count: usize,
    },
    TableLengthMismatch {
        hands_len: usize,
        play_areas_len: usize,
    },
    DirectionMismatch {
        player_count: usize,
        seat: usize,
        mechanism_a_target: usize,
        mechanism_b_target: usize,
    },
}

impl fmt::Display for PassDirectionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPlayerCount { player_count } => {
                write!(f, "player_count must be >= 2, got {player_count}")
            }
            Self::SeatOutOfRange { seat, player_count } => {
                write!(f, "seat {seat} out of range for {player_count} players")
            }
            Self::TableLengthMismatch {
                hands_len,
                play_areas_len,
            } => write!(
                f,
                "hands len ({hands_len}) does not match play_areas len ({play_areas_len})"
            ),
            Self::DirectionMismatch {
                player_count,
                seat,
                mechanism_a_target,
                mechanism_b_target,
            } => write!(
                f,
                "pass-left direction mismatch for {player_count}p seat {seat}: {mechanism_a_target} vs {mechanism_b_target}"
            ),
        }
    }
}

impl std::error::Error for PassDirectionError {}

/// Canonical neighbor seat resolver matching Agricola clockwise turn order.
pub fn resolve_neighbor_seat(
    seat: usize,
    player_count: usize,
    direction: NeighborDirection,
) -> Result<usize, PassDirectionError> {
    if player_count < 2 {
        return Err(PassDirectionError::InvalidPlayerCount { player_count });
    }
    if seat >= player_count {
        return Err(PassDirectionError::SeatOutOfRange { seat, player_count });
    }
    let target = match direction {
        NeighborDirection::LeftClockwise => (seat + 1) % player_count,
        NeighborDirection::RightCounterClockwise => (seat + player_count - 1) % player_count,
    };
    Ok(target)
}

/// Convenience wrapper for the canonical left-neighbor seat (`(seat + 1) % player_count`).
pub fn left_neighbor_seat(seat: usize, player_count: usize) -> Result<usize, PassDirectionError> {
    resolve_neighbor_seat(seat, player_count, NeighborDirection::LeftClockwise)
}

/// Routes a played card to its canonical `PostPlayDestination` without leaving
/// duplicate copies in both play area and recipient hand.
pub fn apply_post_play_transfer(
    hands: &mut [Vec<String>],
    play_areas: &mut [Vec<String>],
    from_seat: usize,
    card_id: &str,
    destination: PostPlayDestination,
    round: u8,
) -> Result<PassTransferRecord, PassDirectionError> {
    if hands.len() != play_areas.len() {
        return Err(PassDirectionError::TableLengthMismatch {
            hands_len: hands.len(),
            play_areas_len: play_areas.len(),
        });
    }
    let player_count = hands.len();
    if player_count < 2 {
        return Err(PassDirectionError::InvalidPlayerCount { player_count });
    }
    if from_seat >= player_count {
        return Err(PassDirectionError::SeatOutOfRange {
            seat: from_seat,
            player_count,
        });
    }

    // Remove any existing occurrence in from_seat's play area or hand before routing.
    play_areas[from_seat].retain(|c| c != card_id);
    hands[from_seat].retain(|c| c != card_id);

    let to_seat = match destination {
        PostPlayDestination::KeepInPlayArea => {
            play_areas[from_seat].push(card_id.to_string());
            Some(from_seat)
        }
        PostPlayDestination::PassToLeftNeighborHand => {
            let target =
                resolve_neighbor_seat(from_seat, player_count, NeighborDirection::LeftClockwise)?;
            hands[target].push(card_id.to_string());
            Some(target)
        }
        PostPlayDestination::PassToRightNeighborHand => {
            let target = resolve_neighbor_seat(
                from_seat,
                player_count,
                NeighborDirection::RightCounterClockwise,
            )?;
            hands[target].push(card_id.to_string());
            Some(target)
        }
        PostPlayDestination::RemoveFromGame => None,
    };

    Ok(PassTransferRecord {
        card_id: card_id.to_string(),
        from_seat,
        to_seat,
        destination,
        round,
    })
}

/// Regression check ensuring two pass-left routing functions agree for every
/// seat on a `player_count`-seat table (catches P1-1 clockwise/CCW mismatches
/// that only surface at `player_count >= 3`).
pub fn verify_direction_consistency<F, G>(
    player_count: usize,
    mechanism_a: F,
    mechanism_b: G,
) -> Result<(), PassDirectionError>
where
    F: Fn(usize, usize) -> usize,
    G: Fn(usize, usize) -> usize,
{
    if player_count < 2 {
        return Err(PassDirectionError::InvalidPlayerCount { player_count });
    }
    for seat in 0..player_count {
        let a = mechanism_a(seat, player_count);
        let b = mechanism_b(seat, player_count);
        if a != b {
            return Err(PassDirectionError::DirectionMismatch {
                player_count,
                seat,
                mechanism_a_target: a,
                mechanism_b_target: b,
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_left_neighbor_cycles_clockwise_in_3_and_4_player_games() {
        assert_eq!(left_neighbor_seat(0, 3).unwrap(), 1);
        assert_eq!(left_neighbor_seat(1, 3).unwrap(), 2);
        assert_eq!(left_neighbor_seat(2, 3).unwrap(), 0);

        assert_eq!(left_neighbor_seat(0, 4).unwrap(), 1);
        assert_eq!(left_neighbor_seat(3, 4).unwrap(), 0);
    }

    #[test]
    fn pass_left_transfer_moves_card_to_left_neighbor_hand_without_duplication() {
        let mut hands = vec![vec!["B002".to_string()], Vec::new(), Vec::new()];
        let mut play_areas = vec![Vec::new(), Vec::new(), Vec::new()];

        let rec = apply_post_play_transfer(
            &mut hands,
            &mut play_areas,
            0,
            "B002",
            PostPlayDestination::PassToLeftNeighborHand,
            2,
        )
        .expect("transfer ok");

        assert_eq!(rec.to_seat, Some(1));
        assert!(hands[0].is_empty());
        assert!(play_areas[0].is_empty());
        assert_eq!(hands[1], vec!["B002".to_string()]);
        assert!(hands[2].is_empty());
    }

    #[test]
    fn consistency_check_catches_3p_clockwise_vs_ccw_bug() {
        let clockwise = |seat: usize, n: usize| (seat + 1) % n;
        let counter_clockwise = |seat: usize, n: usize| (seat + n - 1) % n;

        // In 2p both happen to match (which hid P1-1 in 2p tests!)
        assert!(verify_direction_consistency(2, clockwise, counter_clockwise).is_ok());

        // In 3p and 4p the mismatch is caught immediately.
        let err = verify_direction_consistency(3, clockwise, counter_clockwise).unwrap_err();
        assert_eq!(
            err,
            PassDirectionError::DirectionMismatch {
                player_count: 3,
                seat: 0,
                mechanism_a_target: 1,
                mechanism_b_target: 2,
            }
        );
    }
}

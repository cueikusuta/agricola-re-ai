//! Shared foundation for pass-left special board, worker, and farmyard operations (#577).
//!
//! Provides pure domain primitives for:
//! - Left-neighbor pass-left seat resolution
//! - Temporary all-fence lift & rebuild budget/supply validation (max 15 fences)
//! - Targeted worker retrieval from a specific action space for immediate reuse
//! - Special-shape multi-tile plowing coordinate & orthogonal connectivity validation
//! - Direct crop token increment/decrement on sown fields
//! - Direct resource take from an accumulation space without placing a worker

use crate::model::Space;
use serde::{Deserialize, Serialize};

/// Maximum fences a player owns in Agricola Revised Edition.
pub const MAX_PLAYER_FENCES: u8 = 15;
pub const FARMYARD_ROWS: u8 = 3;
pub const FARMYARD_COLS: u8 = 5;

/// Resolves the seat index of the left-hand neighbor (clockwise next player) for pass-left cards.
///
/// Kept `const` for callers in const contexts, so the seat arithmetic is
/// spelled out here instead of delegating to the canonical
/// `crate::post_play_destination::left_neighbor_seat`; the unit test below
/// pins both helpers to the same result for every seat/count pair,
/// including the solo and out-of-range cases where there is no neighbour.
pub const fn left_neighbor_player(player_id: usize, player_count: usize) -> Option<usize> {
    if player_count < 2 || player_id >= player_count {
        None
    } else {
        Some((player_id + 1) % player_count)
    }
}

/// Validation error for temporary all-fence lift & rebuild operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FenceRebuildError {
    ExceedsMaxFenceSupply {
        requested: u8,
        max_allowed: u8,
    },
    InsufficientWood {
        required_wood: u8,
        available_wood: u8,
    },
}

/// Result of validating a temporary all-fence lift and rebuild.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FenceRebuildOutcome {
    pub rebuilt_fences: u8,
    pub additional_wood_spent: u8,
    pub unused_lifted_fences_returned: u8,
}

/// Validates lifting `lifted_fences` from the board and rebuilding `target_fences` total fences,
/// using up to `available_wood` for any net increase above `lifted_fences`.
pub const fn validate_fence_rebuild(
    lifted_fences: u8,
    target_fences: u8,
    available_wood: u8,
) -> Result<FenceRebuildOutcome, FenceRebuildError> {
    if target_fences > MAX_PLAYER_FENCES {
        return Err(FenceRebuildError::ExceedsMaxFenceSupply {
            requested: target_fences,
            max_allowed: MAX_PLAYER_FENCES,
        });
    }
    let additional_wood = target_fences.saturating_sub(lifted_fences);
    if additional_wood > available_wood {
        return Err(FenceRebuildError::InsufficientWood {
            required_wood: additional_wood,
            available_wood,
        });
    }
    Ok(FenceRebuildOutcome {
        rebuilt_fences: target_fences,
        additional_wood_spent: additional_wood,
        unused_lifted_fences_returned: lifted_fences.saturating_sub(target_fences),
    })
}

/// Retrieves one worker of the active player from `target_space` back into hand for immediate reuse.
/// Returns `true` if a worker was found and removed from `occupied_spaces`.
pub fn retrieve_worker_from_space(occupied_spaces: &mut Vec<Space>, target_space: Space) -> bool {
    if let Some(pos) = occupied_spaces.iter().position(|&s| s == target_space) {
        occupied_spaces.remove(pos);
        true
    } else {
        false
    }
}

/// Coordinate on the 3x5 farmyard grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FarmCoord {
    pub row: u8,
    pub col: u8,
}

impl FarmCoord {
    pub const fn new(row: u8, col: u8) -> Self {
        Self { row, col }
    }

    pub const fn is_in_bounds(self) -> bool {
        self.row < FARMYARD_ROWS && self.col < FARMYARD_COLS
    }

    pub const fn is_orthogonally_adjacent(self, other: Self) -> bool {
        let dr = self.row.abs_diff(other.row);
        let dc = self.col.abs_diff(other.col);
        (dr == 1 && dc == 0) || (dr == 0 && dc == 1)
    }
}

/// Error returned when validating a special-shape multi-tile plow placement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpecialPlowError {
    EmptyShape,
    OutOfBounds(FarmCoord),
    DuplicateCoord(FarmCoord),
    TileAlreadyOccupied(FarmCoord),
    DisconnectedShape,
}

/// Validates that `shape` is non-empty, within 3x5 bounds, free of duplicates/occupied tiles,
/// and forms a single orthogonally connected component.
pub fn validate_connected_plow_shape(
    shape: &[FarmCoord],
    occupied_tiles: &[FarmCoord],
) -> Result<(), SpecialPlowError> {
    if shape.is_empty() {
        return Err(SpecialPlowError::EmptyShape);
    }
    for (idx, &coord) in shape.iter().enumerate() {
        if !coord.is_in_bounds() {
            return Err(SpecialPlowError::OutOfBounds(coord));
        }
        if shape[..idx].contains(&coord) {
            return Err(SpecialPlowError::DuplicateCoord(coord));
        }
        if occupied_tiles.contains(&coord) {
            return Err(SpecialPlowError::TileAlreadyOccupied(coord));
        }
    }

    let mut visited = vec![false; shape.len()];
    let mut stack = vec![0usize];
    visited[0] = true;
    let mut visited_count = 1usize;

    while let Some(curr) = stack.pop() {
        for (next, &coord) in shape.iter().enumerate() {
            if !visited[next] && shape[curr].is_orthogonally_adjacent(coord) {
                visited[next] = true;
                visited_count += 1;
                stack.push(next);
            }
        }
    }

    if visited_count == shape.len() {
        Ok(())
    } else {
        Err(SpecialPlowError::DisconnectedShape)
    }
}

/// Error returned when directly adjusting crop tokens on a field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FieldCropAdjustError {
    FieldNotSown,
    InsufficientCrops { current: u8, remove: u8 },
}

/// Directly increments or decrements crop tokens on a field (`delta > 0` adds, `delta < 0` removes).
/// When `require_already_sown` is true, rejects fields with 0 crop tokens.
pub const fn adjust_field_crops(
    current_tokens: u8,
    delta: i8,
    require_already_sown: bool,
) -> Result<u8, FieldCropAdjustError> {
    if require_already_sown && current_tokens == 0 {
        return Err(FieldCropAdjustError::FieldNotSown);
    }
    if delta >= 0 {
        Ok(current_tokens.saturating_add(delta as u8))
    } else {
        let remove = delta.unsigned_abs();
        if current_tokens < remove {
            Err(FieldCropAdjustError::InsufficientCrops {
                current: current_tokens,
                remove,
            })
        } else {
            Ok(current_tokens - remove)
        }
    }
}

/// Directly takes goods from an accumulation space pile without placing a worker.
/// If `max_take` is `None`, takes the entire pile; otherwise takes `min(pile, max_take)`.
/// Returns `(taken_amount, remaining_pile)`.
pub const fn take_from_accumulation_pile(current_pile: u32, max_take: Option<u32>) -> (u32, u32) {
    let taken = match max_take {
        Some(limit) => {
            if current_pile < limit {
                current_pile
            } else {
                limit
            }
        }
        None => current_pile,
    };
    (taken, current_pile - taken)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn left_neighbor_wraps_around() {
        assert_eq!(left_neighbor_player(0, 4), Some(1));
        assert_eq!(left_neighbor_player(3, 4), Some(0));
        assert_eq!(left_neighbor_player(0, 0), None);
        // No neighbour exists in a solo game or for an out-of-range seat;
        // the card stays with its owner instead of passing to oneself.
        assert_eq!(left_neighbor_player(0, 1), None);
        assert_eq!(left_neighbor_player(2, 2), None);
        assert_eq!(left_neighbor_player(4, 4), None);
    }

    #[test]
    fn left_neighbor_agrees_with_canonical_seat() {
        for player_count in 0..=5 {
            for seat in 0..=5 {
                assert_eq!(
                    left_neighbor_player(seat, player_count),
                    crate::post_play_destination::left_neighbor_seat(seat, player_count),
                    "seat {seat} of {player_count}"
                );
            }
        }
    }

    #[test]
    fn fence_lift_and_rebuild_validation() {
        assert_eq!(
            validate_fence_rebuild(6, 4, 0),
            Ok(FenceRebuildOutcome {
                rebuilt_fences: 4,
                additional_wood_spent: 0,
                unused_lifted_fences_returned: 2,
            })
        );
        assert_eq!(
            validate_fence_rebuild(6, 9, 3),
            Ok(FenceRebuildOutcome {
                rebuilt_fences: 9,
                additional_wood_spent: 3,
                unused_lifted_fences_returned: 0,
            })
        );
        assert_eq!(
            validate_fence_rebuild(6, 10, 3),
            Err(FenceRebuildError::InsufficientWood {
                required_wood: 4,
                available_wood: 3,
            })
        );
        assert_eq!(
            validate_fence_rebuild(10, 16, 10),
            Err(FenceRebuildError::ExceedsMaxFenceSupply {
                requested: 16,
                max_allowed: 15,
            })
        );
    }

    #[test]
    fn worker_retrieval_from_specific_space() {
        let mut occupied = vec![Space::Forest, Space::ClayPit];
        assert!(retrieve_worker_from_space(&mut occupied, Space::Forest));
        assert_eq!(occupied, vec![Space::ClayPit]);
        assert!(!retrieve_worker_from_space(&mut occupied, Space::Forest));
    }

    #[test]
    fn special_plow_shape_validation() {
        let l_shape = [
            FarmCoord::new(0, 2),
            FarmCoord::new(1, 2),
            FarmCoord::new(1, 3),
        ];
        let occupied = [FarmCoord::new(0, 0), FarmCoord::new(1, 0)];
        assert_eq!(validate_connected_plow_shape(&l_shape, &occupied), Ok(()));

        let disconnected = [FarmCoord::new(0, 2), FarmCoord::new(2, 4)];
        assert_eq!(
            validate_connected_plow_shape(&disconnected, &occupied),
            Err(SpecialPlowError::DisconnectedShape)
        );

        let overlapping = [FarmCoord::new(0, 0), FarmCoord::new(0, 1)];
        assert_eq!(
            validate_connected_plow_shape(&overlapping, &occupied),
            Err(SpecialPlowError::TileAlreadyOccupied(FarmCoord::new(0, 0)))
        );
    }

    #[test]
    fn direct_field_crop_adjustment_and_pile_take() {
        assert_eq!(
            adjust_field_crops(0, 1, true),
            Err(FieldCropAdjustError::FieldNotSown)
        );
        assert_eq!(adjust_field_crops(2, 1, true), Ok(3));
        assert_eq!(adjust_field_crops(2, -1, true), Ok(1));
        assert_eq!(
            adjust_field_crops(1, -2, true),
            Err(FieldCropAdjustError::InsufficientCrops {
                current: 1,
                remove: 2
            })
        );

        assert_eq!(take_from_accumulation_pile(5, Some(2)), (2, 3));
        assert_eq!(take_from_accumulation_pile(1, Some(2)), (1, 0));
        assert_eq!(take_from_accumulation_pile(5, None), (5, 0));
    }
}

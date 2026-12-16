//! #728: Unified special-field (card field) sow routing, E070 optional rotation
//! guard, and single-source-of-truth field-count queries.
//!
//! Resolves the three code-side architectural gaps logged in Issue #728:
//! 1. **Card-field sow candidate routing**: enumerates legal sow targets across
//!    both farmyard board fields and `Player::card_fields` with per-field crop
//!    restrictions, preserving existing `Detail::Sow` serialization compatibility.
//! 2. **E070 optional crop rotation**: makes crop rotation after the last crop
//!    is harvested explicitly optional (`accept: bool`), fail-closed on invalid
//!    state or insufficient seed, and guarantees zero unintended resource gain.
//! 3. **Single-source-of-truth field counting**: unifies board-only vs
//!    board+card-field counting behind explicit `FieldCountScope` and
//!    `FieldOccupancyFilter` parameters.

use crate::model::{Good, Supply};
use serde::{Deserialize, Serialize};
use std::fmt;

/// Crop kind eligible for sowing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SowCropKind {
    Grain,
    Vegetable,
}

impl SowCropKind {
    pub fn to_good(self) -> Good {
        match self {
            Self::Grain => Good::Grain,
            Self::Vegetable => Good::Vegetable,
        }
    }

    /// Standard Agricola Revised Edition tokens placed on field when sowing 1 seed.
    pub fn default_sown_tokens(self) -> u8 {
        match self {
            Self::Grain => 3,
            Self::Vegetable => 2,
        }
    }
}

/// Crop restriction enforced on a farmyard or card field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AllowedCropFilter {
    AnyGrainOrVeg,
    GrainOnly,
    VegOnly,
}

impl AllowedCropFilter {
    pub fn allows(self, crop: SowCropKind) -> bool {
        match self {
            Self::AnyGrainOrVeg => true,
            Self::GrainOnly => crop == SowCropKind::Grain,
            Self::VegOnly => crop == SowCropKind::Vegetable,
        }
    }
}

/// Lightweight snapshot of a field (board tile or card field) for unified queries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnifiedFieldSlot {
    pub target: SowTarget,
    pub crop: Option<SowCropKind>,
    pub tokens: u8,
    pub allowed: AllowedCropFilter,
    /// Whether this card field counts toward general field totals/prerequisites.
    pub counts_as_field: bool,
}

impl UnifiedFieldSlot {
    pub fn is_empty(&self) -> bool {
        self.tokens == 0 || self.crop.is_none()
    }
}

/// Target identifier distinguishing farmyard board cells from card fields.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum SowTarget {
    BoardField {
        cell_index: usize,
    },
    CardField {
        card_field_index: usize,
        card_id: String,
    },
}

/// Concrete legal sow candidate emitted for `detail_hints` and client/AI routing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnifiedSowCandidate {
    pub target: SowTarget,
    pub crop: SowCropKind,
}

/// Enumerates all legal `(target, crop)` sow candidates across board fields and
/// card fields given the player's available grain and vegetable seeds.
pub fn enumerate_unified_sow_targets(
    fields: &[UnifiedFieldSlot],
    available_grain: u32,
    available_veg: u32,
) -> Vec<UnifiedSowCandidate> {
    let mut out = Vec::new();
    for slot in fields {
        if !slot.is_empty() {
            continue;
        }
        if available_grain > 0 && slot.allowed.allows(SowCropKind::Grain) {
            out.push(UnifiedSowCandidate {
                target: slot.target.clone(),
                crop: SowCropKind::Grain,
            });
        }
        if available_veg > 0 && slot.allowed.allows(SowCropKind::Vegetable) {
            out.push(UnifiedSowCandidate {
                target: slot.target.clone(),
                crop: SowCropKind::Vegetable,
            });
        }
    }
    out
}

/// Scope selector preventing silent drift between board-only and board+card-field counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FieldCountScope {
    BoardOnly,
    CardFieldsOnly,
    BoardAndCardFields,
}

/// Occupancy filter for field-count queries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FieldOccupancyFilter {
    All,
    EmptyOnly,
    SownOnly,
}

/// Single-source-of-truth field counter across board and card fields.
pub fn count_fields_unified(
    fields: &[UnifiedFieldSlot],
    scope: FieldCountScope,
    occupancy: FieldOccupancyFilter,
) -> usize {
    fields
        .iter()
        .filter(|slot| {
            let scope_ok = match (&slot.target, scope) {
                (SowTarget::BoardField { .. }, FieldCountScope::BoardOnly) => true,
                (SowTarget::BoardField { .. }, FieldCountScope::BoardAndCardFields) => true,
                (SowTarget::BoardField { .. }, FieldCountScope::CardFieldsOnly) => false,
                (SowTarget::CardField { .. }, FieldCountScope::BoardOnly) => false,
                (SowTarget::CardField { .. }, FieldCountScope::CardFieldsOnly) => {
                    slot.counts_as_field
                }
                (SowTarget::CardField { .. }, FieldCountScope::BoardAndCardFields) => {
                    slot.counts_as_field
                }
            };
            if !scope_ok {
                return false;
            }
            match occupancy {
                FieldOccupancyFilter::All => true,
                FieldOccupancyFilter::EmptyOnly => slot.is_empty(),
                FieldOccupancyFilter::SownOnly => !slot.is_empty(),
            }
        })
        .count()
}

/// Errors returned by fail-closed E070 optional crop-rotation checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpecialFieldError {
    FieldNotEmpty,
    CropNotAllowed {
        requested: SowCropKind,
        allowed: AllowedCropFilter,
    },
    SameCropAsPrevious {
        crop: SowCropKind,
    },
    InsufficientSeed {
        crop: SowCropKind,
    },
    PaymentFailed(String),
}

impl fmt::Display for SpecialFieldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FieldNotEmpty => write!(f, "cannot rotate crop onto a non-empty field"),
            Self::CropNotAllowed { requested, allowed } => {
                write!(f, "crop {requested:?} is not allowed by filter {allowed:?}")
            }
            Self::SameCropAsPrevious { crop } => {
                write!(
                    f,
                    "crop rotation must switch away from previous crop {crop:?}"
                )
            }
            Self::InsufficientSeed { crop } => {
                write!(f, "insufficient {crop:?} seed in supply for crop rotation")
            }
            Self::PaymentFailed(msg) => write!(f, "payment failed: {msg}"),
        }
    }
}

impl std::error::Error for SpecialFieldError {}

/// Outcome of an optional E070 crop-rotation decision after harvesting the last crop.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum E070RotationOutcome {
    Declined,
    Rotated {
        new_crop: SowCropKind,
        tokens_placed: u8,
    },
}

/// Resolves E070 optional crop rotation after the last token is harvested from `slot`.
///
/// - Respects player choice (`accept == false` leaves `slot` empty and supply untouched).
/// - Fails closed if `slot` is not empty, if `rotate_to` matches `previous_crop`,
///   if `slot.allowed` forbids `rotate_to`, or if the player lacks the required seed.
/// - Grants zero unintended bonus resources.
pub fn resolve_e070_optional_rotation(
    slot: &mut UnifiedFieldSlot,
    previous_crop: SowCropKind,
    rotate_to: SowCropKind,
    accept: bool,
    supply: &mut Supply,
) -> Result<E070RotationOutcome, SpecialFieldError> {
    if !accept {
        return Ok(E070RotationOutcome::Declined);
    }
    if !slot.is_empty() {
        return Err(SpecialFieldError::FieldNotEmpty);
    }
    if rotate_to == previous_crop {
        return Err(SpecialFieldError::SameCropAsPrevious { crop: rotate_to });
    }
    if !slot.allowed.allows(rotate_to) {
        return Err(SpecialFieldError::CropNotAllowed {
            requested: rotate_to,
            allowed: slot.allowed,
        });
    }
    let good = rotate_to.to_good();
    if supply.get(good) < 1 {
        return Err(SpecialFieldError::InsufficientSeed { crop: rotate_to });
    }
    supply
        .pay(good, 1)
        .map_err(SpecialFieldError::PaymentFailed)?;
    let tokens_placed = rotate_to.default_sown_tokens();
    slot.crop = Some(rotate_to);
    slot.tokens = tokens_placed;
    Ok(E070RotationOutcome::Rotated {
        new_crop: rotate_to,
        tokens_placed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_fields() -> Vec<UnifiedFieldSlot> {
        vec![
            UnifiedFieldSlot {
                target: SowTarget::BoardField { cell_index: 2 },
                crop: None,
                tokens: 0,
                allowed: AllowedCropFilter::AnyGrainOrVeg,
                counts_as_field: true,
            },
            UnifiedFieldSlot {
                target: SowTarget::CardField {
                    card_field_index: 0,
                    card_id: "E070".to_string(),
                },
                crop: None,
                tokens: 0,
                allowed: AllowedCropFilter::VegOnly,
                counts_as_field: true,
            },
            UnifiedFieldSlot {
                target: SowTarget::BoardField { cell_index: 3 },
                crop: Some(SowCropKind::Grain),
                tokens: 2,
                allowed: AllowedCropFilter::AnyGrainOrVeg,
                counts_as_field: true,
            },
        ]
    }

    #[test]
    fn enumerates_board_and_card_field_sow_candidates_respecting_crop_filters() {
        let fields = sample_fields();
        let candidates = enumerate_unified_sow_targets(&fields, 1, 1);

        // Cell 2 accepts Grain & Veg (2), E070 card field accepts VegOnly (1), Cell 3 is sown (0)
        assert_eq!(candidates.len(), 3);
        assert!(candidates.iter().any(|c| {
            c.target
                == SowTarget::CardField {
                    card_field_index: 0,
                    card_id: "E070".to_string(),
                }
                && c.crop == SowCropKind::Vegetable
        }));
        assert!(!candidates.iter().any(|c| {
            matches!(c.target, SowTarget::CardField { .. }) && c.crop == SowCropKind::Grain
        }));
    }

    #[test]
    fn unified_field_counter_separates_board_and_card_fields_cleanly() {
        let fields = sample_fields();
        assert_eq!(
            count_fields_unified(
                &fields,
                FieldCountScope::BoardOnly,
                FieldOccupancyFilter::All
            ),
            2
        );
        assert_eq!(
            count_fields_unified(
                &fields,
                FieldCountScope::CardFieldsOnly,
                FieldOccupancyFilter::EmptyOnly
            ),
            1
        );
        assert_eq!(
            count_fields_unified(
                &fields,
                FieldCountScope::BoardAndCardFields,
                FieldOccupancyFilter::EmptyOnly
            ),
            2
        );
        assert_eq!(
            count_fields_unified(
                &fields,
                FieldCountScope::BoardAndCardFields,
                FieldOccupancyFilter::SownOnly
            ),
            1
        );
    }

    #[test]
    fn e070_rotation_is_optional_and_fails_closed_without_extra_gain() {
        let mut slot = UnifiedFieldSlot {
            target: SowTarget::CardField {
                card_field_index: 0,
                card_id: "E070".to_string(),
            },
            crop: None,
            tokens: 0,
            allowed: AllowedCropFilter::AnyGrainOrVeg,
            counts_as_field: true,
        };
        let mut supply = Supply::default();
        supply.set(Good::Vegetable, 1);

        // Declining leaves slot empty and supply unchanged.
        let declined = resolve_e070_optional_rotation(
            &mut slot,
            SowCropKind::Grain,
            SowCropKind::Vegetable,
            false,
            &mut supply,
        )
        .expect("decline ok");
        assert_eq!(declined, E070RotationOutcome::Declined);
        assert!(slot.is_empty());
        assert_eq!(supply.get(Good::Vegetable), 1);

        // Rotating to same crop fails closed.
        let same_err = resolve_e070_optional_rotation(
            &mut slot,
            SowCropKind::Grain,
            SowCropKind::Grain,
            true,
            &mut supply,
        )
        .unwrap_err();
        assert_eq!(
            same_err,
            SpecialFieldError::SameCropAsPrevious {
                crop: SowCropKind::Grain
            }
        );

        // Accepting valid rotation consumes 1 veg and places 2 veg tokens, zero extra food/grain.
        let rotated = resolve_e070_optional_rotation(
            &mut slot,
            SowCropKind::Grain,
            SowCropKind::Vegetable,
            true,
            &mut supply,
        )
        .expect("rotation ok");
        assert_eq!(
            rotated,
            E070RotationOutcome::Rotated {
                new_crop: SowCropKind::Vegetable,
                tokens_placed: 2
            }
        );
        assert_eq!(supply.get(Good::Vegetable), 0);
        assert_eq!(supply.get(Good::Food), 0);
        assert_eq!(slot.tokens, 2);
    }
}

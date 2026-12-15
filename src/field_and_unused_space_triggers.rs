//! Shared foundation for plow, sow, field-tile placement, and unused farmyard space triggers (#585).
//!
//! Strictly distinguishes:
//! - Unrestricted "Sow" actions (A079/C073/D017) vs restricted sow effects (D058/E071/E079).
//! - Field-tile-only triggers (A105/C037/D104) vs field-tile-or-field-card triggers (C080/E164).
//! - Per-action vs per-field trigger multiplicity on multi-plow / multi-sow actions.
//! - Mandatory food-payment gating on field-tile placement (C037).
//! - Per-action unused-space consumption tracking (A073/C048).
//! - Pasture-adjacent sow crop bonus (+1 placed crop token, E071).

use serde::{Deserialize, Serialize};

/// Crop type sown onto a field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CropKind {
    Grain,
    Vegetable,
}

impl CropKind {
    /// Standard number of crop tokens placed on a field when sowing in Agricola Revised Edition
    /// (1 from supply + 2 from general supply for grain = 3; 1 + 1 for vegetable = 2).
    pub const fn standard_sown_tokens(self) -> u8 {
        match self {
            Self::Grain => 3,
            Self::Vegetable => 2,
        }
    }
}

/// Computes total crop tokens placed on a single field when sowing, accounting for
/// pasture-adjacent +1 bonus cards such as E071.
pub const fn sown_tokens_for_field(
    crop: CropKind,
    adjacent_to_pasture: bool,
    pasture_adjacent_bonus: bool,
) -> u8 {
    let bonus = if adjacent_to_pasture && pasture_adjacent_bonus {
        1
    } else {
        0
    };
    crop.standard_sown_tokens() + bonus
}

/// Whether a sow action is an unrestricted general "Sow" action or a restricted card-granted sow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SowActionKind {
    /// Standard unrestricted "Sow" action (eligible for A079/C073/D017).
    Unrestricted,
    /// Restricted sow (e.g. single-field or specific-crop sow, ineligible for unrestricted-only cards).
    Restricted { max_fields: Option<u8> },
}

/// Filter deciding which sow action kinds may trigger a card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SowTriggerFilter {
    UnrestrictedOnly,
    AnySow,
}

impl SowTriggerFilter {
    pub const fn matches(self, kind: SowActionKind) -> bool {
        match self {
            Self::UnrestrictedOnly => matches!(kind, SowActionKind::Unrestricted),
            Self::AnySow => true,
        }
    }
}

/// Origin of a newly acquired or plowed field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FieldSource {
    /// Physical field tile placed onto the farmyard board.
    FieldTile,
    /// Card-based virtual field (e.g. Beanfield, Turnip Field, Lettuce Patch).
    FieldCard,
}

/// Filter distinguishing field-tile-only triggers (A105/C037/D104) from triggers that
/// also fire on field cards (C080/E164).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FieldSourceFilter {
    TileOnly,
    TileOrCard,
}

impl FieldSourceFilter {
    pub const fn matches(self, source: FieldSource) -> bool {
        match self {
            Self::TileOnly => matches!(source, FieldSource::FieldTile),
            Self::TileOrCard => true,
        }
    }
}

/// Controls whether a multi-field plow or multi-field sow fires once per action or once per field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TriggerMultiplicity {
    OncePerAction,
    PerField,
}

/// Computes how many times a trigger fires given the number of matching fields affected in one action.
pub const fn compute_trigger_count(
    multiplicity: TriggerMultiplicity,
    matching_field_count: usize,
) -> usize {
    if matching_field_count == 0 {
        return 0;
    }
    match multiplicity {
        TriggerMultiplicity::OncePerAction => 1,
        TriggerMultiplicity::PerField => matching_field_count,
    }
}

/// Summary of a single sow action used to evaluate sow-triggered cards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SowActionSummary {
    pub kind: SowActionKind,
    pub grain_fields_sown: usize,
    pub vegetable_fields_sown: usize,
}

impl SowActionSummary {
    pub const fn total_fields_sown(self) -> usize {
        self.grain_fields_sown + self.vegetable_fields_sown
    }
}

/// Evaluates how many times a sow trigger fires for a given sow action summary.
pub const fn evaluate_sow_trigger(
    summary: SowActionSummary,
    filter: SowTriggerFilter,
    required_crop: Option<CropKind>,
    multiplicity: TriggerMultiplicity,
) -> usize {
    if !filter.matches(summary.kind) {
        return 0;
    }
    let matching_fields = match required_crop {
        Some(CropKind::Grain) => summary.grain_fields_sown,
        Some(CropKind::Vegetable) => summary.vegetable_fields_sown,
        None => summary.total_fields_sown(),
    };
    compute_trigger_count(multiplicity, matching_fields)
}

/// Summary of a plow / field-acquisition action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlowActionSummary {
    pub field_tiles_placed: usize,
    pub field_cards_gained: usize,
}

/// Evaluates how many times a plow/field trigger fires for a given plow action summary.
pub const fn evaluate_plow_trigger(
    summary: PlowActionSummary,
    filter: FieldSourceFilter,
    multiplicity: TriggerMultiplicity,
) -> usize {
    let matching_fields = match filter {
        FieldSourceFilter::TileOnly => summary.field_tiles_placed,
        FieldSourceFilter::TileOrCard => summary.field_tiles_placed + summary.field_cards_gained,
    };
    compute_trigger_count(multiplicity, matching_fields)
}

/// Error returned when a mandatory cost gate forbids placing a field tile (e.g. C037).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FieldPlacementError {
    InsufficientFood { required: u32, available: u32 },
}

/// Validates and deducts mandatory food cost required to place a field tile (e.g. C037).
/// Returns remaining food on success, or forbids placement if food is insufficient.
pub const fn validate_field_tile_food_gate(
    available_food: u32,
    required_food_per_tile: u32,
    tiles_to_place: u32,
) -> Result<u32, FieldPlacementError> {
    let total_required = required_food_per_tile.saturating_mul(tiles_to_place);
    if available_food < total_required {
        Err(FieldPlacementError::InsufficientFood {
            required: total_required,
            available: available_food,
        })
    } else {
        Ok(available_food - total_required)
    }
}

/// Tracks how many previously unused farmyard spaces became used during a single action
/// (e.g. A073 Agricultural Fertilizers triggers on >= 2 spaces consumed in one action; C048).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionUnusedSpaceTracker {
    spaces_consumed_this_action: u8,
}

impl ActionUnusedSpaceTracker {
    pub const fn new() -> Self {
        Self {
            spaces_consumed_this_action: 0,
        }
    }

    /// Records `count` previously unused farmyard spaces becoming used during the current action.
    pub fn record_spaces_used(&mut self, count: u8) {
        self.spaces_consumed_this_action = self.spaces_consumed_this_action.saturating_add(count);
    }

    pub const fn spaces_consumed(self) -> u8 {
        self.spaces_consumed_this_action
    }

    /// Returns whether at least `threshold` unused farmyard spaces were consumed in this action.
    pub const fn meets_threshold(self, threshold: u8) -> bool {
        self.spaces_consumed_this_action >= threshold
    }

    /// Resets the tracker at the boundary of the next action.
    pub fn reset_for_next_action(&mut self) {
        self.spaces_consumed_this_action = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a079_unrestricted_vegetable_sow_vs_restricted_sow() {
        let unrestricted = SowActionSummary {
            kind: SowActionKind::Unrestricted,
            grain_fields_sown: 1,
            vegetable_fields_sown: 2,
        };
        // A079 fires once per unrestricted Sow action when >=1 vegetable field is sown.
        assert_eq!(
            evaluate_sow_trigger(
                unrestricted,
                SowTriggerFilter::UnrestrictedOnly,
                Some(CropKind::Vegetable),
                TriggerMultiplicity::OncePerAction,
            ),
            1
        );

        let restricted = SowActionSummary {
            kind: SowActionKind::Restricted {
                max_fields: Some(1),
            },
            grain_fields_sown: 0,
            vegetable_fields_sown: 1,
        };
        assert_eq!(
            evaluate_sow_trigger(
                restricted,
                SowTriggerFilter::UnrestrictedOnly,
                Some(CropKind::Vegetable),
                TriggerMultiplicity::OncePerAction,
            ),
            0
        );
        assert_eq!(
            evaluate_sow_trigger(
                restricted,
                SowTriggerFilter::AnySow,
                Some(CropKind::Vegetable),
                TriggerMultiplicity::PerField,
            ),
            1
        );
    }

    #[test]
    fn field_tile_only_vs_field_card_and_multiplicity() {
        let summary = PlowActionSummary {
            field_tiles_placed: 2,
            field_cards_gained: 1,
        };
        // TileOnly + PerField (e.g. Mountain Plowman / tile-only per-field trigger)
        assert_eq!(
            evaluate_plow_trigger(
                summary,
                FieldSourceFilter::TileOnly,
                TriggerMultiplicity::PerField,
            ),
            2
        );
        // TileOnly + OncePerAction
        assert_eq!(
            evaluate_plow_trigger(
                summary,
                FieldSourceFilter::TileOnly,
                TriggerMultiplicity::OncePerAction,
            ),
            1
        );
        // TileOrCard + PerField (e.g. C080/E164)
        assert_eq!(
            evaluate_plow_trigger(
                summary,
                FieldSourceFilter::TileOrCard,
                TriggerMultiplicity::PerField,
            ),
            3
        );

        let card_only = PlowActionSummary {
            field_tiles_placed: 0,
            field_cards_gained: 1,
        };
        assert_eq!(
            evaluate_plow_trigger(
                card_only,
                FieldSourceFilter::TileOnly,
                TriggerMultiplicity::OncePerAction,
            ),
            0
        );
        assert_eq!(
            evaluate_plow_trigger(
                card_only,
                FieldSourceFilter::TileOrCard,
                TriggerMultiplicity::OncePerAction,
            ),
            1
        );
    }

    #[test]
    fn c037_mandatory_food_gate_forbids_field_tile_without_food() {
        assert_eq!(
            validate_field_tile_food_gate(0, 1, 1),
            Err(FieldPlacementError::InsufficientFood {
                required: 1,
                available: 0
            })
        );
        assert_eq!(validate_field_tile_food_gate(1, 1, 1), Ok(0));
        assert_eq!(
            validate_field_tile_food_gate(1, 1, 2),
            Err(FieldPlacementError::InsufficientFood {
                required: 2,
                available: 1
            })
        );
        assert_eq!(validate_field_tile_food_gate(3, 1, 2), Ok(1));
    }

    #[test]
    fn a073_unused_space_tracker_resets_per_action() {
        let mut tracker = ActionUnusedSpaceTracker::new();
        tracker.record_spaces_used(1);
        assert!(!tracker.meets_threshold(2));

        tracker.record_spaces_used(1);
        assert!(tracker.meets_threshold(2));
        assert_eq!(tracker.spaces_consumed(), 2);

        tracker.reset_for_next_action();
        assert_eq!(tracker.spaces_consumed(), 0);
        assert!(!tracker.meets_threshold(2));
    }

    #[test]
    fn e071_pasture_adjacent_sow_bonus() {
        assert_eq!(sown_tokens_for_field(CropKind::Grain, false, true), 3);
        assert_eq!(sown_tokens_for_field(CropKind::Grain, true, true), 4);
        assert_eq!(sown_tokens_for_field(CropKind::Vegetable, false, true), 2);
        assert_eq!(sown_tokens_for_field(CropKind::Vegetable, true, true), 3);
        assert_eq!(sown_tokens_for_field(CropKind::Grain, true, false), 3);
    }
}

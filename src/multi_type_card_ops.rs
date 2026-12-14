//! Parameterized multi-type card counting and absent-slot handling primitives
//! for A060, D059, D060, and D025 (Issue #319).
//!
//! Avoids locking pending human-checklist rulings by modeling:
//! - `CardExistenceStatus`: distinguishes confirmed cards from absent/gap slots
//!   (such as D025) so dealing and pool audits never panic or silently miscount.
//! - `MultiTypeCardCategory`: represents single-type and dual-type cards
//!   (`MinorAndMajor`, `OccupationAndMinor`).
//! - `MultiTypeCountPolicy`: parameterizes whether dual-type cards count toward
//!   minor slots only, major slots only, or both slots (Academic-style).

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Card type classification including dual-type / hybrid cards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum MultiTypeCardCategory {
    OccupationOnly,
    MinorOnly,
    MajorOnly,
    /// Dual-type improvement (e.g. A060 / D059 / D060 candidate rulings).
    MinorAndMajor,
    /// Dual-type occupation + minor (Academic E148-style).
    OccupationAndMinor,
}

/// Existence state of a catalog slot (handles gap IDs like D025 cleanly).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CardExistenceStatus {
    /// Confirmed present in the Revised Edition catalog with the given category.
    Present(MultiTypeCardCategory),
    /// Confirmed absent / gap number in catalog (excluded from dealing and counts).
    AbsentSlot,
}

/// Policy controlling how `MinorAndMajor` cards contribute to deck and played counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DualImprovementCountPolicy {
    /// Count only as a minor improvement (included in minor deck/played totals).
    MinorSlotOnly,
    /// Count only as a major improvement (excluded from minor deck cap).
    MajorSlotOnly,
    /// Count as BOTH minor and major improvement simultaneously.
    DualCountBoth,
}

/// Catalog entry for multi-type slot auditing and counting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultiTypeCatalogEntry {
    pub card_id: String,
    pub existence: CardExistenceStatus,
}

/// Aggregated category totals under a chosen `DualImprovementCountPolicy`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CategoryCountSummary {
    pub occupations: usize,
    pub minor_improvements: usize,
    pub major_improvements: usize,
    pub distinct_present_cards: usize,
    pub absent_slots_skipped: usize,
}

/// Errors produced during catalog slot validation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MultiTypeCardError {
    DuplicateCardId(String),
}

/// Counts occupations, minor improvements, and major improvements across
/// `entries` under `policy`, skipping `AbsentSlot` entries and rejecting
/// duplicate card IDs.
pub fn count_catalog_categories(
    entries: &[MultiTypeCatalogEntry],
    policy: DualImprovementCountPolicy,
) -> Result<CategoryCountSummary, MultiTypeCardError> {
    let mut seen = BTreeSet::new();
    let mut summary = CategoryCountSummary::default();

    for entry in entries {
        if !seen.insert(entry.card_id.as_str()) {
            return Err(MultiTypeCardError::DuplicateCardId(entry.card_id.clone()));
        }
        match entry.existence {
            CardExistenceStatus::AbsentSlot => {
                summary.absent_slots_skipped += 1;
            }
            CardExistenceStatus::Present(cat) => {
                summary.distinct_present_cards += 1;
                match cat {
                    MultiTypeCardCategory::OccupationOnly => {
                        summary.occupations += 1;
                    }
                    MultiTypeCardCategory::MinorOnly => {
                        summary.minor_improvements += 1;
                    }
                    MultiTypeCardCategory::MajorOnly => {
                        summary.major_improvements += 1;
                    }
                    MultiTypeCardCategory::OccupationAndMinor => {
                        summary.occupations += 1;
                        summary.minor_improvements += 1;
                    }
                    MultiTypeCardCategory::MinorAndMajor => match policy {
                        DualImprovementCountPolicy::MinorSlotOnly => {
                            summary.minor_improvements += 1;
                        }
                        DualImprovementCountPolicy::MajorSlotOnly => {
                            summary.major_improvements += 1;
                        }
                        DualImprovementCountPolicy::DualCountBoth => {
                            summary.minor_improvements += 1;
                            summary.major_improvements += 1;
                        }
                    },
                }
            }
        }
    }
    Ok(summary)
}

/// Filters `entries` to dealable card IDs belonging to the minor-improvement
/// deck under `policy` (automatically excluding `AbsentSlot` entries like D025).
pub fn dealable_minor_deck_ids(
    entries: &[MultiTypeCatalogEntry],
    policy: DualImprovementCountPolicy,
) -> Result<Vec<String>, MultiTypeCardError> {
    let mut seen = BTreeSet::new();
    let mut ids = Vec::new();
    for entry in entries {
        if !seen.insert(entry.card_id.as_str()) {
            return Err(MultiTypeCardError::DuplicateCardId(entry.card_id.clone()));
        }
        let include = match entry.existence {
            CardExistenceStatus::AbsentSlot => false,
            CardExistenceStatus::Present(
                MultiTypeCardCategory::MinorOnly | MultiTypeCardCategory::OccupationAndMinor,
            ) => true,
            CardExistenceStatus::Present(MultiTypeCardCategory::MinorAndMajor) => matches!(
                policy,
                DualImprovementCountPolicy::MinorSlotOnly
                    | DualImprovementCountPolicy::DualCountBoth
            ),
            CardExistenceStatus::Present(
                MultiTypeCardCategory::OccupationOnly | MultiTypeCardCategory::MajorOnly,
            ) => false,
        };
        if include {
            ids.push(entry.card_id.clone());
        }
    }
    Ok(ids)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_issue_319_entries() -> Vec<MultiTypeCatalogEntry> {
        vec![
            MultiTypeCatalogEntry {
                card_id: "D025".to_string(),
                existence: CardExistenceStatus::AbsentSlot,
            },
            MultiTypeCatalogEntry {
                card_id: "A060".to_string(),
                existence: CardExistenceStatus::Present(MultiTypeCardCategory::MinorAndMajor),
            },
            MultiTypeCatalogEntry {
                card_id: "D059".to_string(),
                existence: CardExistenceStatus::Present(MultiTypeCardCategory::MinorAndMajor),
            },
            MultiTypeCatalogEntry {
                card_id: "D060".to_string(),
                existence: CardExistenceStatus::Present(MultiTypeCardCategory::MinorAndMajor),
            },
            MultiTypeCatalogEntry {
                card_id: "A001".to_string(),
                existence: CardExistenceStatus::Present(MultiTypeCardCategory::MinorOnly),
            },
            MultiTypeCatalogEntry {
                card_id: "E148".to_string(),
                existence: CardExistenceStatus::Present(MultiTypeCardCategory::OccupationAndMinor),
            },
        ]
    }

    #[test]
    fn dual_improvement_policies_produce_expected_slot_counts() {
        let entries = sample_issue_319_entries();

        let minor_only =
            count_catalog_categories(&entries, DualImprovementCountPolicy::MinorSlotOnly)
                .expect("minor only");
        assert_eq!(minor_only.absent_slots_skipped, 1);
        assert_eq!(minor_only.distinct_present_cards, 5);
        assert_eq!(minor_only.minor_improvements, 5); // A060, D059, D060, A001, E148
        assert_eq!(minor_only.major_improvements, 0);
        assert_eq!(minor_only.occupations, 1); // E148

        let major_only =
            count_catalog_categories(&entries, DualImprovementCountPolicy::MajorSlotOnly)
                .expect("major only");
        assert_eq!(major_only.minor_improvements, 2); // A001, E148
        assert_eq!(major_only.major_improvements, 3); // A060, D059, D060

        let both = count_catalog_categories(&entries, DualImprovementCountPolicy::DualCountBoth)
            .expect("both");
        assert_eq!(both.minor_improvements, 5);
        assert_eq!(both.major_improvements, 3);
    }

    #[test]
    fn absent_slot_d025_is_excluded_from_dealable_minor_deck() {
        let entries = sample_issue_319_entries();
        let ids_minor =
            dealable_minor_deck_ids(&entries, DualImprovementCountPolicy::MinorSlotOnly)
                .expect("dealable");
        assert!(!ids_minor.iter().any(|id| id == "D025"));
        assert_eq!(ids_minor, vec!["A060", "D059", "D060", "A001", "E148"]);

        let ids_major =
            dealable_minor_deck_ids(&entries, DualImprovementCountPolicy::MajorSlotOnly)
                .expect("dealable major policy");
        assert_eq!(ids_major, vec!["A001", "E148"]);
    }

    #[test]
    fn duplicate_catalog_ids_fail_closed() {
        let entries = vec![
            MultiTypeCatalogEntry {
                card_id: "A060".to_string(),
                existence: CardExistenceStatus::Present(MultiTypeCardCategory::MinorAndMajor),
            },
            MultiTypeCatalogEntry {
                card_id: "A060".to_string(),
                existence: CardExistenceStatus::Present(MultiTypeCardCategory::MinorOnly),
            },
        ];
        assert_eq!(
            count_catalog_categories(&entries, DualImprovementCountPolicy::MinorSlotOnly),
            Err(MultiTypeCardError::DuplicateCardId("A060".to_string()))
        );
    }

    #[test]
    fn serde_roundtrip_preserves_summary() {
        let entries = sample_issue_319_entries();
        let summary = count_catalog_categories(&entries, DualImprovementCountPolicy::DualCountBoth)
            .expect("ok");
        let json = serde_json::to_string(&summary).expect("serialize");
        let restored: CategoryCountSummary = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(restored, summary);
    }
}

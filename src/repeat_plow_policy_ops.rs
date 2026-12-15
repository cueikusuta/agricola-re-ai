//! Parameterized action-space matching and repeat-use optional-plow tracking
//! primitives for A091, B090, B091, and E019 (Issue #702).
//!
//! Resolves the review-derived design splits from PR #558 without locking
//! pending source-text confirmations:
//! - Parameterizes whether 3/4-player `Grove` counts as a wood accumulation
//!   space for A091 (`WoodSpacePolicy`).
//! - Parameterizes whether B090 triggers on `Cultivation`, `Farmland`, or both
//!   (`PlowTriggerSpacePolicy`).
//! - Tracks per-player, per-card repeat-use counts, cadence, usage caps, and
//!   optional plow acceptance cleanly.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Action spaces relevant to repeat-use additional-plow cards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum PlowTriggerSpace {
    Forest,
    Copse,
    Grove,
    Farmland,
    Cultivation,
    ClayPit,
    ReedBank,
    Other,
}

/// Parameterized policy for A091 wood-accumulation space matching.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum WoodSpacePolicy {
    /// Matches only `Forest` and `Copse` (2-player baseline).
    ForestAndCopseOnly,
    /// Matches `Forest`, `Copse`, and `Grove` (3/4-player wood accumulation space).
    IncludeGroveWhenEnabled,
}

/// Parameterized policy for B090 trigger space matching pending printed-text check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PlowTriggerSpacePolicy {
    CultivationOnly,
    FarmlandOnly,
    FarmlandAndCultivation,
}

/// Returns whether `space` qualifies as a wood accumulation space under `policy`.
pub fn matches_wood_space(
    space: PlowTriggerSpace,
    policy: WoodSpacePolicy,
    player_count: u8,
) -> bool {
    match space {
        PlowTriggerSpace::Forest | PlowTriggerSpace::Copse => true,
        PlowTriggerSpace::Grove => {
            policy == WoodSpacePolicy::IncludeGroveWhenEnabled && player_count >= 3
        }
        _ => false,
    }
}

/// Returns whether `space` qualifies under `B090`'s parameterized trigger policy.
pub fn matches_plow_trigger_space(space: PlowTriggerSpace, policy: PlowTriggerSpacePolicy) -> bool {
    match policy {
        PlowTriggerSpacePolicy::CultivationOnly => space == PlowTriggerSpace::Cultivation,
        PlowTriggerSpacePolicy::FarmlandOnly => space == PlowTriggerSpace::Farmland,
        PlowTriggerSpacePolicy::FarmlandAndCultivation => {
            matches!(
                space,
                PlowTriggerSpace::Farmland | PlowTriggerSpace::Cultivation
            )
        }
    }
}

/// Configuration for a repeat-use optional-plow card effect.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepeatPlowRule {
    pub card_id: String,
    /// Trigger every `cadence`-th qualifying use (1 = every use, 2 = every 2nd use).
    pub cadence: u8,
    /// Optional lifetime cap on total bonus plows granted (`None` = unlimited).
    pub max_total_plows: Option<u8>,
}

/// Outcome of resolving an eligible optional-plow trigger.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum OptionalPlowOutcome {
    NotTriggeredCadence,
    NotTriggeredCapReached,
    NoLegalFieldCell,
    DeclinedByPlayer,
    PlowedExtraField,
}

/// Per-player, per-card counter state for repeat-use plow effects.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepeatPlowTracker {
    /// `player -> card_id -> qualifying_space_uses`
    qualifying_uses: BTreeMap<u8, BTreeMap<String, u16>>,
    /// `player -> card_id -> plows_actually_taken`
    plows_taken: BTreeMap<u8, BTreeMap<String, u8>>,
}

impl RepeatPlowTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn uses_for(&self, player: u8, card_id: &str) -> u16 {
        self.qualifying_uses
            .get(&player)
            .and_then(|m| m.get(card_id))
            .copied()
            .unwrap_or(0)
    }

    pub fn plows_taken_for(&self, player: u8, card_id: &str) -> u8 {
        self.plows_taken
            .get(&player)
            .and_then(|m| m.get(card_id))
            .copied()
            .unwrap_or(0)
    }

    /// Records a qualifying space use and resolves whether an optional extra
    /// plow is granted, declined, or blocked by cap / board fullness.
    pub fn record_use_and_resolve(
        &mut self,
        player: u8,
        rule: &RepeatPlowRule,
        has_legal_field_cell: bool,
        player_accepts: bool,
    ) -> OptionalPlowOutcome {
        let uses = self
            .qualifying_uses
            .entry(player)
            .or_default()
            .entry(rule.card_id.clone())
            .or_insert(0);
        *uses = uses.saturating_add(1);
        let current_uses = *uses;

        let cadence = u16::from(rule.cadence.max(1));
        if !current_uses.is_multiple_of(cadence) {
            return OptionalPlowOutcome::NotTriggeredCadence;
        }

        let taken = self
            .plows_taken
            .entry(player)
            .or_default()
            .entry(rule.card_id.clone())
            .or_insert(0);
        if let Some(cap) = rule.max_total_plows {
            if *taken >= cap {
                return OptionalPlowOutcome::NotTriggeredCapReached;
            }
        }

        if !has_legal_field_cell {
            return OptionalPlowOutcome::NoLegalFieldCell;
        }
        if !player_accepts {
            return OptionalPlowOutcome::DeclinedByPlayer;
        }

        *taken = taken.saturating_add(1);
        OptionalPlowOutcome::PlowedExtraField
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a091_wood_space_policy_parameterizes_grove_inclusion() {
        assert!(matches_wood_space(
            PlowTriggerSpace::Forest,
            WoodSpacePolicy::ForestAndCopseOnly,
            2
        ));
        assert!(!matches_wood_space(
            PlowTriggerSpace::Grove,
            WoodSpacePolicy::ForestAndCopseOnly,
            4
        ));
        assert!(!matches_wood_space(
            PlowTriggerSpace::Grove,
            WoodSpacePolicy::IncludeGroveWhenEnabled,
            2
        ));
        assert!(matches_wood_space(
            PlowTriggerSpace::Grove,
            WoodSpacePolicy::IncludeGroveWhenEnabled,
            3
        ));
        assert!(matches_wood_space(
            PlowTriggerSpace::Grove,
            WoodSpacePolicy::IncludeGroveWhenEnabled,
            4
        ));
    }

    #[test]
    fn b090_plow_trigger_policy_parameterizes_cultivation_vs_farmland() {
        assert!(matches_plow_trigger_space(
            PlowTriggerSpace::Cultivation,
            PlowTriggerSpacePolicy::CultivationOnly
        ));
        assert!(!matches_plow_trigger_space(
            PlowTriggerSpace::Farmland,
            PlowTriggerSpacePolicy::CultivationOnly
        ));
        assert!(matches_plow_trigger_space(
            PlowTriggerSpace::Farmland,
            PlowTriggerSpacePolicy::FarmlandOnly
        ));
        assert!(matches_plow_trigger_space(
            PlowTriggerSpace::Farmland,
            PlowTriggerSpacePolicy::FarmlandAndCultivation
        ));
        assert!(matches_plow_trigger_space(
            PlowTriggerSpace::Cultivation,
            PlowTriggerSpacePolicy::FarmlandAndCultivation
        ));
    }

    #[test]
    fn repeat_plow_tracker_enforces_cadence_and_usage_cap() {
        let mut tracker = RepeatPlowTracker::new();
        let rule = RepeatPlowRule {
            card_id: "A091".to_string(),
            cadence: 2,
            max_total_plows: Some(2),
        };

        assert_eq!(
            tracker.record_use_and_resolve(0, &rule, true, true),
            OptionalPlowOutcome::NotTriggeredCadence
        );
        assert_eq!(
            tracker.record_use_and_resolve(0, &rule, true, true),
            OptionalPlowOutcome::PlowedExtraField
        );
        assert_eq!(
            tracker.record_use_and_resolve(0, &rule, true, true),
            OptionalPlowOutcome::NotTriggeredCadence
        );
        assert_eq!(
            tracker.record_use_and_resolve(0, &rule, true, true),
            OptionalPlowOutcome::PlowedExtraField
        );
        // 5th use: cadence miss; 6th use: cap reached (2/2 taken).
        assert_eq!(
            tracker.record_use_and_resolve(0, &rule, true, true),
            OptionalPlowOutcome::NotTriggeredCadence
        );
        assert_eq!(
            tracker.record_use_and_resolve(0, &rule, true, true),
            OptionalPlowOutcome::NotTriggeredCapReached
        );
        assert_eq!(tracker.uses_for(0, "A091"), 6);
        assert_eq!(tracker.plows_taken_for(0, "A091"), 2);
    }

    #[test]
    fn optional_plow_resolution_handles_decline_and_full_farm() {
        let mut tracker = RepeatPlowTracker::new();
        let rule = RepeatPlowRule {
            card_id: "B090".to_string(),
            cadence: 1,
            max_total_plows: None,
        };

        assert_eq!(
            tracker.record_use_and_resolve(1, &rule, false, true),
            OptionalPlowOutcome::NoLegalFieldCell
        );
        assert_eq!(
            tracker.record_use_and_resolve(1, &rule, true, false),
            OptionalPlowOutcome::DeclinedByPlayer
        );
        assert_eq!(tracker.plows_taken_for(1, "B090"), 0);

        assert_eq!(
            tracker.record_use_and_resolve(1, &rule, true, true),
            OptionalPlowOutcome::PlowedExtraField
        );
        assert_eq!(tracker.plows_taken_for(1, "B090"), 1);
    }

    #[test]
    fn serde_roundtrip_preserves_repeat_plow_tracker() {
        let mut tracker = RepeatPlowTracker::new();
        let rule = RepeatPlowRule {
            card_id: "E019".to_string(),
            cadence: 1,
            max_total_plows: Some(3),
        };
        tracker.record_use_and_resolve(0, &rule, true, true);
        let json = serde_json::to_string(&tracker).expect("serialize");
        let restored: RepeatPlowTracker = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(restored, tracker);
    }
}

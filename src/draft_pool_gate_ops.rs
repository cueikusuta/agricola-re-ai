//! 4-player 10-7 draft pool readiness gate, player-count eligibility filter,
//! and official-evidence verification contract (Issue #105).
//!
//! Enforces the Issue #105 acceptance rules:
//! - Cards without independent official player-count evidence are never counted
//!   toward the 40+40 minimum draft gate or the 80+80 diversity target.
//! - 2p / 3p / 4p pools filter strictly by printed minimum player count
//!   (`OnePlus` / `ThreePlus` / `FourPlus`).
//! - Duplicate card IDs fail closed during pool verification.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Minimum verified counts per deck for a legal 4-player 10-7 draft.
pub const MIN_FOUR_PLAYER_10_7_GATE: usize = 40;
/// Initial diversity target per deck for 4-player 10-7 play.
pub const DIVERSITY_FOUR_PLAYER_TARGET: usize = 80;

/// Deck category of a draftable card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum DraftDeckKind {
    Occupation,
    MinorImprovement,
}

/// Printed minimum player-count badge (Agricola: Revised Edition 2016).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum PlayerCountBadge {
    /// `1+` (eligible in 1, 2, 3, and 4 player games).
    OnePlus,
    /// `3+` (eligible in 3 and 4 player games).
    ThreePlus,
    /// `4+` (eligible only in 4 player games).
    FourPlus,
}

impl PlayerCountBadge {
    /// Returns whether a card with this badge is legal for `player_count`.
    pub fn is_eligible_for(self, player_count: u8) -> bool {
        match self {
            Self::OnePlus => (1..=4).contains(&player_count),
            Self::ThreePlus => (3..=4).contains(&player_count),
            Self::FourPlus => player_count == 4,
        }
    }
}

/// Independent official verification status of a card's player-count & effect contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum OfficialVerificationStatus {
    /// Independently verified against official Revised Edition sources + tests.
    VerifiedOfficial,
    /// Not yet independently verified; must NEVER count toward 40+40 / 80+80 gates.
    Unverified,
}

/// Single candidate card entry evaluated for 2p/3p/4p draft pool readiness.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DraftPoolCardEntry {
    pub card_id: String,
    pub deck: DraftDeckKind,
    pub player_badge: PlayerCountBadge,
    pub verification: OfficialVerificationStatus,
    pub has_interaction_test: bool,
}

/// Errors produced when validating a draft pool.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DraftPoolGateError {
    InvalidPlayerCount(u8),
    InvalidDealCount(u8),
    DuplicateCardId(String),
}

/// Readiness report for a specific `(player_count, deal_count)` draft format.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DraftPoolReadinessReport {
    pub player_count: u8,
    pub deal_count: u8,
    pub required_per_deck: usize,
    pub verified_occupations: usize,
    pub verified_minors: usize,
    pub unverified_occupations: usize,
    pub unverified_minors: usize,
    pub verified_with_interaction_tests: usize,
    pub min_gate_satisfied: bool,
    pub diversity_target_satisfied: bool,
}

/// Filters `entries` to cards that are both `VerifiedOfficial` and legal for
/// `player_count`, rejecting duplicate card IDs.
pub fn filter_verified_eligible_pool<'a>(
    entries: &'a [DraftPoolCardEntry],
    player_count: u8,
) -> Result<Vec<&'a DraftPoolCardEntry>, DraftPoolGateError> {
    if !(2..=4).contains(&player_count) {
        return Err(DraftPoolGateError::InvalidPlayerCount(player_count));
    }
    let mut seen = BTreeSet::new();
    let mut eligible = Vec::new();
    for entry in entries {
        if !seen.insert(entry.card_id.as_str()) {
            return Err(DraftPoolGateError::DuplicateCardId(entry.card_id.clone()));
        }
        if entry.verification == OfficialVerificationStatus::VerifiedOfficial
            && entry.player_badge.is_eligible_for(player_count)
        {
            eligible.push(entry);
        }
    }
    Ok(eligible)
}

/// Evaluates draft pool readiness for `(player_count, deal_count)` (e.g. `(4, 10)`
/// for 4-player 10-7 drafting).
///
/// Unverified cards are tracked separately and NEVER credited toward
/// `min_gate_satisfied` or `diversity_target_satisfied`.
pub fn evaluate_draft_pool_readiness(
    entries: &[DraftPoolCardEntry],
    player_count: u8,
    deal_count: u8,
) -> Result<DraftPoolReadinessReport, DraftPoolGateError> {
    if !(2..=4).contains(&player_count) {
        return Err(DraftPoolGateError::InvalidPlayerCount(player_count));
    }
    if deal_count == 0 {
        return Err(DraftPoolGateError::InvalidDealCount(deal_count));
    }
    let mut seen = BTreeSet::new();
    let mut verified_occupations = 0usize;
    let mut verified_minors = 0usize;
    let mut unverified_occupations = 0usize;
    let mut unverified_minors = 0usize;
    let mut verified_with_interaction_tests = 0usize;

    for entry in entries {
        if !seen.insert(entry.card_id.as_str()) {
            return Err(DraftPoolGateError::DuplicateCardId(entry.card_id.clone()));
        }
        if !entry.player_badge.is_eligible_for(player_count) {
            continue;
        }
        match (entry.verification, entry.deck) {
            (OfficialVerificationStatus::VerifiedOfficial, DraftDeckKind::Occupation) => {
                verified_occupations += 1;
                if entry.has_interaction_test {
                    verified_with_interaction_tests += 1;
                }
            }
            (OfficialVerificationStatus::VerifiedOfficial, DraftDeckKind::MinorImprovement) => {
                verified_minors += 1;
                if entry.has_interaction_test {
                    verified_with_interaction_tests += 1;
                }
            }
            (OfficialVerificationStatus::Unverified, DraftDeckKind::Occupation) => {
                unverified_occupations += 1;
            }
            (OfficialVerificationStatus::Unverified, DraftDeckKind::MinorImprovement) => {
                unverified_minors += 1;
            }
        }
    }

    let required_per_deck = usize::from(player_count) * usize::from(deal_count);
    let min_gate_satisfied =
        verified_occupations >= required_per_deck && verified_minors >= required_per_deck;
    let diversity_target_satisfied = verified_occupations >= DIVERSITY_FOUR_PLAYER_TARGET
        && verified_minors >= DIVERSITY_FOUR_PLAYER_TARGET;

    Ok(DraftPoolReadinessReport {
        player_count,
        deal_count,
        required_per_deck,
        verified_occupations,
        verified_minors,
        unverified_occupations,
        unverified_minors,
        verified_with_interaction_tests,
        min_gate_satisfied,
        diversity_target_satisfied,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_entry(
        id: &str,
        deck: DraftDeckKind,
        badge: PlayerCountBadge,
        verified: bool,
    ) -> DraftPoolCardEntry {
        DraftPoolCardEntry {
            card_id: id.to_string(),
            deck,
            player_badge: badge,
            verification: if verified {
                OfficialVerificationStatus::VerifiedOfficial
            } else {
                OfficialVerificationStatus::Unverified
            },
            has_interaction_test: verified,
        }
    }

    #[test]
    fn player_count_badge_filters_2p_3p_and_4p_strictly() {
        let entries = vec![
            make_entry(
                "A001",
                DraftDeckKind::MinorImprovement,
                PlayerCountBadge::OnePlus,
                true,
            ),
            make_entry(
                "A100",
                DraftDeckKind::Occupation,
                PlayerCountBadge::ThreePlus,
                true,
            ),
            make_entry(
                "A140",
                DraftDeckKind::Occupation,
                PlayerCountBadge::FourPlus,
                true,
            ),
        ];

        let p2 = filter_verified_eligible_pool(&entries, 2).expect("2p");
        assert_eq!(p2.len(), 1);
        assert_eq!(p2[0].card_id, "A001");

        let p3 = filter_verified_eligible_pool(&entries, 3).expect("3p");
        assert_eq!(p3.len(), 2);

        let p4 = filter_verified_eligible_pool(&entries, 4).expect("4p");
        assert_eq!(p4.len(), 3);
    }

    #[test]
    fn unverified_cards_never_satisfy_40_40_or_80_80_gates() {
        let mut entries = Vec::new();
        for i in 0..50 {
            entries.push(make_entry(
                &format!("OCC_UNV_{i}"),
                DraftDeckKind::Occupation,
                PlayerCountBadge::OnePlus,
                false,
            ));
            entries.push(make_entry(
                &format!("MIN_UNV_{i}"),
                DraftDeckKind::MinorImprovement,
                PlayerCountBadge::OnePlus,
                false,
            ));
        }

        let report = evaluate_draft_pool_readiness(&entries, 4, 10).expect("report");
        assert_eq!(report.required_per_deck, MIN_FOUR_PLAYER_10_7_GATE);
        assert_eq!(report.verified_occupations, 0);
        assert_eq!(report.verified_minors, 0);
        assert_eq!(report.unverified_occupations, 50);
        assert_eq!(report.unverified_minors, 50);
        assert!(!report.min_gate_satisfied);
        assert!(!report.diversity_target_satisfied);
    }

    #[test]
    fn verified_40_40_satisfies_min_gate_and_80_80_satisfies_diversity_target() {
        let mut entries = Vec::new();
        for i in 0..40 {
            entries.push(make_entry(
                &format!("OCC_{i}"),
                DraftDeckKind::Occupation,
                PlayerCountBadge::OnePlus,
                true,
            ));
            entries.push(make_entry(
                &format!("MIN_{i}"),
                DraftDeckKind::MinorImprovement,
                PlayerCountBadge::OnePlus,
                true,
            ));
        }
        let r40 = evaluate_draft_pool_readiness(&entries, 4, 10).expect("40+40");
        assert!(r40.min_gate_satisfied);
        assert!(!r40.diversity_target_satisfied);
        assert_eq!(r40.verified_with_interaction_tests, 80);

        for i in 40..80 {
            entries.push(make_entry(
                &format!("OCC_{i}"),
                DraftDeckKind::Occupation,
                PlayerCountBadge::FourPlus,
                true,
            ));
            entries.push(make_entry(
                &format!("MIN_{i}"),
                DraftDeckKind::MinorImprovement,
                PlayerCountBadge::ThreePlus,
                true,
            ));
        }
        let r80 = evaluate_draft_pool_readiness(&entries, 4, 10).expect("80+80");
        assert!(r80.min_gate_satisfied);
        assert!(r80.diversity_target_satisfied);
    }

    #[test]
    fn duplicate_card_ids_fail_closed() {
        let entries = vec![
            make_entry(
                "A001",
                DraftDeckKind::MinorImprovement,
                PlayerCountBadge::OnePlus,
                true,
            ),
            make_entry(
                "A001",
                DraftDeckKind::MinorImprovement,
                PlayerCountBadge::OnePlus,
                true,
            ),
        ];
        assert_eq!(
            evaluate_draft_pool_readiness(&entries, 4, 10),
            Err(DraftPoolGateError::DuplicateCardId("A001".to_string()))
        );
    }

    #[test]
    fn serde_roundtrip_preserves_readiness_report() {
        let entries = vec![make_entry(
            "A001",
            DraftDeckKind::MinorImprovement,
            PlayerCountBadge::OnePlus,
            true,
        )];
        let report = evaluate_draft_pool_readiness(&entries, 4, 10).expect("ok");
        let json = serde_json::to_string(&report).expect("serialize");
        let restored: DraftPoolReadinessReport = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(restored, report);
    }
}

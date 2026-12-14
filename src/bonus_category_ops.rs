//! Score-category separation (`"bonus_points"` vs `"cards"`) and monotonic
//! upper-bound tamper validation primitives for `Player::bonus_points`
//! integration covering E098 / E101 and existing bonus-point cards (Issue #692).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Target scoring breakdown category on the final scoreboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ScoreBonusCategory {
    /// Credited to `Player::bonus_points` -> `"bonus_points"` scoreboard row
    /// (e.g. B132, B134, E098, E099, E100, E101).
    BonusPointsRow,
    /// Credited to `animal_acquisition_bonus_points` / printed card VP -> `"cards"` row
    /// (e.g. A153, B154).
    CardsRow,
}

/// Errors produced when validating monotonic bonus-point transitions or caps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BonusCategoryError {
    NegativeGrant {
        card_id: String,
        delta: i32,
    },
    NonMonotonicTransition {
        player: u8,
        before: i32,
        after: i32,
    },
    CapExceeded {
        player: u8,
        total: i32,
        max_cap: i32,
    },
    CategoryConflict {
        card_id: String,
        existing: ScoreBonusCategory,
        attempted: ScoreBonusCategory,
    },
}

/// Single-player scoreboard breakdown separating `"bonus_points"` and `"cards"`
/// so no card's points can be counted in both rows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BonusCategoryTotals {
    pub bonus_points_row: i32,
    pub cards_row: i32,
}

impl BonusCategoryTotals {
    pub fn combined_total(self) -> i32 {
        self.bonus_points_row.saturating_add(self.cards_row)
    }
}

/// Monotonic, cap-enforced tracker binding each card ID to a single scoreboard row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonotonicBonusCategoryTracker {
    pub max_bonus_points_cap: i32,
    card_categories: BTreeMap<String, ScoreBonusCategory>,
    per_player: BTreeMap<u8, BonusCategoryTotals>,
}

impl MonotonicBonusCategoryTracker {
    pub fn new(max_bonus_points_cap: i32) -> Self {
        Self {
            max_bonus_points_cap,
            card_categories: BTreeMap::new(),
            per_player: BTreeMap::new(),
        }
    }

    /// Registers a card's authoritative scoreboard row; conflicting registrations fail closed.
    pub fn bind_card_category(
        &mut self,
        card_id: impl Into<String>,
        category: ScoreBonusCategory,
    ) -> Result<(), BonusCategoryError> {
        let id = card_id.into();
        if let Some(&existing) = self.card_categories.get(&id) {
            if existing != category {
                return Err(BonusCategoryError::CategoryConflict {
                    card_id: id,
                    existing,
                    attempted: category,
                });
            }
            return Ok(());
        }
        self.card_categories.insert(id, category);
        Ok(())
    }

    /// Applies a non-negative bonus delta to `player`, checking category consistency
    /// and enforcing the upper-bound tamper cap on `BonusPointsRow`.
    pub fn record_grant(
        &mut self,
        player: u8,
        card_id: impl Into<String>,
        category: ScoreBonusCategory,
        delta: i32,
    ) -> Result<BonusCategoryTotals, BonusCategoryError> {
        let card_id = card_id.into();
        if delta < 0 {
            return Err(BonusCategoryError::NegativeGrant { card_id, delta });
        }
        self.bind_card_category(card_id, category)?;

        let entry = self.per_player.entry(player).or_default();
        match category {
            ScoreBonusCategory::BonusPointsRow => {
                let next = entry.bonus_points_row.saturating_add(delta);
                if next > self.max_bonus_points_cap {
                    return Err(BonusCategoryError::CapExceeded {
                        player,
                        total: next,
                        max_cap: self.max_bonus_points_cap,
                    });
                }
                entry.bonus_points_row = next;
            }
            ScoreBonusCategory::CardsRow => {
                entry.cards_row = entry.cards_row.saturating_add(delta);
            }
        }
        Ok(*entry)
    }

    pub fn totals_for(&self, player: u8) -> BonusCategoryTotals {
        self.per_player.get(&player).copied().unwrap_or_default()
    }
}

/// Validates a state transition of `Player::bonus_points` against monotonicity
/// and upper-bound invariants (mirrors `validation.rs` tamper checks).
pub fn validate_monotonic_bonus_transition(
    player: u8,
    before: i32,
    after: i32,
    max_cap: i32,
) -> Result<(), BonusCategoryError> {
    if after < before {
        return Err(BonusCategoryError::NonMonotonicTransition {
            player,
            before,
            after,
        });
    }
    if after > max_cap {
        return Err(BonusCategoryError::CapExceeded {
            player,
            total: after,
            max_cap,
        });
    }
    Ok(())
}

/// Evaluates whether a start-round sole-strictly-fewest condition holds
/// (e.g. comparing a player's count against all opponents' counts).
pub fn is_strictly_fewest_among_players(my_count: u32, opponent_counts: &[u32]) -> bool {
    !opponent_counts.is_empty() && opponent_counts.iter().all(|&opp| my_count < opp)
}

/// Evaluates whether a start-round tied-or-most condition holds against opponents.
pub fn is_at_least_max_among_players(my_count: u32, opponent_counts: &[u32]) -> bool {
    !opponent_counts.is_empty() && opponent_counts.iter().all(|&opp| my_count >= opp)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separates_bonus_points_row_from_cards_row_without_double_counting() {
        let mut tracker = MonotonicBonusCategoryTracker::new(50);
        tracker
            .record_grant(0, "E098", ScoreBonusCategory::BonusPointsRow, 1)
            .expect("E098 -> bonus_points");
        tracker
            .record_grant(0, "E101", ScoreBonusCategory::BonusPointsRow, 1)
            .expect("E101 -> bonus_points");
        tracker
            .record_grant(0, "A153", ScoreBonusCategory::CardsRow, 2)
            .expect("A153 -> cards");

        let t = tracker.totals_for(0);
        assert_eq!(t.bonus_points_row, 2);
        assert_eq!(t.cards_row, 2);
        assert_eq!(t.combined_total(), 4);

        // Conflicting category binding for E098 fails closed.
        let err = tracker.record_grant(0, "E098", ScoreBonusCategory::CardsRow, 1);
        assert_eq!(
            err,
            Err(BonusCategoryError::CategoryConflict {
                card_id: "E098".to_string(),
                existing: ScoreBonusCategory::BonusPointsRow,
                attempted: ScoreBonusCategory::CardsRow,
            })
        );
    }

    #[test]
    fn enforces_monotonicity_and_upper_bound_tamper_cap() {
        validate_monotonic_bonus_transition(0, 0, 2, 30).expect("valid increase");
        assert_eq!(
            validate_monotonic_bonus_transition(0, 3, 2, 30),
            Err(BonusCategoryError::NonMonotonicTransition {
                player: 0,
                before: 3,
                after: 2,
            })
        );
        assert_eq!(
            validate_monotonic_bonus_transition(0, 25, 35, 30),
            Err(BonusCategoryError::CapExceeded {
                player: 0,
                total: 35,
                max_cap: 30,
            })
        );

        let mut tracker = MonotonicBonusCategoryTracker::new(5);
        assert_eq!(
            tracker.record_grant(1, "E098", ScoreBonusCategory::BonusPointsRow, -1),
            Err(BonusCategoryError::NegativeGrant {
                card_id: "E098".to_string(),
                delta: -1,
            })
        );
        tracker
            .record_grant(1, "E098", ScoreBonusCategory::BonusPointsRow, 5)
            .expect("at cap ok");
        assert_eq!(
            tracker.record_grant(1, "E098", ScoreBonusCategory::BonusPointsRow, 1),
            Err(BonusCategoryError::CapExceeded {
                player: 1,
                total: 6,
                max_cap: 5,
            })
        );
    }

    #[test]
    fn player_comparison_helpers_handle_ties_and_strict_bounds() {
        assert!(is_strictly_fewest_among_players(1, &[2, 3, 4]));
        assert!(!is_strictly_fewest_among_players(2, &[2, 3, 4]));
        assert!(is_at_least_max_among_players(4, &[2, 4, 3]));
        assert!(!is_at_least_max_among_players(3, &[2, 4, 3]));
    }

    #[test]
    fn serde_roundtrip_preserves_tracker() {
        let mut tracker = MonotonicBonusCategoryTracker::new(40);
        tracker
            .record_grant(0, "E098", ScoreBonusCategory::BonusPointsRow, 2)
            .expect("ok");
        let json = serde_json::to_string(&tracker).expect("serialize");
        let restored: MonotonicBonusCategoryTracker =
            serde_json::from_str(&json).expect("deserialize");
        assert_eq!(restored, tracker);
    }
}

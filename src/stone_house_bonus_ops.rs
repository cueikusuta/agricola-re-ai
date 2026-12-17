//! #640: Exclusive `stone_house_bonus` arbitration foundation for `C030`
//! (Half-Timbered House) and `D034` (Luxurious Hostel).
//!
//! Both cards state that a player may score bonus points for a stone house
//! from at most one card. Rather than locking Q-8 (auto-max vs owner-selected)
//! prematurely or using play-order-first (which wrongly lets a 0-point D034
//! consume the exclusive slot and erase C030's points), this module provides:
//! - Pure per-card scoring evaluators (`score_c030_half_timbered_house`,
//!   `score_d034_luxurious_hostel`),
//! - Explicit arbitration policy (`StoneHouseBonusPolicy::{MaxScore, OwnerSelected}`),
//! - Deterministic tie-breaking and fail-closed validation on invalid owner
//!   selections.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Member cards belonging to the exclusive `stone_house_bonus` scoring group.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum StoneHouseBonusCard {
    /// C030 Half-Timbered House: 1 bonus point per stone room.
    C030HalfTimberedHouse,
    /// D034 Luxurious Hostel: 4 bonus points if stone rooms > family members.
    D034LuxuriousHostel,
}

impl StoneHouseBonusCard {
    pub fn card_id(self) -> &'static str {
        match self {
            Self::C030HalfTimberedHouse => "C030",
            Self::D034LuxuriousHostel => "D034",
        }
    }
}

/// Snapshot of a player's stone-house state at end-of-game scoring.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoneHouseScoringContext {
    pub is_stone_house: bool,
    pub room_count: u32,
    pub family_members: u32,
}

/// Arbitration policy when a player owns multiple `stone_house_bonus` cards
/// (supports both Q-8 options cleanly).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StoneHouseBonusPolicy {
    /// Automatically selects the card yielding the highest bonus points
    /// (never lets a 0-point card consume the slot over a positive-scoring card).
    MaxScore,
    /// Applies the card explicitly chosen by the owner (validated against owned cards).
    OwnerSelected(StoneHouseBonusCard),
}

/// Result of exclusive `stone_house_bonus` arbitration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoneHouseBonusResolution {
    pub applied_card: Option<StoneHouseBonusCard>,
    pub bonus_points: i32,
}

/// Errors returned when resolving an explicit owner selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoneHouseBonusError {
    SelectedCardNotOwned(StoneHouseBonusCard),
}

impl fmt::Display for StoneHouseBonusError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SelectedCardNotOwned(card) => {
                write!(
                    f,
                    "selected stone_house_bonus card {} is not owned by player",
                    card.card_id()
                )
            }
        }
    }
}

impl std::error::Error for StoneHouseBonusError {}

/// Scores `C030` (Half-Timbered House): 1 bonus point per stone room if the
/// player has a stone house; 0 otherwise.
pub fn score_c030_half_timbered_house(ctx: StoneHouseScoringContext) -> i32 {
    if ctx.is_stone_house {
        ctx.room_count as i32
    } else {
        0
    }
}

/// Scores `D034` (Luxurious Hostel): 4 bonus points if the player has a stone
/// house with strictly more stone rooms than family members; 0 otherwise.
pub fn score_d034_luxurious_hostel(ctx: StoneHouseScoringContext) -> i32 {
    if ctx.is_stone_house && ctx.room_count > ctx.family_members {
        4
    } else {
        0
    }
}

/// Evaluates a single `StoneHouseBonusCard` under `ctx`.
pub fn evaluate_stone_house_bonus_card(
    card: StoneHouseBonusCard,
    ctx: StoneHouseScoringContext,
) -> i32 {
    match card {
        StoneHouseBonusCard::C030HalfTimberedHouse => score_c030_half_timbered_house(ctx),
        StoneHouseBonusCard::D034LuxuriousHostel => score_d034_luxurious_hostel(ctx),
    }
}

/// Resolves exclusive `stone_house_bonus` scoring across all `owned_cards`
/// under `policy`, guaranteeing at most one card scores.
pub fn resolve_stone_house_bonus(
    owned_cards: &[StoneHouseBonusCard],
    ctx: StoneHouseScoringContext,
    policy: StoneHouseBonusPolicy,
) -> Result<StoneHouseBonusResolution, StoneHouseBonusError> {
    if owned_cards.is_empty() {
        return Ok(StoneHouseBonusResolution {
            applied_card: None,
            bonus_points: 0,
        });
    }

    match policy {
        StoneHouseBonusPolicy::OwnerSelected(chosen) => {
            if !owned_cards.contains(&chosen) {
                return Err(StoneHouseBonusError::SelectedCardNotOwned(chosen));
            }
            let pts = evaluate_stone_house_bonus_card(chosen, ctx);
            Ok(StoneHouseBonusResolution {
                applied_card: Some(chosen),
                bonus_points: pts,
            })
        }
        StoneHouseBonusPolicy::MaxScore => {
            let mut best_card: Option<StoneHouseBonusCard> = None;
            let mut best_pts = 0i32;

            for &card in owned_cards {
                let pts = evaluate_stone_house_bonus_card(card, ctx);
                let better = match best_card {
                    None => pts > 0,
                    Some(prev) => pts > best_pts || (pts == best_pts && pts > 0 && card < prev),
                };
                if better {
                    best_card = Some(card);
                    best_pts = pts;
                }
            }

            Ok(StoneHouseBonusResolution {
                applied_card: best_card,
                bonus_points: best_pts,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn max_score_avoids_play_order_bug_from_issue_640_examples() {
        let owned = [
            StoneHouseBonusCard::D034LuxuriousHostel,
            StoneHouseBonusCard::C030HalfTimberedHouse,
        ];

        // Example 1 from #640: stone house, 5 rooms, 2 family -> D034=4, C030=5 -> picks C030 (5)
        let ctx1 = StoneHouseScoringContext {
            is_stone_house: true,
            room_count: 5,
            family_members: 2,
        };
        let res1 = resolve_stone_house_bonus(&owned, ctx1, StoneHouseBonusPolicy::MaxScore)
            .expect("resolve 1");
        assert_eq!(
            res1.applied_card,
            Some(StoneHouseBonusCard::C030HalfTimberedHouse)
        );
        assert_eq!(res1.bonus_points, 5);

        // Example 2 from #640: stone house, 3 rooms, 3 family -> D034=0, C030=3 -> picks C030 (3)
        let ctx2 = StoneHouseScoringContext {
            is_stone_house: true,
            room_count: 3,
            family_members: 3,
        };
        let res2 = resolve_stone_house_bonus(&owned, ctx2, StoneHouseBonusPolicy::MaxScore)
            .expect("resolve 2");
        assert_eq!(
            res2.applied_card,
            Some(StoneHouseBonusCard::C030HalfTimberedHouse)
        );
        assert_eq!(res2.bonus_points, 3);

        // 3 rooms, 2 family -> D034=4, C030=3 -> picks D034 (4)
        let ctx3 = StoneHouseScoringContext {
            is_stone_house: true,
            room_count: 3,
            family_members: 2,
        };
        let res3 = resolve_stone_house_bonus(&owned, ctx3, StoneHouseBonusPolicy::MaxScore)
            .expect("resolve 3");
        assert_eq!(
            res3.applied_card,
            Some(StoneHouseBonusCard::D034LuxuriousHostel)
        );
        assert_eq!(res3.bonus_points, 4);
    }

    #[test]
    fn non_stone_house_scores_zero_and_owner_selected_validates_ownership() {
        let owned = [StoneHouseBonusCard::C030HalfTimberedHouse];
        let clay_ctx = StoneHouseScoringContext {
            is_stone_house: false,
            room_count: 5,
            family_members: 2,
        };
        let res = resolve_stone_house_bonus(&owned, clay_ctx, StoneHouseBonusPolicy::MaxScore)
            .expect("clay house");
        assert_eq!(res.applied_card, None);
        assert_eq!(res.bonus_points, 0);

        let err = resolve_stone_house_bonus(
            &owned,
            StoneHouseScoringContext {
                is_stone_house: true,
                room_count: 4,
                family_members: 2,
            },
            StoneHouseBonusPolicy::OwnerSelected(StoneHouseBonusCard::D034LuxuriousHostel),
        )
        .unwrap_err();
        assert_eq!(
            err,
            StoneHouseBonusError::SelectedCardNotOwned(StoneHouseBonusCard::D034LuxuriousHostel)
        );
    }
}

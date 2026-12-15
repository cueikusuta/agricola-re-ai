//! Post-audit policy parameterization and arrival-resolution primitives for
//! future-round space reservations covering the 7 audited cards (A089, B014,
//! B018, B093, B096, D091, E028) from Issue #635.
//!
//! Resolves the P2 audit gap on A089 without prematurely locking an undecided
//! ruling by parameterizing `OffsetPlacementPolicy` (`AllInRange`,
//! `ChooseSubset`, `ChooseOnlyWhenSupplyShort`), and codifies conditional
//! arrival / discard behavior (such as B014 on round 12).

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Maximum playable round in Agricola: Revised Edition.
pub const MAX_GAME_ROUND: u8 = 14;

/// Policy governing how multi-offset future-round placements (e.g. A089 `+3/+6/+9`)
/// select target rounds when played.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum OffsetPlacementPolicy {
    /// Automatically place on every valid round `current + offset <= 14` (up to supply).
    AllInRange,
    /// Player may freely choose any subset of the valid future rounds (up to supply).
    ChooseSubset,
    /// Automatically place on all valid rounds when supply is sufficient; require
    /// an explicit subset choice only when `available_supply < valid_rounds.len()`.
    ChooseOnlyWhenSupplyShort,
}

/// Target round specification for a future-round reservation card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReservationTargetSpec {
    /// Fixed absolute round (e.g. B014 Falconry Tower -> round 12).
    FixedRound(u8),
    /// Relative offsets from play round (e.g. A089 -> `[3, 6, 9]`).
    RelativeOffsets(Vec<u8>),
    /// One placement per building resource owned (e.g. B018 offset
    /// `"per_building_resource"`; the concrete round count depends on game
    /// state and is not a fixed offset list).
    PerBuildingResource,
    /// The next `count` odd-numbered rounds (e.g. B096 `"next_2_odd"`).
    NextNOddRounds(u8),
    /// Consecutive next `count` rounds (`current + 1 ..= current + count`).
    NextConsecutiveRounds(u8),
}

/// Condition checked when a reserved future-round item arrives at round start.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ArrivalCondition {
    Always,
    RequiresStoneHouse,
    RequiresAvailableFarmSpace,
}

/// Resolution rule when a reserved item's round arrives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FutureRoundArrivalRule {
    UnconditionalGrant,
    ConditionalElseDiscard(ArrivalCondition),
    OptionalAcceptOrDecline(ArrivalCondition),
}

/// Outcome of resolving a single arriving future-round reservation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ArrivalOutcome {
    Granted,
    DeclinedByPlayer,
    DiscardedConditionUnmet,
}

/// Errors produced when validating offset placements or reservation targets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FutureRoundPolicyError {
    InvalidCurrentRound(u8),
    MissingRequiredSelection {
        valid_rounds: Vec<u8>,
        max_selectable: usize,
    },
    UnexpectedSelectionForAutomaticPolicy,
    DuplicateChosenRound(u8),
    InvalidChosenRound {
        chosen: u8,
        valid_rounds: Vec<u8>,
    },
    SelectionExceedsSupply {
        chosen_count: usize,
        available_supply: usize,
    },
    SupplyShortageMismatch {
        chosen_count: usize,
        expected_count: usize,
    },
}

/// Computes sorted, deduplicated valid future rounds `<= 14` from `current_round`
/// and `offsets`.
pub fn valid_offset_rounds(
    current_round: u8,
    offsets: &[u8],
) -> Result<Vec<u8>, FutureRoundPolicyError> {
    if current_round == 0 || current_round > MAX_GAME_ROUND {
        return Err(FutureRoundPolicyError::InvalidCurrentRound(current_round));
    }
    let mut set = BTreeSet::new();
    for &off in offsets {
        if off == 0 {
            continue;
        }
        let target = current_round.saturating_add(off);
        if target <= MAX_GAME_ROUND {
            set.insert(target);
        }
    }
    Ok(set.into_iter().collect())
}

/// Resolves which future rounds receive a placed marker/piece under `policy`.
pub fn resolve_offset_placements(
    current_round: u8,
    offsets: &[u8],
    available_supply: usize,
    policy: OffsetPlacementPolicy,
    chosen_rounds: Option<&[u8]>,
) -> Result<Vec<u8>, FutureRoundPolicyError> {
    let valid = valid_offset_rounds(current_round, offsets)?;
    if valid.is_empty() || available_supply == 0 {
        return Ok(Vec::new());
    }

    match policy {
        OffsetPlacementPolicy::AllInRange => {
            if chosen_rounds.is_some() {
                return Err(FutureRoundPolicyError::UnexpectedSelectionForAutomaticPolicy);
            }
            Ok(valid.into_iter().take(available_supply).collect())
        }
        OffsetPlacementPolicy::ChooseSubset => {
            let chosen =
                chosen_rounds.ok_or_else(|| FutureRoundPolicyError::MissingRequiredSelection {
                    valid_rounds: valid.clone(),
                    max_selectable: available_supply.min(valid.len()),
                })?;
            validate_chosen_subset(&valid, chosen, available_supply)
        }
        OffsetPlacementPolicy::ChooseOnlyWhenSupplyShort => {
            if available_supply >= valid.len() {
                if chosen_rounds.is_some() {
                    return Err(FutureRoundPolicyError::UnexpectedSelectionForAutomaticPolicy);
                }
                Ok(valid)
            } else {
                let chosen = chosen_rounds.ok_or_else(|| {
                    FutureRoundPolicyError::MissingRequiredSelection {
                        valid_rounds: valid.clone(),
                        max_selectable: available_supply,
                    }
                })?;
                let validated = validate_chosen_subset(&valid, chosen, available_supply)?;
                if validated.len() != available_supply {
                    return Err(FutureRoundPolicyError::SupplyShortageMismatch {
                        chosen_count: validated.len(),
                        expected_count: available_supply,
                    });
                }
                Ok(validated)
            }
        }
    }
}

fn validate_chosen_subset(
    valid: &[u8],
    chosen: &[u8],
    available_supply: usize,
) -> Result<Vec<u8>, FutureRoundPolicyError> {
    if chosen.len() > available_supply {
        return Err(FutureRoundPolicyError::SelectionExceedsSupply {
            chosen_count: chosen.len(),
            available_supply,
        });
    }
    let mut seen = BTreeSet::new();
    for &r in chosen {
        if !seen.insert(r) {
            return Err(FutureRoundPolicyError::DuplicateChosenRound(r));
        }
        if !valid.contains(&r) {
            return Err(FutureRoundPolicyError::InvalidChosenRound {
                chosen: r,
                valid_rounds: valid.to_vec(),
            });
        }
    }
    Ok(seen.into_iter().collect())
}

/// Evaluates an arriving future-round reservation against its arrival rule.
pub fn resolve_arrival(
    rule: FutureRoundArrivalRule,
    condition_met: bool,
    player_accepts: bool,
) -> ArrivalOutcome {
    match rule {
        FutureRoundArrivalRule::UnconditionalGrant => ArrivalOutcome::Granted,
        FutureRoundArrivalRule::ConditionalElseDiscard(_) => {
            if condition_met {
                ArrivalOutcome::Granted
            } else {
                ArrivalOutcome::DiscardedConditionUnmet
            }
        }
        FutureRoundArrivalRule::OptionalAcceptOrDecline(_) => {
            if !condition_met {
                ArrivalOutcome::DiscardedConditionUnmet
            } else if player_accepts {
                ArrivalOutcome::Granted
            } else {
                ArrivalOutcome::DeclinedByPlayer
            }
        }
    }
}

/// Audit descriptor for each of the 7 future-round cards tracked in Issue #635.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditedFutureRoundCard {
    pub card_id: String,
    pub target_spec: ReservationTargetSpec,
    pub arrival_rule: FutureRoundArrivalRule,
    pub requires_policy_parameter: bool,
}

/// Returns the canonical 7-card audit matrix from Issue #635
/// (A089, B014, B018, B093, B096, D091, E028).
pub fn audited_seven_card_matrix() -> Vec<AuditedFutureRoundCard> {
    vec![
        AuditedFutureRoundCard {
            card_id: "A089".to_string(),
            target_spec: ReservationTargetSpec::RelativeOffsets(vec![3, 6, 9]),
            arrival_rule: FutureRoundArrivalRule::OptionalAcceptOrDecline(
                ArrivalCondition::RequiresAvailableFarmSpace,
            ),
            requires_policy_parameter: true,
        },
        AuditedFutureRoundCard {
            card_id: "B014".to_string(),
            target_spec: ReservationTargetSpec::FixedRound(12),
            arrival_rule: FutureRoundArrivalRule::ConditionalElseDiscard(
                ArrivalCondition::RequiresStoneHouse,
            ),
            requires_policy_parameter: false,
        },
        AuditedFutureRoundCard {
            card_id: "B018".to_string(),
            target_spec: ReservationTargetSpec::PerBuildingResource,
            arrival_rule: FutureRoundArrivalRule::OptionalAcceptOrDecline(
                ArrivalCondition::RequiresAvailableFarmSpace,
            ),
            requires_policy_parameter: false,
        },
        AuditedFutureRoundCard {
            card_id: "B093".to_string(),
            target_spec: ReservationTargetSpec::RelativeOffsets(vec![2, 3, 4]),
            arrival_rule: FutureRoundArrivalRule::UnconditionalGrant,
            requires_policy_parameter: false,
        },
        AuditedFutureRoundCard {
            card_id: "B096".to_string(),
            target_spec: ReservationTargetSpec::NextNOddRounds(2),
            arrival_rule: FutureRoundArrivalRule::UnconditionalGrant,
            requires_policy_parameter: false,
        },
        AuditedFutureRoundCard {
            card_id: "D091".to_string(),
            target_spec: ReservationTargetSpec::RelativeOffsets(vec![4, 7, 10]),
            arrival_rule: FutureRoundArrivalRule::OptionalAcceptOrDecline(
                ArrivalCondition::RequiresAvailableFarmSpace,
            ),
            requires_policy_parameter: false,
        },
        AuditedFutureRoundCard {
            card_id: "E028".to_string(),
            target_spec: ReservationTargetSpec::RelativeOffsets(vec![3]),
            arrival_rule: FutureRoundArrivalRule::UnconditionalGrant,
            requires_policy_parameter: false,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a089_all_offsets_policy_clamps_to_round_14_and_supply() {
        // Round 4 + [3, 6, 9] => [7, 10, 13]
        let r =
            resolve_offset_placements(4, &[3, 6, 9], 4, OffsetPlacementPolicy::AllInRange, None)
                .expect("all in range");
        assert_eq!(r, vec![7, 10, 13]);

        // Round 7 + [3, 6, 9] => [10, 13] (16 clamped out)
        let clamped =
            resolve_offset_placements(7, &[3, 6, 9], 4, OffsetPlacementPolicy::AllInRange, None)
                .expect("clamped");
        assert_eq!(clamped, vec![10, 13]);

        // Supply cap 2 truncates deterministically to earliest 2 rounds.
        let capped =
            resolve_offset_placements(4, &[3, 6, 9], 2, OffsetPlacementPolicy::AllInRange, None)
                .expect("capped");
        assert_eq!(capped, vec![7, 10]);
    }

    #[test]
    fn a089_choose_subset_and_supply_bounded_policies_enforce_constraints() {
        // ChooseSubset allows choosing a valid subset.
        let subset = resolve_offset_placements(
            4,
            &[3, 6, 9],
            3,
            OffsetPlacementPolicy::ChooseSubset,
            Some(&[13, 7]),
        )
        .expect("subset valid");
        assert_eq!(subset, vec![7, 13]);

        // Invalid round rejected.
        let bad = resolve_offset_placements(
            4,
            &[3, 6, 9],
            3,
            OffsetPlacementPolicy::ChooseSubset,
            Some(&[8]),
        );
        assert!(matches!(
            bad,
            Err(FutureRoundPolicyError::InvalidChosenRound { chosen: 8, .. })
        ));

        // ChooseOnlyWhenSupplyShort auto-places when supply >= valid.len(),
        // and requires exact supply-sized choice when supply < valid.len().
        let auto = resolve_offset_placements(
            4,
            &[3, 6, 9],
            3,
            OffsetPlacementPolicy::ChooseOnlyWhenSupplyShort,
            None,
        )
        .expect("auto when sufficient supply");
        assert_eq!(auto, vec![7, 10, 13]);

        let short_missing = resolve_offset_placements(
            4,
            &[3, 6, 9],
            2,
            OffsetPlacementPolicy::ChooseOnlyWhenSupplyShort,
            None,
        );
        assert!(matches!(
            short_missing,
            Err(FutureRoundPolicyError::MissingRequiredSelection {
                max_selectable: 2,
                ..
            })
        ));

        let short_ok = resolve_offset_placements(
            4,
            &[3, 6, 9],
            2,
            OffsetPlacementPolicy::ChooseOnlyWhenSupplyShort,
            Some(&[7, 13]),
        )
        .expect("short choice ok");
        assert_eq!(short_ok, vec![7, 13]);
    }

    #[test]
    fn b014_round_12_stone_house_condition_grants_or_discards() {
        let rule =
            FutureRoundArrivalRule::ConditionalElseDiscard(ArrivalCondition::RequiresStoneHouse);
        assert_eq!(resolve_arrival(rule, true, true), ArrivalOutcome::Granted);
        assert_eq!(
            resolve_arrival(rule, false, true),
            ArrivalOutcome::DiscardedConditionUnmet
        );

        let opt = FutureRoundArrivalRule::OptionalAcceptOrDecline(
            ArrivalCondition::RequiresAvailableFarmSpace,
        );
        assert_eq!(
            resolve_arrival(opt, true, false),
            ArrivalOutcome::DeclinedByPlayer
        );
        assert_eq!(resolve_arrival(opt, true, true), ArrivalOutcome::Granted);
    }

    #[test]
    fn seven_card_audit_matrix_covers_all_seven_cards() {
        let matrix = audited_seven_card_matrix();
        let ids: Vec<&str> = matrix.iter().map(|c| c.card_id.as_str()).collect();
        assert_eq!(
            ids,
            vec!["A089", "B014", "B018", "B093", "B096", "D091", "E028"]
        );
        // target_spec mirrors data/bga-card-specs for all 7 cards (Issue #635 / PR #1497 review).
        let specs: Vec<&ReservationTargetSpec> = matrix.iter().map(|c| &c.target_spec).collect();
        assert_eq!(
            specs,
            vec![
                &ReservationTargetSpec::RelativeOffsets(vec![3, 6, 9]),
                &ReservationTargetSpec::FixedRound(12),
                &ReservationTargetSpec::PerBuildingResource,
                &ReservationTargetSpec::RelativeOffsets(vec![2, 3, 4]),
                &ReservationTargetSpec::NextNOddRounds(2),
                &ReservationTargetSpec::RelativeOffsets(vec![4, 7, 10]),
                &ReservationTargetSpec::RelativeOffsets(vec![3]),
            ]
        );
        assert!(matrix[0].requires_policy_parameter);
        assert!(matrix[1..].iter().all(|c| !c.requires_policy_parameter));
    }

    #[test]
    fn serde_roundtrip_preserves_audit_matrix() {
        let matrix = audited_seven_card_matrix();
        let json = serde_json::to_string(&matrix).expect("serialize");
        let restored: Vec<AuditedFutureRoundCard> =
            serde_json::from_str(&json).expect("deserialize");
        assert_eq!(restored, matrix);
    }
}

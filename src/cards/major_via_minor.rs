//! Major-improvement remapping and scoped discount rules.
use super::{CardDefinition, CardEffect, CardSet, PassiveRule};
use crate::model::{Good, Improvement};
use serde::{Deserialize, Serialize};

/// Single shared constant for the major improvements on the bottom row of the
/// supply board (shared between `MajorViaMinorScope::SupplyBoardBottomRow` and
/// bottom-row counting).
pub const SUPPLY_BOARD_BOTTOM_ROW_MAJORS: [Improvement; 5] = [
    Improvement::ClayOven,
    Improvement::StoneOven,
    Improvement::Joinery,
    Improvement::Pottery,
    Improvement::Basketry,
];

/// Which major improvements a remapping or scoped-discount rule targets.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MajorViaMinorScope {
    Any,
    Only(Vec<Improvement>),
    SupplyBoardBottomRow,
}

impl MajorViaMinorScope {
    pub fn matches(&self, improvement: Improvement) -> bool {
        match self {
            Self::Any => true,
            Self::Only(list) => list.contains(&improvement),
            Self::SupplyBoardBottomRow => SUPPLY_BOARD_BOTTOM_ROW_MAJORS.contains(&improvement),
        }
    }
}

/// How an optional `cost_override` on `AllowMajorViaMinorScoped` interacts
/// with other major-improvement discounts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MajorCostOverrideMode {
    /// Replace printed cost, then apply scoped and global discounts.
    Override,
    /// Fixed price: replace printed cost and do not stack further discounts.
    Fixed,
}

/// Normalized permission entry extracted from a played card's passive effects.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MajorViaMinorPermission {
    pub scope: MajorViaMinorScope,
    pub cost_override: Option<Vec<(Good, u32)>>,
    pub cost_mode: MajorCostOverrideMode,
}

/// Extract all active `AllowMajorViaMinor*` permissions from `played_cards`.
pub fn major_via_minor_permissions_for_defs(
    defs: &[CardDefinition],
    played_cards: &[String],
) -> Vec<MajorViaMinorPermission> {
    let mut perms = Vec::new();
    for card_id in played_cards {
        let Some(card) = defs.iter().find(|c| c.id == *card_id) else {
            continue;
        };
        for effect in &card.effects {
            match effect {
                CardEffect::Passive {
                    rule:
                        PassiveRule::AllowMajorViaMinor {
                            joinery_and_well_only,
                        },
                } => {
                    let scope = if *joinery_and_well_only {
                        MajorViaMinorScope::Only(vec![Improvement::Joinery, Improvement::Well])
                    } else {
                        MajorViaMinorScope::Any
                    };
                    perms.push(MajorViaMinorPermission {
                        scope,
                        cost_override: None,
                        cost_mode: MajorCostOverrideMode::Override,
                    });
                }
                CardEffect::Passive {
                    rule:
                        PassiveRule::AllowMajorViaMinorScoped {
                            scope,
                            cost_override,
                            cost_mode,
                        },
                } => {
                    perms.push(MajorViaMinorPermission {
                        scope: scope.clone(),
                        cost_override: cost_override.clone(),
                        cost_mode: cost_mode.unwrap_or(MajorCostOverrideMode::Override),
                    });
                }
                _ => {}
            }
        }
    }
    perms
}

/// Union of all played `AllowMajorViaMinor*` permissions for `improvement`.
pub fn major_via_minor_allowed_for_defs(
    defs: &[CardDefinition],
    played_cards: &[String],
    improvement: Improvement,
) -> bool {
    major_via_minor_permissions_for_defs(defs, played_cards)
        .iter()
        .any(|perm| perm.scope.matches(improvement))
}

/// Convenience wrapper for `CardSet` callers.
pub fn major_via_minor_allowed(
    card_set: &CardSet,
    played_cards: &[String],
    improvement: Improvement,
) -> bool {
    major_via_minor_allowed_for_defs(&card_set.definitions, played_cards, improvement)
}

/// Resolved cost override entry: `(cost_pairs, mode)`.
pub type ResolvedMajorCostOverride = (Vec<(Good, u32)>, MajorCostOverrideMode);

/// Resolve any cost override granted by played `AllowMajorViaMinorScoped` cards
/// for `improvement`. Fails closed if two played cards specify conflicting
/// overrides for the same improvement (`docs/vocab-design/improvement-action-remapping.md` §4.4 #4).
pub fn major_via_minor_cost_override_for_defs(
    defs: &[CardDefinition],
    played_cards: &[String],
    improvement: Improvement,
) -> Result<Option<ResolvedMajorCostOverride>, String> {
    let mut resolved: Option<ResolvedMajorCostOverride> = None;
    for perm in major_via_minor_permissions_for_defs(defs, played_cards) {
        if !perm.scope.matches(improvement) {
            continue;
        }
        let Some(cost) = perm.cost_override else {
            continue;
        };
        let candidate = (cost, perm.cost_mode);
        if let Some(existing) = &resolved {
            if existing != &candidate {
                return Err(format!(
                    "conflicting major-via-minor cost overrides for {improvement:?}"
                ));
            }
        } else {
            resolved = Some(candidate);
        }
    }
    Ok(resolved)
}

/// Collect cumulative scoped major-improvement discounts from `played_cards`
/// matching `improvement`.
pub fn scoped_major_discounts_for_defs(
    defs: &[CardDefinition],
    played_cards: &[String],
    improvement: Improvement,
) -> Vec<(Good, u32)> {
    let mut totals: std::collections::BTreeMap<Good, u32> = std::collections::BTreeMap::new();
    for card_id in played_cards {
        let Some(card) = defs.iter().find(|c| c.id == *card_id) else {
            continue;
        };
        for effect in &card.effects {
            if let CardEffect::Passive {
                rule: PassiveRule::ScopedMajorDiscount { scope, discounts },
            } = effect
            {
                if scope.matches(improvement) {
                    for &(good, amount) in discounts {
                        *totals.entry(good).or_insert(0) += amount;
                    }
                }
            }
        }
    }
    totals.into_iter().collect()
}


//! #550: Owner-choice and mixed-material fence payment foundation (A016 follow-up).
//!
//! Addresses the PR #494 review finding (#550) that narrowed fence payment to an
//! all-or-nothing single-material auto-priority rule. Provides:
//! - Configurable payment granularity (`FencePaymentGranularity::{SingleMaterialOnly, MixedAllowed}`),
//! - Legal payment-plan enumeration (`enumerate_legal_fence_payments`) so the owner
//!   can explicitly choose between wood, substitute material (e.g. Clay for A016),
//!   or any legal wood+substitute mix,
//! - Atomic fail-closed `apply_fence_payment` guaranteeing zero partial deduction.

use crate::model::{Good, Supply};
use serde::{Deserialize, Serialize};
use std::fmt;

/// Granularity policy for fence material substitution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FencePaymentGranularity {
    /// Entire fence cost must be paid in Wood OR entirely in the substitute good.
    SingleMaterialOnly,
    /// Owner may freely mix Wood and the substitute good (e.g. `w + s == due`).
    MixedAllowed,
}

/// Concrete owner-selected payment split for `segments_due` fence segments.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct FencePaymentSplit {
    pub wood_amount: u32,
    pub substitute_good: Option<Good>,
    pub substitute_amount: u32,
}

impl FencePaymentSplit {
    pub fn total_paid(&self) -> u32 {
        self.wood_amount.saturating_add(self.substitute_amount)
    }
}

/// Fail-closed errors returned by fence payment validation and execution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FencePaymentError {
    ZeroSegments,
    SubstituteNotPermitted {
        attempted: Option<Good>,
    },
    WrongSubstituteGood {
        expected: Good,
        got: Option<Good>,
    },
    MixedPaymentDisallowed,
    TotalMismatch {
        due: u32,
        provided: u32,
    },
    InsufficientGood {
        good: Good,
        required: u32,
        available: u32,
    },
    PaymentFailed(String),
}

impl fmt::Display for FencePaymentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroSegments => write!(f, "segments_due must be > 0"),
            Self::SubstituteNotPermitted { attempted } => {
                write!(f, "substitute good {attempted:?} is not permitted")
            }
            Self::WrongSubstituteGood { expected, got } => {
                write!(f, "expected substitute good {expected:?}, got {got:?}")
            }
            Self::MixedPaymentDisallowed => {
                write!(f, "mixed material fence payment is disallowed by policy")
            }
            Self::TotalMismatch { due, provided } => {
                write!(f, "fence payment total {provided} does not match due {due}")
            }
            Self::InsufficientGood {
                good,
                required,
                available,
            } => write!(
                f,
                "insufficient {good:?}: required {required}, available {available}"
            ),
            Self::PaymentFailed(msg) => write!(f, "payment failed: {msg}"),
        }
    }
}

impl std::error::Error for FencePaymentError {}

/// Enumerates all legal owner-selectable `FencePaymentSplit` options for
/// `segments_due` fences given `supply`, an optional `substitute_good` (e.g.,
/// `Some(Good::Clay)` for A016), and `granularity`.
pub fn enumerate_legal_fence_payments(
    supply: &Supply,
    segments_due: u32,
    substitute_good: Option<Good>,
    granularity: FencePaymentGranularity,
) -> Vec<FencePaymentSplit> {
    if segments_due == 0 {
        return Vec::new();
    }
    let avail_wood = supply.get(Good::Wood);
    let mut options = Vec::new();

    match substitute_good {
        None => {
            if avail_wood >= segments_due {
                options.push(FencePaymentSplit {
                    wood_amount: segments_due,
                    substitute_good: None,
                    substitute_amount: 0,
                });
            }
        }
        Some(sub) if sub == Good::Wood => {
            if avail_wood >= segments_due {
                options.push(FencePaymentSplit {
                    wood_amount: segments_due,
                    substitute_good: None,
                    substitute_amount: 0,
                });
            }
        }
        Some(sub) => {
            let avail_sub = supply.get(sub);
            match granularity {
                FencePaymentGranularity::SingleMaterialOnly => {
                    if avail_wood >= segments_due {
                        options.push(FencePaymentSplit {
                            wood_amount: segments_due,
                            substitute_good: Some(sub),
                            substitute_amount: 0,
                        });
                    }
                    if avail_sub >= segments_due {
                        options.push(FencePaymentSplit {
                            wood_amount: 0,
                            substitute_good: Some(sub),
                            substitute_amount: segments_due,
                        });
                    }
                }
                FencePaymentGranularity::MixedAllowed => {
                    let min_wood = segments_due.saturating_sub(avail_sub);
                    let max_wood = avail_wood.min(segments_due);
                    if min_wood <= max_wood {
                        for wood in (min_wood..=max_wood).rev() {
                            options.push(FencePaymentSplit {
                                wood_amount: wood,
                                substitute_good: Some(sub),
                                substitute_amount: segments_due - wood,
                            });
                        }
                    }
                }
            }
        }
    }

    options
}

/// Returns `true` if at least one legal fence payment split exists under `granularity`.
pub fn fence_affordable_with_policy(
    supply: &Supply,
    segments_due: u32,
    substitute_good: Option<Good>,
    granularity: FencePaymentGranularity,
) -> bool {
    !enumerate_legal_fence_payments(supply, segments_due, substitute_good, granularity).is_empty()
}

/// Validates and atomically executes an owner-chosen `FencePaymentSplit`.
pub fn apply_fence_payment(
    supply: &mut Supply,
    segments_due: u32,
    allowed_substitute: Option<Good>,
    granularity: FencePaymentGranularity,
    split: FencePaymentSplit,
) -> Result<(), FencePaymentError> {
    if segments_due == 0 {
        return Err(FencePaymentError::ZeroSegments);
    }
    if split.total_paid() != segments_due {
        return Err(FencePaymentError::TotalMismatch {
            due: segments_due,
            provided: split.total_paid(),
        });
    }
    if split.substitute_amount > 0 {
        let Some(expected_sub) = allowed_substitute else {
            return Err(FencePaymentError::SubstituteNotPermitted {
                attempted: split.substitute_good,
            });
        };
        if split.substitute_good != Some(expected_sub) {
            return Err(FencePaymentError::WrongSubstituteGood {
                expected: expected_sub,
                got: split.substitute_good,
            });
        }
        if granularity == FencePaymentGranularity::SingleMaterialOnly && split.wood_amount > 0 {
            return Err(FencePaymentError::MixedPaymentDisallowed);
        }
    }

    let avail_wood = supply.get(Good::Wood);
    if avail_wood < split.wood_amount {
        return Err(FencePaymentError::InsufficientGood {
            good: Good::Wood,
            required: split.wood_amount,
            available: avail_wood,
        });
    }
    if split.substitute_amount > 0 {
        let sub = split.substitute_good.expect("validated above");
        let avail_sub = supply.get(sub);
        if avail_sub < split.substitute_amount {
            return Err(FencePaymentError::InsufficientGood {
                good: sub,
                required: split.substitute_amount,
                available: avail_sub,
            });
        }
    }

    if split.wood_amount > 0 {
        supply
            .pay(Good::Wood, split.wood_amount)
            .map_err(FencePaymentError::PaymentFailed)?;
    }
    if split.substitute_amount > 0 {
        let sub = split.substitute_good.expect("validated above");
        supply
            .pay(sub, split.substitute_amount)
            .map_err(FencePaymentError::PaymentFailed)?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixed_mode_allows_wood_and_clay_split_where_single_material_cannot_pay() {
        let mut s = Supply::default();
        s.set(Good::Wood, 2);
        s.set(Good::Clay, 3);

        // Need 4 fences: neither wood(2) nor clay(3) alone suffices.
        assert!(!fence_affordable_with_policy(
            &s,
            4,
            Some(Good::Clay),
            FencePaymentGranularity::SingleMaterialOnly
        ));
        let mixed = enumerate_legal_fence_payments(
            &s,
            4,
            Some(Good::Clay),
            FencePaymentGranularity::MixedAllowed,
        );
        // Valid splits: (2 wood, 2 clay) and (1 wood, 3 clay)
        assert_eq!(mixed.len(), 2);
        assert_eq!(mixed[0].wood_amount, 2);
        assert_eq!(mixed[0].substitute_amount, 2);
        assert_eq!(mixed[1].wood_amount, 1);
        assert_eq!(mixed[1].substitute_amount, 3);

        apply_fence_payment(
            &mut s,
            4,
            Some(Good::Clay),
            FencePaymentGranularity::MixedAllowed,
            mixed[0],
        )
        .expect("mixed payment ok");
        assert_eq!(s.get(Good::Wood), 0);
        assert_eq!(s.get(Good::Clay), 1);
    }

    #[test]
    fn single_material_mode_preserves_owner_choice_between_all_wood_and_all_clay() {
        let mut s = Supply::default();
        s.set(Good::Wood, 4);
        s.set(Good::Clay, 4);

        let opts = enumerate_legal_fence_payments(
            &s,
            4,
            Some(Good::Clay),
            FencePaymentGranularity::SingleMaterialOnly,
        );
        assert_eq!(opts.len(), 2);
        assert_eq!(opts[0].wood_amount, 4);
        assert_eq!(opts[1].substitute_amount, 4);

        // Mixed split is rejected under SingleMaterialOnly.
        let err = apply_fence_payment(
            &mut s,
            4,
            Some(Good::Clay),
            FencePaymentGranularity::SingleMaterialOnly,
            FencePaymentSplit {
                wood_amount: 2,
                substitute_good: Some(Good::Clay),
                substitute_amount: 2,
            },
        )
        .unwrap_err();
        assert_eq!(err, FencePaymentError::MixedPaymentDisallowed);
        assert_eq!(s.get(Good::Wood), 4);
        assert_eq!(s.get(Good::Clay), 4);
    }
}

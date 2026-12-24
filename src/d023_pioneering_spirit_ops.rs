//! Dedicated rules for `D023` 開拓者の魂 (Pioneering Spirit), Issue #3045.
//!
//! Operating authority: `data/bga-card-base-ledger.csv` row `D023` `card_text`
//! (printed text summarized in our own words): the card is an action space
//! usable only by its owner. In rounds 3–5 it performs the plain Renovation
//! action; in rounds 6–8 its owner chooses one of 1 vegetable, 1 boar, or
//! 1 cattle; in rounds 1–2 and 9–14 it is inactive.
//!
//! Sources for the interpretation: `docs/rule-decisions.md` (2026-12-14
//! Lane-C Batch C3-1 investigation), `data/bga-card-specs/D023.json` and
//! `data/bga-card-tests/D023.json`, Revised Compendium v4.1, BGA Wiki
//! https://agricola.cloudfree.jp/?p=2898, and BGA forum discussion p=228268
//! (plain Renovation, no extra improvement, in R3–5; one animal/vegetable
//! choice in R6–8; livestock follows the ordinary housing/cooking/discard
//! rules). The card itself is the persistent personal space (no once-per-game
//! use limit, one worker per round), exposed through
//! [`crate::model::Space::PioneeringSpirit`].
//!
//! Design decisions recorded for the review follow-up (PR #3215):
//!
//! - `owns_card` matches the `CARD_ID` string against `played_cards`
//!   deliberately. The declarative V13 route other virtual spaces could read
//!   live from their definitions (`CardEffect::VirtualSpace` /
//!   `grant_card_action_space`) is not implemented yet, and adding an effect
//!   variant would extend the shared vocabulary instead of this card's file.
//!   `played_cards` is `LOG_VERSION=5` hash material, so the string predicate
//!   stays replayable with no extra state.
//! - Access is decided in two layers on purpose. The engine gates the ACTIVE
//!   player's placement on owner + round + occupancy, while the model-side
//!   structural validation (`PublicState::available_spaces` /
//!   `validate_search_public`) accepts the space whenever ANYONE owns the
//!   card, so a saved `used` entry stays valid across seat changes and round
//!   boundaries. Non-owner placements are rejected by the engine gate rather
//!   than by the saved-state validator (`src/validation.rs` incremental
//!   checks are unchanged); tightening that to per-seat checks is the
//!   remaining §8.4 follow-up of
//!   `docs/vocab-design/virtual-action-spaces.md`.
//! - Shared/occupancy bookkeeping excludes this space through
//!   [`crate::model::Space::is_virtual_action_space`]: it never enters
//!   `first_non_accum_space_used`, the A025 Bassinet share, B151 小百姓 or the
//!   occupancy-ignore rules, so another player's re-entry offers can never
//!   list a space whose apply path would reject them.

use crate::cards::CardSet;
use crate::engine::{AnimalPlan, ConstructionPayment, Detail, PurchaseMode, RenovationTarget};
use crate::model::{Animal, Good, Player};

/// External card identifier of the personal action space.
pub const CARD_ID: &str = "D023";

/// Active mode of D023's owner-only action space in `round`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PioneeringSpiritMode {
    /// Rounds 1–2 and 9–14: space has no effect and must not be used.
    Inactive,
    /// Rounds 3–5: plain Renovation action only (no bonus improvement).
    Renovate,
    /// Rounds 6–8: gain 1 vegetable, 1 boar, or 1 cattle.
    ChooseGain,
}

/// Resolves the round-dependent mode of D023.
pub fn mode_for_round(round: u8) -> PioneeringSpiritMode {
    match round {
        3..=5 => PioneeringSpiritMode::Renovate,
        6..=8 => PioneeringSpiritMode::ChooseGain,
        _ => PioneeringSpiritMode::Inactive,
    }
}

/// Whether `player` has D023 in their played area.
pub fn owns_card(player: &Player) -> bool {
    player.played_cards.iter().any(|id| id == CARD_ID)
}

/// Whether D023 grants a usable space to `player` in `round`.
/// The space is owner-only (checked by the caller's active seat) and reusable
/// in every active round; the once-per-round occupancy is enforced by the
/// shared `used` set.
pub fn usable_by_owner(player: &Player, round: u8) -> bool {
    owns_card(player) && mode_for_round(round) != PioneeringSpiritMode::Inactive
}

/// Whether the structural board may contain D023's space for `round`
/// (used by state validation of the `used` set; the placement gate further
/// restricts it to the card's owner).
pub fn structural_space_available(players: &[Player], round: u8) -> bool {
    mode_for_round(round) != PioneeringSpiritMode::Inactive && players.iter().any(owns_card)
}

/// The resolved effect of a D023 placement, derived from the supplied detail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PioneeringSpiritEffect {
    /// Plain Renovation, with optional explicit target / wood-payment choice.
    Renovate {
        with_wood: bool,
        requested: Option<RenovationTarget>,
    },
    /// Gain 1 vegetable.
    Vegetable,
    /// Gain 1 boar or 1 cattle with the standard animal-placement plan.
    Animal(AnimalPlan),
}

/// Whether `detail` is a plain Renovation detail with no follow-up extras
/// (no bonus improvement, no baking, no fences, no occupation sharing).
pub fn is_plain_renovation_detail(detail: &Detail) -> bool {
    match detail {
        Detail::Renovate {
            bonus_improvement,
            instant_bake,
            pastures,
        } => bonus_improvement.is_none() && *instant_bake == 0 && pastures.is_empty(),
        Detail::RenovateDetailed {
            bonus_improvement,
            instant_baking,
            purchase_mode,
            pastures,
            occupancy,
        } => {
            bonus_improvement.is_none()
                && instant_baking.is_empty()
                && *purchase_mode == PurchaseMode::Auto
                && pastures.is_empty()
                && occupancy.is_none()
        }
        _ => false,
    }
}

/// Resolves `detail` into the exact D023 effect for `round`, rejecting every
/// out-of-window or out-of-scope detail before any state mutation.
pub fn resolve_effect(
    round: u8,
    detail: &Detail,
    construction: Option<(bool, Option<RenovationTarget>)>,
) -> Result<PioneeringSpiritEffect, String> {
    match mode_for_round(round) {
        PioneeringSpiritMode::Inactive => {
            Err("D023 Pioneering Spirit is inactive in this round".into())
        }
        PioneeringSpiritMode::Renovate => {
            // A construction-payment wrapper must be a plain Renovation/RenovationTo.
            if construction.is_some() && !is_plain_renovation_detail(detail) {
                return Err("D023 requires a plain Renovation detail".into());
            }
            if !is_plain_renovation_detail(detail) {
                return Err("D023 rounds 3-5 allow only a plain Renovation action".into());
            }
            let (with_wood, requested) = construction.unwrap_or((false, None));
            Ok(PioneeringSpiritEffect::Renovate {
                with_wood,
                requested,
            })
        }
        PioneeringSpiritMode::ChooseGain => {
            if construction.is_some() {
                return Err("D023 rounds 6-8 do not accept a construction payment".into());
            }
            match detail {
                Detail::MarketChoice(Good::Vegetable) => Ok(PioneeringSpiritEffect::Vegetable),
                Detail::Animals(plan) if matches!(plan.animal, Animal::Boar | Animal::Cattle) => {
                    Ok(PioneeringSpiritEffect::Animal(plan.clone()))
                }
                _ => Err("D023 rounds 6-8 require vegetable, boar, or cattle".into()),
            }
        }
    }
}

/// Applies the gained vegetable or the animal placement (housing, cooking,
/// and discard follow the ordinary `place_animals` rules). Renovation is
/// applied by the engine's shared `renovate_for_action` path so all renovation
/// cost discounts and downstream triggers remain identical to the normal
/// Renovation action.
pub fn apply_gain(
    player: &mut Player,
    definitions: &CardSet,
    effect: PioneeringSpiritEffect,
) -> Result<(), String> {
    match effect {
        PioneeringSpiritEffect::Vegetable => {
            player.supply.gain(Good::Vegetable, 1);
            Ok(())
        }
        PioneeringSpiritEffect::Animal(plan) => {
            crate::engine::place_animals(player, &plan, 1, &definitions.definitions)
        }
        PioneeringSpiritEffect::Renovate { .. } => {
            Err("renovation must go through the shared engine path".into())
        }
    }
}

/// Extracts the optional explicit construction payment carried by `detail`.
pub fn construction_payment(
    detail: &Detail,
) -> Result<Option<(bool, Option<RenovationTarget>)>, String> {
    match detail {
        Detail::WithConstructionPayment { payment, .. } => match payment {
            ConstructionPayment::Renovation => Ok(Some((true, None))),
            ConstructionPayment::RenovationTo { target, with_wood } => {
                Ok(Some((*with_wood, Some(*target))))
            }
            _ => Err("D023 only accepts Renovation construction payments".into()),
        },
        _ => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn d023_ops_round_window_matches_the_printed_text() {
        for round in [1, 2, 9, 10, 11, 12, 13, 14] {
            assert_eq!(mode_for_round(round), PioneeringSpiritMode::Inactive);
        }
        for round in 3..=5 {
            assert_eq!(mode_for_round(round), PioneeringSpiritMode::Renovate);
        }
        for round in 6..=8 {
            assert_eq!(mode_for_round(round), PioneeringSpiritMode::ChooseGain);
        }
    }

    #[test]
    fn d023_ops_owner_only_persistence_and_detail_gates() {
        let mut player = Player::new(0, 0);
        assert!(!usable_by_owner(&player, 4));
        player.played_cards.push(CARD_ID.to_owned());
        assert!(usable_by_owner(&player, 3));
        assert!(usable_by_owner(&player, 8));
        assert!(!usable_by_owner(&player, 2));
        assert!(!usable_by_owner(&player, 9));

        let plain = Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        };
        assert_eq!(
            resolve_effect(4, &plain, None),
            Ok(PioneeringSpiritEffect::Renovate {
                with_wood: false,
                requested: None
            })
        );
        assert_eq!(
            resolve_effect(4, &plain, Some((false, Some(RenovationTarget::Stone)))),
            Ok(PioneeringSpiritEffect::Renovate {
                with_wood: false,
                requested: Some(RenovationTarget::Stone)
            })
        );
        assert!(resolve_effect(2, &plain, None).is_err());
        assert!(resolve_effect(9, &plain, None).is_err());

        let with_bonus = Detail::Renovate {
            bonus_improvement: Some(crate::model::Improvement::Joinery),
            instant_bake: 0,
            pastures: vec![],
        };
        assert!(resolve_effect(4, &with_bonus, None).is_err());

        assert_eq!(
            resolve_effect(6, &Detail::MarketChoice(Good::Vegetable), None),
            Ok(PioneeringSpiritEffect::Vegetable)
        );
        let boar_plan = AnimalPlan {
            animal: Animal::Boar,
            to_pastures: vec![],
            to_stables: vec![],
            pet: false,
            cook: 0,
            discard: 0,
            to_cards: vec![],
        };
        assert_eq!(
            resolve_effect(7, &Detail::Animals(boar_plan.clone()), None),
            Ok(PioneeringSpiritEffect::Animal(boar_plan.clone()))
        );
        assert!(resolve_effect(5, &Detail::Animals(boar_plan), None).is_err());
        assert!(resolve_effect(6, &Detail::MarketChoice(Good::Grain), None).is_err());

        let explicit = Detail::WithConstructionPayment {
            detail: Box::new(plain.clone()),
            payment: ConstructionPayment::RenovationTo {
                target: RenovationTarget::Clay,
                with_wood: true,
            },
        };
        assert_eq!(
            construction_payment(&explicit),
            Ok(Some((true, Some(RenovationTarget::Clay))))
        );
        assert_eq!(construction_payment(&plain), Ok(None));
    }
}

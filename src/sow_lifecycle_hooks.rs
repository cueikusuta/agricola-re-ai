//! `before_sow` and `after_sow` lifecycle hook foundation primitives (#757).
//!
//! Complements existing basic `after_sow` gains by providing:
//! - `before_sow` pre-action sub-action insertion hooks (e.g. optional plow-1-field
//!   before sowing).
//! - Rich `AfterSowPayload` carrying sowed field count, vegetable flag, orthogonal
//!   pasture adjacency on the 3x5 farm grid, and unrestricted-vs-restricted sow origin.
//! - Declarative hook matching for sow-triggered cards (A079/C073/D017/E071/E079).

use crate::model::Good;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Origin of a sow action, distinguishing standard unrestricted Sow from restricted card sows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SowActionOrigin {
    UnrestrictedActionSpace,
    CardRestrictedSow { source_card_id: String },
}

impl SowActionOrigin {
    pub fn is_unrestricted(&self) -> bool {
        matches!(self, Self::UnrestrictedActionSpace)
    }
}

/// Optional sub-action that a `before_sow` hook may insert immediately prior to sowing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum BeforeSowSubAction {
    PlowOneField { optional_cost: Vec<(Good, u32)> },
    GainSeedBeforeSow { good: Good, amount: u32 },
    GrantExtraActionTag { action_tag: String },
}

/// Context passed into `before_sow` hooks before any crops are placed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BeforeSowContext {
    pub actor: usize,
    pub origin: SowActionOrigin,
    pub empty_fields_before: u32,
    pub unused_farm_spaces: u32,
}

/// Registered `before_sow` hook owned by a player.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BeforeSowHookSpec {
    pub card_id: String,
    pub owner: usize,
    pub unrestricted_only: bool,
    pub requires_unused_space: bool,
    pub sub_action: BeforeSowSubAction,
}

/// Actionable `before_sow` insertion offered to the acting player.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BeforeSowOption {
    pub card_id: String,
    pub sub_action: BeforeSowSubAction,
}

/// Collects all legal `before_sow` sub-action options for `ctx.actor`.
pub fn collect_before_sow_options(
    ctx: &BeforeSowContext,
    hooks: &[BeforeSowHookSpec],
) -> Vec<BeforeSowOption> {
    hooks
        .iter()
        .filter(|h| h.owner == ctx.actor)
        .filter(|h| !h.unrestricted_only || ctx.origin.is_unrestricted())
        .filter(|h| !h.requires_unused_space || ctx.unused_farm_spaces > 0)
        .map(|h| BeforeSowOption {
            card_id: h.card_id.clone(),
            sub_action: h.sub_action.clone(),
        })
        .collect()
}

/// Single field sowed during a sow action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SowedFieldEntry {
    /// Tile index `0..15` on the 3-row x 5-column farm board (`row * 5 + col`).
    pub tile: u8,
    /// Crop planted (`Good::Grain` or `Good::Vegetable`).
    pub crop: Good,
}

/// Rich payload emitted immediately after a sow action resolves (#757).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AfterSowPayload {
    pub actor: usize,
    pub sowed_fields: Vec<SowedFieldEntry>,
    pub sowed_field_count: u32,
    pub planted_grain_count: u32,
    pub planted_vegetable_count: u32,
    pub planted_any_vegetable: bool,
    pub pasture_adjacent_sowed_tiles: Vec<u8>,
    pub sowed_adjacent_to_pasture: bool,
    pub is_unrestricted_sow_action: bool,
}

/// Returns whether two tile indices (`0..15`) on the 3x5 farm grid are orthogonally adjacent.
pub fn is_orthogonally_adjacent_3x5(a: u8, b: u8) -> bool {
    if a >= 15 || b >= 15 || a == b {
        return false;
    }
    let (ra, ca) = (a / 5, a % 5);
    let (rb, cb) = (b / 5, b % 5);
    ra.abs_diff(rb) + ca.abs_diff(cb) == 1
}

/// Constructs an `AfterSowPayload` from the sowed entries, current pasture tiles, and sow origin.
pub fn build_after_sow_payload(
    actor: usize,
    origin: &SowActionOrigin,
    sowed_fields: Vec<SowedFieldEntry>,
    pasture_tiles: &BTreeSet<u8>,
) -> AfterSowPayload {
    let mut planted_grain_count = 0u32;
    let mut planted_vegetable_count = 0u32;
    let mut pasture_adjacent_sowed_tiles = Vec::new();

    for entry in &sowed_fields {
        match entry.crop {
            Good::Grain => planted_grain_count += 1,
            Good::Vegetable => planted_vegetable_count += 1,
            _ => {}
        }
        let adj = pasture_tiles
            .iter()
            .any(|&p| is_orthogonally_adjacent_3x5(entry.tile, p));
        if adj {
            pasture_adjacent_sowed_tiles.push(entry.tile);
        }
    }

    let sowed_field_count = sowed_fields.len() as u32;
    AfterSowPayload {
        actor,
        sowed_fields,
        sowed_field_count,
        planted_grain_count,
        planted_vegetable_count,
        planted_any_vegetable: planted_vegetable_count > 0,
        sowed_adjacent_to_pasture: !pasture_adjacent_sowed_tiles.is_empty(),
        pasture_adjacent_sowed_tiles,
        is_unrestricted_sow_action: origin.is_unrestricted(),
    }
}

/// Predicate controlling whether an `after_sow` hook activates.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AfterSowCondition {
    Always,
    UnrestrictedSowOnly,
    MinSowedFields(u32),
    PlantedVegetable,
    AdjacentToPasture,
    All(Vec<AfterSowCondition>),
}

/// Effect produced when an `after_sow` hook matches.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AfterSowEffect {
    GainGoods(Vec<(Good, u32)>),
    AddExtraCropToMatchingFields {
        extra_tokens: u32,
        only_vegetable_fields: bool,
        only_pasture_adjacent_fields: bool,
    },
    GrantOptionalSubAction {
        action_tag: String,
    },
}

/// Registered `after_sow` hook owned by a player.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AfterSowHookSpec {
    pub card_id: String,
    pub owner: usize,
    pub condition: AfterSowCondition,
    pub effect: AfterSowEffect,
}

/// Triggered `after_sow` grant ready for execution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TriggeredAfterSowGrant {
    pub card_id: String,
    pub recipient: usize,
    pub effect: AfterSowEffect,
    pub targeted_tiles: Vec<u8>,
}

fn eval_after_sow_condition(payload: &AfterSowPayload, cond: &AfterSowCondition) -> bool {
    match cond {
        AfterSowCondition::Always => true,
        AfterSowCondition::UnrestrictedSowOnly => payload.is_unrestricted_sow_action,
        AfterSowCondition::MinSowedFields(min) => payload.sowed_field_count >= *min,
        AfterSowCondition::PlantedVegetable => payload.planted_any_vegetable,
        AfterSowCondition::AdjacentToPasture => payload.sowed_adjacent_to_pasture,
        AfterSowCondition::All(parts) => parts.iter().all(|c| eval_after_sow_condition(payload, c)),
    }
}

/// Dispatches all matching `after_sow` hooks for `payload.actor`.
pub fn dispatch_after_sow_hooks(
    payload: &AfterSowPayload,
    hooks: &[AfterSowHookSpec],
) -> Vec<TriggeredAfterSowGrant> {
    if payload.sowed_field_count == 0 {
        return Vec::new();
    }
    let adj_set: BTreeSet<u8> = payload
        .pasture_adjacent_sowed_tiles
        .iter()
        .copied()
        .collect();
    let mut grants = Vec::new();

    for hook in hooks {
        if hook.owner != payload.actor {
            continue;
        }
        if !eval_after_sow_condition(payload, &hook.condition) {
            continue;
        }
        let targeted_tiles = match &hook.effect {
            AfterSowEffect::AddExtraCropToMatchingFields {
                only_vegetable_fields,
                only_pasture_adjacent_fields,
                ..
            } => payload
                .sowed_fields
                .iter()
                .filter(|f| !*only_vegetable_fields || f.crop == Good::Vegetable)
                .filter(|f| !*only_pasture_adjacent_fields || adj_set.contains(&f.tile))
                .map(|f| f.tile)
                .collect(),
            _ => Vec::new(),
        };
        grants.push(TriggeredAfterSowGrant {
            card_id: hook.card_id.clone(),
            recipient: hook.owner,
            effect: hook.effect.clone(),
            targeted_tiles,
        });
    }
    grants
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn before_sow_offers_plow_sub_action_only_when_origin_and_space_allow() {
        let hooks = vec![BeforeSowHookSpec {
            card_id: "E079".to_string(),
            owner: 0,
            unrestricted_only: true,
            requires_unused_space: true,
            sub_action: BeforeSowSubAction::PlowOneField {
                optional_cost: vec![(Good::Food, 1)],
            },
        }];

        let ok_ctx = BeforeSowContext {
            actor: 0,
            origin: SowActionOrigin::UnrestrictedActionSpace,
            empty_fields_before: 1,
            unused_farm_spaces: 4,
        };
        let opts = collect_before_sow_options(&ok_ctx, &hooks);
        assert_eq!(opts.len(), 1);
        assert_eq!(opts[0].card_id, "E079");

        // Restricted card-granted sow must not trigger unrestricted-only hook
        let restricted_ctx = BeforeSowContext {
            origin: SowActionOrigin::CardRestrictedSow {
                source_card_id: "D008".to_string(),
            },
            ..ok_ctx
        };
        assert!(collect_before_sow_options(&restricted_ctx, &hooks).is_empty());

        // Full board (0 unused spaces) must not offer plow
        let full_board_ctx = BeforeSowContext {
            unused_farm_spaces: 0,
            ..ok_ctx
        };
        assert!(collect_before_sow_options(&full_board_ctx, &hooks).is_empty());
    }

    #[test]
    fn after_sow_payload_computes_vegetable_and_3x5_pasture_adjacency() {
        // 3x5 grid: tile 6 is (row 1, col 1); pasture at tile 7 (row 1, col 2) is adjacent,
        // while tile 0 (row 0, col 0) is not adjacent to tile 7.
        let mut pastures = BTreeSet::new();
        pastures.insert(7);

        let payload = build_after_sow_payload(
            0,
            &SowActionOrigin::UnrestrictedActionSpace,
            vec![
                SowedFieldEntry {
                    tile: 0,
                    crop: Good::Grain,
                },
                SowedFieldEntry {
                    tile: 6,
                    crop: Good::Vegetable,
                },
            ],
            &pastures,
        );
        assert_eq!(payload.sowed_field_count, 2);
        assert_eq!(payload.planted_grain_count, 1);
        assert_eq!(payload.planted_vegetable_count, 1);
        assert!(payload.planted_any_vegetable);
        assert!(payload.sowed_adjacent_to_pasture);
        assert_eq!(payload.pasture_adjacent_sowed_tiles, vec![6]);
        assert!(payload.is_unrestricted_sow_action);

        let hooks = vec![
            AfterSowHookSpec {
                card_id: "E071_PASTURE_ADJ".to_string(),
                owner: 0,
                condition: AfterSowCondition::All(vec![
                    AfterSowCondition::UnrestrictedSowOnly,
                    AfterSowCondition::AdjacentToPasture,
                ]),
                effect: AfterSowEffect::AddExtraCropToMatchingFields {
                    extra_tokens: 1,
                    only_vegetable_fields: false,
                    only_pasture_adjacent_fields: true,
                },
            },
            AfterSowHookSpec {
                card_id: "VEG_BONUS".to_string(),
                owner: 0,
                condition: AfterSowCondition::PlantedVegetable,
                effect: AfterSowEffect::GainGoods(vec![(Good::Food, 2)]),
            },
        ];

        let grants = dispatch_after_sow_hooks(&payload, &hooks);
        assert_eq!(grants.len(), 2);
        assert_eq!(grants[0].card_id, "E071_PASTURE_ADJ");
        assert_eq!(grants[0].targeted_tiles, vec![6]);
        assert_eq!(grants[1].card_id, "VEG_BONUS");
    }
}

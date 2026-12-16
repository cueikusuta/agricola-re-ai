//! Shared foundation for construction, renovation, fence, and stable cost discounts,
//! fixed-cost overrides, resource substitutions, and D154 stone-house scoring (#579).
//!
//! Covers:
//! - Deterministic composition of fixed-cost overrides (C128/D121) and additive discounts
//!   (C014/C088/C122/D082/D154) with floor-0 clamping
//! - Multi-room / multi-unit scope separation (`PerUnit` vs `PerAction`)
//! - Substitute payment options: B145 (1..=2 Reed -> 1 Wood) and D088 (up to 2 building resources -> 1 Grain)
//! - D154 end-game bonus (+1 VP per other player living in a Stone house)

use crate::model::{Good, Supply};
use serde::{Deserialize, Serialize};

const BUILDING_GOODS: [Good; 4] = [Good::Wood, Good::Clay, Good::Reed, Good::Stone];
const ALL_GOODS: [Good; 7] = [
    Good::Wood,
    Good::Clay,
    Good::Reed,
    Good::Stone,
    Good::Food,
    Good::Grain,
    Good::Vegetable,
];

/// Whether a cost discount applies to each built unit (e.g. each room) or once per action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DiscountScope {
    PerUnit,
    PerAction,
}

/// A modifier in the construction/renovation cost pipeline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CostModifier {
    /// Replaces the per-unit base cost with a fixed bundle (e.g. C128/D121).
    FixedPerUnitOverride { card_id: String, cost: Supply },
    /// Subtracts a resource discount either per unit or once per action (clamped at 0).
    AdditiveDiscount {
        card_id: String,
        scope: DiscountScope,
        discount: Supply,
    },
}

fn supply_total(s: &Supply) -> u32 {
    ALL_GOODS.iter().map(|&g| s.get(g)).sum()
}

fn scale_supply(unit: &Supply, count: u32) -> Supply {
    let mut out = Supply::default();
    for good in ALL_GOODS {
        out.set(good, unit.get(good).saturating_mul(count));
    }
    out
}

fn subtract_supply_floor_zero(base: &mut Supply, discount: &Supply) {
    for good in ALL_GOODS {
        base.set(good, base.get(good).saturating_sub(discount.get(good)));
    }
}

/// Evaluates the effective total cost for building `unit_count` units (rooms/stables/fences),
/// applying fixed per-unit overrides first (selecting the lowest-total override if multiple apply),
/// followed by `PerUnit` additive discounts (scaled by `unit_count`) and `PerAction` additive
/// discounts, clamping every resource at 0.
pub fn compute_construction_cost(
    base_unit_cost: &Supply,
    unit_count: u32,
    modifiers: &[CostModifier],
) -> Supply {
    if unit_count == 0 {
        return Supply::default();
    }

    // 1. Fixed per-unit overrides take precedence over the base per-unit cost.
    let effective_unit = modifiers
        .iter()
        .filter_map(|m| match m {
            CostModifier::FixedPerUnitOverride { cost, .. } => Some(cost),
            CostModifier::AdditiveDiscount { .. } => None,
        })
        .min_by_key(|c| supply_total(c))
        .unwrap_or(base_unit_cost);

    // 2. Apply PerUnit additive discounts to a single unit (floor 0), then scale by unit_count.
    let mut unit_after_per_unit = effective_unit.clone();
    for modifier in modifiers {
        if let CostModifier::AdditiveDiscount {
            scope: DiscountScope::PerUnit,
            discount,
            ..
        } = modifier
        {
            subtract_supply_floor_zero(&mut unit_after_per_unit, discount);
        }
    }

    let mut total = scale_supply(&unit_after_per_unit, unit_count);

    // 3. Apply PerAction additive discounts once across the entire action (floor 0).
    for modifier in modifiers {
        if let CostModifier::AdditiveDiscount {
            scope: DiscountScope::PerAction,
            discount,
            ..
        } = modifier
        {
            subtract_supply_floor_zero(&mut total, discount);
        }
    }

    total
}

/// Checks if `player_supply` can pay every good required in `cost`.
pub fn can_afford_supply_cost(player_supply: &Supply, cost: &Supply) -> bool {
    let mut scratch = player_supply.clone();
    for good in ALL_GOODS {
        let amt = cost.get(good);
        if amt > 0 && scratch.pay(good, amt).is_err() {
            return false;
        }
    }
    true
}

/// B145: replaces 1..=2 Reed in `cost` with 1 Wood if `cost` requires Reed.
pub fn apply_b145_reed_to_wood_substitute(cost: &Supply) -> Option<Supply> {
    let reed = cost.get(Good::Reed);
    if reed == 0 {
        return None;
    }
    let replaced = reed.min(2);
    let mut alt = cost.clone();
    alt.set(Good::Reed, reed - replaced);
    alt.gain(Good::Wood, 1);
    Some(alt)
}

/// D088: replaces up to 2 units of any single building resource in `cost` with 1 Grain,
/// returning all distinct substituted cost bundles.
pub fn apply_d088_building_to_grain_substitutes(cost: &Supply) -> Vec<Supply> {
    let mut out = Vec::new();
    for good in BUILDING_GOODS {
        let amt = cost.get(good);
        if amt > 0 {
            let replaced = amt.min(2);
            let mut alt = cost.clone();
            alt.set(good, amt - replaced);
            alt.gain(Good::Grain, 1);
            out.push(alt);
        }
    }
    out
}

/// House material used for end-game stone-house bonus scoring (D154).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HouseMaterial {
    Wood,
    Clay,
    Stone,
}

/// D154 end-game bonus: +1 point for each *other* player living in a Stone house.
pub fn score_d154_other_stone_houses(owner_id: usize, player_houses: &[HouseMaterial]) -> u32 {
    player_houses
        .iter()
        .enumerate()
        .filter(|&(pid, &mat)| pid != owner_id && mat == HouseMaterial::Stone)
        .count() as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn supply_from(entries: &[(Good, u32)]) -> Supply {
        let mut s = Supply::default();
        for &(g, amt) in entries {
            s.gain(g, amt);
        }
        s
    }

    #[test]
    fn fixed_override_plus_additive_discounts_and_floor_zero() {
        // Standard wood room: 5 Wood + 2 Reed.
        let base_room = supply_from(&[(Good::Wood, 5), (Good::Reed, 2)]);
        let modifiers = [
            // Fixed override: 3 Wood + 1 Reed per room.
            CostModifier::FixedPerUnitOverride {
                card_id: "C128".to_string(),
                cost: supply_from(&[(Good::Wood, 3), (Good::Reed, 1)]),
            },
            // Per-unit discount: -1 Wood per room.
            CostModifier::AdditiveDiscount {
                card_id: "C014".to_string(),
                scope: DiscountScope::PerUnit,
                discount: supply_from(&[(Good::Wood, 1)]),
            },
            // Per-action discount: -1 Reed once per action (even when building 2 rooms).
            CostModifier::AdditiveDiscount {
                card_id: "D082".to_string(),
                scope: DiscountScope::PerAction,
                discount: supply_from(&[(Good::Reed, 1)]),
            },
        ];

        // 2 rooms simultaneously: unit becomes (2 Wood, 1 Reed) * 2 = (4 Wood, 2 Reed),
        // then PerAction -1 Reed => (4 Wood, 1 Reed).
        let two_rooms = compute_construction_cost(&base_room, 2, &modifiers);
        assert_eq!(two_rooms.get(Good::Wood), 4);
        assert_eq!(two_rooms.get(Good::Reed), 1);

        // Floor-0 clamp check: excessive discount never underflows.
        let huge_discount = [CostModifier::AdditiveDiscount {
            card_id: "TEST".to_string(),
            scope: DiscountScope::PerAction,
            discount: supply_from(&[(Good::Wood, 99), (Good::Reed, 99)]),
        }];
        let clamped = compute_construction_cost(&base_room, 1, &huge_discount);
        assert_eq!(clamped.get(Good::Wood), 0);
        assert_eq!(clamped.get(Good::Reed), 0);
    }

    #[test]
    fn b145_and_d088_substitute_payment_options() {
        let room_cost = supply_from(&[(Good::Wood, 5), (Good::Reed, 2)]);
        let b145_alt = apply_b145_reed_to_wood_substitute(&room_cost).unwrap();
        assert_eq!(b145_alt.get(Good::Wood), 6);
        assert_eq!(b145_alt.get(Good::Reed), 0);

        let player_supply = supply_from(&[(Good::Wood, 6)]);
        assert!(!can_afford_supply_cost(&player_supply, &room_cost));
        assert!(can_afford_supply_cost(&player_supply, &b145_alt));

        let d088_alts = apply_d088_building_to_grain_substitutes(&room_cost);
        assert_eq!(d088_alts.len(), 2); // Wood substitution and Reed substitution
        assert!(d088_alts
            .iter()
            .any(|c| c.get(Good::Wood) == 3 && c.get(Good::Reed) == 2 && c.get(Good::Grain) == 1));
        assert!(d088_alts
            .iter()
            .any(|c| c.get(Good::Wood) == 5 && c.get(Good::Reed) == 0 && c.get(Good::Grain) == 1));
    }

    #[test]
    fn d154_other_player_stone_house_bonus() {
        let houses = [
            HouseMaterial::Stone, // player 0 (owner - excluded)
            HouseMaterial::Clay,  // player 1
            HouseMaterial::Stone, // player 2 (+1)
            HouseMaterial::Stone, // player 3 (+1)
        ];
        assert_eq!(score_d154_other_stone_houses(0, &houses), 2);
        assert_eq!(score_d154_other_stone_houses(1, &houses), 3);
    }
}

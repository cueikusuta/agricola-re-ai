//! Stone-house gated passive/round-start triggers, pre-action build choices, and
//! alternative major-improvement build rules (`E126`, `E154`, `E109`, `D119`).

use crate::model::{Good, Supply};

/// House material used by stone-house gated cards (`E126`, `E154`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HouseMaterial {
    Wood,
    Clay,
    Stone,
}

fn add_good(supply: &mut Supply, good: Good, amount: u32) {
    let current = supply.get(good);
    supply.set(good, current.saturating_add(amount));
}

/// Choice options granted at the start of each round by `E126` Tax Collector (収税官)
/// once the owner lives in a Stone house.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaxCollectorChoice {
    Wood2,
    Clay2,
    Reed1,
    Stone1,
}

impl TaxCollectorChoice {
    pub fn reward(self) -> (Good, u32) {
        match self {
            Self::Wood2 => (Good::Wood, 2),
            Self::Clay2 => (Good::Clay, 2),
            Self::Reed1 => (Good::Reed, 1),
            Self::Stone1 => (Good::Stone, 1),
        }
    }
}

/// Applies `E126` Tax Collector (収税官) at the start of a round.
///
/// Grants the chosen resource only if `owner_house == HouseMaterial::Stone` and `choice` is `Some`.
pub fn apply_e126_tax_collector_round_start(
    owner_house: HouseMaterial,
    choice: Option<TaxCollectorChoice>,
    owner_supply: &mut Supply,
) -> Option<(Good, u32)> {
    if owner_house != HouseMaterial::Stone {
        return None;
    }
    let (good, amount) = choice?.reward();
    add_good(owner_supply, good, amount);
    Some((good, amount))
}

/// Applies `E154` Margrave (辺境伯) renovation trigger.
///
/// Whenever any player (including the owner) renovates, grants 2 food to the owner if
/// the owner currently lives in a Stone house.
pub fn apply_e154_margrave_on_any_renovation(
    owner_house: HouseMaterial,
    owner_supply: &mut Supply,
) -> u32 {
    if owner_house != HouseMaterial::Stone {
        return 0;
    }
    add_good(owner_supply, Good::Food, 2);
    2
}

/// Computes `E154` Margrave (辺境伯) end-game bonus points.
///
/// If the owner lives in a Stone house, awards 1 bonus point per player (in `all_player_houses`)
/// who lives in a Wood or Clay house.
pub fn score_e154_margrave_bonus(
    owner_house: HouseMaterial,
    all_player_houses: &[HouseMaterial],
) -> i32 {
    if owner_house != HouseMaterial::Stone {
        return 0;
    }
    all_player_houses
        .iter()
        .filter(|&&h| matches!(h, HouseMaterial::Wood | HouseMaterial::Clay))
        .count() as i32
}

/// Applies `E109` Braid Maker (編みひも作り) optional harvest conversion.
///
/// Once per harvest, if `use_conversion` is true and the owner has at least 1 reed,
/// pays 1 reed and grants 2 food.
pub fn apply_e109_braid_maker_harvest(
    use_conversion: bool,
    owner_supply: &mut Supply,
) -> Result<bool, String> {
    if !use_conversion {
        return Ok(false);
    }
    owner_supply.pay(Good::Reed, 1)?;
    add_good(owner_supply, Good::Food, 2);
    Ok(true)
}

/// Alternative build specification granted by `E109` Braid Maker (編みひも作り)
/// for Basketmaker's Workshop on a Minor Improvement action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AltMajorBuildSpec {
    pub major_id: &'static str,
    pub allowed_on_minor_action: bool,
    pub cost: Vec<(Good, u32)>,
}

/// Returns the `E109` Braid Maker alternative build rule for Basketmaker's Workshop:
/// buildable on a Minor Improvement action for 1 reed + 1 stone.
pub fn e109_basketmakers_workshop_alt_build() -> AltMajorBuildSpec {
    AltMajorBuildSpec {
        major_id: "basketmakers_workshop",
        allowed_on_minor_action: true,
        cost: vec![(Good::Reed, 1), (Good::Stone, 1)],
    }
}

/// Pays the `E109` alternative cost (1 reed + 1 stone) to build Basketmaker's Workshop
/// during a Minor Improvement action.
pub fn pay_e109_basketmakers_workshop_via_minor(owner_supply: &mut Supply) -> Result<(), String> {
    if owner_supply.get(Good::Reed) < 1 || owner_supply.get(Good::Stone) < 1 {
        return Err(
            "insufficient resources for E109 Basketmaker's Workshop (need 1 reed + 1 stone)"
                .to_string(),
        );
    }
    owner_supply.pay(Good::Reed, 1)?;
    owner_supply.pay(Good::Stone, 1)?;
    Ok(())
}

/// Action space categories checked by `D119` Wood Barterer (森の労役者).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildSpaceActionKind {
    BuildFences,
    BuildRooms,
    Other,
}

/// Pre-action choice offered by `D119` Wood Barterer (森の労役者) before using a
/// Build Fences or Build Rooms action space.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WoodBartererChoice {
    Skip,
    Gain2Wood,
    /// Exchange `wood_count` wood (1 or 2) for the same number of reed.
    ExchangeWoodForReed(u32),
}

/// Outcome of resolving `D119` Wood Barterer before a qualifying action space.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WoodBartererOutcome {
    pub wood_gained: u32,
    pub wood_paid: u32,
    pub reed_gained: u32,
}

/// Applies `D119` Wood Barterer (森の労役者) before an action space is executed.
///
/// Triggers only when `space_kind` is `BuildFences` or `BuildRooms`.
pub fn apply_d119_wood_barterer_before_action(
    space_kind: BuildSpaceActionKind,
    choice: WoodBartererChoice,
    owner_supply: &mut Supply,
) -> Result<WoodBartererOutcome, String> {
    if space_kind == BuildSpaceActionKind::Other {
        return Ok(WoodBartererOutcome {
            wood_gained: 0,
            wood_paid: 0,
            reed_gained: 0,
        });
    }

    match choice {
        WoodBartererChoice::Skip => Ok(WoodBartererOutcome {
            wood_gained: 0,
            wood_paid: 0,
            reed_gained: 0,
        }),
        WoodBartererChoice::Gain2Wood => {
            add_good(owner_supply, Good::Wood, 2);
            Ok(WoodBartererOutcome {
                wood_gained: 2,
                wood_paid: 0,
                reed_gained: 0,
            })
        }
        WoodBartererChoice::ExchangeWoodForReed(count) => {
            if count == 0 || count > 2 {
                return Err(format!(
                    "D119 allows exchanging 1 or 2 wood for reed, got {count}"
                ));
            }
            owner_supply.pay(Good::Wood, count)?;
            add_good(owner_supply, Good::Reed, count);
            Ok(WoodBartererOutcome {
                wood_gained: 0,
                wood_paid: count,
                reed_gained: count,
            })
        }
    }
}

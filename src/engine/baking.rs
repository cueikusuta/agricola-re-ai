use super::*;
use crate::cards::CardEffect;
use std::sync::LazyLock;

// Player-only baking entry points use the same immutable printed definitions
// as the standard deals. Build this index once, never once per bake.
static LIVESTOCK_BAKING_REWARDS: LazyLock<BTreeMap<String, Vec<(Animal, u32)>>> =
    LazyLock::new(|| {
        crate::cards::default_registry()
            .iter()
            .filter_map(|card| {
                let rates: Vec<_> = card
                    .effects
                    .iter()
                    .filter_map(|effect| match *effect {
                        CardEffect::AfterBakeBreadGainIfAnimal { animal, amount } => {
                            Some((animal, amount))
                        }
                        _ => None,
                    })
                    .collect();
                (!rates.is_empty()).then(|| (card.external_id.clone(), rates))
            })
            .collect()
    });

fn baking_food_after_livestock_rewards(p: &Player, food: u32, remaining_grain: u32) -> Result<u32> {
    p.played_cards
        .iter()
        .filter_map(|id| LIVESTOCK_BAKING_REWARDS.get(id))
        .flatten()
        .filter(|(animal, _)| {
            // The effect checks what is still kept after the conversion.
            // Grain-backed housing (C086) loses its most recent occupants
            // when its capacity falls; the worker transaction releases them.
            let displaced = p
                .card_animal_holdings
                .iter()
                .filter(|holding| {
                    holding.capacity == crate::card_animal_hold::SlotCapacity::PerGrainInSupply
                })
                .flat_map(|holding| holding.animals.iter().skip(remaining_grain as usize))
                .filter(|&occupant| occupant == animal)
                .count() as u32;
            p.animal_count(*animal) > displaced
        })
        .try_fold(food, |food, &(_, amount)| {
            food.checked_add(amount)
                .ok_or_else(|| "food count overflow".into())
        })
}

pub(super) fn can_bake(p: &Player) -> bool {
    p.supply.grain > 0
        && p.improvements.iter().any(|i| {
            matches!(
                i,
                Improvement::Fireplace2
                    | Improvement::Fireplace3
                    | Improvement::Hearth4
                    | Improvement::Hearth5
                    | Improvement::ClayOven
                    | Improvement::StoneOven
            )
        })
}

/// Execute an explicit allocation. A fireplace/hearth can bake any number of grain;
/// each oven has a per-baking-action cap and cannot be used twice.
pub(super) fn bake_allocated(p: &mut Player, allocation: &[BakeAllocation]) -> Result<()> {
    let mut used = BTreeSet::new();
    let mut total = 0u32;
    let mut food = 0u32;
    for entry in allocation {
        if entry.grain == 0
            || !used.insert(entry.improvement)
            || !p.improvements.contains(&entry.improvement)
        {
            return Err("invalid baking improvement or repeated use".into());
        }
        let (cap, rate) = match entry.improvement {
            Improvement::Fireplace2 | Improvement::Fireplace3 => (u32::MAX, 2),
            Improvement::Hearth4 | Improvement::Hearth5 => (u32::MAX, 3),
            Improvement::ClayOven => (1, 5),
            Improvement::StoneOven => (2, 4),
            _ => return Err("improvement cannot bake".into()),
        };
        if entry.grain > cap {
            return Err("oven baking cap exceeded".into());
        }
        total = total
            .checked_add(entry.grain)
            .ok_or("grain count overflow")?;
        food = food
            .checked_add(entry.grain.checked_mul(rate).ok_or("food count overflow")?)
            .ok_or("food count overflow")?;
    }
    if total == 0 {
        return Ok(());
    }
    let remaining_grain = p
        .supply
        .grain
        .checked_sub(total)
        .ok_or("insufficient Grain")?;
    let food = baking_food_after_livestock_rewards(p, food, remaining_grain)?;
    let resulting_food = p
        .supply
        .food
        .checked_add(food)
        .ok_or("food count overflow")?;
    p.supply.grain = remaining_grain;
    p.supply.food = resulting_food;
    // C053 三つ足やかん (Gypsy's Crock): 「鍋進歩を使って品物2つを同時に
    // 食料に変えるたび、追加で食料1を得る。」 Grain baked on a cooking
    // improvement (fireplace/hearth, the bowl-icon family) is a conversion of
    // goods into food; one baking action is one simultaneous batch. Ovens
    // carry no bowl icon and never count (`is_cooking` gate below). Baking
    // bread together with cooking another good on the same improvement also
    // counts per Compendium v4.1 (spec test `C053-bake-plus-cook`).
    let cooking_grain: u32 = allocation
        .iter()
        .filter(|entry| entry.improvement.is_cooking())
        .map(|entry| entry.grain)
        .sum();
    if cooking_grain >= crate::c053_gypsys_crock_ops::GOODS_PER_BATCH
        && crate::c053_gypsys_crock_ops::player_has_gypsys_crock(p)
    {
        let bonus = crate::c053_gypsys_crock_ops::gypsys_crock_bonus_food(cooking_grain);
        p.supply.food = p
            .supply
            .food
            .checked_add(bonus)
            .ok_or("food count overflow")?;
    }
    Ok(())
}

/// Compatibility for scalar baking parameters: a deterministic choice of
/// oven use followed by a cooking card, never used by the new detail policy.
pub(super) fn bake_bread(p: &mut Player, amount: u32) -> Result<()> {
    if amount == 0 {
        return Ok(());
    }
    let mut left = amount;
    let mut allocation = Vec::new();
    for (improvement, capacity) in [(Improvement::ClayOven, 1), (Improvement::StoneOven, 2)] {
        if p.improvements.contains(&improvement) && left > 0 {
            let grain = left.min(capacity);
            left -= grain;
            allocation.push(BakeAllocation { improvement, grain });
        }
    }
    if left > 0 {
        let card = p
            .improvements
            .iter()
            .copied()
            .find(|i| matches!(i, Improvement::Hearth4 | Improvement::Hearth5))
            .or_else(|| {
                p.improvements
                    .iter()
                    .copied()
                    .find(|i| matches!(i, Improvement::Fireplace2 | Improvement::Fireplace3))
            })
            .ok_or("bake amount exceeds oven capacities")?;
        allocation.push(BakeAllocation {
            improvement: card,
            grain: left,
        });
    }
    bake_allocated(p, &allocation)
}

/// Bake as much grain as the player's improvements allow, using the same
/// canonical capacity/rate table as [`bake_allocated`] (ovens first, then the
/// best hearth/fireplace) and the same deterministic order as the legacy
/// [`bake_bread`]. Returns `(grain baked, food produced)`.
///
/// This is the engine's single implementation of "take the Bake Bread
/// action with everything you have": the A024 Threshing Board granted action
/// resolves through it, so the granted action and the space action can never
/// disagree about rates or oven capacities.
pub(crate) fn bake_bread_max(p: &mut Player) -> Result<(u32, u32)> {
    if p.supply.grain == 0 {
        return Err("no grain to bake".into());
    }
    let mut left = p.supply.grain;
    let mut allocation = Vec::new();
    for (improvement, capacity) in [(Improvement::ClayOven, 1), (Improvement::StoneOven, 2)] {
        if p.improvements.contains(&improvement) && left > 0 {
            let grain = left.min(capacity);
            left -= grain;
            allocation.push(BakeAllocation { improvement, grain });
        }
    }
    if left > 0 {
        let card = p
            .improvements
            .iter()
            .copied()
            .find(|i| matches!(i, Improvement::Hearth4 | Improvement::Hearth5))
            .or_else(|| {
                p.improvements
                    .iter()
                    .copied()
                    .find(|i| matches!(i, Improvement::Fireplace2 | Improvement::Fireplace3))
            });
        if let Some(improvement) = card {
            allocation.push(BakeAllocation {
                improvement,
                grain: left,
            });
        }
    }
    if allocation.is_empty() {
        return Err("no baking improvement available".into());
    }
    let grain_baked = allocation.iter().map(|a| a.grain).sum();
    // Food is measured from the canonical `bake_allocated` rates rather than
    // re-deriving them, so the two can never drift apart.
    let food_before = p.supply.get(Good::Food);
    bake_allocated(p, &allocation)?;
    let food_baked = p.supply.get(Good::Food) - food_before;
    Ok((grain_baked, food_baked))
}

#[cfg(test)]
mod c053_gypsys_crock_tests {
    use super::*;

    #[test]
    fn c053_grants_bonus_food_when_two_grain_are_baked_on_a_fireplace() {
        let mut p = Player::new(0, 0);
        p.improvements.push(Improvement::Fireplace2);
        p.played_cards.push("C053".into());
        p.supply.grain = 3;
        bake_allocated(
            &mut p,
            &[BakeAllocation {
                improvement: Improvement::Fireplace2,
                grain: 2,
            }],
        )
        .unwrap();
        // 2 grain -> 4 food plus the C053 batch bonus of 1 (C053-normal).
        assert_eq!(p.supply.grain, 1);
        assert_eq!(p.supply.food, 5);
    }

    #[test]
    fn c053_does_not_fire_for_one_baked_grain_or_oven_baking() {
        let mut single = Player::new(0, 0);
        single.improvements.push(Improvement::Fireplace2);
        single.played_cards.push("C053".into());
        single.supply.grain = 2;
        bake_allocated(
            &mut single,
            &[BakeAllocation {
                improvement: Improvement::Fireplace2,
                grain: 1,
            }],
        )
        .unwrap();
        // One grain converted alone is not a batch of 2 (C053-one-good).
        assert_eq!(single.supply.grain, 1);
        assert_eq!(single.supply.food, 2);

        let mut oven = Player::new(0, 0);
        oven.improvements.push(Improvement::StoneOven);
        oven.played_cards.push("C053".into());
        oven.supply.grain = 3;
        bake_allocated(
            &mut oven,
            &[BakeAllocation {
                improvement: Improvement::StoneOven,
                grain: 2,
            }],
        )
        .unwrap();
        // Ovens carry no bowl icon: 2 grain -> 8 food with no C053 bonus.
        assert_eq!(oven.supply.grain, 1);
        assert_eq!(oven.supply.food, 8);
    }
}

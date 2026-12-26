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

pub(crate) fn can_bake_registered(set: &crate::cards::CardSet, p: &Player) -> bool {
    p.supply.grain > 0 && crate::baking_capability::owned_baking_count(set, p) > 0
}

pub(super) fn can_bake(p: &Player) -> bool {
    p.supply.grain > 0
        && p.improvements.iter().any(|&improvement| {
            crate::baking_capability::major_baking_profile(improvement).is_some()
        })
}

/// Execute an explicit allocation from the existing physical market.
/// The typed quote core can represent minor slots separately, but this public
/// legacy allocation cannot accidentally create or claim one.
pub(super) fn bake_allocated(p: &mut Player, allocation: &[BakeAllocation]) -> Result<()> {
    use crate::baking_capability::{quote_baking, BakingSource};
    let quote = quote_baking(
        allocation
            .iter()
            .map(|entry| (BakingSource::Major(entry.improvement), entry.grain)),
        |source| match source {
            BakingSource::Major(improvement) => p.improvements.contains(&improvement),
            BakingSource::Minor(_) => false,
        },
    )?;
    apply_baking_quote(p, quote)
}

/// Typed source allocation, for the future ordinary/granted bake router.
/// Ownership is checked from the exact CardSet, not a client-supplied list.
/// Until that router is connected, no normal deal exposes minor ovens.
pub(crate) fn bake_registered_sources(
    set: &crate::cards::CardSet,
    p: &mut Player,
    allocation: &[crate::baking_capability::BakingSourceAllocation],
) -> Result<()> {
    let quote = crate::baking_capability::quote_baking(
        allocation.iter().map(|entry| (entry.source, entry.grain)),
        |source| crate::baking_capability::owns_baking_source(set, p, source),
    )?;
    apply_baking_quote(p, quote)
}

impl Game {
    /// Pure typed source quote of an actual owner's current registered ovens.
    /// This is not a work action or a grant and cannot mutate the live game.
    pub fn preview_registered_baking(
        &self,
        player: usize,
        allocation: &[crate::baking_capability::BakingSourceAllocation],
    ) -> Result<Player> {
        let mut projected = self
            .public
            .players
            .get(player)
            .ok_or("invalid baking owner")?
            .clone();
        bake_registered_sources(self.card_set.card_set(), &mut projected, allocation)?;
        Ok(projected)
    }
}

fn apply_baking_quote(p: &mut Player, quote: crate::baking_capability::BakingQuote) -> Result<()> {
    let total = quote.grain;
    let food = quote.food;
    let cooking_grain = quote.cooking_grain;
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
    // C053 三つ足やかん (Gypsy's Crock): grain baked on a cooking improvement
    // (fireplace / cooking hearth, the pot-icon improvements) counts as goods
    // converted to food, so one baking action's cooking-improvement grain
    // forms one simultaneous batch. Grain baked on an oven (ClayOven /
    // StoneOven, no pot icon) never counts: the printed card requires a
    // cooking improvement.
    crate::d_round_and_cooking_ops::apply_gypsy_crock_bonus(p, cooking_grain);
    // B029 料理教室: baking bread is the pot-improvement half of the printed
    // same-turn pair (the printed definition lists パンを焼く). This is the
    // single conversion choke point, so every bake route — sow/buy/renovate
    // work details, granted bake actions, harvest-feeding A061 bakes and the
    // non-harvest round-end bake — records here; the non-turn routes are dead
    // for the award because the per-turn flags are cleared at
    // `prepare_pre_harvest` and every turn boundary.
    crate::special_rule_cards_ops::cookery_lesson_note_pot_improvement_use(p);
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
    for improvement in [Improvement::ClayOven, Improvement::StoneOven] {
        let capacity = crate::baking_capability::major_baking_profile(improvement)
            .expect("physical oven profile")
            .max_grain;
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

/// The legacy A024 confirmation still means bake as much as possible.
/// Prefer finite higher-value slots before unlimited cooking improvements,
/// preserving the legacy physical-only path and one conversion receipt.
pub(crate) fn bake_registered_max(
    set: &crate::cards::CardSet,
    p: &mut Player,
) -> Result<(u32, u32)> {
    use crate::baking_capability::{owned_baking_sources, BakingSource, BakingSourceAllocation};
    let mut sources = owned_baking_sources(&set.definitions, p);
    if !sources
        .iter()
        .any(|source| matches!(source, BakingSource::Minor(_)))
    {
        return bake_bread_max(p);
    }
    sources.sort_by_key(|source| {
        let profile = source.profile().expect("owned baking source");
        (
            profile.max_grain == u32::MAX,
            std::cmp::Reverse(profile.food_per_grain),
        )
    });
    let mut left = p.supply.grain;
    let mut allocation = Vec::new();
    for source in sources {
        let grain = left.min(source.profile().expect("owned baking source").max_grain);
        if grain > 0 {
            allocation.push(BakingSourceAllocation { source, grain });
            left -= grain;
        }
    }
    if allocation.is_empty() {
        return Err("no registered grain baking available".into());
    }
    let grain_baked = p.supply.grain - left;
    let before = p.supply.food;
    bake_registered_sources(set, p, &allocation)?;
    Ok((grain_baked, p.supply.food - before))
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
    for improvement in [Improvement::ClayOven, Improvement::StoneOven] {
        let capacity = crate::baking_capability::major_baking_profile(improvement)
            .expect("physical oven profile")
            .max_grain;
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

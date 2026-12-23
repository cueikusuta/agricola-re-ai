//! Immediate tiered exchange + card-as-field, harvest/scoring pair conversion,
//! non-double-counted resource-pair scoring, and cattle-space scoring (`B141`, `E132`, `C133`, `C134`).

use crate::model::{Good, Supply};

fn add_good(supply: &mut Supply, good: Good, amount: u32) {
    let current = supply.get(good);
    supply.set(good, current.saturating_add(amount));
}

/// Tiered clay-to-grain exchange options on play for `B141` Field Caretaker (畑の世話人).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldCaretakerTier {
    /// Pay 0 clay -> gain 1 grain.
    Clay0ForGrain1,
    /// Pay 1 clay -> gain 2 grain.
    Clay1ForGrain2,
    /// Pay 3 clay -> gain 3 grain.
    Clay3ForGrain3,
}

impl FieldCaretakerTier {
    pub fn clay_cost(self) -> u32 {
        match self {
            Self::Clay0ForGrain1 => 0,
            Self::Clay1ForGrain2 => 1,
            Self::Clay3ForGrain3 => 3,
        }
    }

    pub fn grain_gain(self) -> u32 {
        match self {
            Self::Clay0ForGrain1 => 1,
            Self::Clay1ForGrain2 => 2,
            Self::Clay3ForGrain3 => 3,
        }
    }
}

/// Result of playing `B141` Field Caretaker (畑の世話人).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FieldCaretakerOutcome {
    pub clay_paid: u32,
    pub grain_gained: u32,
    /// `B141` always acts as 1 additional field space once played.
    pub grants_card_field: bool,
}

/// Applies `B141` Field Caretaker (畑の世話人) on play.
///
/// Immediately exchanges 0/1/3 clay for 1/2/3 grain (or skips if `tier` is `None`),
/// and marks the card itself as 1 extra field (`grants_card_field = true`).
pub fn apply_b141_field_caretaker_on_play(
    tier: Option<FieldCaretakerTier>,
    supply: &mut Supply,
) -> Result<FieldCaretakerOutcome, String> {
    if let Some(t) = tier {
        let cost = t.clay_cost();
        let gain = t.grain_gain();
        if cost > 0 {
            supply.pay(Good::Clay, cost)?;
        }
        add_good(supply, Good::Grain, gain);
        Ok(FieldCaretakerOutcome {
            clay_paid: cost,
            grain_gained: gain,
            grants_card_field: true,
        })
    } else {
        Ok(FieldCaretakerOutcome {
            clay_paid: 0,
            grain_gained: 0,
            grants_card_field: true,
        })
    }
}

/// Applies `E132` Vegetable Lover (野菜愛好家) harvest conversion.
///
/// Once per harvest, if `use_conversion` is true, pays 1 grain + 1 vegetable and grants 6 food.
pub fn apply_e132_vegetable_lover_harvest(
    use_conversion: bool,
    supply: &mut Supply,
) -> Result<u32, String> {
    if !use_conversion {
        return Ok(0);
    }
    if supply.get(Good::Grain) < 1 || supply.get(Good::Vegetable) < 1 {
        return Err("E132 harvest conversion requires 1 grain and 1 vegetable".to_string());
    }
    supply.pay(Good::Grain, 1)?;
    supply.pay(Good::Vegetable, 1)?;
    add_good(supply, Good::Food, 6);
    Ok(6)
}

/// Applies `E132` Vegetable Lover (野菜愛好家) end-game scoring conversion.
///
/// Once at end scoring, converts `pairs` (`0..=3`) of `[grain + vegetable]` into `2 * pairs` bonus points.
pub fn apply_e132_vegetable_lover_scoring(pairs: u32, supply: &mut Supply) -> Result<i32, String> {
    if pairs > 3 {
        return Err(format!(
            "E132 end scoring converts at most 3 grain+vegetable pairs, got {pairs}"
        ));
    }
    if pairs == 0 {
        return Ok(0);
    }
    if supply.get(Good::Grain) < pairs || supply.get(Good::Vegetable) < pairs {
        return Err(format!(
            "insufficient grain/vegetable for {pairs} E132 scoring pairs"
        ));
    }
    supply.pay(Good::Grain, pairs)?;
    supply.pay(Good::Vegetable, pairs)?;
    Ok((pairs * 2) as i32)
}

/// Outcome of resolving `C133` Soldier (兵士) end-game scoring.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SoldierScoringOutcome {
    pub pairs_scored: u32,
    pub bonus_points: i32,
    pub remaining_stone_for_other_scoring: u32,
    pub remaining_wood_for_other_scoring: u32,
}

/// Number of `[1 stone + 1 wood]` pairs available in `supply` for `C133` Soldier (兵士).
///
/// The printed effect is automatic (spec `optional: false`,
/// `decision_owner: none`), so at scoring every available pair is spent from
/// the shared scoring pool. The paired resources stay in the player's real
/// stock — E124's per-wood/per-stone penalty still applies to them (BGA
/// developer answer #101927, docs/rule-decisions.md) — while other positive
/// scoring sources must read the pool after the pairs
/// (`crate::cards::supply_after_soldier_pairs`).
pub fn available_stone_wood_pairs(supply: &Supply) -> u32 {
    supply.get(Good::Stone).min(supply.get(Good::Wood))
}

/// Resolves `C133` Soldier (兵士) end-game scoring.
///
/// Awards 1 bonus point per `[1 stone + 1 wood]` pair in `supply` (up to `requested_pairs`,
/// or all available pairs when `requested_pairs` is `None`). Because resources scored by `C133`
/// cannot score additional bonus points elsewhere, the scored stone and wood are deducted from
/// `scoring_pool_supply` so downstream scoring cards cannot double-count them.
pub fn apply_c133_soldier_scoring(
    requested_pairs: Option<u32>,
    scoring_pool_supply: &mut Supply,
) -> Result<SoldierScoringOutcome, String> {
    let available = available_stone_wood_pairs(scoring_pool_supply);
    let pairs = match requested_pairs {
        Some(n) if n > available => {
            return Err(format!(
                "C133 requested {n} stone+wood pairs, only {available} available"
            ));
        }
        Some(n) => n,
        None => available,
    };

    if pairs > 0 {
        scoring_pool_supply.pay(Good::Stone, pairs)?;
        scoring_pool_supply.pay(Good::Wood, pairs)?;
    }

    Ok(SoldierScoringOutcome {
        pairs_scored: pairs,
        bonus_points: pairs as i32,
        remaining_stone_for_other_scoring: scoring_pool_supply.get(Good::Stone),
        remaining_wood_for_other_scoring: scoring_pool_supply.get(Good::Wood),
    })
}

/// Computes `C134` Cattle Prince (牛の王子) end-game bonus points.
///
/// Awards 1 bonus point for each farm space (including rooms/pet spaces, pastures, and stables)
/// that currently holds at least 1 cattle.
pub fn score_c134_cattle_prince(cattle_per_farm_space: &[u32]) -> i32 {
    cattle_per_farm_space
        .iter()
        .filter(|&&count| count >= 1)
        .count() as i32
}

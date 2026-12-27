//! Stock-threshold mandatory/optional conversion, card-stored cache with fixed release
//! rounds, immediate crop purchase + card field, and harvest clay conversion
//! (`A048`, `A081`, `B113`, `E039`).

use crate::model::{Good, Supply};
use serde::{Deserialize, Serialize};

fn add_good(supply: &mut Supply, good: Good, amount: u32) {
    let current = supply.get(good);
    supply.set(good, current.saturating_add(amount));
}

/// Outcome of resolving `A048` Shaving Horse (削り馬) after adding wood to stock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShavingHorseOutcome {
    /// Wood stock after deposit was `< 5`, or no wood was deposited; no conversion available.
    NotTriggered,
    /// Wood stock was `5..=6` and player declined the optional conversion.
    SkippedOptional,
    /// Exchanged 1 wood for 3 food (either optional at `5..=6` or mandatory at `>= 7`).
    Converted { mandatory: bool },
}

/// Applies `A048` Shaving Horse (削り馬) whenever `wood_deposited >= 1` is added to `supply`.
///
/// After the deposit (assumed already reflected in `supply`):
/// - If `wood < 5`: does not trigger.
/// - If `5 <= wood <= 6`: exchanges 1 wood for 3 food if `accept_optional` is `true`.
/// - If `wood >= 7`: **must** exchange 1 wood for 3 food regardless of `accept_optional`.
pub fn apply_a048_shaving_horse_after_wood_deposit(
    wood_deposited: u32,
    accept_optional: bool,
    supply: &mut Supply,
) -> Result<ShavingHorseOutcome, String> {
    if wood_deposited == 0 {
        return Ok(ShavingHorseOutcome::NotTriggered);
    }
    let current_wood = supply.get(Good::Wood);
    if current_wood < 5 {
        return Ok(ShavingHorseOutcome::NotTriggered);
    }
    if current_wood >= 7 {
        supply.pay(Good::Wood, 1)?;
        add_good(supply, Good::Food, 3);
        return Ok(ShavingHorseOutcome::Converted { mandatory: true });
    }
    if !accept_optional {
        return Ok(ShavingHorseOutcome::SkippedOptional);
    }
    supply.pay(Good::Wood, 1)?;
    add_good(supply, Good::Food, 3);
    Ok(ShavingHorseOutcome::Converted { mandatory: false })
}

/// Accumulation spaces that trigger `A081` Temporary Storage (一時保管庫).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StorageTriggerAccumSpace {
    Clay,
    Reed,
    Stone,
}

/// Card-stored resource cache for `A081` Temporary Storage (一時保管庫).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TemporaryStorageCard {
    pub wood: u32,
    pub clay: u32,
    pub reed: u32,
}

impl TemporaryStorageCard {
    pub fn new() -> Self {
        Self::default()
    }

    /// Places 1 wood / clay / reed onto the card when using a Clay / Reed / Stone
    /// accumulation space respectively.
    pub fn on_use_accum_space(&mut self, space: StorageTriggerAccumSpace) -> Good {
        match space {
            StorageTriggerAccumSpace::Clay => {
                self.wood += 1;
                Good::Wood
            }
            StorageTriggerAccumSpace::Reed => {
                self.clay += 1;
                Good::Clay
            }
            StorageTriggerAccumSpace::Stone => {
                self.reed += 1;
                Good::Reed
            }
        }
    }

    /// At the start of rounds 7, 11, and 14, transfers all goods on the card into `supply`.
    pub fn collect_at_round_start(&mut self, round: u8, supply: &mut Supply) -> Vec<(Good, u32)> {
        if !matches!(round, 7 | 11 | 14) {
            return Vec::new();
        }
        let mut moved = Vec::new();
        if self.wood > 0 {
            add_good(supply, Good::Wood, self.wood);
            moved.push((Good::Wood, self.wood));
            self.wood = 0;
        }
        if self.clay > 0 {
            add_good(supply, Good::Clay, self.clay);
            moved.push((Good::Clay, self.clay));
            self.clay = 0;
        }
        if self.reed > 0 {
            add_good(supply, Good::Reed, self.reed);
            moved.push((Good::Reed, self.reed));
            self.reed = 0;
        }
        moved
    }
}

/// Optional on-play purchase for `B113` Seedbed Caretaker (苗床の管理人).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeedbedCaretakerChoice {
    Skip,
    BuyGrainFor1Food,
    BuyVegetableFor3Food,
}

/// Outcome of playing `B113` Seedbed Caretaker (苗床の管理人).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeedbedCaretakerOutcome {
    pub purchased: Option<(Good, u32)>,
    /// `B113` always acts as 1 additional field space once played.
    pub grants_card_field: bool,
}

/// Applies `B113` Seedbed Caretaker (苗床の管理人) on play.
pub fn apply_b113_seedbed_caretaker_on_play(
    choice: SeedbedCaretakerChoice,
    supply: &mut Supply,
) -> Result<SeedbedCaretakerOutcome, String> {
    let purchased = match choice {
        SeedbedCaretakerChoice::Skip => None,
        SeedbedCaretakerChoice::BuyGrainFor1Food => {
            supply.pay(Good::Food, 1)?;
            add_good(supply, Good::Grain, 1);
            Some((Good::Grain, 1))
        }
        SeedbedCaretakerChoice::BuyVegetableFor3Food => {
            supply.pay(Good::Food, 3)?;
            add_good(supply, Good::Vegetable, 1);
            Some((Good::Vegetable, 1))
        }
    };
    Ok(SeedbedCaretakerOutcome {
        purchased,
        grants_card_field: true,
    })
}

/// Optional once-per-harvest clay conversion for `E039` Paintbrush (絵筆).
///
/// Carried plan-driven by `FeedingPlan::e039_paintbrush` (Issue #3362), so
/// the choice serializes with the harvest plan; `Skip` is the declined
/// default and is omitted from save JSON by the plan field's
/// `skip_serializing_if` (the A061 byte-identical pattern).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaintbrushChoice {
    #[default]
    Skip,
    Clay1ForFood2,
    Clay1ForBonus1,
}

/// Outcome of resolving `E039` Paintbrush (絵筆) during a harvest.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PaintbrushOutcome {
    pub clay_paid: u32,
    pub food_gained: u32,
    pub bonus_points_gained: i32,
}

/// Applies `E039` Paintbrush (絵筆) during a harvest (at most 1 clay -> 2 food or 1 bonus point).
pub fn apply_e039_paintbrush_harvest(
    choice: PaintbrushChoice,
    supply: &mut Supply,
) -> Result<PaintbrushOutcome, String> {
    match choice {
        PaintbrushChoice::Skip => Ok(PaintbrushOutcome::default()),
        PaintbrushChoice::Clay1ForFood2 => {
            supply.pay(Good::Clay, 1)?;
            add_good(supply, Good::Food, 2);
            Ok(PaintbrushOutcome {
                clay_paid: 1,
                food_gained: 2,
                bonus_points_gained: 0,
            })
        }
        PaintbrushChoice::Clay1ForBonus1 => {
            supply.pay(Good::Clay, 1)?;
            Ok(PaintbrushOutcome {
                clay_paid: 1,
                food_gained: 0,
                bonus_points_gained: 1,
            })
        }
    }
}

//! Unified per-card single-type counter foundation (Issue #595 — unblocks 21 cards).
//!
//! Supports all four card-counter archetypes under a single serializable ledger:
//! 1. **Consumption counters** (B019/B021/B048/B055/C019/C075/C115/C120/D020/D118/E027/E056/E074)
//!    including isolated fence stocks (E074) and field-tile stocks (B019).
//! 2. **Threshold auto-triggers**:
//!    - Reach 0 -> `FamilyGrowthWithoutRoom` (B021)
//!    - Reach 4 -> forced exchange + on-card wild-boar housing slot (C148)
//!    - Reach 3 -> collect all accumulated goods (D158)
//! 3. **Non-consuming reference multipliers** (E031/E038/E051/E052/E110).
//! 4. **Bidirectional increment/decrement toggle** (E162 Entrepreneur).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::model::{Good, Supply};

/// Kind of token stored on a card counter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardCounterKind {
    Good(Good),
    Fence,
    FieldTile,
    WildBoarSlot,
}

/// Effect triggered automatically when a counter crosses its configured threshold.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThresholdEffect {
    FamilyGrowthWithoutRoom,
    ForceExchangeForCardBoarSlot,
    CollectAllToSupply,
}

/// Threshold rule attached to a card counter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThresholdRule {
    OnZero(ThresholdEffect),
    OnReach {
        target: u32,
        effect: ThresholdEffect,
    },
}

/// Direction for bidirectional card-counter toggle cards (e.g. E162).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToggleDirection {
    /// Move 1 unit from player supply onto the card.
    MoveFromSupplyToCard,
    /// Discard 1 unit from the card.
    DiscardFromCard,
}

/// State of a single card's counter.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardCounterEntry {
    pub card_id: String,
    pub kind: CardCounterKind,
    pub count: u32,
    pub cap: Option<u32>,
    /// True when tokens are isolated from the player's normal supply (e.g. E074 fences).
    pub isolated_from_supply: bool,
    /// On-card wild-boar housing capacity unlocked (e.g. C148).
    pub boar_housing_slots: u8,
    pub threshold: Option<ThresholdRule>,
    pub threshold_fired_count: u32,
}

/// Outcome of mutating a card counter.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CounterMutationOutcome {
    pub card_id: String,
    pub new_count: u32,
    pub delta_applied: i64,
    pub triggered_effect: Option<ThresholdEffect>,
    pub collected_amount: u32,
}

/// Per-player ledger storing all card-level counters.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardCounterLedger {
    entries: BTreeMap<String, CardCounterEntry>,
}

impl CardCounterLedger {
    pub fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }

    pub fn init_counter(
        &mut self,
        card_id: impl Into<String>,
        kind: CardCounterKind,
        initial_count: u32,
        cap: Option<u32>,
        isolated_from_supply: bool,
        threshold: Option<ThresholdRule>,
    ) {
        let id = card_id.into();
        let clamped = match cap {
            Some(limit) => initial_count.min(limit),
            None => initial_count,
        };
        self.entries.insert(
            id.clone(),
            CardCounterEntry {
                card_id: id,
                kind,
                count: clamped,
                cap,
                isolated_from_supply,
                boar_housing_slots: 0,
                threshold,
                threshold_fired_count: 0,
            },
        );
    }

    pub fn get(&self, card_id: &str) -> Option<&CardCounterEntry> {
        self.entries.get(card_id)
    }

    pub fn count_of(&self, card_id: &str) -> u32 {
        self.entries.get(card_id).map(|e| e.count).unwrap_or(0)
    }

    /// Non-consuming reference multiplier (E031/E038/E051/E052/E110).
    pub fn reference_scaled(&self, card_id: &str, per_token: u32) -> u32 {
        self.count_of(card_id).saturating_mul(per_token)
    }

    /// Adds up to `amount` tokens (respecting optional `cap`) and evaluates `OnReach` thresholds.
    pub fn add_or_refill(
        &mut self,
        card_id: &str,
        amount: u32,
    ) -> Result<CounterMutationOutcome, String> {
        let entry = self
            .entries
            .get_mut(card_id)
            .ok_or_else(|| format!("card counter '{card_id}' not initialized"))?;
        let before = entry.count;
        let next = before.saturating_add(amount);
        entry.count = match entry.cap {
            Some(limit) => next.min(limit),
            None => next,
        };
        let added = entry.count.saturating_sub(before);

        let mut triggered_effect = None;
        let mut collected_amount = 0;
        if let Some(ThresholdRule::OnReach { target, effect }) = entry.threshold {
            if entry.count >= target {
                triggered_effect = Some(effect);
                entry.threshold_fired_count = entry.threshold_fired_count.saturating_add(1);
                match effect {
                    ThresholdEffect::ForceExchangeForCardBoarSlot => {
                        entry.count = entry.count.saturating_sub(target);
                        entry.boar_housing_slots = entry.boar_housing_slots.saturating_add(1);
                    }
                    ThresholdEffect::CollectAllToSupply => {
                        collected_amount = entry.count;
                        entry.count = 0;
                    }
                    ThresholdEffect::FamilyGrowthWithoutRoom => {}
                }
            }
        }

        Ok(CounterMutationOutcome {
            card_id: entry.card_id.clone(),
            new_count: entry.count,
            delta_applied: i64::from(added),
            triggered_effect,
            collected_amount,
        })
    }

    /// Consumes `amount` tokens from `card_id`, failing if insufficient, and evaluates `OnZero`.
    pub fn consume(
        &mut self,
        card_id: &str,
        amount: u32,
    ) -> Result<CounterMutationOutcome, String> {
        let entry = self
            .entries
            .get_mut(card_id)
            .ok_or_else(|| format!("card counter '{card_id}' not initialized"))?;
        if amount == 0 {
            return Err("consume amount must be > 0".to_string());
        }
        if entry.count < amount {
            return Err(format!(
                "card counter '{card_id}' has {} < requested {amount}",
                entry.count
            ));
        }
        entry.count -= amount;

        let mut triggered_effect = None;
        if entry.count == 0 {
            if let Some(ThresholdRule::OnZero(effect)) = entry.threshold {
                triggered_effect = Some(effect);
                entry.threshold_fired_count = entry.threshold_fired_count.saturating_add(1);
            }
        }

        Ok(CounterMutationOutcome {
            card_id: entry.card_id.clone(),
            new_count: entry.count,
            delta_applied: -i64::from(amount),
            triggered_effect,
            collected_amount: 0,
        })
    }

    /// Bidirectional toggle step (E162 Entrepreneur): moves 1 `Good` from `supply`
    /// onto the card or discards 1 from the card. Returns the list of building
    /// resource types currently missing (`== 0`) in `supply`.
    pub fn apply_toggle_step(
        &mut self,
        card_id: &str,
        direction: ToggleDirection,
        supply: &mut Supply,
    ) -> Result<Vec<Good>, String> {
        let entry = self
            .entries
            .get_mut(card_id)
            .ok_or_else(|| format!("card counter '{card_id}' not initialized"))?;
        let good = match entry.kind {
            CardCounterKind::Good(g) => g,
            other => {
                return Err(format!(
                    "toggle_step requires CardCounterKind::Good, got {other:?}"
                ));
            }
        };

        match direction {
            ToggleDirection::MoveFromSupplyToCard => {
                supply.pay(good, 1)?;
                entry.count = entry.count.saturating_add(1);
            }
            ToggleDirection::DiscardFromCard => {
                if entry.count == 0 {
                    return Err(format!("card counter '{card_id}' is empty, cannot discard"));
                }
                entry.count -= 1;
            }
        }

        let missing_building_goods: Vec<Good> = [Good::Wood, Good::Clay, Good::Reed, Good::Stone]
            .into_iter()
            .filter(|&g| supply.get(g) == 0)
            .collect();
        Ok(missing_building_goods)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn b021_consumption_triggers_family_growth_on_zero() {
        let mut ledger = CardCounterLedger::new();
        ledger.init_counter(
            "B021",
            CardCounterKind::Good(Good::Food),
            2,
            Some(2),
            false,
            Some(ThresholdRule::OnZero(
                ThresholdEffect::FamilyGrowthWithoutRoom,
            )),
        );

        let first = ledger.consume("B021", 1).expect("consume 1");
        assert_eq!(first.new_count, 1);
        assert_eq!(first.triggered_effect, None);

        let second = ledger.consume("B021", 1).expect("consume last");
        assert_eq!(second.new_count, 0);
        assert_eq!(
            second.triggered_effect,
            Some(ThresholdEffect::FamilyGrowthWithoutRoom)
        );
        assert!(ledger.consume("B021", 1).is_err());
    }

    #[test]
    fn c148_and_d158_on_reach_thresholds_and_boar_slot_generation() {
        let mut ledger = CardCounterLedger::new();
        ledger.init_counter(
            "C148",
            CardCounterKind::Good(Good::Food),
            0,
            None,
            false,
            Some(ThresholdRule::OnReach {
                target: 4,
                effect: ThresholdEffect::ForceExchangeForCardBoarSlot,
            }),
        );
        ledger.init_counter(
            "D158",
            CardCounterKind::Good(Good::Grain),
            0,
            None,
            false,
            Some(ThresholdRule::OnReach {
                target: 3,
                effect: ThresholdEffect::CollectAllToSupply,
            }),
        );

        let r1 = ledger.add_or_refill("C148", 3).expect("add 3");
        assert_eq!(r1.triggered_effect, None);
        let r2 = ledger.add_or_refill("C148", 1).expect("reach 4");
        assert_eq!(
            r2.triggered_effect,
            Some(ThresholdEffect::ForceExchangeForCardBoarSlot)
        );
        assert_eq!(r2.new_count, 0);
        assert_eq!(ledger.get("C148").expect("c148").boar_housing_slots, 1);

        let d = ledger.add_or_refill("D158", 3).expect("reach 3");
        assert_eq!(
            d.triggered_effect,
            Some(ThresholdEffect::CollectAllToSupply)
        );
        assert_eq!(d.collected_amount, 3);
        assert_eq!(d.new_count, 0);
    }

    #[test]
    fn e074_isolated_fences_reference_multiplier_and_e162_toggle() {
        let mut ledger = CardCounterLedger::new();
        ledger.init_counter("E074", CardCounterKind::Fence, 4, Some(4), true, None);
        assert!(ledger.get("E074").expect("e074").isolated_from_supply);
        assert_eq!(ledger.reference_scaled("E074", 2), 8);
        ledger.consume("E074", 2).expect("free fences");
        assert_eq!(ledger.count_of("E074"), 2);

        ledger.init_counter(
            "E162",
            CardCounterKind::Good(Good::Food),
            0,
            None,
            false,
            None,
        );
        let mut supply = Supply {
            food: 2,
            wood: 1,
            ..Supply::default()
        };
        let missing = ledger
            .apply_toggle_step("E162", ToggleDirection::MoveFromSupplyToCard, &mut supply)
            .expect("move to card");
        assert_eq!(supply.food, 1);
        assert_eq!(ledger.count_of("E162"), 1);
        assert_eq!(missing, vec![Good::Clay, Good::Reed, Good::Stone]);

        ledger
            .apply_toggle_step("E162", ToggleDirection::DiscardFromCard, &mut supply)
            .expect("discard from card");
        assert_eq!(ledger.count_of("E162"), 0);

        let json = serde_json::to_string(&ledger).expect("serialize");
        let parsed: CardCounterLedger = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(parsed, ledger);
    }
}

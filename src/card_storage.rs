//! V07 Card-Local Storage, Ordered LIFO Stacks, Irretrievable Banks,
//! Unique/Pair Collections, Non-Resource Tokens, and Threshold/Empty Triggers
//! (`docs/vocab-design/card-storage-and-stacks.md` §4.2–§4.5).
//!
//! Design invariants:
//! - Storage items (`bag`, `irretrievable_bank`, `stack`, `unique_types`,
//!   `pairs`, `tokens`) are strictly separated from `Player::supply`, standard
//!   end-game crop/farm scoring, and `CardAnimalHolding` (§4.5).
//! - `irretrievable_bank` enforces owner-supply deduction on deposit and forbids
//!   normal withdrawal to `Player::supply` at the API level (§4.4).
//! - `stack` stores items bottom-to-top (`index 0` = bottom, `last()` = top) and
//!   rolls back atomically if combined supply payment fails (§4.3).
//! - Threshold flushes subtract/clear the counter directly so repeated cycles
//!   (e.g., D158 3 -> 0 -> 3 -> 0) fire indefinitely without synthetic `fired_key`
//!   entries in resource maps (§4.4, F4/F8).

use crate::model::{Animal, Good, Player};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// An item stored inside a card's ordered LIFO stack or unique collection.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardStorageItem {
    Good(Good),
    Animal(Animal),
}

/// Non-resource game tokens held on a card (separates field tiles, fences,
/// stone rooms, and persons from `Good` counters; fixes F2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardTokenKind {
    /// Unplowed field tiles held on a card (e.g., B019, C019, D020).
    FieldTile,
    /// Unbuilt personal fences held on a card (e.g., E074).
    Fence,
    /// Unbuilt stone room token held on a card (e.g., C087).
    StoneRoom,
    /// Person token held on a card (e.g., D103, pending U8).
    Person,
}

/// How `flush_bag_threshold` clears the counter when `bag_count(good) >= threshold`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FlushMode {
    /// Subtract exactly `threshold` per firing (repeats while `>= threshold`).
    ExactThreshold,
    /// Clear the entire balance of `good` on firing (fires once per call).
    All,
}

/// Typed per-card storage state stored in `PublicState::card_storage` (§4.2 Option B).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardStorageState {
    /// Unordered retrievable goods (e.g., B048, B055, C075, C081, C115, C120,
    /// D114, D118, D156, D158, E051, E056).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub bag: BTreeMap<Good, u32>,
    /// Irretrievable bank: goods deposited here cannot be withdrawn back to
    /// `Player::supply`; they can only be inspected or discarded to general
    /// supply (e.g., E027, E031, E038, E052, E110, E162).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub irretrievable_bank: BTreeMap<Good, u32>,
    /// Ordered LIFO stack: `index 0` = bottom, `last()` = top
    /// (e.g., A102, D126, E040, E103, E123).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stack: Vec<CardStorageItem>,
    /// Unique set of distinct goods/animals (e.g., D124, E134).
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub unique_types: BTreeSet<CardStorageItem>,
    /// Heterogeneous resource pairs stored on a card (e.g., C146).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pairs: Vec<(Good, Good)>,
    /// Non-resource tokens stored on a card (field tiles, fences, stone rooms, persons).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub tokens: BTreeMap<CardTokenKind, u32>,
    /// One-shot empty-trigger latch (e.g., B021), cleanly separated from resource maps (F8).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub empty_trigger_fired: bool,
}

impl CardStorageState {
    /// Returns `true` when all storage containers are empty AND the one-shot
    /// `empty_trigger_fired` latch is unset, meaning the map entry can be pruned.
    pub fn is_empty_for_pruning(&self) -> bool {
        self.bag.is_empty()
            && self.irretrievable_bank.is_empty()
            && self.stack.is_empty()
            && self.unique_types.is_empty()
            && self.pairs.is_empty()
            && self.tokens.is_empty()
            && !self.empty_trigger_fired
    }

    // -------------------------------------------------------------------------
    // A. Unordered retrievable bag
    // -------------------------------------------------------------------------

    pub fn bag_count(&self, good: Good) -> u32 {
        self.bag.get(&good).copied().unwrap_or(0)
    }

    pub fn bag_total(&self) -> u32 {
        self.bag.values().copied().sum()
    }

    /// Add `amount` of `good` from general supply into the bag.
    pub fn add_bag(&mut self, good: Good, amount: u32) -> Result<u32, String> {
        if amount == 0 {
            return Ok(self.bag_count(good));
        }
        let next = self
            .bag_count(good)
            .checked_add(amount)
            .ok_or_else(|| "card storage bag overflow".to_owned())?;
        self.bag.insert(good, next);
        Ok(next)
    }

    /// Top up `good` in the bag from general supply to `target` (B055 pattern).
    /// Returns the number of units actually added.
    pub fn restock_bag(&mut self, good: Good, target: u32) -> u32 {
        let current = self.bag_count(good);
        if current >= target {
            return 0;
        }
        let added = target - current;
        self.bag.insert(good, target);
        added
    }

    /// Move `amount` of `good` from the owner's personal supply into the bag.
    /// Fails closed without mutating either supply or bag if insufficient.
    pub fn add_bag_from_owner(
        &mut self,
        owner: &mut Player,
        good: Good,
        amount: u32,
    ) -> Result<u32, String> {
        if amount == 0 {
            return Ok(self.bag_count(good));
        }
        if owner.supply.get(good) < amount {
            return Err("insufficient owner supply for card storage".into());
        }
        let next = self
            .bag_count(good)
            .checked_add(amount)
            .ok_or_else(|| "card storage bag overflow".to_owned())?;
        owner.supply.pay(good, amount)?;
        self.bag.insert(good, next);
        Ok(next)
    }

    /// Take up to `amount` of `good` from the bag (removing the key on 0).
    /// Returns the actual quantity removed.
    pub fn take_bag(&mut self, good: Good, amount: u32) -> u32 {
        if amount == 0 {
            return 0;
        }
        let current = self.bag_count(good);
        let taken = current.min(amount);
        if taken == 0 {
            return 0;
        }
        let remaining = current - taken;
        if remaining == 0 {
            self.bag.remove(&good);
        } else {
            self.bag.insert(good, remaining);
        }
        taken
    }

    /// Take all units of `good` from the bag and return the removed count.
    pub fn take_all_bag(&mut self, good: Good) -> u32 {
        self.bag.remove(&good).unwrap_or(0)
    }

    /// Take up to `amount` of `good` from the bag and credit it to `owner.supply`.
    pub fn take_bag_to_owner(&mut self, owner: &mut Player, good: Good, amount: u32) -> u32 {
        let taken = self.take_bag(good, amount);
        if taken > 0 {
            owner.supply.gain(good, taken);
        }
        taken
    }

    // -------------------------------------------------------------------------
    // B. Irretrievable bank (no withdrawal to owner supply by API design)
    // -------------------------------------------------------------------------

    pub fn bank_count(&self, good: Good) -> u32 {
        self.irretrievable_bank.get(&good).copied().unwrap_or(0)
    }

    /// Deposit `amount` of `good` from general supply into the irretrievable bank
    /// (e.g., E052 Cubbyhole).
    pub fn deposit_to_bank_from_supply(&mut self, good: Good, amount: u32) -> Result<u32, String> {
        if amount == 0 {
            return Ok(self.bank_count(good));
        }
        let next = self
            .bank_count(good)
            .checked_add(amount)
            .ok_or_else(|| "card irretrievable bank overflow".to_owned())?;
        self.irretrievable_bank.insert(good, next);
        Ok(next)
    }

    /// Irreversibly move `amount` of `good` from `owner.supply` onto the card's
    /// bank (e.g., E027, E110, E162). Fails closed if `owner.supply.get(good) < amount` (F3).
    pub fn deposit_to_bank_from_owner(
        &mut self,
        owner: &mut Player,
        good: Good,
        amount: u32,
    ) -> Result<u32, String> {
        if amount == 0 {
            return Ok(self.bank_count(good));
        }
        if owner.supply.get(good) < amount {
            return Err("insufficient owner supply for irretrievable bank deposit".into());
        }
        let next = self
            .bank_count(good)
            .checked_add(amount)
            .ok_or_else(|| "card irretrievable bank overflow".to_owned())?;
        owner.supply.pay(good, amount)?;
        self.irretrievable_bank.insert(good, next);
        Ok(next)
    }

    /// Discard exactly `amount` of `good` from the irretrievable bank to the
    /// general supply (e.g., E027 burning 6 food, E162 burning 1 food).
    /// Fails closed if the bank holds fewer than `amount`.
    pub fn discard_from_bank(&mut self, good: Good, amount: u32) -> Result<u32, String> {
        if amount == 0 {
            return Ok(self.bank_count(good));
        }
        let current = self.bank_count(good);
        if current < amount {
            return Err("insufficient goods in irretrievable bank".into());
        }
        let remaining = current - amount;
        if remaining == 0 {
            self.irretrievable_bank.remove(&good);
        } else {
            self.irretrievable_bank.insert(good, remaining);
        }
        Ok(remaining)
    }

    // -------------------------------------------------------------------------
    // C. Ordered LIFO stack (bottom = index 0, top = last())
    // -------------------------------------------------------------------------

    /// Initialize or replace the stack from a bottom-to-top slice.
    pub fn init_stack_bottom_to_top(&mut self, items: impl IntoIterator<Item = CardStorageItem>) {
        self.stack = items.into_iter().collect();
    }

    pub fn push_stack(&mut self, item: CardStorageItem) {
        self.stack.push(item);
    }

    pub fn peek_top(&self) -> Option<CardStorageItem> {
        self.stack.last().copied()
    }

    pub fn pop_top(&mut self) -> Option<CardStorageItem> {
        self.stack.pop()
    }

    /// Predicate `card_storage_top_matches_gained` (E103 pattern).
    pub fn top_matches(&self, item: CardStorageItem) -> bool {
        self.peek_top() == Some(item)
    }

    /// Pop up to `max_pops` matching goods from the top of the LIFO stack to
    /// satisfy `required` cost entries, decrementing `required` in place.
    /// Stops as soon as the top item is not a needed `Good` or `max_pops` is hit.
    pub fn pop_top_for_payment(
        &mut self,
        required: &mut BTreeMap<Good, u32>,
        max_pops: usize,
    ) -> Vec<Good> {
        let mut used = Vec::new();
        while used.len() < max_pops {
            let Some(CardStorageItem::Good(top_good)) = self.peek_top() else {
                break;
            };
            let need = required.get(&top_good).copied().unwrap_or(0);
            if need == 0 {
                break;
            }
            self.stack.pop();
            if need == 1 {
                required.remove(&top_good);
            } else {
                required.insert(top_good, need - 1);
            }
            used.push(top_good);
        }
        used
    }

    /// Atomic payment helper (§4.3 rollback invariant): applies up to `max_pops`
    /// top-of-stack goods toward `cost`, then pays the remaining cost from
    /// `owner.supply`. If `owner.supply` cannot cover the remainder, NEITHER
    /// `self.stack` NOR `owner.supply` is mutated.
    pub fn apply_stack_payment_with_supply(
        &mut self,
        owner: &mut Player,
        cost: &BTreeMap<Good, u32>,
        max_pops: usize,
    ) -> Result<Vec<Good>, String> {
        let mut candidate_storage = self.clone();
        let mut remaining = cost.clone();
        let popped = candidate_storage.pop_top_for_payment(&mut remaining, max_pops);

        let mut candidate_supply = owner.supply.clone();
        for (good, amount) in remaining {
            if amount > 0 {
                candidate_supply.pay(good, amount)?;
            }
        }

        self.stack = candidate_storage.stack;
        owner.supply = candidate_supply;
        Ok(popped)
    }

    // -------------------------------------------------------------------------
    // D. Unique type collection (D124, E134) & heterogeneous pairs (C146)
    // -------------------------------------------------------------------------

    pub fn contains_unique(&self, item: CardStorageItem) -> bool {
        self.unique_types.contains(&item)
    }

    pub fn insert_unique(&mut self, item: CardStorageItem) -> bool {
        self.unique_types.insert(item)
    }

    /// Irreversibly place one unit of `good` from `owner.supply` into the unique
    /// set (D124 pattern). Fails closed if already present or unaffordable.
    pub fn insert_unique_from_owner(
        &mut self,
        owner: &mut Player,
        good: Good,
    ) -> Result<(), String> {
        let item = CardStorageItem::Good(good);
        if self.unique_types.contains(&item) {
            return Err("good already present in card unique set".into());
        }
        owner.supply.pay(good, 1)?;
        self.unique_types.insert(item);
        Ok(())
    }

    /// Count source `card_storage_distinct_types` (E134 / D124).
    pub fn distinct_type_count(&self) -> usize {
        self.unique_types.len()
    }

    pub fn push_pair(&mut self, a: Good, b: Good) {
        self.pairs.push((a, b));
    }

    pub fn pop_pair(&mut self) -> Option<(Good, Good)> {
        self.pairs.pop()
    }

    pub fn pair_count(&self) -> usize {
        self.pairs.len()
    }

    // -------------------------------------------------------------------------
    // E. Non-resource tokens (field tiles, fences, stone rooms, persons)
    // -------------------------------------------------------------------------

    pub fn token_count(&self, kind: CardTokenKind) -> u32 {
        self.tokens.get(&kind).copied().unwrap_or(0)
    }

    pub fn add_tokens(&mut self, kind: CardTokenKind, amount: u32) -> Result<u32, String> {
        if amount == 0 {
            return Ok(self.token_count(kind));
        }
        let next = self
            .token_count(kind)
            .checked_add(amount)
            .ok_or_else(|| "card token counter overflow".to_owned())?;
        self.tokens.insert(kind, next);
        Ok(next)
    }

    pub fn take_tokens(&mut self, kind: CardTokenKind, amount: u32) -> Result<u32, String> {
        if amount == 0 {
            return Ok(self.token_count(kind));
        }
        let current = self.token_count(kind);
        if current < amount {
            return Err("insufficient tokens on card".into());
        }
        let remaining = current - amount;
        if remaining == 0 {
            self.tokens.remove(&kind);
        } else {
            self.tokens.insert(kind, remaining);
        }
        Ok(remaining)
    }

    /// Move up to `max_amount` unbuilt fences from the player's remaining 15-fence
    /// personal reserve (`15 - built_fences - spent_fences - fences_already_on_cards`) onto this
    /// card as `CardTokenKind::Fence` (E074 / F2 / U10). Never mutates or inspects
    /// built board fences as a source.
    pub fn place_fences_from_personal_reserve(
        &mut self,
        owner: &Player,
        fences_already_on_cards: usize,
        max_amount: usize,
    ) -> usize {
        let remaining_reserve =
            (owner.fence_materials_remaining() as usize).saturating_sub(fences_already_on_cards);
        let to_place = remaining_reserve.min(max_amount);
        if to_place > 0 {
            let next = self.token_count(CardTokenKind::Fence) + to_place as u32;
            self.tokens.insert(CardTokenKind::Fence, next);
        }
        to_place
    }

    // -------------------------------------------------------------------------
    // F. Repeatable threshold flush (F4) & one-shot empty trigger (F8)
    // -------------------------------------------------------------------------

    /// Evaluates a threshold flush against `bag[good]` (§4.4).
    ///
    /// Returns `(flushes, total_removed)` after atomically subtracting/clearing
    /// the bag balance so subsequent `0 -> threshold` cycles keep firing cleanly.
    pub fn flush_bag_threshold(
        &mut self,
        good: Good,
        threshold: u32,
        mode: FlushMode,
    ) -> (u32, u32) {
        if threshold == 0 {
            return (0, 0);
        }
        let mut flushes = 0u32;
        let mut removed_total = 0u32;
        while self.bag_count(good) >= threshold {
            let removed = match mode {
                FlushMode::ExactThreshold => self.take_bag(good, threshold),
                FlushMode::All => self.take_all_bag(good),
            };
            removed_total = removed_total.saturating_add(removed);
            flushes += 1;
            if mode == FlushMode::All {
                break;
            }
        }
        (flushes, removed_total)
    }

    /// Evaluates a one-shot empty trigger (`before > 0 && after == 0 && !empty_trigger_fired`).
    /// Latches `empty_trigger_fired = true` on the first transition to zero (B021 / F8).
    pub fn check_and_fire_empty_trigger(&mut self, before: u32, after: u32) -> bool {
        if before > 0 && after == 0 && !self.empty_trigger_fired {
            self.empty_trigger_fired = true;
            true
        } else {
            false
        }
    }
}

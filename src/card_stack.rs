//! Card stacking mechanism: ordered stacks (LIFO) and token multisets on played cards.
//!
//! This module provides the shared infrastructure for cards that place resources/tokens
//! on themselves and later consume them. Two modes are supported:
//! - `CardStackMode::Stack` — ordered LIFO stack (bottom-to-top order matters)
//! - `CardStackMode::Multiset` — unordered token multiset (count per token type)
//!
//! The mechanism is deliberately generic: it stores `CardStackToken` which can represent
//! any game token (goods, animals, etc.) and the mode determines access patterns.

use crate::model::{Animal, Good};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::BTreeMap;

/// A single token that can be placed on a card.
/// Covers all token types used by the stacking cards.
///
/// Serde representation is a stable flat string (`good_wood`, `animal_sheep`,
/// `marker`), NOT the derived externally-tagged enum shape: multiset `counts`
/// uses `CardStackToken` as a map key, and serde_json rejects map keys that
/// serialize as objects. The flat string keeps the same type usable both as a
/// map key and as a list element (`items`).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CardStackToken {
    Good(Good),
    Animal(Animal),
    /// Generic marker token for cards that just need a placeholder
    Marker,
}

impl CardStackToken {
    /// Stable string form, used as the serialized value and as the
    /// `counts` map key.
    pub fn key(&self) -> String {
        match self {
            CardStackToken::Good(good) => format!("good_{}", format!("{good:?}").to_lowercase()),
            CardStackToken::Animal(animal) => {
                format!("animal_{}", format!("{animal:?}").to_lowercase())
            }
            CardStackToken::Marker => "marker".to_string(),
        }
    }

    /// Inverse of [`CardStackToken::key`]. Unknown keys are a hard error so a
    /// typo can never silently turn into a different token (the
    /// `good_from_debug_name` pattern in model.rs).
    pub fn from_key(key: &str) -> Result<Self, String> {
        if key == "marker" {
            return Ok(CardStackToken::Marker);
        }
        let (kind, name) = key
            .split_once('_')
            .ok_or_else(|| format!("invalid card stack token key '{key}'"))?;
        match kind {
            "good" => match name {
                "wood" => Ok(CardStackToken::Good(Good::Wood)),
                "clay" => Ok(CardStackToken::Good(Good::Clay)),
                "reed" => Ok(CardStackToken::Good(Good::Reed)),
                "stone" => Ok(CardStackToken::Good(Good::Stone)),
                "food" => Ok(CardStackToken::Good(Good::Food)),
                "grain" => Ok(CardStackToken::Good(Good::Grain)),
                "vegetable" => Ok(CardStackToken::Good(Good::Vegetable)),
                other => Err(format!("unknown good '{other}' in card stack token key")),
            },
            "animal" => match name {
                "sheep" => Ok(CardStackToken::Animal(Animal::Sheep)),
                "boar" => Ok(CardStackToken::Animal(Animal::Boar)),
                "cattle" => Ok(CardStackToken::Animal(Animal::Cattle)),
                other => Err(format!("unknown animal '{other}' in card stack token key")),
            },
            other => Err(format!(
                "unknown token kind '{other}' in card stack token key"
            )),
        }
    }
}

impl Serialize for CardStackToken {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.key())
    }
}

impl<'de> Deserialize<'de> for CardStackToken {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let key = String::deserialize(deserializer)?;
        CardStackToken::from_key(&key).map_err(serde::de::Error::custom)
    }
}

/// How the tokens on a card are organized and accessed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum CardStackMode {
    /// Ordered LIFO stack: items have a fixed bottom-to-top order.
    /// `push` adds to top, `pop`/`peek` access the top.
    #[default]
    Stack,
    /// Unordered multiset: items grouped by token type with counts.
    /// `add`/`remove` operate on counts per type.
    Multiset,
}

/// The tokens stored on a single played card, with a mode determining access semantics.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct CardStack {
    /// Access mode for this stack.
    #[serde(default)]
    pub mode: CardStackMode,
    /// For `Stack` mode: items in bottom-to-top order (last = top).
    /// For `Multiset` mode: count per token type.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<CardStackToken>,
    /// For `Multiset` mode: count per token type (more efficient for lookups).
    /// Kept in sync with `items` when mode is Multiset.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub counts: BTreeMap<CardStackToken, u32>,
}

impl CardStack {
    /// Create a new empty stack with the given mode.
    pub fn new(mode: CardStackMode) -> Self {
        Self {
            mode,
            items: Vec::new(),
            counts: BTreeMap::new(),
        }
    }

    /// Create a new LIFO stack with initial items (bottom to top).
    pub fn new_stack(items: Vec<CardStackToken>) -> Self {
        Self {
            mode: CardStackMode::Stack,
            items,
            counts: BTreeMap::new(),
        }
    }

    /// Create a new multiset with initial counts.
    pub fn new_multiset(counts: BTreeMap<CardStackToken, u32>) -> Self {
        let mut items = Vec::new();
        for (token, count) in &counts {
            for _ in 0..*count {
                items.push(token.clone());
            }
        }
        Self {
            mode: CardStackMode::Multiset,
            items,
            counts,
        }
    }

    /// Returns the current mode.
    pub fn mode(&self) -> CardStackMode {
        self.mode
    }

    /// Returns true if the stack/multiset is empty.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Returns the number of items (stack height or total multiset count).
    pub fn len(&self) -> usize {
        self.items.len()
    }

    // ===== Stack mode operations =====

    /// Push a token onto the top of the stack (Stack mode only).
    pub fn push(&mut self, token: CardStackToken) -> Result<(), String> {
        if self.mode != CardStackMode::Stack {
            return Err("push only allowed in Stack mode".into());
        }
        self.items.push(token);
        Ok(())
    }

    /// Push multiple tokens onto the stack in order (first = bottom-most of the batch).
    pub fn push_batch(&mut self, tokens: Vec<CardStackToken>) -> Result<(), String> {
        if self.mode != CardStackMode::Stack {
            return Err("push_batch only allowed in Stack mode".into());
        }
        self.items.extend(tokens);
        Ok(())
    }

    /// Pop and return the top token (Stack mode only).
    pub fn pop(&mut self) -> Result<CardStackToken, String> {
        if self.mode != CardStackMode::Stack {
            return Err("pop only allowed in Stack mode".into());
        }
        self.items.pop().ok_or("stack is empty".into())
    }

    /// Peek at the top token without removing it (Stack mode only).
    pub fn peek(&self) -> Result<&CardStackToken, String> {
        if self.mode != CardStackMode::Stack {
            return Err("peek only allowed in Stack mode".into());
        }
        self.items.last().ok_or("stack is empty".into())
    }

    /// Pop multiple tokens from the top (Stack mode only).
    /// Returns them in top-to-bottom order (first returned = original top).
    pub fn pop_multiple(&mut self, n: usize) -> Result<Vec<CardStackToken>, String> {
        if self.mode != CardStackMode::Stack {
            return Err("pop_multiple only allowed in Stack mode".into());
        }
        if n > self.items.len() {
            return Err(format!(
                "cannot pop {n} from stack of size {}",
                self.items.len()
            ));
        }
        let start = self.items.len() - n;
        Ok(self.items.drain(start..).rev().collect())
    }

    /// Get all items in bottom-to-top order (Stack mode).
    pub fn items_bottom_to_top(&self) -> &[CardStackToken] {
        &self.items
    }

    // ===== Multiset mode operations =====

    /// Add tokens of a given type (Multiset mode only).
    pub fn add(&mut self, token: CardStackToken, count: u32) -> Result<(), String> {
        if self.mode != CardStackMode::Multiset {
            return Err("add only allowed in Multiset mode".into());
        }
        if count == 0 {
            return Ok(());
        }
        *self.counts.entry(token.clone()).or_insert(0) += count;
        for _ in 0..count {
            self.items.push(token.clone());
        }
        Ok(())
    }

    /// Remove tokens of a given type (Multiset mode only).
    /// Returns the actual number removed (may be less than requested).
    pub fn remove(&mut self, token: &CardStackToken, count: u32) -> Result<u32, String> {
        if self.mode != CardStackMode::Multiset {
            return Err("remove only allowed in Multiset mode".into());
        }
        let current = self.counts.get(token).copied().unwrap_or(0);
        let removed = current.min(count);
        if removed == 0 {
            return Ok(0);
        }
        let new_count = current - removed;
        if new_count == 0 {
            self.counts.remove(token);
        } else {
            self.counts.insert(token.clone(), new_count);
        }
        // Remove from items vec (order doesn't matter for multiset)
        let mut removed_count = 0;
        self.items.retain(|t| {
            if t == token && removed_count < removed as usize {
                removed_count += 1;
                false
            } else {
                true
            }
        });
        Ok(removed)
    }

    /// Get the count of a specific token type (Multiset mode).
    pub fn count(&self, token: &CardStackToken) -> u32 {
        if self.mode != CardStackMode::Multiset {
            return 0;
        }
        self.counts.get(token).copied().unwrap_or(0)
    }

    /// Get all token types and their counts (Multiset mode).
    pub fn all_counts(&self) -> &BTreeMap<CardStackToken, u32> {
        &self.counts
    }

    /// Number of distinct token types in the multiset.
    pub fn distinct_types(&self) -> usize {
        if self.mode != CardStackMode::Multiset {
            return 0;
        }
        self.counts.len()
    }

    // ===== Common operations ====

    /// Clear all tokens.
    pub fn clear(&mut self) {
        self.items.clear();
        self.counts.clear();
    }

    /// Check if a token type exists (any count > 0).
    pub fn contains(&self, token: &CardStackToken) -> bool {
        match self.mode {
            CardStackMode::Stack => self.items.iter().any(|t| t == token),
            CardStackMode::Multiset => self.counts.get(token).copied().unwrap_or(0) > 0,
        }
    }
}

/// Key for identifying a card stack: (player_index, card_id).
/// Used in the global `PublicState::card_stacks` map.
///
/// Serde representation is a flat `"player:card_id"` string, NOT the derived
/// struct shape: the registry is a map keyed by this type, and serde_json
/// rejects map keys that serialize as objects. Card ids (`A001`..`E168` and
/// engine test ids) never contain `:`, so the composite form round-trips.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CardStackKey {
    pub player: usize,
    pub card_id: String,
}

impl CardStackKey {
    pub fn new(player: usize, card_id: impl Into<String>) -> Self {
        Self {
            player,
            card_id: card_id.into(),
        }
    }
}

impl CardStackKey {
    /// Flat string form used as the serialized map key.
    fn composite(&self) -> String {
        format!("{}:{}", self.player, self.card_id)
    }
}

impl Serialize for CardStackKey {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.composite())
    }
}

impl<'de> Deserialize<'de> for CardStackKey {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(deserializer)?;
        let (player, card_id) = raw
            .split_once(':')
            .ok_or_else(|| serde::de::Error::custom(format!("invalid card stack key '{raw}'")))?;
        let player: usize = player
            .parse()
            .map_err(|_| serde::de::Error::custom(format!("invalid player index in '{raw}'")))?;
        if card_id.is_empty() {
            return Err(serde::de::Error::custom(format!(
                "empty card id in '{raw}'"
            )));
        }
        Ok(CardStackKey {
            player,
            card_id: card_id.to_string(),
        })
    }
}

/// Global registry of all card stacks in the game.
/// Keyed by (player, card_id) so each played card can have its own stack.
pub type CardStackRegistry = BTreeMap<CardStackKey, CardStack>;

/// Helper to get or create a stack for a card.
pub fn get_or_create_stack<'a>(
    registry: &'a mut CardStackRegistry,
    player: usize,
    card_id: &'a str,
    mode: CardStackMode,
) -> &'a mut CardStack {
    let key = CardStackKey {
        player,
        card_id: card_id.to_string(),
    };
    registry.entry(key).or_insert_with(|| CardStack::new(mode))
}

/// Helper to get a stack for a card (returns None if not exists).
pub fn get_stack<'a>(
    registry: &'a CardStackRegistry,
    player: usize,
    card_id: &'a str,
) -> Option<&'a CardStack> {
    let key = CardStackKey {
        player,
        card_id: card_id.to_string(),
    };
    registry.get(&key)
}

/// Helper to get a mutable stack for a card (returns None if not exists).
pub fn get_stack_mut<'a>(
    registry: &'a mut CardStackRegistry,
    player: usize,
    card_id: &'a str,
) -> Option<&'a mut CardStack> {
    let key = CardStackKey {
        player,
        card_id: card_id.to_string(),
    };
    registry.get_mut(&key)
}

/// Remove a card's stack entirely (e.g., when card leaves play).
pub fn remove_stack(registry: &mut CardStackRegistry, player: usize, card_id: &str) {
    let key = CardStackKey {
        player,
        card_id: card_id.to_string(),
    };
    registry.remove(&key);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stack_mode_push_pop_peek() {
        let mut stack = CardStack::new_stack(vec![]);
        stack.push(CardStackToken::Good(Good::Wood)).unwrap();
        stack.push(CardStackToken::Good(Good::Clay)).unwrap();
        stack.push(CardStackToken::Good(Good::Reed)).unwrap();

        assert_eq!(stack.len(), 3);
        assert_eq!(stack.peek().unwrap(), &CardStackToken::Good(Good::Reed));

        let top = stack.pop().unwrap();
        assert_eq!(top, CardStackToken::Good(Good::Reed));
        assert_eq!(stack.len(), 2);
        assert_eq!(stack.peek().unwrap(), &CardStackToken::Good(Good::Clay));
    }

    #[test]
    fn stack_mode_push_batch_bottom_to_top() {
        let mut stack = CardStack::new_stack(vec![]);
        // Push batch: wood, clay, reed (wood = bottom, reed = top)
        stack
            .push_batch(vec![
                CardStackToken::Good(Good::Wood),
                CardStackToken::Good(Good::Clay),
                CardStackToken::Good(Good::Reed),
            ])
            .unwrap();

        assert_eq!(stack.len(), 3);
        assert_eq!(
            stack.items_bottom_to_top()[0],
            CardStackToken::Good(Good::Wood)
        );
        assert_eq!(
            stack.items_bottom_to_top()[1],
            CardStackToken::Good(Good::Clay)
        );
        assert_eq!(
            stack.items_bottom_to_top()[2],
            CardStackToken::Good(Good::Reed)
        );
        assert_eq!(stack.peek().unwrap(), &CardStackToken::Good(Good::Reed));
    }

    #[test]
    fn stack_mode_pop_multiple() {
        let mut stack = CardStack::new_stack(vec![
            CardStackToken::Good(Good::Wood),
            CardStackToken::Good(Good::Clay),
            CardStackToken::Good(Good::Reed),
            CardStackToken::Good(Good::Stone),
        ]);

        let popped = stack.pop_multiple(2).unwrap();
        assert_eq!(popped.len(), 2);
        // Returns in top-to-bottom order
        assert_eq!(popped[0], CardStackToken::Good(Good::Stone));
        assert_eq!(popped[1], CardStackToken::Good(Good::Reed));
        assert_eq!(stack.len(), 2);
        assert_eq!(stack.peek().unwrap(), &CardStackToken::Good(Good::Clay));
    }

    #[test]
    fn stack_mode_errors_on_wrong_mode() {
        let mut multiset = CardStack::new_multiset(BTreeMap::new());
        assert!(multiset.push(CardStackToken::Good(Good::Wood)).is_err());
        assert!(multiset.pop().is_err());
        assert!(multiset.peek().is_err());
        assert!(multiset.pop_multiple(1).is_err());
    }

    #[test]
    fn multiset_mode_add_remove_count() {
        let mut ms = CardStack::new_multiset(BTreeMap::new());
        ms.add(CardStackToken::Good(Good::Wood), 3).unwrap();
        ms.add(CardStackToken::Good(Good::Clay), 2).unwrap();
        ms.add(CardStackToken::Animal(Animal::Sheep), 1).unwrap();

        assert_eq!(ms.count(&CardStackToken::Good(Good::Wood)), 3);
        assert_eq!(ms.count(&CardStackToken::Good(Good::Clay)), 2);
        assert_eq!(ms.count(&CardStackToken::Animal(Animal::Sheep)), 1);
        assert_eq!(ms.distinct_types(), 3);
        assert_eq!(ms.len(), 6);

        let removed = ms.remove(&CardStackToken::Good(Good::Wood), 2).unwrap();
        assert_eq!(removed, 2);
        assert_eq!(ms.count(&CardStackToken::Good(Good::Wood)), 1);
        assert_eq!(ms.len(), 4);

        // Remove more than available
        let removed = ms.remove(&CardStackToken::Good(Good::Wood), 5).unwrap();
        assert_eq!(removed, 1);
        assert_eq!(ms.count(&CardStackToken::Good(Good::Wood)), 0);
        assert!(!ms.contains(&CardStackToken::Good(Good::Wood)));
    }

    #[test]
    fn multiset_mode_errors_on_wrong_mode() {
        let mut stack = CardStack::new_stack(vec![]);
        assert!(stack.add(CardStackToken::Good(Good::Wood), 1).is_err());
        assert!(stack.remove(&CardStackToken::Good(Good::Wood), 1).is_err());
        assert_eq!(stack.count(&CardStackToken::Good(Good::Wood)), 0);
        assert_eq!(stack.distinct_types(), 0);
    }

    #[test]
    fn registry_get_or_create() {
        let mut registry = CardStackRegistry::new();
        let stack = get_or_create_stack(&mut registry, 0, "B083", CardStackMode::Stack);
        stack.push(CardStackToken::Good(Good::Food)).unwrap();

        let stack2 = get_or_create_stack(&mut registry, 0, "B083", CardStackMode::Stack);
        assert_eq!(stack2.len(), 1); // Same stack, not a new one

        let stack3 = get_or_create_stack(&mut registry, 1, "B083", CardStackMode::Stack);
        assert_eq!(stack3.len(), 0); // Different player, new stack
    }

    #[test]
    fn registry_remove_stack() {
        let mut registry = CardStackRegistry::new();
        let stack = get_or_create_stack(&mut registry, 0, "B083", CardStackMode::Stack);
        stack.push(CardStackToken::Good(Good::Food)).unwrap();
        assert!(get_stack(&registry, 0, "B083").is_some());

        remove_stack(&mut registry, 0, "B083");
        assert!(get_stack(&registry, 0, "B083").is_none());
    }
}

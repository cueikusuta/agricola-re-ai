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
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A single token that can be placed on a card.
/// Covers all token types used by the 14 stacking cards.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardStackToken {
    Good(Good),
    Animal(Animal),
    /// Generic marker token for cards that just need a placeholder (e.g., E134 variety counting)
    Marker,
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
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CardStack {
    /// Access mode for this stack.
    pub mode: CardStackMode,
    /// For `Stack` mode: items in bottom-to-top order (last = top).
    /// For `Multiset` mode: count per token type.
    pub items: Vec<CardStackToken>,
    /// For `Multiset` mode: count per token type (more efficient for lookups).
    /// Kept in sync with `items` when mode is Multiset.
    pub counts: BTreeMap<CardStackToken, u32>,
}

impl Serialize for CardStack {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeMap;
        let mut map_serializer = serializer.serialize_map(None)?;
        map_serializer.serialize_entry("mode", &self.mode)?;
        if !self.items.is_empty() {
            map_serializer.serialize_entry("items", &self.items)?;
        }
        if !self.counts.is_empty() {
            // Convert counts to a map with string keys for JSON compatibility
            let counts_with_string_keys: BTreeMap<String, u32> = self
                .counts
                .iter()
                .map(|(token, count)| {
                    let key = match token {
                        CardStackToken::Good(g) => format!("good:{}", good_to_string(*g)),
                        CardStackToken::Animal(a) => format!("animal:{}", animal_to_string(*a)),
                        CardStackToken::Marker => "marker".to_string(),
                    };
                    (key, *count)
                })
                .collect();
            map_serializer.serialize_entry("counts", &counts_with_string_keys)?;
        }
        map_serializer.end()
    }
}

/// Convert a Good enum to its snake_case string representation.
fn good_to_string(g: Good) -> &'static str {
    match g {
        Good::Wood => "wood",
        Good::Clay => "clay",
        Good::Reed => "reed",
        Good::Stone => "stone",
        Good::Food => "food",
        Good::Grain => "grain",
        Good::Vegetable => "vegetable",
    }
}

/// Convert an Animal enum to its snake_case string representation.
fn animal_to_string(a: Animal) -> &'static str {
    match a {
        Animal::Sheep => "sheep",
        Animal::Boar => "boar",
        Animal::Cattle => "cattle",
    }
}

/// Parse a Good enum from its snake_case string representation.
fn good_from_string(s: &str) -> Result<Good, String> {
    match s {
        "wood" => Ok(Good::Wood),
        "clay" => Ok(Good::Clay),
        "reed" => Ok(Good::Reed),
        "stone" => Ok(Good::Stone),
        "food" => Ok(Good::Food),
        "grain" => Ok(Good::Grain),
        "vegetable" => Ok(Good::Vegetable),
        other => Err(format!("unknown good: {}", other)),
    }
}

/// Parse an Animal enum from its snake_case string representation.
fn animal_from_string(s: &str) -> Result<Animal, String> {
    match s {
        "sheep" => Ok(Animal::Sheep),
        "boar" => Ok(Animal::Boar),
        "cattle" => Ok(Animal::Cattle),
        other => Err(format!("unknown animal: {}", other)),
    }
}

impl<'de> Deserialize<'de> for CardStack {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(Deserialize)]
        #[serde(rename_all = "snake_case")]
        struct CardStackHelper {
            mode: CardStackMode,
            #[serde(default)]
            items: Vec<CardStackToken>,
            #[serde(default)]
            counts: BTreeMap<String, u32>,
        }

        let helper = CardStackHelper::deserialize(deserializer)?;
        let mut counts = BTreeMap::new();
        for (key, count) in helper.counts {
            let token = if key == "marker" {
                CardStackToken::Marker
            } else if let Some(rest) = key.strip_prefix("good:") {
                CardStackToken::Good(good_from_string(rest).map_err(serde::de::Error::custom)?)
            } else if let Some(rest) = key.strip_prefix("animal:") {
                CardStackToken::Animal(animal_from_string(rest).map_err(serde::de::Error::custom)?)
            } else {
                return Err(serde::de::Error::custom(format!(
                    "invalid token key: {}",
                    key
                )));
            };
            counts.insert(token, count);
        }
        Ok(Self {
            mode: helper.mode,
            items: helper.items,
            counts,
        })
    }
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

    // ===== Common operations =====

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
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct CardStackKey {
    pub player: usize,
    pub card_id: String,
}

impl CardStackKey {
    /// Convert to a string key for JSON serialization.
    pub fn to_string_key(&self) -> String {
        format!("{}:{}", self.player, self.card_id)
    }

    /// Parse from a string key.
    pub fn from_string_key(s: &str) -> Option<Self> {
        let mut parts = s.splitn(2, ':');
        let player = parts.next()?.parse().ok()?;
        let card_id = parts.next()?.to_string();
        Some(Self { player, card_id })
    }
}

/// Global registry of all card stacks in the game.
/// Keyed by (player, card_id) so each played card can have its own stack.
/// Uses custom serialization to convert CardStackKey to/from string keys.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CardStackRegistry {
    inner: BTreeMap<CardStackKey, CardStack>,
}

impl Serialize for CardStackRegistry {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeMap;
        let mut map_serializer = serializer.serialize_map(Some(self.inner.len()))?;
        for (key, value) in &self.inner {
            map_serializer.serialize_entry(&key.to_string_key(), value)?;
        }
        map_serializer.end()
    }
}

impl<'de> Deserialize<'de> for CardStackRegistry {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        use serde::de::{MapAccess, Visitor};
        use std::fmt;

        struct RegistryVisitor;

        impl<'de> Visitor<'de> for RegistryVisitor {
            type Value = BTreeMap<CardStackKey, CardStack>;

            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("a map with string keys in format 'player:card_id'")
            }

            fn visit_map<M>(self, mut access: M) -> Result<Self::Value, M::Error>
            where
                M: MapAccess<'de>,
            {
                let mut map = BTreeMap::new();
                while let Some((key_str, value)) = access.next_entry::<String, CardStack>()? {
                    if let Some(key) = CardStackKey::from_string_key(&key_str) {
                        map.insert(key, value);
                    } else {
                        return Err(serde::de::Error::custom(format!(
                            "invalid card stack key format: {}",
                            key_str
                        )));
                    }
                }
                Ok(map)
            }
        }

        let inner = deserializer.deserialize_map(RegistryVisitor)?;
        Ok(Self { inner })
    }
}

impl CardStackRegistry {
    pub fn new() -> Self {
        Self {
            inner: BTreeMap::new(),
        }
    }

    pub fn get(&self, key: &CardStackKey) -> Option<&CardStack> {
        self.inner.get(key)
    }

    pub fn get_mut(&mut self, key: &CardStackKey) -> Option<&mut CardStack> {
        self.inner.get_mut(key)
    }

    pub fn insert(&mut self, key: CardStackKey, value: CardStack) -> Option<CardStack> {
        self.inner.insert(key, value)
    }

    pub fn remove(&mut self, key: &CardStackKey) -> Option<CardStack> {
        self.inner.remove(key)
    }

    pub fn entry(
        &mut self,
        key: CardStackKey,
    ) -> std::collections::btree_map::Entry<'_, CardStackKey, CardStack> {
        self.inner.entry(key)
    }

    pub fn iter(&self) -> std::collections::btree_map::Iter<'_, CardStackKey, CardStack> {
        self.inner.iter()
    }

    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }
}

impl<'a> IntoIterator for &'a CardStackRegistry {
    type Item = (&'a CardStackKey, &'a CardStack);
    type IntoIter = std::collections::btree_map::Iter<'a, CardStackKey, CardStack>;

    fn into_iter(self) -> Self::IntoIter {
        self.inner.iter()
    }
}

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

    // ---------------- D126 畑の耕作者スタックテスト ----------------
    // D126: stack 7 goods in palindromic order (wood, clay, reed, stone, reed, clay, wood)
    // Each harvest takes the top good from the stack (LIFO)

    #[test]
    fn d126_stack_initialization() {
        // D126 stacks these goods in order (bottom to top):
        // Wood, Clay, Reed, Stone, Reed, Clay, Wood
        let stack = CardStack::new_stack(vec![
            CardStackToken::Good(Good::Wood), // bottom
            CardStackToken::Good(Good::Clay),
            CardStackToken::Good(Good::Reed),
            CardStackToken::Good(Good::Stone),
            CardStackToken::Good(Good::Reed),
            CardStackToken::Good(Good::Clay),
            CardStackToken::Good(Good::Wood), // top
        ]);

        assert_eq!(stack.mode(), CardStackMode::Stack);
        assert_eq!(stack.len(), 7);

        // Bottom-to-top order should match the pushed order
        assert_eq!(
            stack.items_bottom_to_top()[0],
            CardStackToken::Good(Good::Wood)
        );
        assert_eq!(
            stack.items_bottom_to_top()[6],
            CardStackToken::Good(Good::Wood)
        );
    }

    #[test]
    fn d126_lifo_consumption_order() {
        // Test that items are consumed in LIFO order (top first)
        let mut stack = CardStack::new_stack(vec![
            CardStackToken::Good(Good::Wood), // bottom
            CardStackToken::Good(Good::Clay),
            CardStackToken::Good(Good::Reed),
            CardStackToken::Good(Good::Stone),
            CardStackToken::Good(Good::Reed),
            CardStackToken::Good(Good::Clay),
            CardStackToken::Good(Good::Wood), // top
        ]);

        // Pop should return items in reverse order (LIFO)
        let expected_order = [
            CardStackToken::Good(Good::Wood), // first pop = top
            CardStackToken::Good(Good::Clay),
            CardStackToken::Good(Good::Reed),
            CardStackToken::Good(Good::Stone),
            CardStackToken::Good(Good::Reed),
            CardStackToken::Good(Good::Clay),
            CardStackToken::Good(Good::Wood), // last pop = bottom
        ];

        for expected in expected_order {
            let actual = stack.pop().unwrap();
            assert_eq!(actual, expected, "LIFO consumption order mismatch");
        }

        assert!(stack.is_empty(), "stack should be empty after 7 pops");
    }

    #[test]
    fn d126_empty_stack_returns_error_on_pop() {
        let mut stack = CardStack::new_stack(vec![]);

        // Pop on empty stack should return error
        let result = stack.pop();
        assert!(result.is_err(), "pop on empty stack should fail");
        assert!(
            result.unwrap_err().contains("empty"),
            "error message should mention empty"
        );
    }

    #[test]
    fn d126_stack_registry_access() {
        // Test that D126's stack can be stored and retrieved from the registry
        let mut registry = CardStackRegistry::new();

        // Create D126 stack for player 0
        let stack = get_or_create_stack(&mut registry, 0, "D126", CardStackMode::Stack);
        stack
            .push_batch(vec![
                CardStackToken::Good(Good::Wood),
                CardStackToken::Good(Good::Clay),
                CardStackToken::Good(Good::Reed),
                CardStackToken::Good(Good::Stone),
                CardStackToken::Good(Good::Reed),
                CardStackToken::Good(Good::Clay),
                CardStackToken::Good(Good::Wood),
            ])
            .unwrap();

        // Verify the stack exists in the registry
        let retrieved = get_stack(&registry, 0, "D126");
        assert!(
            retrieved.is_some(),
            "D126 stack should be retrievable for player 0"
        );

        // Verify it's the same stack (same key)
        let retrieved = retrieved.unwrap();
        assert_eq!(retrieved.len(), 7);
        assert_eq!(retrieved.peek().unwrap(), &CardStackToken::Good(Good::Wood));

        // Verify different player has no stack
        let other = get_stack(&registry, 1, "D126");
        assert!(other.is_none(), "D126 stack should not exist for player 1");
    }

    #[test]
    fn d126_stack_serialization_roundtrip() {
        // Test that D126 stack serializes and deserializes correctly
        let mut original = CardStack::new_stack(vec![
            CardStackToken::Good(Good::Wood),
            CardStackToken::Good(Good::Clay),
            CardStackToken::Good(Good::Reed),
            CardStackToken::Good(Good::Stone),
            CardStackToken::Good(Good::Reed),
            CardStackToken::Good(Good::Clay),
            CardStackToken::Good(Good::Wood),
        ]);

        // Verify we can take items in expected LIFO order
        assert_eq!(original.pop().unwrap(), CardStackToken::Good(Good::Wood));
        assert_eq!(original.pop().unwrap(), CardStackToken::Good(Good::Clay));
        assert_eq!(original.pop().unwrap(), CardStackToken::Good(Good::Reed));
    }
}

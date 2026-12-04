//! Common foundation for card-attached storage (V07) and virtual zones (V13/V14).
//!
//! - **V07 (`StoredItem`, `CardStorage`)**: Stores resources, animals, tiles,
//!   rooms, people, fences, or stables directly on a played card. Map entries
//!   are serialized as JSON pair arrays (`Vec<(StoredItem, u32)>`) so non-string
//!   keys remain JSON-compatible.
//! - **V13 (`CardSpaceId`, `CardActionSpace`, `CardSpaceEffect`)**: Turns a
//!   played card into a public or owner-only action space (including personal
//!   accumulation spaces with round-card reveal reset triggers).
//! - **V14 (`VirtualField`, `VirtualFieldCrop`)**: Turns a played card into one
//!   or more virtual sowable field slots (`cell >= FARM_CELLS`) integrated with
//!   sowing, harvesting, and field-count scoring without interfering with farm
//!   grid plowing adjacency.

use crate::model::{Animal, Crop, Good, RoundCard};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::BTreeMap;

/// An item held on a played card (V07).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum StoredItem {
    Good(Good),
    Animal(Animal),
    FieldTile,
    StoneRoom,
    Person,
    Fence,
    Stable,
}

fn is_false(b: &bool) -> bool {
    !*b
}

mod serde_item_counts {
    use super::*;

    pub fn serialize<S>(map: &BTreeMap<StoredItem, u32>, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let pairs: Vec<(StoredItem, u32)> = map.iter().map(|(&k, &v)| (k, v)).collect();
        pairs.serialize(serializer)
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<BTreeMap<StoredItem, u32>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let pairs = Vec::<(StoredItem, u32)>::deserialize(deserializer)?;
        let mut map = BTreeMap::new();
        for (k, v) in pairs {
            if v > 0 {
                *map.entry(k).or_insert(0) += v;
            }
        }
        Ok(map)
    }
}

/// Per-card item storage state (V07).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardStorage {
    /// Stored item counts, serialized as `[(item, count), ...]` for JSON map compatibility.
    #[serde(
        default,
        with = "serde_item_counts",
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    pub items: BTreeMap<StoredItem, u32>,
    /// When `true`, items placed on this card cannot be taken back into supply
    /// (e.g. E110 Dentist).
    #[serde(default, skip_serializing_if = "is_false")]
    pub irretrievable: bool,
    /// Optional total item capacity on this card.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capacity: Option<u32>,
}

impl CardStorage {
    pub fn new(irretrievable: bool, capacity: Option<u32>) -> Self {
        Self {
            items: BTreeMap::new(),
            irretrievable,
            capacity,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.items.values().all(|&v| v == 0)
    }

    pub fn count(&self, item: StoredItem) -> u32 {
        self.items.get(&item).copied().unwrap_or(0)
    }

    pub fn total(&self) -> u32 {
        self.items.values().copied().sum()
    }

    /// Add `amount` of `item` onto this card, enforcing `capacity` if set.
    pub fn add(&mut self, item: StoredItem, amount: u32) -> Result<(), String> {
        if amount == 0 {
            return Ok(());
        }
        if let Some(cap) = self.capacity {
            let next_total = self
                .total()
                .checked_add(amount)
                .ok_or("card storage total overflow")?;
            if next_total > cap {
                return Err(format!(
                    "card storage capacity exceeded: {next_total} > {cap}"
                ));
            }
        }
        let entry = self.items.entry(item).or_insert(0);
        *entry = entry
            .checked_add(amount)
            .ok_or("card storage count overflow")?;
        Ok(())
    }

    /// Take up to `amount` of `item` from this card. Fails if `irretrievable`.
    pub fn take_up_to(&mut self, item: StoredItem, amount: u32) -> Result<u32, String> {
        if self.irretrievable {
            return Err("stored items on this card are irretrievable".into());
        }
        if amount == 0 {
            return Ok(0);
        }
        let current = self.count(item);
        let taken = current.min(amount);
        if taken == 0 {
            return Ok(0);
        }
        let remaining = current - taken;
        if remaining == 0 {
            self.items.remove(&item);
        } else {
            self.items.insert(item, remaining);
        }
        Ok(taken)
    }

    /// Take exactly `amount` of `item`, returning an error if insufficient or irretrievable.
    pub fn take_exact(&mut self, item: StoredItem, amount: u32) -> Result<(), String> {
        if self.irretrievable {
            return Err("stored items on this card are irretrievable".into());
        }
        if self.count(item) < amount {
            return Err("insufficient stored items on card".into());
        }
        let _ = self.take_up_to(item, amount)?;
        Ok(())
    }

    /// Refill `item` up to `target` (never reduces existing count). Returns the amount added.
    pub fn refill_to(&mut self, item: StoredItem, target: u32) -> Result<u32, String> {
        let current = self.count(item);
        if current >= target {
            return Ok(0);
        }
        let delta = target - current;
        self.add(item, delta)?;
        Ok(delta)
    }

    /// Discard all units of `item` from this card (bypasses `irretrievable`).
    pub fn clear_item(&mut self, item: StoredItem) -> u32 {
        self.items.remove(&item).unwrap_or(0)
    }

    /// Discard all items from this card.
    pub fn clear_all(&mut self) {
        self.items.clear();
    }
}

/// Compact, `Copy` identifier for a card-provided action space (V13).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct CardSpaceId(pub u16);

/// Effect executed when a worker is placed on a [`CardActionSpace`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CardSpaceEffect {
    /// Take all accumulated goods of `good` from this card action space.
    TakeAccumulated { good: Good },
    /// Gain a fixed amount of `good`.
    GainResource { good: Good, amount: u32 },
}

/// Round-card reveal condition that discards accumulated goods on a card action space.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardSpaceResetTrigger {
    /// Either Western Quarry or Eastern Quarry is newly revealed.
    StoneQuarry,
}

impl CardSpaceResetTrigger {
    pub fn matches_round_card(self, card: RoundCard) -> bool {
        match self {
            Self::StoneQuarry => {
                matches!(card, RoundCard::WesternQuarry | RoundCard::EasternQuarry)
            }
        }
    }
}

/// Definition of an action space created by a played card (V13).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardActionSpace {
    pub id: CardSpaceId,
    pub card_id: String,
    pub owner: usize,
    pub owner_only: bool,
    pub effect: CardSpaceEffect,
    /// Optional round-start accumulation `(good, amount)` placed onto this space.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accumulation: Option<(Good, u32)>,
    /// Optional reveal trigger that clears accumulated goods on this space.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reset_on_reveal: Option<CardSpaceResetTrigger>,
}

/// Crop/sowing rule for a card acting as a virtual field (V14).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VirtualFieldCrop {
    /// Standard grain or vegetable field (e.g. E070 Crop Rotation Field, E072 Artichoke Field).
    GrainOrVegetable,
    /// Vegetables only (e.g. C070 Lettuce Patch).
    VegetableOnly,
    /// Grain only.
    GrainOnly,
    /// Wood sown and harvested like grain (1 wood -> 3 wood; e.g. D075 Wood Field).
    WoodAsGrain,
    /// Stone sown and harvested like vegetables (1 stone -> 2 stone; e.g. E080 Rock Garden).
    StoneAsVegetable,
}

impl VirtualFieldCrop {
    /// Validate a `Plant::crop` assignment for this virtual field and return
    /// `(good_to_pay_and_store, initial_remaining_count)`.
    pub fn sow_spec(self, crop: Crop) -> Result<(Good, u8), String> {
        match (self, crop) {
            (Self::GrainOrVegetable, Crop::Grain) => Ok((Good::Grain, 3)),
            (Self::GrainOrVegetable, Crop::Vegetable) => Ok((Good::Vegetable, 2)),
            (Self::VegetableOnly, Crop::Vegetable) => Ok((Good::Vegetable, 2)),
            (Self::GrainOnly, Crop::Grain) => Ok((Good::Grain, 3)),
            (Self::WoodAsGrain, Crop::Grain) => Ok((Good::Wood, 3)),
            (Self::StoneAsVegetable, Crop::Vegetable) => Ok((Good::Stone, 2)),
            (Self::VegetableOnly, Crop::Grain) => {
                Err("only vegetables may be planted on this virtual field".into())
            }
            (Self::GrainOnly, Crop::Vegetable) => {
                Err("only grain may be planted on this virtual field".into())
            }
            (Self::WoodAsGrain, Crop::Vegetable) => {
                Err("wood virtual field must be sown like grain (Crop::Grain)".into())
            }
            (Self::StoneAsVegetable, Crop::Grain) => {
                Err("stone virtual field must be sown like vegetable (Crop::Vegetable)".into())
            }
        }
    }
}

/// A virtual field slot attached to a played card (V14).
///
/// Multi-slot cards that count as 1 field (e.g. D075 Wood Field with 2 slots,
/// E080 Rock Garden with 3 slots) register one `VirtualField` per sowable slot,
/// with `counts_as_field = true` on the first slot and `false` on the rest.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VirtualField {
    pub card_id: String,
    pub allowed: VirtualFieldCrop,
    pub counts_as_field: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub planted_good: Option<Good>,
    #[serde(default)]
    pub remaining: u8,
}

impl VirtualField {
    pub fn new(
        card_id: impl Into<String>,
        allowed: VirtualFieldCrop,
        counts_as_field: bool,
    ) -> Self {
        Self {
            card_id: card_id.into(),
            allowed,
            counts_as_field,
            planted_good: None,
            remaining: 0,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.planted_good.is_none() && self.remaining == 0
    }

    /// Sow on this empty virtual field, setting `planted_good` and `remaining`.
    pub fn plant(&mut self, good: Good, remaining: u8) -> Result<(), String> {
        if !self.is_empty() {
            return Err("virtual field is already planted".into());
        }
        self.planted_good = Some(good);
        self.remaining = remaining;
        Ok(())
    }

    /// Remove 1 unit from this virtual field. Returns `Some((good, became_empty))`
    /// if a unit was removed, or `None` if the field was empty.
    pub fn remove_one(&mut self) -> Option<(Good, bool)> {
        let good = self.planted_good?;
        if self.remaining == 0 {
            self.planted_good = None;
            return None;
        }
        self.remaining -= 1;
        let became_empty = self.remaining == 0;
        if became_empty {
            self.planted_good = None;
        }
        Some((good, became_empty))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Space;

    #[test]
    fn card_storage_json_roundtrip_handles_non_string_keys() {
        let mut storage = CardStorage::new(false, Some(10));
        storage.add(StoredItem::Good(Good::Food), 3).unwrap();
        storage.add(StoredItem::Animal(Animal::Sheep), 2).unwrap();
        storage.add(StoredItem::StoneRoom, 1).unwrap();
        storage.add(StoredItem::FieldTile, 1).unwrap();
        storage.add(StoredItem::Person, 1).unwrap();

        let json = serde_json::to_string(&storage).expect("serialize CardStorage");
        let parsed: CardStorage = serde_json::from_str(&json).expect("deserialize CardStorage");
        assert_eq!(parsed, storage);
        assert_eq!(parsed.count(StoredItem::Good(Good::Food)), 3);
        assert_eq!(parsed.count(StoredItem::Animal(Animal::Sheep)), 2);
        assert_eq!(parsed.total(), 8);
    }

    #[test]
    fn card_storage_enforces_capacity_irretrievable_and_refill() {
        let mut storage = CardStorage::new(false, Some(3));
        storage.add(StoredItem::Good(Good::Food), 3).unwrap();
        assert!(storage.add(StoredItem::Good(Good::Food), 1).is_err());

        assert_eq!(
            storage.take_up_to(StoredItem::Good(Good::Food), 2).unwrap(),
            2
        );
        assert_eq!(storage.count(StoredItem::Good(Good::Food)), 1);

        assert_eq!(
            storage.refill_to(StoredItem::Good(Good::Food), 3).unwrap(),
            2
        );
        assert_eq!(storage.count(StoredItem::Good(Good::Food)), 3);
        assert_eq!(
            storage.refill_to(StoredItem::Good(Good::Food), 3).unwrap(),
            0
        );

        let mut locked = CardStorage::new(true, None);
        locked.add(StoredItem::Good(Good::Wood), 2).unwrap();
        assert!(locked.take_up_to(StoredItem::Good(Good::Wood), 1).is_err());
        assert!(locked.take_exact(StoredItem::Good(Good::Wood), 1).is_err());
        assert_eq!(locked.clear_item(StoredItem::Good(Good::Wood)), 2);
        assert!(locked.is_empty());
    }

    #[test]
    fn card_space_serializes_as_json_map_key() {
        let mut accum: BTreeMap<Space, u32> = BTreeMap::new();
        accum.insert(Space::Forest, 3);
        accum.insert(Space::Card(CardSpaceId(0)), 2);
        accum.insert(Space::Card(CardSpaceId(7)), 5);

        let json = serde_json::to_string(&accum).expect("serialize Space map");
        let parsed: BTreeMap<Space, u32> =
            serde_json::from_str(&json).expect("deserialize Space map");
        assert_eq!(parsed, accum);
        assert!(json.contains("\"forest\""));
        assert!(json.contains("\"card_space_0\""));
    }

    #[test]
    fn virtual_field_sow_and_remove_rules() {
        let mut wood_slot = VirtualField::new("D075", VirtualFieldCrop::WoodAsGrain, true);
        assert!(wood_slot.allowed.sow_spec(Crop::Vegetable).is_err());
        let (good, rem) = wood_slot.allowed.sow_spec(Crop::Grain).unwrap();
        assert_eq!((good, rem), (Good::Wood, 3));
        wood_slot.plant(good, rem).unwrap();
        assert_eq!(wood_slot.remove_one(), Some((Good::Wood, false)));
        assert_eq!(wood_slot.remove_one(), Some((Good::Wood, false)));
        assert_eq!(wood_slot.remove_one(), Some((Good::Wood, true)));
        assert!(wood_slot.is_empty());

        let mut stone_slot = VirtualField::new("E080", VirtualFieldCrop::StoneAsVegetable, true);
        assert!(stone_slot.allowed.sow_spec(Crop::Grain).is_err());
        let (good, rem) = stone_slot.allowed.sow_spec(Crop::Vegetable).unwrap();
        assert_eq!((good, rem), (Good::Stone, 2));
        stone_slot.plant(good, rem).unwrap();
        assert_eq!(stone_slot.remove_one(), Some((Good::Stone, false)));
        assert_eq!(stone_slot.remove_one(), Some((Good::Stone, true)));
        assert!(stone_slot.is_empty());
    }
}

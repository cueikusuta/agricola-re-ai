//! Common virtual-field infrastructure for played cards that act as fields
//! (`V14_CARD_AS_FIELD`).
//!
//! Several Minor Improvements turn the played card itself into one or more
//! virtual field slots outside the 15-cell farmyard (`is_farmyard_tile == false`):
//! - `C070` レタス畑 (Lettuce Patch): vegetable-only field; harvested vegetable
//!   may be turned into 4 food.
//! - `D025` 魔女の踊り場 (Witch's Dance Floor): standard sowable card field.
//! - `D075` 樹木畑 (Wood Field): wood-only, `counts_as_fields = 1` (the card
//!   prints as 1 field), `plants_as_fields = 2`, wood sown & harvested like
//!   grain (3 placed per sowing).
//! - `E068` サクランボ果樹園 (Cherry Orchard): wood-only like grain; removing the
//!   last wood on harvest triggers a vegetable gain.
//! - `E069` スイカ畑 (Melon Patch): vegetable-only; removing the last vegetable
//!   on harvest triggers plowing 1 field.
//! - `E070` 輪作畑 (Crop Rotation Field): grain/vegetable; removing the last
//!   grain or vegetable (by harvest OR another card effect) triggers auto-resow
//!   of the opposite crop.
//! - `E072` アーティチョーク畑 (Artichoke Field): grain/vegetable; harvesting at
//!   least 1 good from the card grants 1 food.
//! - `E080` 石の庭 (Rock Garden): stone-only, `counts_as_fields = 1`,
//!   `plants_as_fields = 3`, stone sown & harvested like vegetable (2 placed).
//!
//! Design notes:
//! - Virtual card fields are stored on [`Player::card_fields`] with
//!   `#[serde(default, skip_serializing_if = "Vec::is_empty")]`, so states
//!   without virtual card fields serialize byte-identically and preserve
//!   `LOG_VERSION=5` `state_hash()`.
//! - Because `is_farmyard_tile` is `false`, virtual card fields do NOT occupy a
//!   farmyard cell, do NOT reduce unused-space counts, and do NOT force the
//!   player's first farmyard plow to be adjacent to a non-existent cell
//!   (`Player::farm_fields()` vs `Player::fields()`).
//! - [`Player::fields()`] includes `counts_as_fields` from every virtual card
//!   field for card field-count checks, but end-game field-tile points use
//!   only `Player::farm_fields()`. Separately, [`Player::total_crop()`] includes grain/vegetables currently planted on
//!   virtual card fields (wood and stone on card fields never inflate crop scores).

use crate::model::{Crop, Good, Player};
use serde::{Deserialize, Serialize};

/// Goods that can be planted on a virtual card field.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardFieldCrop {
    Grain,
    Vegetable,
    Wood,
    Stone,
}

impl CardFieldCrop {
    /// Convert this card-field crop into the corresponding supply [`Good`].
    pub const fn to_good(self) -> Good {
        match self {
            Self::Grain => Good::Grain,
            Self::Vegetable => Good::Vegetable,
            Self::Wood => Good::Wood,
            Self::Stone => Good::Stone,
        }
    }

    /// Convert a supply [`Good`] into a [`CardFieldCrop`], if plantable on a card field.
    pub const fn from_good(good: Good) -> Option<Self> {
        match good {
            Good::Grain => Some(Self::Grain),
            Good::Vegetable => Some(Self::Vegetable),
            Good::Wood => Some(Self::Wood),
            Good::Stone => Some(Self::Stone),
            _ => None,
        }
    }

    /// Convert to standard [`Crop`] when this is grain or vegetable.
    pub const fn as_crop(self) -> Option<Crop> {
        match self {
            Self::Grain => Some(Crop::Grain),
            Self::Vegetable => Some(Crop::Vegetable),
            Self::Wood | Self::Stone => None,
        }
    }

    /// Opposite standard crop for `E070` 輪作畑 (Grain <-> Vegetable).
    pub const fn opposite_standard_crop(self) -> Option<Self> {
        match self {
            Self::Grain => Some(Self::Vegetable),
            Self::Vegetable => Some(Self::Grain),
            Self::Wood | Self::Stone => None,
        }
    }
}

/// How sowing and harvesting behave on a virtual card field (`sow_harvest_like`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SowHarvestLike {
    /// Standard Agricola rules: Grain places 3, Vegetable places 2.
    StandardCrop,
    /// Treated like grain: sowing places 3 goods (1 from supply + 2 from general supply).
    LikeGrain,
    /// Treated like vegetable: sowing places 2 goods (1 from supply + 1 from general supply).
    LikeVegetable,
}

impl SowHarvestLike {
    /// Number of goods placed on the slot when sowing `crop` (excluding B115 extra).
    pub fn base_sow_amount(self, crop: CardFieldCrop) -> Result<u8, String> {
        match self {
            Self::StandardCrop => match crop {
                CardFieldCrop::Grain => Ok(3),
                CardFieldCrop::Vegetable => Ok(2),
                CardFieldCrop::Wood | CardFieldCrop::Stone => Err(
                    "non-standard crop requires explicit LikeGrain or LikeVegetable rule".into(),
                ),
            },
            Self::LikeGrain => Ok(3),
            Self::LikeVegetable => Ok(2),
        }
    }
}

/// Static rule definition for a card acting as a virtual field.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardFieldSpec {
    /// Card ID providing this virtual field (e.g. `"C070"`, `"D075"`, `"E080"`).
    pub card_id: String,
    /// How many fields this card declares for card field-count checks (default 1;
    /// `D075` 樹木畑 prints as 1 field while planting as if it were 2 fields).
    #[serde(default = "default_one")]
    pub counts_as_fields: u8,
    /// How many independent sowable slots this card provides (default 1; `D075` = 2, `E080` = 3).
    #[serde(default = "default_one")]
    pub plants_as_fields: u8,
    /// Allowed plantable goods on this card field.
    pub allowed_crops: Vec<CardFieldCrop>,
    /// Sowing/harvesting stack-size rule (`sow_harvest_like`).
    pub sow_harvest_like: SowHarvestLike,
    /// Virtual card fields are never farmyard tiles (`false`).
    #[serde(default)]
    pub is_farmyard_tile: bool,
}

const fn default_one() -> u8 {
    1
}

impl CardFieldSpec {
    /// Standard grain/vegetable virtual card field (`counts_as_fields = 1`, `plants_as_fields = 1`).
    pub fn standard(card_id: impl Into<String>) -> Self {
        Self {
            card_id: card_id.into(),
            counts_as_fields: 1,
            plants_as_fields: 1,
            allowed_crops: vec![CardFieldCrop::Grain, CardFieldCrop::Vegetable],
            sow_harvest_like: SowHarvestLike::StandardCrop,
            is_farmyard_tile: false,
        }
    }

    /// Vegetable-only virtual card field (`C070`, `E069`).
    pub fn vegetable_only(card_id: impl Into<String>) -> Self {
        Self {
            card_id: card_id.into(),
            counts_as_fields: 1,
            plants_as_fields: 1,
            allowed_crops: vec![CardFieldCrop::Vegetable],
            sow_harvest_like: SowHarvestLike::LikeVegetable,
            is_farmyard_tile: false,
        }
    }

    /// Wood-only virtual card field sown & harvested like grain (`D075`, `E068`).
    pub fn wood_like_grain(
        card_id: impl Into<String>,
        counts_as_fields: u8,
        plants_as_fields: u8,
    ) -> Self {
        Self {
            card_id: card_id.into(),
            counts_as_fields,
            plants_as_fields,
            allowed_crops: vec![CardFieldCrop::Wood],
            sow_harvest_like: SowHarvestLike::LikeGrain,
            is_farmyard_tile: false,
        }
    }

    /// Stone-only virtual card field sown & harvested like vegetable (`E080`).
    pub fn stone_like_vegetable(
        card_id: impl Into<String>,
        counts_as_fields: u8,
        plants_as_fields: u8,
    ) -> Self {
        Self {
            card_id: card_id.into(),
            counts_as_fields,
            plants_as_fields,
            allowed_crops: vec![CardFieldCrop::Stone],
            sow_harvest_like: SowHarvestLike::LikeVegetable,
            is_farmyard_tile: false,
        }
    }

    /// Validate spec invariants.
    pub fn validate(&self) -> Result<(), String> {
        if self.card_id.trim().is_empty() {
            return Err("card field spec requires non-empty card_id".into());
        }
        if self.counts_as_fields == 0 {
            return Err("card field counts_as_fields must be at least 1".into());
        }
        if self.plants_as_fields == 0 {
            return Err("card field plants_as_fields must be at least 1".into());
        }
        if self.allowed_crops.is_empty() {
            return Err("card field allowed_crops must not be empty".into());
        }
        if self.is_farmyard_tile {
            return Err("virtual card field must have is_farmyard_tile == false".into());
        }
        for &crop in &self.allowed_crops {
            self.sow_harvest_like.base_sow_amount(crop)?;
        }
        Ok(())
    }
}

/// Active planting currently sitting on one slot of a virtual card field.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardFieldPlanting {
    pub crop: CardFieldCrop,
    pub remaining: u8,
}

/// Runtime state of a played card acting as a virtual field.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardField {
    pub spec: CardFieldSpec,
    /// One slot per `spec.plants_as_fields`.
    pub slots: Vec<Option<CardFieldPlanting>>,
}

impl CardField {
    /// Construct an empty virtual card field from its validated spec.
    pub fn new(spec: CardFieldSpec) -> Result<Self, String> {
        spec.validate()?;
        let slot_count = usize::from(spec.plants_as_fields);
        Ok(Self {
            spec,
            slots: vec![None; slot_count],
        })
    }

    /// Validate runtime state invariants.
    pub fn validate(&self) -> Result<(), String> {
        self.spec.validate()?;
        if self.slots.len() != usize::from(self.spec.plants_as_fields) {
            return Err("card field slot count does not match plants_as_fields".into());
        }
        for planting in self.slots.iter().flatten() {
            if planting.remaining == 0 {
                return Err("card field planting must have remaining > 0".into());
            }
            if !self.allows_crop(planting.crop) {
                return Err("card field contains disallowed crop".into());
            }
        }
        Ok(())
    }

    pub fn counts_as_fields(&self) -> usize {
        usize::from(self.spec.counts_as_fields)
    }

    pub fn plants_as_fields(&self) -> usize {
        usize::from(self.spec.plants_as_fields)
    }

    pub fn allows_crop(&self, crop: CardFieldCrop) -> bool {
        self.spec.allowed_crops.contains(&crop)
    }

    pub fn sown_slots(&self) -> usize {
        self.slots.iter().filter(|s| s.is_some()).count()
    }

    pub fn empty_slots(&self) -> usize {
        self.slots.iter().filter(|s| s.is_none()).count()
    }

    pub fn total_goods(&self) -> u32 {
        self.slots
            .iter()
            .filter_map(|s| s.map(|p| u32::from(p.remaining)))
            .sum()
    }

    pub fn crop_total(&self, crop: CardFieldCrop) -> u32 {
        self.slots
            .iter()
            .filter_map(|s| s.filter(|p| p.crop == crop).map(|p| u32::from(p.remaining)))
            .sum()
    }
}

/// Why goods were removed from a virtual card field slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardFieldRemovalCause {
    /// Standard harvest field phase removal.
    Harvest,
    /// Non-harvest removal triggered by a card effect (e.g. taking a crop from a field).
    CardEffect,
}

/// Event emitted whenever goods are removed from a virtual card field slot.
/// Supports both `on_card_field_harvest` and `on_card_field_last_good_removed`
/// (including non-harvest removals for `E070` 輪作畑).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardFieldRemovalEvent {
    pub card_id: String,
    pub slot_index: usize,
    pub crop: CardFieldCrop,
    pub good: Good,
    pub amount: u32,
    pub cause: CardFieldRemovalCause,
    /// `true` iff this removal emptied the slot (`remaining` reached `0`).
    pub removed_last_good: bool,
}

/// Event emitted during the harvest field phase when a virtual card field slot yields goods.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardFieldHarvestEvent {
    pub card_id: String,
    pub slot_index: usize,
    pub crop: CardFieldCrop,
    pub good: Good,
    pub amount: u32,
    /// `true` iff this harvest removed the last good from the slot.
    pub removed_last_good: bool,
}

impl CardFieldHarvestEvent {
    /// Convert this harvest event into a unified [`CardFieldRemovalEvent`].
    pub fn to_removal_event(&self) -> CardFieldRemovalEvent {
        CardFieldRemovalEvent {
            card_id: self.card_id.clone(),
            slot_index: self.slot_index,
            crop: self.crop,
            good: self.good,
            amount: self.amount,
            cause: CardFieldRemovalCause::Harvest,
            removed_last_good: self.removed_last_good,
        }
    }
}

/// Vocabulary triggers for V14 card-field hooks (`docs/bga-card-effect-vocabulary.md`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardFieldHookTrigger {
    /// `on_card_field_harvest`: fires when at least 1 good is harvested from the card field.
    OnCardFieldHarvest,
    /// `on_card_field_last_good_removed`: fires whenever the last good is removed from the card field
    /// (by harvest OR by a card effect).
    OnCardFieldLastGoodRemoved,
}

impl CardFieldHookTrigger {
    /// Returns `true` when `event` satisfies this trigger for `card_id`.
    pub fn matches_removal_event(self, card_id: &str, event: &CardFieldRemovalEvent) -> bool {
        if event.card_id != card_id || event.amount == 0 {
            return false;
        }
        match self {
            Self::OnCardFieldHarvest => event.cause == CardFieldRemovalCause::Harvest,
            Self::OnCardFieldLastGoodRemoved => event.removed_last_good,
        }
    }

    /// Returns `true` when a harvest `event` satisfies this trigger for `card_id`.
    pub fn matches_harvest_event(self, card_id: &str, event: &CardFieldHarvestEvent) -> bool {
        if event.card_id != card_id || event.amount == 0 {
            return false;
        }
        match self {
            Self::OnCardFieldHarvest => true,
            Self::OnCardFieldLastGoodRemoved => event.removed_last_good,
        }
    }
}

/// Register a new virtual card field on `player`. Rejects duplicate `card_id`.
pub fn register_card_field(player: &mut Player, spec: CardFieldSpec) -> Result<(), String> {
    if player
        .card_fields
        .iter()
        .any(|cf| cf.spec.card_id == spec.card_id)
    {
        return Err(format!(
            "card field '{}' is already registered",
            spec.card_id
        ));
    }
    let field = CardField::new(spec)?;
    player.card_fields.push(field);
    Ok(())
}

/// Sow `crop` onto slot `slot_index` of virtual card field `card_id`, paying from `player.supply`.
///
/// Honors `B115` (`extra_sow_crop_per_field`) when `extra == true` and the player has that bonus.
pub fn sow_card_field(
    player: &mut Player,
    card_id: &str,
    slot_index: usize,
    crop: CardFieldCrop,
    extra: bool,
) -> Result<(), String> {
    let field_idx = player
        .card_fields
        .iter()
        .position(|cf| cf.spec.card_id == card_id)
        .ok_or_else(|| format!("card field '{card_id}' not found"))?;
    let (base, allows) = {
        let cf = &player.card_fields[field_idx];
        if slot_index >= cf.slots.len() {
            return Err("card field slot index out of range".into());
        }
        if cf.slots[slot_index].is_some() {
            return Err("card field slot is already sown".into());
        }
        (
            cf.spec.sow_harvest_like.base_sow_amount(crop)?,
            cf.allows_crop(crop),
        )
    };
    if !allows {
        return Err("crop is not allowed on this card field".into());
    }
    let extra_qty = if extra && player.extra_sow_crop_per_field > 0 {
        1u32
    } else {
        0u32
    };
    player.supply.pay(crop.to_good(), 1 + extra_qty)?;
    player.card_fields[field_idx].slots[slot_index] = Some(CardFieldPlanting {
        crop,
        remaining: base + extra_qty as u8,
    });
    Ok(())
}

/// Plant `crop` onto an empty virtual card field slot directly from the general supply
/// (no payment from `player.supply`). Used for automatic re-sowing hooks such as `E070` 輪作畑.
pub fn resow_card_field_free(
    player: &mut Player,
    card_id: &str,
    slot_index: usize,
    crop: CardFieldCrop,
) -> Result<(), String> {
    let cf = player
        .card_fields
        .iter_mut()
        .find(|cf| cf.spec.card_id == card_id)
        .ok_or_else(|| format!("card field '{card_id}' not found"))?;
    if slot_index >= cf.slots.len() {
        return Err("card field slot index out of range".into());
    }
    if cf.slots[slot_index].is_some() {
        return Err("card field slot is already sown".into());
    }
    if !cf.allows_crop(crop) {
        return Err("crop is not allowed on this card field".into());
    }
    let base = cf.spec.sow_harvest_like.base_sow_amount(crop)?;
    cf.slots[slot_index] = Some(CardFieldPlanting {
        crop,
        remaining: base,
    });
    Ok(())
}

/// Remove up to `amount` goods from a virtual card field slot (without crediting supply;
/// callers decide whether the removed good goes to supply or is spent/discarded).
/// Returns the resulting [`CardFieldRemovalEvent`] with `removed_last_good` set accurately.
pub fn remove_from_card_field(
    player: &mut Player,
    card_id: &str,
    slot_index: usize,
    amount: u8,
    cause: CardFieldRemovalCause,
) -> Result<CardFieldRemovalEvent, String> {
    if amount == 0 {
        return Err("removal amount must be > 0".into());
    }
    let cf = player
        .card_fields
        .iter_mut()
        .find(|cf| cf.spec.card_id == card_id)
        .ok_or_else(|| format!("card field '{card_id}' not found"))?;
    if slot_index >= cf.slots.len() {
        return Err("card field slot index out of range".into());
    }
    let Some(planting) = cf.slots[slot_index].as_mut() else {
        return Err("card field slot is empty".into());
    };
    if amount > planting.remaining {
        return Err("insufficient goods on card field slot".into());
    }
    let crop = planting.crop;
    planting.remaining -= amount;
    let removed_last_good = planting.remaining == 0;
    if removed_last_good {
        cf.slots[slot_index] = None;
    }
    Ok(CardFieldRemovalEvent {
        card_id: cf.spec.card_id.clone(),
        slot_index,
        crop,
        good: crop.to_good(),
        amount: u32::from(amount),
        cause,
        removed_last_good,
    })
}

/// Harvest 1 good from every sown slot across all of `player`'s virtual card fields,
/// crediting `player.supply` and returning deterministic [`CardFieldHarvestEvent`] records.
pub fn harvest_card_fields(player: &mut Player) -> Vec<CardFieldHarvestEvent> {
    let mut events = Vec::new();
    for cf in &mut player.card_fields {
        for (slot_index, slot) in cf.slots.iter_mut().enumerate() {
            if let Some(planting) = slot.as_mut() {
                if planting.remaining > 0 {
                    let crop = planting.crop;
                    let good = crop.to_good();
                    player.supply.gain(good, 1);
                    planting.remaining -= 1;
                    let removed_last_good = planting.remaining == 0;
                    if removed_last_good {
                        *slot = None;
                    }
                    events.push(CardFieldHarvestEvent {
                        card_id: cf.spec.card_id.clone(),
                        slot_index,
                        crop,
                        good,
                        amount: 1,
                        removed_last_good,
                    });
                }
            }
        }
    }
    events
}

/// Validate all virtual card fields on `player` (uniqueness of `card_id` + per-field invariants).
pub fn validate_card_fields(player: &Player) -> Result<(), String> {
    let mut seen = std::collections::BTreeSet::new();
    for cf in &player.card_fields {
        if !seen.insert(cf.spec.card_id.as_str()) {
            return Err(format!("duplicate card field '{}'", cf.spec.card_id));
        }
        cf.validate()?;
    }
    Ok(())
}

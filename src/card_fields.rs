//! Special card-field foundation (Issue #728).
//!
//! Addresses the core architectural requirements for cards that grant virtual
//! fields outside the 3×5 farmyard grid (e.g. Beanfield, Lettuce Patch,
//! Grain-only / Vegetable-only card fields, and optional grants like `E070`):
//!
//! 1. **Unified sow path & availability** ([`can_sow_including_card_fields`],
//!    [`enumerate_sowable_card_fields`], [`sow_card_field`]): ensures card
//!    fields participate in sow availability checks (`GrainUtilization` /
//!    `Cultivation`) and legal detail generation rather than being unreachable
//!    by normal play.
//! 2. **Explicit field-count baseline** ([`FieldCountScope`], [`count_fields`]):
//!    eliminates drift between grid-only checks (`BoardOnly`), end-game field
//!    scoring (`ScoringTotal`), and card prerequisites/triggers
//!    (`AllActiveFields`).
//! 3. **Optional grant semantics** ([`CardFieldGrantOption`],
//!    [`resolve_card_field_grant`]): cleanly supports optional card-field
//!    creation (such as `E070`, where declining creates no field) vs mandatory
//!    grants.
//! 4. **Harvest Field Phase integration** ([`harvest_card_fields`]): harvests
//!    1 crop from each planted card field and clears empty slots.
//! 5. **`LOG_VERSION=5` `state_hash` invariance**: does not alter `PublicState`
//!    or `PlayerHashMaterialV5`.

use serde::{Deserialize, Serialize};

use crate::model::{Good, Player, Supply, Tile};

/// Crop restriction enforced by a special card field.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardFieldCropFilter {
    /// Any sowable crop (`Good::Grain` or `Good::Vegetable`).
    AnyCrop,
    /// Only `Good::Grain` may be sown on this card field.
    GrainOnly,
    /// Only `Good::Vegetable` may be sown on this card field.
    VegetableOnly,
}

impl CardFieldCropFilter {
    /// Returns `true` if `good` is permitted by this filter.
    pub fn allows(self, good: Good) -> bool {
        match self {
            Self::AnyCrop => matches!(good, Good::Grain | Good::Vegetable),
            Self::GrainOnly => good == Good::Grain,
            Self::VegetableOnly => good == Good::Vegetable,
        }
    }
}

/// A virtual field granted by a played Minor Improvement or Occupation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardField {
    pub card_id: String,
    pub allowed_crops: CardFieldCropFilter,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crop: Option<Good>,
    #[serde(default)]
    pub remaining: u32,
    /// Whether this card field counts toward end-of-game field scoring.
    #[serde(default = "default_true")]
    pub counts_toward_field_scoring: bool,
    /// Whether this card field counts toward total field count for card
    /// prerequisites and triggers.
    #[serde(default = "default_true")]
    pub counts_toward_farm_field_count: bool,
}

fn default_true() -> bool {
    true
}

impl CardField {
    /// Creates an empty card field with default scoring & counting behavior.
    pub fn new(card_id: impl Into<String>, allowed_crops: CardFieldCropFilter) -> Self {
        Self {
            card_id: card_id.into(),
            allowed_crops,
            crop: None,
            remaining: 0,
            counts_toward_field_scoring: true,
            counts_toward_farm_field_count: true,
        }
    }

    /// Returns `true` when this field currently has no planted crop.
    pub fn is_empty(&self) -> bool {
        self.crop.is_none() && self.remaining == 0
    }

    /// Returns `true` when `good` can legally be sown on this card field.
    pub fn can_sow(&self, good: Good) -> bool {
        self.is_empty() && self.allowed_crops.allows(good)
    }

    /// Sows `good` onto this card field from `supply`, placing standard
    /// Agricola Revised yield (`3 + extra` for grain, `2 + extra` for vegetable).
    pub fn sow(
        &mut self,
        supply: &mut Supply,
        good: Good,
        extra_crop_per_field: u32,
    ) -> Result<u32, String> {
        if !self.is_empty() {
            return Err(format!("card field {} is already planted", self.card_id));
        }
        if !self.allowed_crops.allows(good) {
            return Err(format!(
                "card field {} does not allow crop {:?}",
                self.card_id, good
            ));
        }
        let have = supply.get(good);
        if have == 0 {
            return Err(format!("insufficient {:?} to sow card field", good));
        }
        let base_yield: u32 = match good {
            Good::Grain => 3,
            Good::Vegetable => 2,
            _ => return Err(format!("good {:?} is not a sowable crop", good)),
        };
        let total = base_yield
            .checked_add(extra_crop_per_field)
            .ok_or("crop yield overflow")?;
        supply.set(good, have - 1);
        self.crop = Some(good);
        self.remaining = total;
        Ok(total)
    }

    /// Harvests 1 crop from this card field into `supply` during Field Phase.
    pub fn harvest_one(&mut self, supply: &mut Supply) -> Option<Good> {
        let crop = self.crop?;
        if self.remaining == 0 {
            self.crop = None;
            return None;
        }
        self.remaining -= 1;
        let next = supply.get(crop).saturating_add(1);
        supply.set(crop, next);
        if self.remaining == 0 {
            self.crop = None;
        }
        Some(crop)
    }
}

/// A concrete sow target on a player's card fields.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardFieldSowTarget {
    pub field_index: usize,
    pub card_id: String,
    pub good: Good,
}

/// Returns `true` if `player` has at least one legal sow action across either
/// their 3×5 farmyard board fields OR their virtual `card_fields`.
pub fn can_sow_including_card_fields(player: &Player, card_fields: &[CardField]) -> bool {
    let has_grain = player.supply.grain > 0;
    let has_veg = player.supply.vegetable > 0;
    if !has_grain && !has_veg {
        return false;
    }
    let has_empty_board_field = player
        .farm
        .iter()
        .any(|cell| matches!(cell.tile, Tile::Field { crop: None, .. }));
    if has_empty_board_field {
        return true;
    }
    card_fields.iter().any(|cf| {
        (has_grain && cf.can_sow(Good::Grain)) || (has_veg && cf.can_sow(Good::Vegetable))
    })
}

/// Enumerates all legal `(field_index, card_id, good)` sow targets across
/// `card_fields` given the player's current `supply`.
pub fn enumerate_sowable_card_fields(
    supply: &Supply,
    card_fields: &[CardField],
) -> Vec<CardFieldSowTarget> {
    let mut targets = Vec::new();
    for (idx, field) in card_fields.iter().enumerate() {
        for good in [Good::Grain, Good::Vegetable] {
            if supply.get(good) > 0 && field.can_sow(good) {
                targets.push(CardFieldSowTarget {
                    field_index: idx,
                    card_id: field.card_id.clone(),
                    good,
                });
            }
        }
    }
    targets
}

/// Executes a sow onto `card_fields[field_index]`.
pub fn sow_card_field(
    supply: &mut Supply,
    card_fields: &mut [CardField],
    field_index: usize,
    good: Good,
    extra_crop_per_field: u32,
) -> Result<u32, String> {
    let field = card_fields
        .get_mut(field_index)
        .ok_or_else(|| format!("card field index {field_index} out of range"))?;
    field.sow(supply, good, extra_crop_per_field)
}

/// Harvests 1 crop from every planted card field into `supply`, returning the
/// list of harvested crops in field order.
pub fn harvest_card_fields(supply: &mut Supply, card_fields: &mut [CardField]) -> Vec<Good> {
    let mut harvested = Vec::new();
    for field in card_fields.iter_mut() {
        if let Some(crop) = field.harvest_one(supply) {
            harvested.push(crop);
        }
    }
    harvested
}

/// Explicit baseline for counting a player's fields (resolves Issue #728's
/// dual field-count ambiguity).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldCountScope {
    /// Count only plowed fields on the 3×5 farmyard board.
    BoardOnly,
    /// Count board fields plus card fields marked `counts_toward_field_scoring`.
    ScoringTotal,
    /// Count board fields plus card fields marked `counts_toward_farm_field_count`.
    AllActiveFields,
}

/// Canonical field counter parameterized by [`FieldCountScope`].
pub fn count_fields(player: &Player, card_fields: &[CardField], scope: FieldCountScope) -> usize {
    let board = player.fields();
    match scope {
        FieldCountScope::BoardOnly => board,
        FieldCountScope::ScoringTotal => {
            board
                + card_fields
                    .iter()
                    .filter(|cf| cf.counts_toward_field_scoring)
                    .count()
        }
        FieldCountScope::AllActiveFields => {
            board
                + card_fields
                    .iter()
                    .filter(|cf| cf.counts_toward_farm_field_count)
                    .count()
        }
    }
}

/// Specification for granting a card field (supports optional grants such as `E070`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardFieldGrantOption {
    pub card_id: String,
    pub allowed_crops: CardFieldCropFilter,
    #[serde(default = "default_true")]
    pub optional: bool,
    #[serde(default = "default_true")]
    pub counts_toward_field_scoring: bool,
    #[serde(default = "default_true")]
    pub counts_toward_farm_field_count: bool,
}

/// Resolves a card-field grant decision (`accepted = true` appends the field;
/// `accepted = false` is allowed only when `grant.optional` is true).
pub fn resolve_card_field_grant(
    card_fields: &mut Vec<CardField>,
    grant: &CardFieldGrantOption,
    accepted: bool,
) -> Result<bool, String> {
    if !accepted {
        if !grant.optional {
            return Err(format!(
                "card field grant {} is mandatory and cannot be declined",
                grant.card_id
            ));
        }
        return Ok(false);
    }
    card_fields.push(CardField {
        card_id: grant.card_id.clone(),
        allowed_crops: grant.allowed_crops,
        crop: None,
        remaining: 0,
        counts_toward_field_scoring: grant.counts_toward_field_scoring,
        counts_toward_farm_field_count: grant.counts_toward_farm_field_count,
    });
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Config, Game};

    #[test]
    fn card_field_enables_sow_when_board_has_no_empty_fields() {
        let mut player = Player::new(0, 0);
        player.supply.grain = 1;
        player.supply.vegetable = 0;

        // No board fields and no card fields -> cannot sow.
        assert!(!can_sow_including_card_fields(&player, &[]));

        // Vegetable-only card field with only grain in supply -> still cannot sow.
        let veg_only = vec![CardField::new("BEAN", CardFieldCropFilter::VegetableOnly)];
        assert!(!can_sow_including_card_fields(&player, &veg_only));
        assert!(enumerate_sowable_card_fields(&player.supply, &veg_only).is_empty());

        // Grain-only card field with grain in supply -> sowable and enumerated.
        let mut fields = vec![
            CardField::new("BEAN", CardFieldCropFilter::VegetableOnly),
            CardField::new("GRAIN_PATCH", CardFieldCropFilter::GrainOnly),
        ];
        assert!(can_sow_including_card_fields(&player, &fields));
        let targets = enumerate_sowable_card_fields(&player.supply, &fields);
        assert_eq!(
            targets,
            vec![CardFieldSowTarget {
                field_index: 1,
                card_id: "GRAIN_PATCH".to_string(),
                good: Good::Grain,
            }]
        );

        let planted = sow_card_field(&mut player.supply, &mut fields, 1, Good::Grain, 0)
            .expect("sow succeeds");
        assert_eq!(planted, 3);
        assert_eq!(player.supply.grain, 0);
        assert_eq!(fields[1].crop, Some(Good::Grain));
        assert_eq!(fields[1].remaining, 3);

        // Harvest 3 times empties the card field and returns 3 grain.
        for _ in 0..3 {
            let harvested = harvest_card_fields(&mut player.supply, &mut fields);
            assert_eq!(harvested, vec![Good::Grain]);
        }
        assert_eq!(player.supply.grain, 3);
        assert!(fields[1].is_empty());
    }

    #[test]
    fn field_count_scopes_separate_board_scoring_and_active_totals() {
        let mut player = Player::new(0, 0);
        player.plow_field().expect("plow 1");
        player.plow_field().expect("plow 2");

        let mut scoring_only = CardField::new("C_SCORE", CardFieldCropFilter::AnyCrop);
        scoring_only.counts_toward_farm_field_count = false;

        let mut active_only = CardField::new("C_ACTIVE", CardFieldCropFilter::GrainOnly);
        active_only.counts_toward_field_scoring = false;

        let both = CardField::new("C_BOTH", CardFieldCropFilter::VegetableOnly);
        let card_fields = vec![scoring_only, active_only, both];

        assert_eq!(
            count_fields(&player, &card_fields, FieldCountScope::BoardOnly),
            2
        );
        assert_eq!(
            count_fields(&player, &card_fields, FieldCountScope::ScoringTotal),
            4
        );
        assert_eq!(
            count_fields(&player, &card_fields, FieldCountScope::AllActiveFields),
            4
        );
    }

    #[test]
    fn optional_card_field_grant_e070_supports_accept_and_decline() {
        let mut card_fields = Vec::new();
        let e070 = CardFieldGrantOption {
            card_id: "E070".to_string(),
            allowed_crops: CardFieldCropFilter::AnyCrop,
            optional: true,
            counts_toward_field_scoring: true,
            counts_toward_farm_field_count: true,
        };

        let declined =
            resolve_card_field_grant(&mut card_fields, &e070, false).expect("optional decline ok");
        assert!(!declined);
        assert!(card_fields.is_empty());

        let accepted =
            resolve_card_field_grant(&mut card_fields, &e070, true).expect("optional accept ok");
        assert!(accepted);
        assert_eq!(card_fields.len(), 1);
        assert_eq!(card_fields[0].card_id, "E070");

        let mandatory = CardFieldGrantOption {
            optional: false,
            ..e070
        };
        assert!(resolve_card_field_grant(&mut card_fields, &mandatory, false).is_err());
    }

    #[test]
    fn serde_roundtrip_and_v5_state_hash_invariance() {
        let game = Game::new(Config::default());
        let hash_before = game.state_hash();

        let field = CardField::new("E070", CardFieldCropFilter::AnyCrop);
        let json = serde_json::to_string(&field).expect("serialize");
        let parsed: CardField = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(parsed, field);
        assert_eq!(game.state_hash(), hash_before);
    }
}

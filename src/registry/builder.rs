//! `CardRegistryBuilder` and effect-to-event indexing.
//! Split from `src/registry.rs` with no behavior changes.

use super::*;
use std::collections::BTreeSet;

/// Builder for CardRegistry (validated construction, then freeze).
#[derive(Debug, Default)]
pub struct CardRegistryBuilder {
    pub(super) cards: Vec<RegisteredCard>,
    pub(super) external_to_id: BTreeMap<String, CardId>,
    pub(super) id_to_index: BTreeMap<CardId, usize>,
    pub(super) event_index: EventIndex,
    pub(super) rules_semantic_version: String,
}

impl CardRegistryBuilder {
    pub fn new() -> Self {
        Self {
            cards: Vec::new(),
            external_to_id: BTreeMap::new(),
            id_to_index: BTreeMap::new(),
            event_index: EventIndex::new(),
            rules_semantic_version: "2016-revised-v1".to_string(),
        }
    }

    /// Set custom rules semantic version (for future rule changes).
    pub fn rules_semantic_version(mut self, version: String) -> Self {
        self.rules_semantic_version = version;
        self
    }

    /// Add a card definition with its review metadata.
    ///
    /// The external_id must be in the canonical A001–E168 list.
    /// Returns error if duplicate external_id or invalid ID.
    #[allow(clippy::too_many_arguments)]
    pub fn add_card(
        mut self,
        external_id: String,
        kind: CardKind,
        cost: Vec<(crate::model::Good, u32)>,
        points: i32,
        effects: Vec<crate::cards::CardEffect>,
        use_limit: Option<u32>,
        post_play: PostPlayDestination,
        review: CardReview,
    ) -> Result<Self, RegistryBuildError> {
        // Validate external ID is known
        let canonical = canonical_external_ids();
        if !canonical.contains(&external_id) {
            return Err(RegistryBuildError::UnknownExternalId(external_id));
        }

        // Assign stable CardId from canonical position (1-indexed)
        let card_id = CardId::from_raw(
            canonical
                .iter()
                .position(|id| id == &external_id)
                .ok_or_else(|| RegistryBuildError::UnknownExternalId(external_id.clone()))?
                as u16
                + 1,
        );

        // Check duplicates
        if self.external_to_id.contains_key(&external_id) {
            return Err(RegistryBuildError::DuplicateExternalId(external_id));
        }
        if self.id_to_index.contains_key(&card_id) {
            return Err(RegistryBuildError::DuplicateCardId(card_id.raw()));
        }

        let index = self.cards.len();
        let card = RegisteredCard {
            id: card_id,
            external_id: external_id.clone(),
            kind,
            cost,
            points,
            effects,
            use_limit,
            post_play,
            review,
        };

        self.cards.push(card);
        self.external_to_id.insert(external_id, card_id);
        self.id_to_index.insert(card_id, index);

        // Preserve effect order and repeated entries for the same card.
        for effect in &self.cards[index].effects {
            for kind in crate::card_effect_meta::meta(effect).event_kinds {
                self.event_index
                    .by_kind
                    .get_mut(kind)
                    .unwrap()
                    .push(card_id);
            }
        }

        Ok(self)
    }

    /// Validate all cards and build the immutable registry.
    pub fn freeze(self) -> Result<Arc<CardRegistry>, RegistryBuildError> {
        // Run structural validation on all cards (not player-count-dependent deck composition)
        self.validate_structure()?;

        // Check for duplicate definitions in the set
        let mut seen = BTreeSet::new();
        for card in &self.cards {
            if !seen.insert(card.external_id.clone()) {
                return Err(RegistryBuildError::DuplicateExternalId(
                    card.external_id.clone(),
                ));
            }
        }

        // Build final registry
        let registry = CardRegistry {
            cards: self.cards,
            external_to_id: self.external_to_id,
            id_to_index: self.id_to_index,
            event_index: self.event_index,
            rules_semantic_version: self.rules_semantic_version,
            digest: String::new(), // computed after
        };

        let digest = registry.compute_digest();
        Ok(Arc::new(CardRegistry { digest, ..registry }))
    }

    /// Structural validation: checks card definitions are well-formed without
    /// enforcing player-count-dependent deck composition (7 cards per kind per player).
    fn validate_structure(&self) -> Result<(), RegistryBuildError> {
        for card in &self.cards {
            if card.external_id.is_empty()
                || card.external_id.len() > 64
                || !card
                    .external_id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            {
                return Err(RegistryBuildError::InvalidDefinition(format!(
                    "invalid card id: {}",
                    card.external_id
                )));
            }
            if crate::cards::has_invalid_card_structure(card.points, &card.cost, &card.effects) {
                return Err(RegistryBuildError::InvalidDefinition(format!(
                    "unsupported card cost, points, or effect: {}",
                    card.external_id
                )));
            }
        }
        Ok(())
    }

    /// Convert to legacy CardSet for validation/compat.
    #[allow(dead_code)]
    fn to_card_set(&self) -> CardSet {
        CardSet {
            definitions: self.cards.iter().map(|c| c.to_card_definition()).collect(),
        }
    }
}

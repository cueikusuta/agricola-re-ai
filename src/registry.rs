//! Immutable card registry and pool separation (Issue #253 Step 1).
//!
//! This module introduces:
//! - `CardId(u16)` — stable integer ID with deterministic A001–E168 round-trip
//! - `CardRegistry` — immutable, validated builder → freeze → `Arc<CardRegistry>` sharing
//! - `CardPool` — game-setup-time distribution candidates, separate from full registry
//! - `CardSet` compat adapter — preserves existing API for saves/replays/observations

use crate::card_pool::{CardReview, Eligibility, ReviewStatus};
use crate::cards::{
    post_play_is_played_area, CardDefinition, CardKind, CardSet, PostPlayDestination,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt;
use std::sync::Arc;

/// Stable integer card ID.
///
/// Encoding: external IDs A001–E168 map to 1..=840 deterministically via
/// sorted external ID list index + 1. 0 is reserved for invalid/unregistered.
/// Major improvements and other future card kinds use a separate namespace
/// (offset by 10000) to avoid collisions.
///
/// The mapping is constructed once at registry build time from the canonical
/// sorted list of all known external IDs. This guarantees:
/// - Existing IDs never change when new cards are added
/// - Round-trip: external_id ↔ CardId is bijective for registered cards
/// - Invalid/out-of-range/unregistered are distinguishable (CardId(0))
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct CardId(pub u16);

impl CardId {
    /// Reserved sentinel for invalid / unregistered / out-of-range.
    pub const INVALID: CardId = CardId(0);

    /// Major improvement namespace offset (future use, not in current registry).
    pub const MAJOR_IMPROVEMENT_OFFSET: u16 = 10000;

    /// Create from raw u16 (internal use only; prefer Registry::card_id).
    pub const fn from_raw(raw: u16) -> Self {
        CardId(raw)
    }

    /// Raw value for serialization boundaries / logging / UI.
    pub const fn raw(self) -> u16 {
        self.0
    }

    /// Check if this ID is valid (registered in some registry).
    pub fn is_valid(self) -> bool {
        self.0 != 0
    }
}

impl fmt::Debug for CardId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "CardId({})", self.0)
    }
}

impl fmt::Display for CardId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Canonical external ID ordering for deterministic registry digest.
///
/// The full A001–E168 list is sorted lexicographically (A001, A002, …, E168).
/// This order is used for:
/// - Stable CardId assignment (index + 1)
/// - Canonical SHA256 digest (HashMap iteration order independent)
/// - Save/replay/serialize boundaries
fn canonical_external_ids() -> Vec<String> {
    // A-deck: A001–A169 (169 cards)
    // B-deck: B001–B169 (169 cards)
    // C-deck: C001–C169 (169 cards)
    // D-deck: D001–D169 (169 cards)
    // E-deck: E001–E168 (168 cards)
    // Total: 844 (but officially 840 unique; we include all known codes)
    let mut ids = Vec::with_capacity(844);
    for deck in ['A', 'B', 'C', 'D', 'E'] {
        let max = if deck == 'E' { 168 } else { 169 };
        for i in 1..=max {
            ids.push(format!("{}{:03}", deck, i));
        }
    }
    ids
}

/// Card definition stored in the registry (immutable, validated).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegisteredCard {
    pub id: CardId,
    pub external_id: String,
    pub kind: CardKind,
    pub cost: Vec<(crate::model::Good, u32)>,
    pub points: i32,
    pub effects: Vec<crate::cards::CardEffect>,
    /// Maximum number of times this card can be played/used. `None` means
    /// unlimited. Preserved losslessly through `to_card_definition`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub use_limit: Option<u32>,
    /// Where the card goes after being played (pass-left support). Preserved
    /// losslessly through `to_card_definition` so pool-derived card sets keep
    /// the printed "pass left" behaviour.
    #[serde(default, skip_serializing_if = "post_play_is_played_area")]
    pub post_play: PostPlayDestination,
    /// Review metadata (official verification status, player-count eligibility)
    pub review: CardReview,
}

impl RegisteredCard {
    /// Convert to the legacy CardDefinition for compat adapter.
    /// Preserves `use_limit` and `post_play` so registry -> CardSet conversion
    /// is lossless.
    pub fn to_card_definition(&self) -> CardDefinition {
        CardDefinition {
            use_limit: self.use_limit,
            id: self.external_id.clone(),
            kind: self.kind,
            cost: self.cost.clone(),
            points: self.points,
            effects: self.effects.clone(),
            post_play: self.post_play,
        }
    }

    /// Convert to CardDefinition with effects filtered for the given player count.
    /// Only includes effects whose prerequisite guards are satisfied for `players`.
    pub fn to_card_definition_for_players(&self, players: usize) -> CardDefinition {
        let filtered_effects = filter_effects_for_players(&self.effects, players);
        CardDefinition {
            use_limit: self.use_limit,
            id: self.external_id.clone(),
            kind: self.kind,
            cost: self.cost.clone(),
            points: self.points,
            effects: filtered_effects,
            // Preserve the printed destination: only the effects are filtered
            // here, the card's post-play zone is not player-count dependent.
            post_play: self.post_play,
        }
    }
}

/// Filter a list of effects to only include those whose prerequisite guards
/// are satisfied for the given player count.
///
/// Delegates to [`crate::cards::project_effects_for_players`] so the registry
/// projection and the game-entry projection share exactly one run-grammar:
/// a consecutive run of `MinimumPlayers`/`MaximumPlayers` prerequisites
/// guards every following effect up to the next player-count run or the end
/// of the list; an unsatisfied run drops its guards together with its
/// covered effects, while a satisfied run is kept in place. A trailing run
/// covering no effect is a whole-card requirement and is always kept (so
/// [`crate::cards::CardSet::validate`] can reject an ineligible card instead
/// of silently stripping the requirement).
fn filter_effects_for_players(
    effects: &[crate::cards::CardEffect],
    players: usize,
) -> Vec<crate::cards::CardEffect> {
    crate::cards::project_effects_for_players(effects, players)
}

/// Event kind for static trigger indexing (minimal set for Step 1).
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    /// Worker placed on a space
    #[default]
    WorkerPlaced,
    /// Card played from hand
    CardPlayed,
    /// Round start
    RoundStart,
    /// Harvest phase (the field-phase trigger: fires BEFORE the fields yield
    /// their crops; cards that watch the field state belong here)
    Harvest,
    /// Clay construction (room/stone upgrade)
    ClayConstruction,
    /// Baking
    Bake,
    /// End of a whole harvest: fields + feeding + breeding all resolved.
    /// Fires once per player at the harvest tail (A145 「各収穫の終わりに」,
    /// C066 「各収穫の後に」). Added in the PR #385 review-fix round.
    AfterHarvestComplete,
    /// Improvement played from hand (Major/Minor Improvement action, including renovation-combined)
    ImprovementPlayed,
    /// End of a work phase, once the round's worker quota is filled and
    /// BEFORE the harvest. Site for the E023/E026 sow and E087 renovate
    /// end-of-work-phase offers (t_7b45f356 chapter). Appended at the enum
    /// tail so existing serialized saves stay byte-identical.
    WorkPhaseEnd,
    /// Round end (after the harvest, before the next round setup). Site for
    /// the `round_end` / `returning_home_phase` trigger. Appended at the enum
    /// tail so existing serialized saves stay byte-identical.
    RoundEnd,
    /// The owner renovated their house (house material changed). Site for
    /// `after_renovation` effects. Appended at the enum tail.
    AfterRenovation,
    /// Immediately before the acting player executes a Sow action. Site for
    /// `before_sow` effects. Appended at the enum tail.
    BeforeSow,
    /// Immediately after the acting player executes a Sow action. Site for
    /// `after_sow` effects. Appended at the enum tail.
    AfterSow,
    /// Immediately before the acting player executes a Bake Bread action. Site
    /// for `before_bake_bread` effects. Appended at the enum tail.
    BeforeBakeBread,
}

impl EventKind {
    pub fn all() -> &'static [EventKind] {
        &[
            EventKind::WorkerPlaced,
            EventKind::CardPlayed,
            EventKind::RoundStart,
            EventKind::Harvest,
            EventKind::ClayConstruction,
            EventKind::Bake,
            EventKind::AfterHarvestComplete,
            EventKind::ImprovementPlayed,
            EventKind::WorkPhaseEnd,
            EventKind::RoundEnd,
            EventKind::AfterRenovation,
            EventKind::BeforeSow,
            EventKind::AfterSow,
            EventKind::BeforeBakeBread,
        ]
    }
}

/// Index of CardIds by EventKind for fast trigger lookup.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct EventIndex {
    pub by_kind: HashMap<EventKind, Vec<CardId>>,
}

impl EventIndex {
    fn new() -> Self {
        let mut by_kind = HashMap::new();
        for kind in EventKind::all() {
            by_kind.insert(*kind, Vec::new());
        }
        Self { by_kind }
    }

    pub fn get(&self, kind: EventKind) -> &[CardId] {
        self.by_kind.get(&kind).map(|v| v.as_slice()).unwrap_or(&[])
    }
}

/// Registry build errors.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RegistryBuildError {
    #[error("duplicate external ID: {0}")]
    DuplicateExternalId(String),
    #[error("duplicate CardId assignment: {0}")]
    DuplicateCardId(u16),
    #[error("external ID not in canonical list: {0}")]
    UnknownExternalId(String),
    #[error("validation failed: {0}")]
    Validation(String),
    #[error("card definition invalid: {0}")]
    InvalidDefinition(String),
}

/// Builder for CardRegistry (validated construction, then freeze).
#[derive(Debug, Default)]
pub struct CardRegistryBuilder {
    cards: Vec<RegisteredCard>,
    external_to_id: BTreeMap<String, CardId>,
    id_to_index: BTreeMap<CardId, usize>,
    event_index: EventIndex,
    rules_semantic_version: String,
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

        // Index by event kind (minimal: infer from effect types)
        // For Step 1, we index based on CardEffect variants present
        for effect in &self.cards[index].effects {
            let kind = match effect {
                // Issue #595 card-on-counter variants.
                crate::cards::CardEffect::PlaceGoodsOnCard { .. }
                | crate::cards::CardEffect::PlaceFieldTilesOnCard { .. }
                | crate::cards::CardEffect::PlaceFencesOnCard { .. } => EventKind::CardPlayed,
                crate::cards::CardEffect::AddGoodsToCard { when, .. }
                | crate::cards::CardEffect::TakeGoodsFromCard { when, .. }
                | crate::cards::CardEffect::RestockGoodsOnCard { when, .. }
                | crate::cards::CardEffect::PlowFieldTilesFromCard { when, .. }
                | crate::cards::CardEffect::GainPerGoodsOnCard { when, .. } => match when {
                    crate::cards::CardCounterWhen::WorkerSpaces(_)
                    | crate::cards::CardCounterWhen::AnyAccumulationSpace
                    | crate::cards::CardCounterWhen::WorkerPlacedRounds { .. }
                    | crate::cards::CardCounterWhen::GrainStored => EventKind::WorkerPlaced,
                    crate::cards::CardCounterWhen::RoundStart
                    | crate::cards::CardCounterWhen::RoundStartIfLastPlayer => EventKind::RoundStart,
                    crate::cards::CardCounterWhen::HarvestStart
                    | crate::cards::CardCounterWhen::FeedingPhaseStart => EventKind::Harvest,
                    _ => EventKind::CardPlayed,
                },
                crate::cards::CardEffect::EntrepreneurRoundStartExchange => EventKind::RoundStart,
                crate::cards::CardEffect::AfterWorkerGain { .. } => EventKind::WorkerPlaced,
                crate::cards::CardEffect::OnPlayGain { .. }
                | crate::cards::CardEffect::OnPlayGainPerStored { .. }
                | crate::cards::CardEffect::OnPlayGainIfHouse { .. }
                | crate::cards::CardEffect::OnPlayGainIfRoomCount { .. }
                | crate::cards::CardEffect::OnPlayGainIfRemainingRounds { .. }
                | crate::cards::CardEffect::OnPlayGainPerImprovementPlayed { .. }
                | crate::cards::CardEffect::OnPlayGainPerCount { .. }
| crate::cards::CardEffect::OnPlayExchange { .. }
                                // B-deck on-play chapter 1
                                | crate::cards::CardEffect::OnPlayBuildPasture { .. }
                                | crate::cards::CardEffect::OnPlayDrawPlayOrPassOccupation { .. }
                                | crate::cards::CardEffect::OnPlayPickAndPlayOccupation { .. }
                                | crate::cards::CardEffect::OnPlayGainPerMatchingImprovement { .. }
                                | crate::cards::CardEffect::OnPlayGainByHandOccupationCount { .. }
                                | crate::cards::CardEffect::OnPlayExchangeGain { .. }
                                | crate::cards::CardEffect::OnPlayGainOrExchangeAnimal { .. }
                                | crate::cards::CardEffect::OnPlayGainEachWithAtLeast { .. }
                                | crate::cards::CardEffect::OnPlayGainIfRound { .. }
                                | crate::cards::CardEffect::OnPlayChoiceGain { .. }
                                | crate::cards::CardEffect::OnPlayAddStoneToEmptyFields { .. }
                                | crate::cards::CardEffect::OnPlayAddGoodToSingleGoodFields { .. }
                                | crate::cards::CardEffect::OnPlayPlaceFoodOnNextRoundSpacesPerPlantedField { .. }
                                | crate::cards::CardEffect::OnPlayGainIfPlayerCount { .. }
                                | crate::cards::CardEffect::PostPlayPassLeft => {
                                    EventKind::CardPlayed
                                }
                                crate::cards::CardEffect::PlaceOnRoundSpaces { trigger, .. } => {
                                    match trigger {
                                        crate::cards::RoundSpacePlacementTrigger::OnPlay => {
                                            EventKind::CardPlayed
                                        }
                                        crate::cards::RoundSpacePlacementTrigger::AfterWorkerSpace(
                                            _,
                                        ) => EventKind::WorkerPlaced,
                                        crate::cards::RoundSpacePlacementTrigger::AfterRenovation => {
                                            EventKind::AfterRenovation
                                        }
                                    }
                                }
                                crate::cards::CardEffect::OnPlayGainIfHarvestsEqualOccupations { .. } => {
                                    EventKind::CardPlayed
                                }
                                crate::cards::CardEffect::AfterImprovementPlayedGain { .. } => {
                    EventKind::ImprovementPlayed
                }
                crate::cards::CardEffect::StartRoundGain { .. } => EventKind::RoundStart,
                crate::cards::CardEffect::StartRoundGainIfFoodAtLeastRound { .. } => {
                    EventKind::RoundStart
                }
                crate::cards::CardEffect::StartRoundGainIfNoMinorPlayed { .. } => {
                    EventKind::RoundStart
                }
                crate::cards::CardEffect::StartRoundGainIfFamilyAndRooms { .. }
                | crate::cards::CardEffect::StartRoundGainIfLessonsOccupants { .. }
                | crate::cards::CardEffect::StartRoundGainIfAccumulationGrew { .. }
                | crate::cards::CardEffect::StartRoundGainIfAccumulationAtLeast { .. }
                | crate::cards::CardEffect::StartRoundGainIfNoHarvestAndAnimals { .. } => {
                    EventKind::RoundStart
                }
                // A015/A018/A021/A023/A024 + Issue #580 after_worker_space effects
                crate::cards::CardEffect::AfterWorkerSpaceBuildStable { .. }
                | crate::cards::CardEffect::AfterWorkerSpacePlowFields { .. }
                | crate::cards::CardEffect::AfterWorkerSpaceOptionalPlow { .. }
                | crate::cards::CardEffect::AfterWorkerSpaceFamilyGrowth { .. }
                | crate::cards::CardEffect::AfterWorkerSpaceImprovementAction { .. }
                | crate::cards::CardEffect::AfterWorkerSpaceBakeBread { .. }
                | crate::cards::CardEffect::AfterWorkerSpaceSow { .. }
                | crate::cards::CardEffect::AfterWorkerSpaceBuildRooms { .. }
                | crate::cards::CardEffect::AfterWorkerSpaceBuildRoomOrRenovate { .. }
                | crate::cards::CardEffect::AfterWorkerSpaceRenovateDiscount { .. }
                | crate::cards::CardEffect::AfterWorkerSpacePlayOccupation { .. }
                | crate::cards::CardEffect::AfterWorkerSpaceBuildFences { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::HarvestFieldGainIfNoMinorPlayed { .. } => {
                    EventKind::Harvest
                }
                crate::cards::CardEffect::HarvestFieldGainIfGrainHarvestedAtLeast { .. } => {
                    EventKind::Harvest
                }
                crate::cards::CardEffect::AfterOccupationGainPerFoodCost { .. } => {
                    EventKind::CardPlayed
                }
                crate::cards::CardEffect::AfterOccupationGain { .. } => EventKind::CardPlayed,
                // B049 fires from dispatch_play's two after-play scans when an
                // occupation or an improvement is placed, so it is indexed under
                // the card-play event.
                crate::cards::CardEffect::AfterPlacementGainIfImprovementsEqualOccupations {
                    ..
                } => EventKind::CardPlayed,
                crate::cards::CardEffect::HarvestFieldGain { .. } => EventKind::Harvest,
                // E091: executed plan-driven inside Game::harvest, indexed
                // under the same field-phase event as its siblings.
                crate::cards::CardEffect::HarvestFieldPayFoodToPlow => EventKind::Harvest,
                crate::cards::CardEffect::HarvestFieldGainPointsIfFarmyardFull { .. } => {
                    EventKind::Harvest
                }
                crate::cards::CardEffect::AfterHarvestGain { .. } => {
                    EventKind::AfterHarvestComplete
                }
                crate::cards::CardEffect::AfterHarvestGainIfAtLeast { .. } => {
                    EventKind::AfterHarvestComplete
                }
                crate::cards::CardEffect::AfterHarvestChooseGainIfAtLeast { .. } => {
                    EventKind::AfterHarvestComplete
                }
                crate::cards::CardEffect::HarvestFieldOptionalExchange { .. } => EventKind::Harvest,
                crate::cards::CardEffect::AfterClayConstructionGain { .. } => {
                    EventKind::ClayConstruction
                }
                // D081 / B016 renovation follow-ups fire from the same clay
                // construction dispatch as the legacy family.
                crate::cards::CardEffect::AfterRenovationGain { .. }
                | crate::cards::CardEffect::AfterOtherRenovationGain { .. }
                | crate::cards::CardEffect::AfterRenovationBuildStable { .. } => {
                    EventKind::ClayConstruction
                }
                // Issue #574: B033/E155 on-play gains fire at play time.
                crate::cards::CardEffect::OnPlayGainPointsPerRoundsLeft { .. }
                | crate::cards::CardEffect::OnPlayGainIfRoundAtMost { .. } => {
                    EventKind::CardPlayed
                }
                // A054's payment is fired by the engine's round transition and
                // dynamic costs are payment metadata: neither is dispatched
                // through the event index.
                crate::cards::CardEffect::RoundEndPayOrBegging { .. }
                | crate::cards::CardEffect::DynamicCost(_) => continue,
                crate::cards::CardEffect::BeforeSowGain { .. } => EventKind::BeforeSow,
                crate::cards::CardEffect::BeforeBakeGainPerAccumulationWorker { .. }
                | crate::cards::CardEffect::BeforeBakeOptionalExchange { .. } => {
                    EventKind::BeforeBakeBread
                }
                crate::cards::CardEffect::AfterSowGain { .. }
                | crate::cards::CardEffect::AfterSowRoundThresholdChoiceGain { .. }
                | crate::cards::CardEffect::AfterSowAdjacentPastureExtraGood { .. } => {
                    EventKind::AfterSow
                }
                crate::cards::CardEffect::AfterHarvestBakeGain { .. } => EventKind::Bake,
                crate::cards::CardEffect::AfterWorkerGainIfUsed { .. } => EventKind::WorkerPlaced,
                crate::cards::CardEffect::OnPlayGainAnimal { .. } => EventKind::CardPlayed,
                crate::cards::CardEffect::OnPlayPlowField { .. } => EventKind::CardPlayed,
                // A001/C002/E001: free stable builds fire at play time.
                crate::cards::CardEffect::OnPlayBuildStable { .. } => EventKind::CardPlayed,
                crate::cards::CardEffect::AfterWorkerGainAnimal { .. } => EventKind::WorkerPlaced,
                crate::cards::CardEffect::AfterAnyWorkerGain { .. } => EventKind::WorkerPlaced,
                crate::cards::CardEffect::AfterAnyWorkerOthersGain { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::AfterAnyWorkerGainByCountIfNotActor { .. } => {
                    EventKind::WorkerPlaced
                }
                // A140 ショベル運搬人: after-worker dynamic-count effect.
                crate::cards::CardEffect::AfterWorkerGainOtherAccumulationFood { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::AfterWorkerOptionalBundleGain { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::AfterWorkerPayToScheduleFood { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::AfterWorkerGainIfOwnsAnimal { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::AfterWorkerGainIfFencesAtLeastRound { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::AfterWorkerGainIfAnimalAccumulationAtLeast { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::AfterAnimalAcquisitionBonusPoints { .. } => {
                    EventKind::WorkerPlaced
                }
                // D144 水辺の労働者 / D166 厩のミルカー / D168 家畜の世話人:
                // owner-only triggers on the owner's own worker placement.
                crate::cards::CardEffect::AfterWorkerGainAnySpace { .. }
                | crate::cards::CardEffect::AfterWorkerGainIfSpaceRevealedInRound { .. }
                | crate::cards::CardEffect::AfterStableBuildGainAnimal { .. }
                | crate::cards::CardEffect::AfterStableOrdinalGainAnimal { .. } => {
                    EventKind::WorkerPlaced
                }
                // D160 助産師 / D163 旅する壁職人: cross-player triggers that
                // also resolve from another player's worker placement.
                crate::cards::CardEffect::AfterOtherPlayerFirstPersonFamilyGrowthGain { .. }
                | crate::cards::CardEffect::AfterOtherPlayerStoneConstructionGain { .. } => {
                    EventKind::WorkerPlaced
                }
                // End-of-work-phase trigger chapter (t_7b45f356): E026/E087
                // fire at the end of the work phase, once per allowed round.
                crate::cards::CardEffect::WorkPhaseEndOfferSow { .. }
                | crate::cards::CardEffect::WorkPhaseEndOfferRenovate { .. } => {
                    EventKind::WorkPhaseEnd
                }
                crate::cards::CardEffect::HarvestStartGainIfFields { .. }
                | crate::cards::CardEffect::HarvestStartGain { .. } => EventKind::Harvest,
                // Chapter 1 round-start cards
                crate::cards::CardEffect::StartRoundPlowFieldIfHouse { .. } => {
                    EventKind::RoundStart
                }
                crate::cards::CardEffect::StartRoundCopyUnusedRoundSpace { .. } => {
                    EventKind::RoundStart
                }
                crate::cards::CardEffect::StartRoundPlayOccupationIfLessonsUnderused { .. } => {
                    EventKind::RoundStart
                }
                crate::cards::CardEffect::StartRoundPlayCardIfStoneHouse { .. } => {
                    EventKind::RoundStart
                }
                crate::cards::CardEffect::StartRoundGainIfGoodsOnRoundSpaces { .. } => {
                    EventKind::RoundStart
                }
                crate::cards::CardEffect::StartRoundExchangeForFoodAndPoints { .. } => {
                    EventKind::RoundStart
                }
                crate::cards::CardEffect::StartRoundPlaceFoodOnNextRoundSpaces { .. } => {
                    EventKind::RoundStart
                }
                crate::cards::CardEffect::AfterWorkerOptionalBundleExchange { .. }
                | crate::cards::CardEffect::AfterWorkerChoiceExchange { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::OnPlayOptionalBakeBread => EventKind::CardPlayed,
                crate::cards::CardEffect::AfterHarvestOptionalExchange { .. } => {
                    EventKind::AfterHarvestComplete
                }
                // C019 耕運鋤: the stacking half is a Before (CardPlayed) step
                // and the plow half is an after-worker trigger.
                crate::cards::CardEffect::CardFieldTiles { .. } => EventKind::CardPlayed,
                crate::cards::CardEffect::AfterWorkerPlowCardTiles { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::Passive { .. }
                | crate::cards::CardEffect::Prerequisite { .. }
                | crate::cards::CardEffect::EndGameBonus { .. }
                | crate::cards::CardEffect::HarvestFeedingGain { .. }
                | crate::cards::CardEffect::HarvestFeedingOptionalExchange { .. }
                | crate::cards::CardEffect::HarvestStartOptionalFamilyGrowth { .. }
                | crate::cards::CardEffect::HarvestFeedingOptionalBakeBread
                // C041's post-feeding exchange and C049's feeding exchange are
                // plan-driven by the harvest step, not phase-scan triggers.
                | crate::cards::CardEffect::AfterFeedingOptionalExchange { .. }
                | crate::cards::CardEffect::HarvestFeedingGrainPerEmptyStable { .. } => continue,
                // On-play grant_action (C072 収穫祭計画 / A139 / D002 / D003)
                // fires at card play time.
                crate::cards::CardEffect::OnPlayGrantAction { .. } => EventKind::CardPlayed,
                crate::cards::CardEffect::SpendResource { trigger, .. } => match trigger {
                    crate::cards::SpendTrigger::OnPlay
                    | crate::cards::SpendTrigger::AfterMinorImprovementPlayed => {
                        EventKind::CardPlayed
                    }
                    crate::cards::SpendTrigger::AfterWorkerSpaces { .. } => {
                        EventKind::WorkerPlaced
                    }
                },
                crate::cards::CardEffect::AfterOtherPlayerAdjacentFieldGain { .. }
                | crate::cards::CardEffect::AfterOtherPlayerWorkerBuildRoomDiscount { .. }
                | crate::cards::CardEffect::AfterOtherPlayerWorkerPayToPlayFreeOccupation { .. }
                | crate::cards::CardEffect::BeforeWorkerSpaceOptionalExchange { .. }
                | crate::cards::CardEffect::BeforeOtherPlayerSowGiftForPoints { .. } => {
                    EventKind::WorkerPlaced
                }
                // Non-optional round-end / returning-home goods gains.
                crate::cards::CardEffect::RoundEndGain { .. } => EventKind::RoundEnd,
                #[cfg(test)]
                crate::cards::CardEffect::PendingProbe { .. } => continue,
            };
            self.event_index
                .by_kind
                .get_mut(&kind)
                .unwrap()
                .push(card_id);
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
            if !(-10..=20).contains(&card.points)
                || card
                    .cost
                    .iter()
                    .any(|(_, quantity)| *quantity == 0 || *quantity > 30)
                || card.effects.iter().any(|effect| {
                    let amount = match effect {
                        // Issue #595 card-on-counter variants.
                        crate::cards::CardEffect::PlaceGoodsOnCard { amount, .. }
                        | crate::cards::CardEffect::PlaceFieldTilesOnCard { amount }
                        | crate::cards::CardEffect::PlaceFencesOnCard { amount }
                        | crate::cards::CardEffect::AddGoodsToCard { amount, .. }
                        | crate::cards::CardEffect::GainPerGoodsOnCard { amount_per: amount, .. } => *amount,
                        crate::cards::CardEffect::RestockGoodsOnCard { refill_to: amount, .. } => *amount,
                        crate::cards::CardEffect::PlowFieldTilesFromCard { max: amount, .. } => *amount,
                        crate::cards::CardEffect::TakeGoodsFromCard { take, .. } => match take {
                            crate::cards::CardCounterTake::Amount(n)
                            | crate::cards::CardCounterTake::UpTo(n) => *n,
                            crate::cards::CardCounterTake::All => 1,
                        },
                        crate::cards::CardEffect::EntrepreneurRoundStartExchange => 1,
                        crate::cards::CardEffect::OnPlayGain { amount, .. }
                        | crate::cards::CardEffect::AfterWorkerGain { amount, .. } => *amount,
                        crate::cards::CardEffect::EndGameBonus { .. }
                        | crate::cards::CardEffect::Prerequisite { .. }
                        | crate::cards::CardEffect::Passive { .. }
                        | crate::cards::CardEffect::HarvestFieldPayFoodToPlow
                        | crate::cards::CardEffect::AfterAnimalAcquisitionBonusPoints { .. }
                        // Animal-only rewards carry no good amount to bound.
                        | crate::cards::CardEffect::AfterStableBuildGainAnimal { .. }
                        | crate::cards::CardEffect::AfterStableOrdinalGainAnimal { .. } => 1,
                        #[cfg(test)]
                        crate::cards::CardEffect::PendingProbe { .. } => 1,
                        crate::cards::CardEffect::OnPlayGainPerStored { amount, .. }
| crate::cards::CardEffect::OnPlayGainIfHouse { amount, .. }
                        | crate::cards::CardEffect::OnPlayGainIfRoomCount { amount, .. }
                        | crate::cards::CardEffect::OnPlayGainIfRemainingRounds { amount, .. }
                        | crate::cards::CardEffect::OnPlayGainEachWithAtLeast { amount, .. }
                        | crate::cards::CardEffect::StartRoundGain { amount, .. }
                        | crate::cards::CardEffect::StartRoundGainIfFoodAtLeastRound {
                            amount,
                            ..
                        }
                        | crate::cards::CardEffect::StartRoundGainIfNoMinorPlayed {
                            amount, ..
                        }
                        | crate::cards::CardEffect::HarvestFieldGainIfNoMinorPlayed {
                            amount,
                            ..
                        }
                        | crate::cards::CardEffect::HarvestFieldGainIfGrainHarvestedAtLeast {
                            amount,
                            ..
                        }
                        | crate::cards::CardEffect::OnPlayGainPerImprovementPlayed {
                            amount, ..
                        }
                        | crate::cards::CardEffect::AfterOccupationGainPerFoodCost {
                            amount, ..
                        }
                        | crate::cards::CardEffect::AfterOccupationGain { amount, .. }
                        | crate::cards::CardEffect::HarvestFieldGain { amount, .. }
                        | crate::cards::CardEffect::AfterWorkerGainIfUsed { amount, .. }
                        | crate::cards::CardEffect::AfterWorkerGainIfOwnsAnimal { amount, .. }
                        | crate::cards::CardEffect::AfterWorkerGainIfFencesAtLeastRound { amount, .. }
                        | crate::cards::CardEffect::AfterWorkerGainIfAnimalAccumulationAtLeast {
                            amount,
                            ..
                        } => *amount,
                        | crate::cards::CardEffect::AfterClayConstructionGain { amount, .. }
                                                | crate::cards::CardEffect::AfterRenovationGain { amount, .. }
                                                | crate::cards::CardEffect::AfterHarvestBakeGain { amount }
                                                | crate::cards::CardEffect::OnPlayGainPerCount { amount, .. }
                                                | crate::cards::CardEffect::OnPlayGainIfHarvestsEqualOccupations { amount, .. }
                                                | crate::cards::CardEffect::AfterHarvestGain { amount, .. }
                                                | crate::cards::CardEffect::AfterHarvestGainIfAtLeast { amount, .. } => {
                                                    *amount
                                                }
                        crate::cards::CardEffect::AfterHarvestChooseGainIfAtLeast {
                            amount,
                            upgrade_amount,
                            ..
                        } => (*amount).max(*upgrade_amount),
                        crate::cards::CardEffect::HarvestFieldOptionalExchange {
                            gain_amount,
                            ..
                        } => *gain_amount,
                        crate::cards::CardEffect::OnPlayExchange { receive, .. } => {
                            // Each receive resource represents 1 unit; validate count
                            receive.len().max(1) as u32
                        }
                        // B016 builds a stable instead of granting goods; the
                        // resource-amount sanity check reports the neutral unit.
                        crate::cards::CardEffect::AfterRenovationBuildStable { .. } => 1,
                        crate::cards::CardEffect::BeforeSowGain { amount, .. }
                        | crate::cards::CardEffect::AfterSowGain { amount, .. }
                        | crate::cards::CardEffect::BeforeBakeGainPerAccumulationWorker {
                            amount,
                            ..
                        } => *amount,
                        crate::cards::CardEffect::BeforeBakeOptionalExchange {
                            gain_amount,
                            ..
                        } => *gain_amount,
                        crate::cards::CardEffect::AfterSowRoundThresholdChoiceGain {
                            default_amount,
                            alt_amount,
                            ..
                        } => (*default_amount).max(*alt_amount),
                        crate::cards::CardEffect::AfterSowAdjacentPastureExtraGood {
                            extra_amount,
                            ..
                        } => *extra_amount,
                        crate::cards::CardEffect::OnPlayGainAnimal { amount, .. }
                        | crate::cards::CardEffect::AfterWorkerGainAnimal { amount, .. }
                        | crate::cards::CardEffect::RoundEndGain { amount, .. }
                        | crate::cards::CardEffect::OnPlayGainIfRound { amount, .. }
                        | crate::cards::CardEffect::AfterAnyWorkerGain { amount, .. }
                        | crate::cards::CardEffect::AfterAnyWorkerOthersGain { amount, .. }
                        | crate::cards::CardEffect::AfterAnyWorkerGainByCountIfNotActor {
                            base_amount: amount, ..
                        }
                        | crate::cards::CardEffect::HarvestStartGainIfFields { amount, .. }
                        | crate::cards::CardEffect::HarvestStartGain { amount, .. }
                        | crate::cards::CardEffect::StartRoundGainIfFamilyAndRooms {
                            amount, ..
                        }
                        | crate::cards::CardEffect::StartRoundGainIfLessonsOccupants {
                            amount,
                            ..
                        }
                        | crate::cards::CardEffect::StartRoundGainIfAccumulationGrew {
                            amount,
                            ..
                        }
                        | crate::cards::CardEffect::StartRoundGainIfAccumulationAtLeast {
                            amount,
                            ..
                        }
                        | crate::cards::CardEffect::StartRoundGainIfNoHarvestAndAnimals {
                            amount,
                            ..
                        }
                        | crate::cards::CardEffect::AfterImprovementPlayedGain { amount, .. }
                        | crate::cards::CardEffect::AfterPlacementGainIfImprovementsEqualOccupations {
                            amount, ..
                        } => {
                            *amount
                        }
                        // End-of-work-phase trigger chapter (t_7b45f356):
                        // offers are actions and report the neutral unit.
                        | crate::cards::CardEffect::WorkPhaseEndOfferSow { .. }
                        | crate::cards::CardEffect::WorkPhaseEndOfferRenovate { .. } => 1,
                        // C142: the owner's bundle total bounds the gain amount.
                        crate::cards::CardEffect::AfterWorkerOptionalBundleGain { owner_goods, .. } => {
                            owner_goods.iter().map(|(_, amount)| *amount).sum::<u32>()
                        }
                        // B060: the grain paid bounds the resource amount.
                        crate::cards::CardEffect::AfterWorkerPayToScheduleFood { pay_amount, .. } => {
                            *pay_amount
                        }
                        crate::cards::CardEffect::AfterWorkerGainAnySpace { amount, .. }
                        | crate::cards::CardEffect::AfterWorkerGainIfSpaceRevealedInRound {
                            amount, ..
                        }
                        | crate::cards::CardEffect::AfterOtherPlayerFirstPersonFamilyGrowthGain {
                            amount, ..
                        }
                        | crate::cards::CardEffect::AfterOtherPlayerStoneConstructionGain {
                            amount, ..
                        } => *amount,
                        crate::cards::CardEffect::OnPlayPlowField { fields, .. } => *fields,
                        crate::cards::CardEffect::OnPlayBuildPasture { .. } => 1,
                        crate::cards::CardEffect::OnPlayDrawPlayOrPassOccupation { food_cost } => {
                            *food_cost
                        }
                        crate::cards::CardEffect::OnPlayPickAndPlayOccupation { sample_size } => {
                            *sample_size
                        }
                        crate::cards::CardEffect::OnPlayGainPerMatchingImprovement { pairs } => {
                            pairs.len().max(1) as u32
                        }
                        crate::cards::CardEffect::OnPlayGainByHandOccupationCount { .. } => 1,
                        crate::cards::CardEffect::OnPlayExchangeGain {
                            give_amount,
                            receive_amount,
                            ..
                        } => (*give_amount).max(*receive_amount),
                        crate::cards::CardEffect::OnPlayGainOrExchangeAnimal {
                            gain_amount,
                            pay_amount,
                            ..
                        } => (*gain_amount).max(*pay_amount),
                        crate::cards::CardEffect::OnPlayAddStoneToEmptyFields {
                            amount, ..
                        }
                        | crate::cards::CardEffect::AfterOtherRenovationGain { amount, .. }
                        | crate::cards::CardEffect::OnPlayAddGoodToSingleGoodFields { amount }
                        | crate::cards::CardEffect::OnPlayPlaceFoodOnNextRoundSpacesPerPlantedField {
                            food_per_space: amount,
                            ..
                        }
                        | crate::cards::CardEffect::OnPlayGainIfPlayerCount { amount, .. } => {
                            *amount
                        }
                        crate::cards::CardEffect::PlaceOnRoundSpaces { schedule, .. } => {
                            schedule.max_item_amount()
                        }
                        crate::cards::CardEffect::OnPlayChoiceGain { options } => {
                            options.iter().map(|o| o.amount).max().unwrap_or(1)
                        }
                        // Zone-move metadata carries no gain amount.
                        crate::cards::CardEffect::PostPlayPassLeft => 1,
                        // A001/C002/E001: the on-play stable build carries its
                        // stable amount in the effect params.
                        crate::cards::CardEffect::OnPlayBuildStable { amount, .. } => *amount,
                        // A140: the amount is read from the public
                        // accumulations at resolution time, not fixed here.
                        crate::cards::CardEffect::AfterWorkerGainOtherAccumulationFood { .. }
                        // Chapter 1 round-start cards: no direct resource amount to validate
                        | crate::cards::CardEffect::StartRoundPlowFieldIfHouse { .. }
                        | crate::cards::CardEffect::StartRoundCopyUnusedRoundSpace { .. }
                        | crate::cards::CardEffect::StartRoundPlayOccupationIfLessonsUnderused {
                            ..
                        }
                        | crate::cards::CardEffect::StartRoundPlayCardIfStoneHouse { .. }
                        | crate::cards::CardEffect::StartRoundGainIfGoodsOnRoundSpaces { .. }
                        | crate::cards::CardEffect::StartRoundExchangeForFoodAndPoints { .. }
                        | crate::cards::CardEffect::StartRoundPlaceFoodOnNextRoundSpaces {
                            ..
                        } => 1,
                        // B132: no good-amount to validate (points only)
                        crate::cards::CardEffect::HarvestFieldGainPointsIfFarmyardFull { .. } => 1,
                        // Issue #574 variants
                        crate::cards::CardEffect::OnPlayGainPointsPerRoundsLeft {
                            points_per_round,
                        } => *points_per_round,
                        crate::cards::CardEffect::OnPlayGainIfRoundAtMost {
                            goods,
                            animals,
                            ..
                        } => goods
                            .iter()
                            .map(|(_, amount)| *amount)
                            .chain(animals.iter().map(|(_, amount)| *amount))
                            .max()
                            .unwrap_or(1),
                        crate::cards::CardEffect::RoundEndPayOrBegging { amount, .. } => *amount,
                        crate::cards::CardEffect::DynamicCost(_) => 1,
                        | crate::cards::CardEffect::HarvestFeedingGain { amount, .. } => *amount,
                                                | crate::cards::CardEffect::HarvestFeedingOptionalExchange { options, .. } => {
                                                    options
                                                        .iter()
                                                        .map(|option| option.receive_food + if option.receive_animal { 1 } else { 0 })
                                                        .max()
                                                        .unwrap_or(1)
                                                }
                        // A015/A018/A021/A023/A024 after_worker_space amounts
                        | crate::cards::CardEffect::AfterWorkerSpacePlowFields { amount, .. } => {
                            *amount
                        }
                        | crate::cards::CardEffect::AfterWorkerSpaceOptionalPlow {
                            amount, ..
                        } => *amount,
                        | crate::cards::CardEffect::AfterWorkerSpaceFamilyGrowth {
                            food_amount,
                            ..
                        } => *food_amount,
                        | crate::cards::CardEffect::AfterWorkerSpaceBuildStable {
                            wood_cost, ..
                        } => (*wood_cost).max(1),
                        | crate::cards::CardEffect::AfterWorkerSpaceImprovementAction { .. }
                        | crate::cards::CardEffect::AfterWorkerSpaceBakeBread { .. }
                        // Issue #580 granted sub-actions: single-decision effects.
                        | crate::cards::CardEffect::AfterWorkerSpaceSow { .. }
                        | crate::cards::CardEffect::AfterWorkerSpaceBuildRooms { .. }
                        | crate::cards::CardEffect::AfterWorkerSpaceBuildRoomOrRenovate { .. }
                        | crate::cards::CardEffect::AfterWorkerSpaceRenovateDiscount { .. }
                        | crate::cards::CardEffect::AfterWorkerSpacePlayOccupation { .. }
                        | crate::cards::CardEffect::AfterWorkerSpaceBuildFences { .. }
                        | crate::cards::CardEffect::OnPlayOptionalBakeBread
                        | crate::cards::CardEffect::HarvestFeedingOptionalBakeBread => 1,
                        crate::cards::CardEffect::AfterWorkerOptionalBundleExchange {
                            cost,
                            gain,
                            ..
                        } => crate::cards::bundle_exchange_max_amount(cost, gain),
                        crate::cards::CardEffect::HarvestStartOptionalFamilyGrowth {
                            food_cost,
                        } => *food_cost,
                        crate::cards::CardEffect::AfterHarvestOptionalExchange {
                            cost_amount,
                            gain_amount,
                            ..
                        } => crate::cards::optional_exchange_max_amount(*cost_amount, *gain_amount),
                        crate::cards::CardEffect::AfterWorkerChoiceExchange { options, .. } => {
                            crate::cards::choice_exchange_max_amount(options)
                        }
                        // C019 耕運鋤: the stacked tile count is a non-`Good`
                        // ledger; the per-use plow bound is what may move at
                        // once, and the stacking half is bounded by its tiles.
                        crate::cards::CardEffect::CardFieldTiles { tiles } => *tiles,
                        crate::cards::CardEffect::AfterWorkerPlowCardTiles {
                            max_per_use,
                            ..
                        } => *max_per_use,
                        // C049 ビール屋台: food received per qualifying stable.
                        crate::cards::CardEffect::HarvestFeedingGrainPerEmptyStable {
                            food_per_stable,
                            ..
                        } => *food_per_stable,
                        // C041 農産店: the widest printed receive set.
                        crate::cards::CardEffect::AfterFeedingOptionalExchange {
                            receive_options,
                            ..
                        } => receive_options
                            .iter()
                            .map(|option| option.len() as u32)
                            .max()
                            .unwrap_or(1),
                        // On-play grant_action grants an action, not a
                        // resource amount; the sanity check reports the
                        // neutral unit like the other non-resource effects.
                        crate::cards::CardEffect::OnPlayGrantAction { .. } => 1,
                        crate::cards::CardEffect::SpendResource { options, .. } => {
                            options.len().max(1) as u32
                        }
                        crate::cards::CardEffect::AfterOtherPlayerAdjacentFieldGain {
                            amount, ..
                        } => *amount,
                        crate::cards::CardEffect::AfterOtherPlayerWorkerBuildRoomDiscount {
                            ..
                        } => 1,
                        crate::cards::CardEffect::AfterOtherPlayerWorkerPayToPlayFreeOccupation {
                            food_to_actor,
                            ..
                        } => *food_to_actor,
                        crate::cards::CardEffect::BeforeWorkerSpaceOptionalExchange {
                            gain_amount,
                            ..
                        } => *gain_amount,
                        crate::cards::CardEffect::BeforeOtherPlayerSowGiftForPoints {
                            amount,
                            ..
                        } => *amount,
                                            };
                                            amount == 0 || amount > 30
                })
                || card.effects.iter().any(|effect| {
                    matches!(
                        effect,
                        crate::cards::CardEffect::OnPlayGainPerStored { divisor: 0, .. }
                    ) || matches!(
                        effect,
                        crate::cards::CardEffect::HarvestFieldGain {
                            rule: crate::cards::HarvestFieldRule::Animals { sheep_per: 0, .. }
                                | crate::cards::HarvestFieldRule::Animals { cattle_per: 0, .. },
                            ..
                        }
                    )
                })
            {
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

/// Immutable, validated card registry. Shared via `Arc<CardRegistry>`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CardRegistry {
    cards: Vec<RegisteredCard>,
    external_to_id: BTreeMap<String, CardId>,
    id_to_index: BTreeMap<CardId, usize>,
    event_index: EventIndex,
    rules_semantic_version: String,
    /// Canonical SHA256 digest of all definitions in canonical external ID order.
    digest: String,
}

impl CardRegistry {
    /// Total number of registered cards.
    pub fn len(&self) -> usize {
        self.cards.len()
    }

    pub fn is_empty(&self) -> bool {
        self.cards.is_empty()
    }

    /// Get CardId for an external ID (e.g., "A001").
    pub fn card_id(&self, external_id: &str) -> Option<CardId> {
        self.external_to_id.get(external_id).copied()
    }

    /// Get external ID for a CardId.
    pub fn external_id(&self, card_id: CardId) -> Option<&str> {
        self.cards
            .get(*self.id_to_index.get(&card_id)?)
            .map(|c| c.external_id.as_str())
    }

    /// Get card definition by CardId (O(1) via direct index).
    pub fn get(&self, card_id: CardId) -> Option<&RegisteredCard> {
        self.id_to_index
            .get(&card_id)
            .and_then(|&idx| self.cards.get(idx))
    }

    /// Get card definition by external ID.
    pub fn get_by_external(&self, external_id: &str) -> Option<&RegisteredCard> {
        self.card_id(external_id).and_then(|id| self.get(id))
    }

    /// Iterate all cards in canonical external ID order.
    pub fn iter(&self) -> impl Iterator<Item = &RegisteredCard> {
        self.cards.iter()
    }

    /// Iterate cards of a specific kind.
    pub fn iter_kind(&self, kind: CardKind) -> impl Iterator<Item = &RegisteredCard> {
        self.cards.iter().filter(move |c| c.kind == kind)
    }

    /// Get all CardIds for a given EventKind (static trigger index).
    pub fn event_candidates(&self, kind: EventKind) -> &[CardId] {
        self.event_index.get(kind)
    }

    /// Get the canonical registry digest.
    pub fn digest(&self) -> &str {
        &self.digest
    }

    /// Get the rules semantic version.
    pub fn rules_semantic_version(&self) -> &str {
        &self.rules_semantic_version
    }

    /// Verify a digest matches this registry (for save/replay validation).
    pub fn verify_digest(&self, expected: &str) -> bool {
        self.digest == expected
    }

    /// Compute canonical SHA256 digest.
    ///
    /// Algorithm: sort by canonical external ID order (already stored that way),
    /// serialize each definition's stable fields (id, kind, cost, points, effects),
    /// hash with domain tag "agricola-registry-v1\0".
    fn compute_digest(&self) -> String {
        let mut hasher = Sha256::new();
        hasher.update(b"agricola-registry-v1\0");
        for card in &self.cards {
            // Serialize only stable definition fields (not review metadata)
            let def = card.to_card_definition();
            let serialized = serde_json::to_string(&def).expect("card definition serialization");
            hasher.update(card.external_id.as_bytes());
            hasher.update([0u8]);
            hasher.update(serialized.as_bytes());
            hasher.update([0u8]);
        }
        format!("{:x}", hasher.finalize())
    }

    /// Convert to legacy CardSet (for compat adapter, saves, observations).
    pub fn to_card_set(&self) -> CardSet {
        CardSet {
            definitions: self.cards.iter().map(|c| c.to_card_definition()).collect(),
        }
    }

    /// Get review metadata for a card.
    pub fn review(&self, card_id: CardId) -> Option<&CardReview> {
        self.get(card_id).map(|c| &c.review)
    }

    /// Get review metadata by external ID.
    pub fn review_by_external(&self, external_id: &str) -> Option<&CardReview> {
        self.card_id(external_id).and_then(|id| self.review(id))
    }
}

/// CardPool: game-setup-time distribution candidates.
///
/// Separates the full registry (all 840+ cards) from what can actually be
/// dealt in a specific game. Official mode is fail-closed: only cards that
/// are implemented + tested + officially verified + player-count eligible.
/// Experimental mode is explicit opt-in.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CardPool {
    /// CardIds eligible for dealing in official mode.
    official_eligible: Vec<CardId>,
    /// CardIds eligible in experimental mode (includes unverified).
    experimental_eligible: Vec<CardId>,
    /// Player count this pool was built for.
    players: usize,
    /// Pool digest for save/replay verification.
    digest: String,
    /// Whether experimental mode is enabled.
    experimental_mode: bool,
}

impl CardPool {
    /// Build a pool from a registry for a specific player count.
    ///
    /// Official eligibility: review_status == Verified && eligibility_at(players) == Yes
    /// Experimental eligibility: card is implemented AND eligible for the player count (regardless of review).
    pub fn new(registry: &CardRegistry, players: usize, experimental_mode: bool) -> Self {
        let mut official = Vec::new();
        let mut experimental = Vec::new();

        for card in registry.iter() {
            let eligible_for_players =
                matches!(card.review.eligibility_at(players), Some(Eligibility::Yes));
            let in_experimental = eligible_for_players; // Implemented cards eligible for this player count
            let in_official =
                card.review.review_status == ReviewStatus::Verified && eligible_for_players;

            if in_experimental {
                experimental.push(card.id);
            }
            if in_official {
                official.push(card.id);
            }
        }

        // Sort both by CardId for determinism
        official.sort();
        experimental.sort();

        let digest = Self::compute_digest(&official, &experimental, players, experimental_mode);

        Self {
            official_eligible: official,
            experimental_eligible: experimental,
            players,
            digest,
            experimental_mode,
        }
    }

    /// Get eligible CardIds for the current mode.
    pub fn eligible(&self) -> &[CardId] {
        if self.experimental_mode {
            &self.experimental_eligible
        } else {
            &self.official_eligible
        }
    }

    /// Get eligible CardIds filtered by kind.
    pub fn eligible_kind(&self, registry: &CardRegistry, kind: CardKind) -> Vec<CardId> {
        self.eligible()
            .iter()
            .copied()
            .filter(|id| registry.get(*id).map(|c| c.kind == kind).unwrap_or(false))
            .collect()
    }

    /// Check if a card is eligible in current mode.
    pub fn contains(&self, card_id: CardId) -> bool {
        self.eligible().binary_search(&card_id).is_ok()
    }

    /// Get player count.
    pub fn players(&self) -> usize {
        self.players
    }

    /// Get pool digest.
    pub fn digest(&self) -> &str {
        &self.digest
    }

    /// Whether experimental mode is active.
    pub fn is_experimental(&self) -> bool {
        self.experimental_mode
    }

    /// Count of eligible occupations.
    pub fn occupation_count(&self, registry: &CardRegistry) -> usize {
        self.eligible_kind(registry, CardKind::Occupation).len()
    }

    /// Count of eligible minor improvements.
    pub fn minor_improvement_count(&self, registry: &CardRegistry) -> usize {
        self.eligible_kind(registry, CardKind::MinorImprovement)
            .len()
    }

    fn compute_digest(
        official: &[CardId],
        experimental: &[CardId],
        players: usize,
        experimental_mode: bool,
    ) -> String {
        let mut hasher = Sha256::new();
        hasher.update(b"agricola-pool-v1\0");
        hasher.update(players.to_le_bytes());
        hasher.update([experimental_mode as u8]);
        for id in official {
            hasher.update(id.raw().to_le_bytes());
        }
        hasher.update([0xFF]); // separator
        for id in experimental {
            hasher.update(id.raw().to_le_bytes());
        }
        format!("{:x}", hasher.finalize())
    }
}

/// Compat adapter: build a CardSet from registry + pool (for saves, observations, legacy API).
pub fn card_set_from_pool(registry: &CardRegistry, pool: &CardPool) -> CardSet {
    let players = pool.players();
    let definitions = pool
        .eligible()
        .iter()
        .filter_map(|id| registry.get(*id))
        .map(|c| c.to_card_definition_for_players(players))
        .collect();
    CardSet { definitions }
}

/// Compat adapter: build a CardSet with all registry cards (for full-catalog observations).
pub fn card_set_from_registry(registry: &CardRegistry) -> CardSet {
    registry.to_card_set()
}

/// Build the default registry from all built-in card implementations.
///
/// This collects all card variants across player counts (2, 3, 4), merges
/// player-count-specific variants into single entries with prerequisites,
/// and builds a validated, immutable CardRegistry with CardId assignments.
pub fn build_default_registry() -> Result<Arc<CardRegistry>, RegistryBuildError> {
    use std::collections::BTreeMap;

    // Collect all cards from all player counts, grouped by external_id
    let mut cards_by_id: BTreeMap<String, Vec<(usize, CardDefinition)>> = BTreeMap::new();

    // Helper to collect cards from a function
    fn collect_cards(
        cards_by_id: &mut BTreeMap<String, Vec<(usize, CardDefinition)>>,
        players: usize,
        cards: Vec<CardDefinition>,
    ) {
        for card in cards {
            cards_by_id
                .entry(card.id.clone())
                .or_default()
                .push((players, card));
        }
    }

    // Collect player-count-dependent cards
    for players in 2..=4 {
        collect_cards(
            &mut cards_by_id,
            players,
            crate::cards::verified_scoring_cards(players),
        );
        collect_cards(
            &mut cards_by_id,
            players,
            crate::cards::verified_minor_worker_cards(players),
        );
        collect_cards(
            &mut cards_by_id,
            players,
            crate::cards::verified_worker_bonus_cards(players),
        );
        collect_cards(
            &mut cards_by_id,
            players,
            crate::cards::verified_simple_occupations(players),
        );
        collect_cards(
            &mut cards_by_id,
            players,
            crate::cards::verified_multiplayer_passive_cards(players),
        );
        // D133/D155/D160/D163/D166/D168: the 3+/4+ player D-deck set, gated
        // by table size like the multiplayer passive cards above.
        collect_cards(
            &mut cards_by_id,
            players,
            crate::cards::verified_band_d_high_count_cards(players),
        );
        collect_cards(
            &mut cards_by_id,
            players,
            crate::cards::verified_complex_other_player_and_timing_cards(players),
        );
    }

    // Collect player-count-independent cards (add for all player counts)
    let independent_cards = [
        crate::cards::verified_immediate_resource_cards(),
        crate::cards::verified_round_and_harvest_cards(),
        crate::cards::verified_passive_cards(),
        crate::cards::verified_extra_simple_cards(),
        // Chapter 1 round-start cards (A090/A151/A152/B097/B106/B135/C064)
        crate::cards::verified_round_start_cards(),
        crate::cards::verified_band_c_cards(),
        crate::cards::verified_band_c_day_laborer_and_harvest_cards(),
        crate::cards::verified_band_d_cards(),
        crate::cards::verified_band_e_cards(),
        crate::cards::verified_band_a_cards(),
        crate::cards::verified_band_b_cards(),
        // on_play build_stable chapter (A001 雨除け / C002 厩 / E001 簡易納屋);
        // review stays Unverified, so these cards join the experimental pool
        // only and the A/B two-player preset is untouched.
        crate::cards::verified_build_stable_cards(),
        // B-deck chapter 1: on-play simple cards (B002/B003/B005/B008/B009).
        crate::cards::verified_b_onplay_simple_cards(),
        // A-deck after_worker_space simple gain cards (A015/A018/A021/A023/A024).
        crate::cards::verified_after_worker_space_cards(),
        // Issue #580: action-space trigger cards (added/alternative actions).
        crate::cards::verified_action_space_trigger_cards(),
        // B-deck after_worker_space food-scheduling chapter (B060 仕込み水).
        crate::cards::verified_b_afterworker_schedule_cards(),
    ];
    for cards in independent_cards {
        for players in 2..=4 {
            collect_cards(&mut cards_by_id, players, cards.clone());
        }
    }

    // Now merge variants and build registry
    let mut builder = CardRegistryBuilder::new();

    for (external_id, variants) in cards_by_id {
        // Merge all variants for this external_id
        let (merged_card, eligibility) = merge_card_variants(&external_id, variants);

        // Build review with eligibility
        let review = CardReview {
            card_id: external_id.clone(),
            review_status: ReviewStatus::Unverified,
            eligible_at_2: if eligibility.contains(&2) {
                Eligibility::Yes
            } else {
                Eligibility::No
            },
            eligible_at_3: if eligibility.contains(&3) {
                Eligibility::Yes
            } else {
                Eligibility::No
            },
            eligible_at_4: if eligibility.contains(&4) {
                Eligibility::Yes
            } else {
                Eligibility::No
            },
        };

        builder = builder.add_card(
            external_id,
            merged_card.kind,
            merged_card.cost,
            merged_card.points,
            merged_card.effects,
            merged_card.use_limit,
            merged_card.post_play,
            review,
        )?;
    }
    builder.freeze()
}

/// Merge multiple player-count variants of a card into a single definition.
/// Returns the merged CardDefinition and the set of eligible player counts.
fn merge_card_variants(
    external_id: &str,
    variants: Vec<(usize, CardDefinition)>,
) -> (CardDefinition, Vec<usize>) {
    use crate::cards::{CardEffect, CardRequirement};
    use crate::model::Space;

    // Group by player count
    let mut by_players: BTreeMap<usize, CardDefinition> = BTreeMap::new();
    for (players, card) in variants {
        by_players.insert(players, card);
    }

    #[allow(unused_assignments)]
    let mut eligible_players: Vec<usize> = by_players.keys().copied().collect();

    // Start with the first variant as base
    let base = by_players
        .values()
        .next()
        .expect("at least one variant")
        .clone();
    let mut merged_effects = base.effects.clone();

    // For each player count, compare effects and add missing ones with prerequisites
    // This handles cases like B121 (extra effect at 3+) and B102 (different effect per player count)

    // Special handling for known cards with player-count-dependent effects
    match external_id {
        "B121" => {
            // B121: 2p has 2 effects (Forest, ReedBank), 3p/4p have 3 effects (+ClayPit)
            // Use 2p variant as base, add ClayPit effect with MinimumPlayers(3) prerequisite
            if let Some(card_2p) = by_players.get(&2) {
                merged_effects = card_2p.effects.clone();
            }
            // Add ClayPit effect once (from 3p variant, same as 4p)
            if let Some(card_3p) = by_players.get(&3) {
                for effect in &card_3p.effects {
                    if matches!(effect, CardEffect::AfterWorkerGain { space, .. } if *space == Space::ClayPit)
                    {
                        // Add this effect with MinimumPlayers(3) prerequisite
                        merged_effects.push(CardEffect::Prerequisite {
                            rule: CardRequirement::MinimumPlayers(3),
                        });
                        merged_effects.push(effect.clone());
                    }
                }
            }
            // Eligible for all player counts
            eligible_players = vec![2, 3, 4];
        }
        "B102" => {
            // B102: 2p=Clay3, 3p=Reed2, 4p=Sheep2 (per official spec).
            // cards.rs ships one plain variant per player count; each variant's
            // effects are guarded here behind paired Minimum/MaximumPlayers
            // prerequisites, so the merged card projects exactly one series at
            // any player count. OnPlayGainAnimal (4p sheep) reuses the existing
            // C083 on-play auto-placement path, so B102 is eligible at 4 too.
            merged_effects.clear();
            for (&players, card) in &by_players {
                let count = players as u8;
                merged_effects.push(CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(count),
                });
                merged_effects.push(CardEffect::Prerequisite {
                    rule: CardRequirement::MaximumPlayers(count),
                });
                merged_effects.extend(card.effects.iter().cloned());
            }

            // Eligible for 2, 3 and 4 players (one implemented variant each)
            eligible_players = vec![2, 3, 4];
        }
        "D035" => {
            // D035 飼料部屋 (Fodder Chamber): per-player-count livestock
            // threshold (2p: 7 animals/point, 3p: 5, 4p: 4). Every
            // player-count variant carries the same cards.rs definition
            // (all three guarded runs), so one variant suffices; eligibility
            // covers all supported player counts and the per-player-run
            // guards project exactly one end-game bonus per game.
            if let Some(card) = by_players.get(&2) {
                merged_effects = card.effects.clone();
            }
            eligible_players = vec![2, 3, 4];
        }
        _ => {
            // For other cards, check if effects differ by player count
            // If they do, we'd need more sophisticated merging, but for now
            // assume the base variant is correct for all player counts
            // (most cards don't have player-count-dependent effects)
            // Use the lowest player count variant as base
            if let Some((&min_players, _)) = by_players.iter().next() {
                if let Some(base_card) = by_players.get(&min_players) {
                    merged_effects = base_card.effects.clone();
                }
            }
            // Derive eligibility from prerequisites in the merged effects
            let mut min_players = 2;
            let mut max_players = 4;
            for effect in &merged_effects {
                if let CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(min),
                } = effect
                {
                    min_players = min_players.max(*min as usize);
                }
                if let CardEffect::Prerequisite {
                    rule: CardRequirement::MaximumPlayers(max),
                } = effect
                {
                    max_players = max_players.min(*max as usize);
                }
            }
            eligible_players = (min_players..=max_players).collect();
        }
    }

    (
        CardDefinition {
            use_limit: base.use_limit,
            id: base.id,
            kind: base.kind,
            cost: base.cost,
            points: base.points,
            effects: merged_effects,
            post_play: base.post_play,
        },
        eligible_players,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::CardKind;

    #[test]
    fn card_id_invalid_is_zero() {
        assert_eq!(CardId::INVALID.raw(), 0);
        assert!(!CardId::INVALID.is_valid());
    }

    #[test]
    fn card_id_raw_roundtrip() {
        let id = CardId::from_raw(42);
        assert_eq!(id.raw(), 42);
        assert!(id.is_valid());
    }

    #[test]
    fn canonical_external_ids_length() {
        let ids = canonical_external_ids();
        // A-D: 169 each, E: 168 = 844
        assert_eq!(ids.len(), 844);
        assert_eq!(ids[0], "A001");
        assert_eq!(ids[168], "A169");
        assert_eq!(ids[169], "B001");
        assert_eq!(ids[338], "C001");
        assert_eq!(ids[507], "D001");
        assert_eq!(ids[676], "E001");
        assert_eq!(ids[843], "E168");
    }

    #[test]
    fn card_id_assignment_deterministic() {
        let ids = canonical_external_ids();
        // A001 -> 1, A002 -> 2, ..., E168 -> 844
        assert_eq!(ids.iter().position(|x| x == "A001").unwrap() + 1, 1);
        assert_eq!(ids.iter().position(|x| x == "A169").unwrap() + 1, 169);
        assert_eq!(ids.iter().position(|x| x == "B001").unwrap() + 1, 170);
        assert_eq!(ids.iter().position(|x| x == "E168").unwrap() + 1, 844);
    }

    #[test]
    fn registry_builder_basic() {
        let review = CardReview::unverified("A001");
        let registry = CardRegistryBuilder::new()
            .add_card(
                "A001".into(),
                CardKind::Occupation,
                vec![],
                0,
                vec![],
                None,
                PostPlayDestination::PlayedArea,
                review,
            )
            .unwrap()
            .freeze()
            .unwrap();

        assert_eq!(registry.len(), 1);
        assert_eq!(registry.card_id("A001"), Some(CardId::from_raw(1)));
        assert_eq!(registry.external_id(CardId::from_raw(1)), Some("A001"));
        assert!(registry.get(CardId::from_raw(1)).is_some());
        assert!(registry.get(CardId::from_raw(2)).is_none());
    }

    #[test]
    fn registry_rejects_unknown_external_id() {
        let review = CardReview::unverified("Z999");
        let err = CardRegistryBuilder::new()
            .add_card(
                "Z999".into(),
                CardKind::Occupation,
                vec![],
                0,
                vec![],
                None,
                PostPlayDestination::PlayedArea,
                review,
            )
            .unwrap_err();
        assert!(matches!(err, RegistryBuildError::UnknownExternalId(_)));
    }

    #[test]
    fn registry_rejects_duplicate_external_id() {
        let review = CardReview::unverified("A001");
        let err = CardRegistryBuilder::new()
            .add_card(
                "A001".into(),
                CardKind::Occupation,
                vec![],
                0,
                vec![],
                None,
                PostPlayDestination::PlayedArea,
                review.clone(),
            )
            .unwrap()
            .add_card(
                "A001".into(),
                CardKind::MinorImprovement,
                vec![],
                0,
                vec![],
                None,
                PostPlayDestination::PlayedArea,
                review,
            )
            .unwrap_err();
        assert!(matches!(err, RegistryBuildError::DuplicateExternalId(_)));
    }

    #[test]
    fn registry_digest_deterministic() {
        let review = CardReview::unverified("A001");
        let reg1 = CardRegistryBuilder::new()
            .add_card(
                "A001".into(),
                CardKind::Occupation,
                vec![],
                0,
                vec![],
                None,
                PostPlayDestination::PlayedArea,
                review.clone(),
            )
            .unwrap()
            .freeze()
            .unwrap();
        let reg2 = CardRegistryBuilder::new()
            .add_card(
                "A001".into(),
                CardKind::Occupation,
                vec![],
                0,
                vec![],
                None,
                PostPlayDestination::PlayedArea,
                review,
            )
            .unwrap()
            .freeze()
            .unwrap();
        assert_eq!(reg1.digest(), reg2.digest());
    }

    #[test]
    fn registry_digest_changes_on_mutation() {
        let review1 = CardReview::unverified("A001");
        let review2 = CardReview::unverified("A002");
        let reg1 = CardRegistryBuilder::new()
            .add_card(
                "A001".into(),
                CardKind::Occupation,
                vec![],
                0,
                vec![],
                None,
                PostPlayDestination::PlayedArea,
                review1,
            )
            .unwrap()
            .freeze()
            .unwrap();
        let reg2 = CardRegistryBuilder::new()
            .add_card(
                "A002".into(),
                CardKind::Occupation,
                vec![],
                0,
                vec![],
                None,
                PostPlayDestination::PlayedArea,
                review2,
            )
            .unwrap()
            .freeze()
            .unwrap();
        assert_ne!(reg1.digest(), reg2.digest());
    }

    #[test]
    fn event_index_populated() {
        let review = CardReview::unverified("A001");
        let registry = CardRegistryBuilder::new()
            .add_card(
                "A001".into(),
                CardKind::Occupation,
                vec![],
                0,
                vec![crate::cards::CardEffect::AfterWorkerGain {
                    space: crate::model::Space::Forest,
                    good: crate::model::Good::Wood,
                    amount: 1,
                }],
                None,
                PostPlayDestination::PlayedArea,
                review,
            )
            .unwrap()
            .freeze()
            .unwrap();

        let candidates = registry.event_candidates(EventKind::WorkerPlaced);
        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0], CardId::from_raw(1));
    }

    #[test]
    fn pool_official_vs_experimental() {
        let review_verified = CardReview {
            card_id: "A001".into(),
            review_status: ReviewStatus::Verified,
            eligible_at_2: Eligibility::Yes,
            eligible_at_3: Eligibility::Yes,
            eligible_at_4: Eligibility::Yes,
        };
        // Unverified cards are still eligible in experimental mode; they just
        // aren't official. Set eligibility to Yes so experimental includes them.
        let review_unverified = CardReview {
            card_id: "A002".into(),
            review_status: ReviewStatus::Unverified,
            eligible_at_2: Eligibility::Yes,
            eligible_at_3: Eligibility::No,
            eligible_at_4: Eligibility::No,
        };

        let registry = CardRegistryBuilder::new()
            .add_card(
                "A001".into(),
                CardKind::Occupation,
                vec![],
                0,
                vec![],
                None,
                PostPlayDestination::PlayedArea,
                review_verified,
            )
            .unwrap()
            .add_card(
                "A002".into(),
                CardKind::Occupation,
                vec![],
                0,
                vec![],
                None,
                PostPlayDestination::PlayedArea,
                review_unverified,
            )
            .unwrap()
            .freeze()
            .unwrap();

        let official_pool = CardPool::new(&registry, 2, false);
        let experimental_pool = CardPool::new(&registry, 2, true);

        assert_eq!(official_pool.eligible().len(), 1);
        assert_eq!(official_pool.eligible()[0], CardId::from_raw(1));
        assert_eq!(experimental_pool.eligible().len(), 2);
    }

    #[test]
    fn pool_digest_deterministic() {
        let review = CardReview::unverified("A001");
        let registry = CardRegistryBuilder::new()
            .add_card(
                "A001".into(),
                CardKind::Occupation,
                vec![],
                0,
                vec![],
                None,
                PostPlayDestination::PlayedArea,
                review,
            )
            .unwrap()
            .freeze()
            .unwrap();

        let pool1 = CardPool::new(&registry, 2, false);
        let pool2 = CardPool::new(&registry, 2, false);
        assert_eq!(pool1.digest(), pool2.digest());
    }

    #[test]
    fn default_registry_builds() {
        let registry = build_default_registry().unwrap();
        assert!(registry.len() >= 30); // At least the 30 verified basic cards
        assert!(!registry.digest().is_empty());
    }

    #[test]
    fn card_set_compat_adapters() {
        let registry = build_default_registry().unwrap();
        let pool = CardPool::new(&registry, 2, false);

        let set_from_pool = card_set_from_pool(&registry, &pool);
        let set_from_registry = card_set_from_registry(&registry);

        // Pool set should be subset of registry set
        assert!(set_from_pool.definitions.len() <= set_from_registry.definitions.len());
    }

    #[test]
    fn card_id_roundtrip_all_known_ids() {
        let registry = build_default_registry().unwrap();
        for card in registry.iter() {
            let external = &card.external_id;
            let card_id = registry.card_id(external).unwrap();
            let back = registry.external_id(card_id).unwrap();
            assert_eq!(external, back, "round-trip failed for {external}");
        }
    }

    #[test]
    fn future_card_addition_preserves_existing_ids() {
        // This test documents the guarantee: adding a new card (e.g., "E169")
        // must not change existing CardId assignments.
        // The canonical list is fixed at compile time; new cards would need
        // a new canonical list version, but existing mappings stay stable.
        let ids = canonical_external_ids();
        // A001 is always 1
        assert_eq!(ids.iter().position(|x| x == "A001").unwrap(), 0);
        // E168 is always 844
        assert_eq!(ids.iter().position(|x| x == "E168").unwrap(), 843);
    }

    #[test]
    fn use_limit_preserved_through_registry_to_card_set_round_trip() {
        let review = CardReview::unverified("A001");
        let registry = CardRegistryBuilder::new()
            .add_card(
                "A001".into(),
                CardKind::Occupation,
                vec![],
                0,
                vec![],
                Some(3),
                PostPlayDestination::PlayedArea,
                review.clone(),
            )
            .unwrap()
            .add_card(
                "A002".into(),
                CardKind::MinorImprovement,
                vec![],
                0,
                vec![],
                None,
                PostPlayDestination::PlayedArea,
                review,
            )
            .unwrap()
            .freeze()
            .unwrap();

        let set = card_set_from_registry(&registry);

        let a001 = set.definition("A001").unwrap();
        assert_eq!(a001.use_limit, Some(3));
        let a002 = set.definition("A002").unwrap();
        assert_eq!(a002.use_limit, None);

        // Round-trip equivalence: RegisteredCard -> CardDefinition -> CardSet
        // preserves use_limit losslessly.
        for card in registry.iter() {
            let def = card.to_card_definition();
            let found = set.definition(&card.external_id).unwrap();
            assert_eq!(
                def.use_limit, found.use_limit,
                "use_limit mismatch for {}",
                card.external_id
            );
        }
    }
}

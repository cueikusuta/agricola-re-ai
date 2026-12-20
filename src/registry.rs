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
    /// Helper-only definitions stay visible in the registry and its audit,
    /// but a dealt card must have a live engine dispatch path.
    fn has_unwired_gameplay_effect(&self) -> bool {
        use crate::cards::CardEffect::*;
        // D027 retains the printed prerequisite and points, but no live
        // end-of-renovation decision offers its improvement exchange.
        if self.external_id == "D027" {
            return true;
        }
        // The old Bucksaw definition has its printed price but no effect.
        // Keep it in the catalog, not in new games' card pool.
        if self.external_id == "A037" && self.effects.is_empty() {
            return true;
        }
        self.effects.iter().any(|effect| {
            matches!(
                effect,
                // These helpers are not called from live event dispatch.
                OtherPlayerInterruptCard { .. }
                    | OtherPlayerReactionCard { .. }
                    | OnPlayCarriageTrip
                    // D127's helper is not an actual worker placement yet.
                    | Passive { rule: crate::cards::PassiveRule::HardworkingManPersonalSpace }
                    // Round-start handlers explicitly keep these dormant until
                    // a real decision and resume window exists.
                    | StartRoundPlowFieldIfHouse { .. }
                    | StartRoundCopyUnusedRoundSpace { .. }
                    | StartRoundPlayOccupationIfLessonsUnderused { .. }
                    | StartRoundPlayCardIfStoneHouse { .. }
                    | StartRoundExchangeForFoodAndPoints { .. }
                    | StartRoundPlaceFoodOnNextRoundSpaces { .. }
            )
        })
    }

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
    /// Work phase start: the preparation phase is over and the work phase
    /// opens, before the first worker of the round is placed (A076 わら粘土).
    /// Appended at the enum tail for serde stability, exactly like
    /// `AfterSow` / `WorkPhaseEnd`.
    WorkPhaseStart,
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
    /// A Sow action resolved (B054 肥料運搬車 `after_sow`). Appended at the
    /// enum tail: serde variant names are stable, so existing saves and
    /// PendingDecision payloads keep deserializing.
    AfterSow,
    /// The work phase ended for the round — every player placed their quota
    /// (B117 情報屋 `after_work_phase`, B160 飲み屋の亭主
    /// `end_of_work_phase`). Appended at the enum tail for the same serde
    /// stability reason as `AfterSow`.
    WorkPhaseEnd,
    /// The round ended (all workers placed, harvest resolved if the round
    /// had one) — the "帰宅フェイズ" boundary C084 ライ麦飼料 and the other
    /// non-harvest round-end cards trigger on. Fires in every round; each
    /// card's own condition (e.g. `round_has_no_harvest`) gates whether it
    /// does anything. Appended at the enum tail for the same serde
    /// stability reason as `WorkPhaseEnd`.
    RoundEnd,
    /// A Bake Bread action is about to convert grain (before_bake_bread).
    /// Appended at the enum tail for serde stability (D066 陶磁器).
    BeforeBakeBread,
    /// A Bake Bread action has finished converting grain (after_bake_bread).
    /// Appended at the enum tail for serde stability (C061 ビールジョッキ).
    AfterBakeBread,
    /// A new member actually joined the family, regardless of the source.
    AfterFamilyGrowth,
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
            EventKind::AfterSow,
            EventKind::WorkPhaseEnd,
            EventKind::RoundEnd,
            EventKind::WorkPhaseStart,
            EventKind::BeforeBakeBread,
            EventKind::AfterBakeBread,
            EventKind::AfterFamilyGrowth,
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
                crate::cards::CardEffect::AfterWorkerGain { .. }
                | crate::cards::CardEffect::AfterWorkerGainBundle { .. } => EventKind::WorkerPlaced,
                // t_128d1f02 action-space trigger chapter: all seven variants
                // are after-worker scans (worker placement sites).
                crate::cards::CardEffect::AfterWorkerOrdinalAccumulationGain { .. }
                | crate::cards::CardEffect::AfterWorkerAnimalMarketAdjacentGain { .. }
                | crate::cards::CardEffect::AfterWorkerAccumulationCountGain { .. }
                | crate::cards::CardEffect::AfterWorkerUnusedAccumulationAtLeastGain { .. }
                | crate::cards::CardEffect::AfterWorkerGainByOtherAccumulation { .. }
                | crate::cards::CardEffect::AfterWorkerGainAnimalIfHomeEmpty { .. }
                | crate::cards::CardEffect::AfterWorkerGainIfStockAtMost { .. }
                | crate::cards::CardEffect::AfterWorkerGainPerMarketAnimal { .. }
                | crate::cards::CardEffect::AfterWorkerGainPerBakingImprovement { .. } => {
                    EventKind::WorkerPlaced
                }
                // t_45273004 action-space trigger chapter 2: the after-worker
                // round-card/choice rows scan the same worker-placement site;
                // the before-worker rows are indexed here too so their cards
                // register against WorkerPlaced (their dedicated dispatcher
                // ships with the follow-up before-worker chapter).
                crate::cards::CardEffect::BeforeWorkerGainIfRevealedInRounds { .. }
                | crate::cards::CardEffect::AfterWorkerGainIfPreHarvestRevealedCard { .. }
                | crate::cards::CardEffect::BeforeWorkerGainIfMostRecentRoundCard { .. }
                | crate::cards::CardEffect::BeforeWorkerChoiceAndGainIfMostRecentRoundCard { .. }
                | crate::cards::CardEffect::AfterWorkerGainIfRevealedInRounds { .. }
                | crate::cards::CardEffect::AfterWorkerRoundGatedGain { .. }
                | crate::cards::CardEffect::AfterWorkerChoiceGain { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::OnPlayGain { .. }
                | crate::cards::CardEffect::OnPlayGainPerStored { .. }
                | crate::cards::CardEffect::OnPlayGainIfHouse { .. }
                | crate::cards::CardEffect::OnPlayGainIfRoomCount { .. }
                | crate::cards::CardEffect::OnPlayGainByEmptyFields { .. }
                | crate::cards::CardEffect::OnPlayGainByAnimalTiers { .. }
                | crate::cards::CardEffect::OnPlayGainIfRemainingRounds { .. }
                | crate::cards::CardEffect::OnPlayFirstOccupationImprovementBonus
                | crate::cards::CardEffect::OnPlayUnstartedStageBonus
                | crate::cards::CardEffect::OnPlayPayAnimal { .. }
                | crate::cards::CardEffect::OnPlayGainPerCompletedRoundDiv { .. }
                | crate::cards::CardEffect::OnPlayDoubleChosenSupplyIfRoundAtMost { .. }
                | crate::cards::CardEffect::OnPlayGainPerOtherOccupationIfFirstOwn { .. }
                | crate::cards::CardEffect::OnPlayGainPerImprovementPlayed { .. }
                | crate::cards::CardEffect::OnPlayGainPerCount { .. }
                | crate::cards::CardEffect::PlaceClayOnUnusedFarmyard
                | crate::cards::CardEffect::FreePlayRoundOneLaborStart
                | crate::cards::CardEffect::OpenAirFarmer
| crate::cards::CardEffect::OnPlayExchange { .. }
                                // B-deck on-play chapter 1
                                | crate::cards::CardEffect::OnPlayBuildPasture { .. }
                                | crate::cards::CardEffect::OnPlayUnstartedRoundsWoodAndFence { .. }
                                | crate::cards::CardEffect::OnPlayDrawPlayOrPassOccupation { .. }
                                | crate::cards::CardEffect::OnPlayGainByHandOccupationCount { .. }
                                | crate::cards::CardEffect::OnPlayExchangeGain { .. }
                                | crate::cards::CardEffect::OnPlayGainOrExchangeAnimal { .. }
                                | crate::cards::CardEffect::OnPlayGainEachWithAtLeast { .. }
                                // A006 納屋: per-matching-improvement gain is a
                                // play-time event.
                                | crate::cards::CardEffect::OnPlayGainPerMatchingImprovement { .. }
                                | crate::cards::CardEffect::OnPlayGainIfRound { .. }
                                | crate::cards::CardEffect::OnPlayGainIfPlayerCount { .. }
                                | crate::cards::CardEffect::OnPlayGainAmountEqualRound { .. }
                                | crate::cards::CardEffect::OnPlayGainEachOtherPlayer { .. }
                                | crate::cards::CardEffect::OnPlayChoiceGain { .. }
                                | crate::cards::CardEffect::OnPlayRebuildPasturesWithFreeFences { .. }
                                | crate::cards::CardEffect::OnPlayAddGoodToSingleRemainingFields
                                | crate::cards::CardEffect::OnPlayPlowZigzagField
                                | crate::cards::CardEffect::OnPlayReturnWorkerFromSpace { .. }
                                | crate::cards::CardEffect::OnPlayDiscardGrainFieldForWood { .. }
                                | crate::cards::CardEffect::OnPlayTakeDistinctBuildingResourcesFromAccumulations { .. }
                                | crate::cards::CardEffect::OnPlayAddStoneToEmptyFields { .. }
                                | crate::cards::CardEffect::PostPlayPassLeft
                                | crate::cards::CardEffect::OnPlayPayAlternativeCost { .. }
                                | crate::cards::CardEffect::OnPlayGainWoodPerRoomPlusExtraIfRoomsExceedPeople
                                | crate::cards::CardEffect::OnPlayExchangeAnimal { .. }
                                | crate::cards::CardEffect::OnPlayGainWoodPerAccumulationSpace
                                | crate::cards::CardEffect::OnPlayBuyAnimalWithFood { .. }
                                | crate::cards::CardEffect::OnPlayExchangeUpTo { .. }
                                | crate::cards::CardEffect::OnPlaySowCrop { .. }
                                | crate::cards::CardEffect::OnPlayBarterBuildingResourcesForAnimals { .. }
                                // A019/A044/A047/B020/B045/D043: the placement is a
                                // play-time event; the round-start collection
                                // is indexed below.
                                | crate::cards::CardEffect::OnPlayScheduleNonWoodHouse { .. }
                                | crate::cards::CardEffect::OnPlayPlaceOnRoundSpaces { .. }
                                | crate::cards::CardEffect::OnPlayPlaceAlternatingPayloads {
                                    ..
                                }
                                | crate::cards::CardEffect::OnPlayPlaceFoodOnChosenFutureRound => {
                                    EventKind::CardPlayed
                                }
                                crate::cards::CardEffect::OnPlayGainIfHarvestsEqualOccupations { .. } => {
                                    EventKind::CardPlayed
                                }
                                crate::cards::CardEffect::AfterImprovementPlayedGain { .. } => {
                    EventKind::ImprovementPlayed
                }
                crate::cards::CardEffect::StartRoundGain { .. } => EventKind::RoundStart,
                // A019/B020 (+ A044/A047/B045/D043): collected at each round start.
                crate::cards::CardEffect::StartRoundCollectOwnRoundSpace => EventKind::RoundStart,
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
                // A015/A018/A021/A023/A024 after_worker_space effects
                crate::cards::CardEffect::AfterWorkerSpaceBuildStable { .. }
                | crate::cards::CardEffect::AfterWorkerSpacePlowFields { .. }
                | crate::cards::CardEffect::AfterWorkerSpaceFamilyGrowth { .. }
                | crate::cards::CardEffect::AfterWorkerSpaceImprovementAction { .. }
                | crate::cards::CardEffect::AfterWorkerSpaceBakeBread { .. }
                | crate::cards::CardEffect::AfterWorkerSpaceBuildRooms { .. } => {
                    EventKind::WorkerPlaced
                }
                // A095 釣り師: the granted Major-or-Minor Improvement action
                // follows the worker placement.
                crate::cards::CardEffect::AfterWorkerAccumulationAtMostGrantImprovementAction {
                    ..
                } => EventKind::WorkerPlaced,
                // A115 森林官: the granted one-field sow follows the worker
                // placement.
                crate::cards::CardEffect::AfterWorkerSpaceSowOneField { .. } => {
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
                crate::cards::CardEffect::AfterOccupationBuildStableAtCounts { .. } => {
                    EventKind::CardPlayed
                }
                // B049 fires from dispatch_play's two after-play scans when an
                // occupation or an improvement is placed, so it is indexed under
                // the card-play event.
                crate::cards::CardEffect::AfterPlacementGainIfImprovementsEqualOccupations {
                    ..
                } => EventKind::CardPlayed,
                crate::cards::CardEffect::HarvestFieldGain { .. } => EventKind::Harvest,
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
                crate::cards::CardEffect::AfterHarvestGainPointsIfHouse { .. } => {
                    EventKind::AfterHarvestComplete
                }
                // C113 冬場の管理人: "at the end of each harvest" — the same
                // harvest-tail site as the A145/C066 family.
                crate::cards::CardEffect::AfterHarvestOptionalExchange { .. } => {
                    EventKind::AfterHarvestComplete
                }
                crate::cards::CardEffect::HarvestFieldOptionalExchange { .. } => EventKind::Harvest,
                crate::cards::CardEffect::AfterClayConstructionGain { .. }
                | crate::cards::CardEffect::AfterRoomBuildGain { .. } => {
                    EventKind::ClayConstruction
                }
                // D081 / B016 renovation follow-ups fire from the same clay
                                // construction dispatch as the legacy family.
                                crate::cards::CardEffect::AfterRenovationGain { .. }
                                | crate::cards::CardEffect::AfterRenovationBuildStable { .. }
                                // A120 レンガ大工: the renovation half writes the round-space
                                // schedule, so it is indexed under the same clay-construction
                                // event (its collection half is the RoundStart variant).
                                | crate::cards::CardEffect::AfterRenovationPlaceOnRoundSpaces { .. }
                                | crate::cards::CardEffect::AfterRenovationPlaceOnRoundSpacesRepeating { .. } => {
                                    EventKind::ClayConstruction
                                }
                                // A041 キッチンスライサー: the fireplace -> hearth
                                // upgrade is detected at the same clay-construction
                                // After scan as the renovation follow-ups.
                                | crate::cards::CardEffect::AfterFireplaceUpgradeGain { .. }
                                | crate::cards::CardEffect::AfterMajorImprovementPlaceOnRoundSpaces { .. } => {
                                    EventKind::ClayConstruction
                                }
                crate::cards::CardEffect::AfterRenovationGainFoodAndPointsIfRoundInRange { .. } => {
                    EventKind::ClayConstruction
                }
                crate::cards::CardEffect::AfterRenovationInRounds { .. } => {
                    EventKind::ClayConstruction
                }
                crate::cards::CardEffect::OnPlayGainInRounds { .. } => EventKind::CardPlayed,
                crate::cards::CardEffect::StartRoundGainInRounds { .. } => EventKind::RoundStart,
                crate::cards::CardEffect::AfterWorkerGainInRounds { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::AfterHarvestBakeGain { .. } => EventKind::Bake,
                crate::cards::CardEffect::AfterWorkerGainIfUsed { .. }
                | crate::cards::CardEffect::AfterWorkerGainIfSameGoodAccumulationUsed { .. }
                | crate::cards::CardEffect::AfterWorkerGainPerNewAnimal { .. }
                | crate::cards::CardEffect::AfterWorkerSpaceIfOtherSpaceAccumulationGain { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::OnPlayGainAnimal { .. } => EventKind::CardPlayed,
                crate::cards::CardEffect::OnPlayPlowField { .. } => EventKind::CardPlayed,
                // A001/C002/E001: free stable builds fire at play time.
                crate::cards::CardEffect::OnPlayBuildStable { .. } => EventKind::CardPlayed,
                crate::cards::CardEffect::OnPlayReturnStablesForGood { .. } => {
                    EventKind::CardPlayed
                }
                crate::cards::CardEffect::OnPlayBuildFireplace
                | crate::cards::CardEffect::OnPlaySiteManagerPurchase
                | crate::cards::CardEffect::OnPlayFurrows
                | crate::cards::CardEffect::OnPlayCarriageTrip
                | crate::cards::CardEffect::OnPlayRenovate { .. }
                // A027 窯置き場: the granted fixed-cost oven build fires when
                // its card is played (spec `play: [on_play]`).
                | crate::cards::CardEffect::OnPlayBuildMajorImprovement { .. }
                // E094 預言者: the granted normal-cost fence action fires
                // when its card is played (spec effect `order: 1`).
                | crate::cards::CardEffect::OnPlayBuildFences => {
                    EventKind::CardPlayed
                }
                crate::cards::CardEffect::AfterWorkerGainAnimal { .. }
                | crate::cards::CardEffect::AfterRoomBuildPlaceOnRoundSpaces { .. }
                | crate::cards::CardEffect::AfterWorkerSpacePlaceOnRoundSpaces { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::AfterWorkerOptionalFamilyGrowthForPenalty { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::OnAnyPlayerBuildingResourceConverterPlayed => {
                    EventKind::CardPlayed
                }
                crate::cards::CardEffect::AfterWorkerSpendPlowField { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::AfterWorkerSpendAnimalExchange { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::AfterWorkerScheduleFood { .. } => EventKind::WorkerPlaced,
                crate::cards::CardEffect::HarvestBreedingOptionalBuy { .. } => {
                    EventKind::CardPlayed
                }
                crate::cards::CardEffect::AfterWorkerOptionalBuyBuildingResource { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::AfterWorkerOptionalBuySpecificAnimal { .. }
                | crate::cards::CardEffect::AfterWorkerOptionalBuyAnimalFromTable { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::AfterAnimalMarketOptionalBuySameAnimal { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::AfterBuildRoomOptionalFamilyGrowth { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::AfterWorkerGainPerAnimal { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::AfterWorkerPayToScheduleFood { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::AfterWorkerOptionalExchange { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::AfterWorkerOptionalPayGoodGainAnimal { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::AfterOwnFamilyGrowthGain { .. }
                | crate::cards::CardEffect::AfterOtherPlayerFifthPersonGain { .. } => EventKind::AfterFamilyGrowth,
                crate::cards::CardEffect::AfterOtherPlayerRenovationGain { .. }
                | crate::cards::CardEffect::AfterRoomBuildPerRoomFoodPoints { .. }
                | crate::cards::CardEffect::AfterAnyWoodRoomBuildGain { .. } => EventKind::ClayConstruction,
                crate::cards::CardEffect::StockProtectorFencing { .. } => EventKind::WorkerPlaced,
                crate::cards::CardEffect::BeforeWorkerGainIfAccumulatedWood { .. } => EventKind::WorkerPlaced,
                crate::cards::CardEffect::AfterAnyWorkerGain { .. }
                | crate::cards::CardEffect::AfterOtherPlayerWorkerGain { .. }
                | crate::cards::CardEffect::AfterAnyWorkerWoodlandPairGain { .. }
                | crate::cards::CardEffect::AfterAnyWorkerPigMarketGain { .. } => {
                    EventKind::WorkerPlaced
                }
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
                // A137 川辺の羊飼い: after-worker optional take from the paired space.
                crate::cards::CardEffect::AfterWorkerOptionalTakeOtherAccumulation { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::AfterWorkerOptionalBundleGain { .. } => {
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
                // B054 肥料運搬車: the per-stable food gain fires when the
                // owner's Sow action resolves.
                crate::cards::CardEffect::AfterSowGainPerStable { .. } => EventKind::AfterSow,
                // A079 園芸用くわ / C073 海藻肥料: both fire after the
                // owner's unconditional Sow resolves.
                crate::cards::CardEffect::AfterSowGainIfVegetableSown { .. }
                | crate::cards::CardEffect::AfterSowGainWithRoundAlternative { .. }
                // E071/E079: both halves fire when the owner's sow resolves.
                | crate::cards::CardEffect::AfterSowGainIfSownAtLeast { .. }
                | crate::cards::CardEffect::AfterSowExtraCropOnPastureAdjacent { .. } => {
                    EventKind::AfterSow
                }
                // B117 情報屋 / B160 飲み屋の亭主: both fire at the end of
                // the work phase, for every player.
                crate::cards::CardEffect::AfterWorkPhaseGainIfResourceGreaterThan { .. }
                | crate::cards::CardEffect::EndOfWorkPhaseGainIfOwnerUsedSpaces { .. }
                | crate::cards::CardEffect::EndOfWorkPhaseGainIfSpacesOccupied { .. } => {
                    EventKind::WorkPhaseEnd
                }
                // C084 ライ麦飼料 family / B053 / D064: fires at the round-end dispatch.
                crate::cards::CardEffect::SpecialBreed { .. }
                | crate::cards::CardEffect::NonHarvestRoundEndChooseExchange { .. }
                | crate::cards::CardEffect::NonHarvestRoundEndBakeBread
                | crate::cards::CardEffect::NonHarvestRoundEndFoodDebt => EventKind::RoundEnd,
                // B139 森林科学者: fires at the round-end dispatch in EVERY
                // round (printed trigger: each round's Return Home phase,
                // harvest rounds included).
                crate::cards::CardEffect::RoundEndGainIfBoardWoodEmpty { .. } => {
                    EventKind::RoundEnd
                }
                crate::cards::CardEffect::HarvestStartGainIfFields { .. }
                | crate::cards::CardEffect::HarvestStartGain { .. }
                | crate::cards::CardEffect::HarvestStartGainAnimalByFencedStables => {
                    EventKind::Harvest
                }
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
                                // A076/B070/B089/B110/A096/B116/C103/E102 round-start and
                                // preparation-phase cards fire at the round-start dispatch
                                // (the accumulation refill is the end of the preparation
                                // phase, and it runs immediately before the dispatch).
                                crate::cards::CardEffect::StartRoundBuyCropsIfHarvestRound { .. }
                                | crate::cards::CardEffect::StartRoundGainIfStoneStock { .. }
                                | crate::cards::CardEffect::StartRoundGainIfStoneSpaceRevealed { .. }
                                | crate::cards::CardEffect::StartRoundGainIfReedBedReceivedReed { .. }
                                | crate::cards::CardEffect::StartRoundBuildStableIfStoneHouse { .. }
                                | crate::cards::CardEffect::StartRoundChooseExchange { .. }
                                | crate::cards::CardEffect::StartRoundBuyGoodForFamilyFood { .. } => {
                                    EventKind::RoundStart
                                }
                                // A076 わら粘土: the work phase opens after the preparation
                                // phase and before the first worker placement.
                                crate::cards::CardEffect::WorkPhaseStartOptionalExchange { .. }
                                | crate::cards::CardEffect::WorkPhaseStartGain { .. }
                                | crate::cards::CardEffect::WorkPhaseStartGainPointsIfResources { .. } => {
                                    EventKind::WorkPhaseStart
                                }
                                crate::cards::CardEffect::BeforeBakeGainPerAccumulationWorker { .. }
                                | crate::cards::CardEffect::BeforeBakeOptionalExchange { .. } => {
                                    EventKind::BeforeBakeBread
                                }
                                crate::cards::CardEffect::BeforeBakeBreadOptionalExchange { .. } => {
                                    EventKind::BeforeBakeBread
                                }
                                crate::cards::CardEffect::AfterBakeBreadOptionalExchange { .. } => {
                                    EventKind::AfterBakeBread
                                }
                                // Paid in the canonical bake settlement, including granted bakes.
                                crate::cards::CardEffect::AfterBakeBreadGainIfAnimal { .. } => continue,
                crate::cards::CardEffect::AfterSowGain { .. } => EventKind::WorkerPlaced,
                crate::cards::CardEffect::AfterSowGainPerDistinctCrop { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::AfterSowGainPerDistinctCropIncludingGrants { .. } => {
                    // A granted sow without a work space has its own dispatch.
                    self.event_index
                        .by_kind
                        .get_mut(&EventKind::AfterSow)
                        .unwrap()
                        .push(card_id);
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::AfterWorkerBonusPoints { .. }
                | crate::cards::CardEffect::Passive {
                    rule: crate::cards::PassiveRule::SpecialFoodFirstAccumulationLivestock,
                } => EventKind::WorkerPlaced,
                crate::cards::CardEffect::Passive { .. }
                | crate::cards::CardEffect::Prerequisite { .. }
                | crate::cards::CardEffect::PlayCost { .. }
                | crate::cards::CardEffect::AdditionalPlayCostInRounds { .. } | crate::cards::CardEffect::PlayCostPerFamilyMember { .. }
                | crate::cards::CardEffect::EndGameBonus { .. }
                | crate::cards::CardEffect::AllPlayerEndGameBonus { .. }
                | crate::cards::CardEffect::HarvestFeedingGain { .. }
                | crate::cards::CardEffect::HarvestFeedingGainIfHouse { .. }
                | crate::cards::CardEffect::HarvestFeedingOptionalExchange { .. }
                | crate::cards::CardEffect::BreedingPhaseStartGainAnimalIfUnfencedEmptyStable {
                    ..
                }
                | crate::cards::CardEffect::AnimalHolding { .. } => continue,
                crate::cards::CardEffect::OnPlayGainChoice { .. }
                | crate::cards::CardEffect::OnPlayPlowUpTo { .. } => EventKind::CardPlayed,
                crate::cards::CardEffect::OnPlayPlaceOnCard { .. }
                | crate::cards::CardEffect::AfterWorkerPlaceOnCard { .. }
                | crate::cards::CardEffect::AfterWorkerGainFromCard { .. }
                | crate::cards::CardEffect::AfterRenovationRestockCard { .. }
                | crate::cards::CardEffect::CardEmptyTrigger { .. }
                | crate::cards::CardEffect::CardThresholdTrigger { .. }
                | crate::cards::CardEffect::EndGameScoreFromCard { .. }
                | crate::cards::CardEffect::EndScoringGainVegetablesByCardSets
                | crate::cards::CardEffect::OnPlayOccupationGainAllFromCard { .. }
                | crate::cards::CardEffect::StartRoundGainFromCard { .. }
                | crate::cards::CardEffect::FeedingPhaseGainFromCard { .. }
                | crate::cards::CardEffect::AfterHarvestPlaceOnCard { .. }
                | crate::cards::CardEffect::OnPlayPlaceFieldTilesOnCard { .. }
                | crate::cards::CardEffect::AfterWorkerPlowExtraFromCard { .. }
                | crate::cards::CardEffect::OnPlayPlaceFencesOnCard { .. }
                | crate::cards::CardEffect::BuildFenceFreeFromCard { .. }
                | crate::cards::CardEffect::StartRoundCardChoice { .. }
                | crate::cards::CardEffect::AfterCardPlayGainFromCard { .. }
                | crate::cards::CardEffect::AfterMajorImprovementPlaceOnCard { .. }
                | crate::cards::CardEffect::AfterAnyWorkerPlaceOnCard { .. }
                | crate::cards::CardEffect::MajorImprovementFreeFromCard { .. }
                | crate::cards::CardEffect::AfterRoomBuildPlaceOnCard { .. }
                | crate::cards::CardEffect::BeforeCookingImprovementMoveFromCard { .. }
                | crate::cards::CardEffect::AfterAnyImprovementPlaceOnCard { .. }
                | crate::cards::CardEffect::AfterImprovementGainAnimalIfMajor { .. }
                | crate::cards::CardEffect::FeedingPhaseGainPerCardCounter { .. }
                | crate::cards::CardEffect::GrowFamilyNoRoom
                | crate::cards::CardEffect::MoveAllCardCounterToSupply { .. }
                | crate::cards::CardEffect::ExchangeCardCounterForBoarOnCard { .. }
                | crate::cards::CardEffect::BeforeBakeBreadGainPerAccumulationWorker { .. }
                | crate::cards::CardEffect::ReturningHomeGainIf { .. }
                | crate::cards::CardEffect::Anytime(_) => continue,
                crate::cards::CardEffect::SpendResource { trigger, .. } => match trigger {
                    crate::cards::SpendResourceTrigger::AfterWorkerSpaces { .. } => {
                        EventKind::WorkerPlaced
                    }
                    crate::cards::SpendResourceTrigger::AfterBakeBread => EventKind::AfterBakeBread,
                    crate::cards::SpendResourceTrigger::HarvestStart
                    | crate::cards::SpendResourceTrigger::HarvestFieldPhase
                    | crate::cards::SpendResourceTrigger::HarvestFeeding => continue,
                },
                crate::cards::CardEffect::PlowField { trigger, .. } => match trigger {
                    crate::cards::PlowFieldTrigger::OnPlay
                    | crate::cards::PlowFieldTrigger::AfterMinorFromHand => EventKind::CardPlayed,
                    crate::cards::PlowFieldTrigger::AfterWorkerSpaces { .. }
                    | crate::cards::PlowFieldTrigger::AfterWorkerSpacesIfUsed { .. }
                    | crate::cards::PlowFieldTrigger::BeforeUnconditionalSow
                    | crate::cards::PlowFieldTrigger::AfterAccumulatedAnimalsAccommodated => {
                        EventKind::WorkerPlaced
                    }
                },
                crate::cards::CardEffect::AfterImprovementGain { .. }
                | crate::cards::CardEffect::AfterImprovementChooseGain { .. } => {
                    EventKind::ClayConstruction
                }
                crate::cards::CardEffect::AfterFenceBuildStable { .. }
                | crate::cards::CardEffect::AfterFenceBuildExchange { .. }
                | crate::cards::CardEffect::AfterFencePlaceSheepOnLargePasture { .. }
                | crate::cards::CardEffect::AfterFenceNewPastureGain { .. }
                | crate::cards::CardEffect::AfterStableBuiltGainFood { .. }
                | crate::cards::CardEffect::AfterStableBuildPlaceFoodOnRoundSpaces { .. }
                | crate::cards::CardEffect::AfterTurnMultipleStablesGainAnimal { .. }
                | crate::cards::CardEffect::AfterStableOrdinalGain { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::OnPlayGainByMajorImprovementsThresholds { .. } => {
                    EventKind::CardPlayed
                }
                crate::cards::CardEffect::HardCluster2Card { .. } => EventKind::CardPlayed,
                crate::cards::CardEffect::OnPlayGainPerRemainingRound { .. } => {
                    EventKind::CardPlayed
                }
                crate::cards::CardEffect::OtherPlayerReactionCard { .. }
                | crate::cards::CardEffect::OtherPlayerInterruptCard { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::AfterOccupationPlayOrderReward { .. } => {
                    EventKind::CardPlayed
                }
                crate::cards::CardEffect::OnPlayGainIfOnlyOwnerWithRooms { .. } => {
                    EventKind::CardPlayed
                }
                crate::cards::CardEffect::OnPlayGainBySpace { .. }
                | crate::cards::CardEffect::HarvestFinalBonusExchange { .. } => EventKind::CardPlayed,
                crate::cards::CardEffect::HarvestStartBuyAnimalPerPasture { .. }
                | crate::cards::CardEffect::BeforeFinalHarvestCollectAllBoardGoods => {
                    EventKind::Harvest
                }
                crate::cards::CardEffect::AfterClaySpacePlaceClayToPlow
                | crate::cards::CardEffect::AfterReedBankExchangeReedForVegetable
                | crate::cards::CardEffect::AfterGrainUtilizationPlaceFoodForBonusPoint => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::HarvestFieldOptionalAddCrop { .. }
                | crate::cards::CardEffect::HarvestFieldBonusExchange { .. } => EventKind::Harvest,
                crate::cards::CardEffect::AfterOccupationPlayOptionalPayForFoodPerOccupation {
                    ..
                } => EventKind::CardPlayed,
                crate::cards::CardEffect::SkipNextHarvest
                | crate::cards::CardEffect::SowYieldDelta { .. } => EventKind::CardPlayed,
                crate::cards::CardEffect::ReplantLastCropAfterHarvest
                | crate::cards::CardEffect::StableFertilizerExtraHarvest => EventKind::Harvest,
                crate::cards::CardEffect::AfterWorkerOptionalMultiExchange { .. }
                | crate::cards::CardEffect::AfterWorkerOptionalPayForFoodPerPersonAndGood {
                    ..
                } => EventKind::WorkerPlaced,
                crate::cards::CardEffect::AfterWorkerBuildRoomAndStableGainAnimalByHouse {
                    ..
                } => EventKind::WorkerPlaced,
                crate::cards::CardEffect::OnPlayChooseAnimalDoubleIfRoundAtMost { .. } => {
                    EventKind::CardPlayed
                }
                crate::cards::CardEffect::BeforeHarvestDiscardFieldGrainForBoars { .. } => continue,
                // D126 畑の耕作者: the stack is created when the card is
                // played, so the event index treats it as a CardPlayed entry.
                crate::cards::CardEffect::CardStackLoad { .. } => EventKind::CardPlayed,
                crate::cards::CardEffect::HarvestStartBasketCarrierPurchase { .. } => continue,
                // E140 荷馬車の運転手: an after-worker trigger on the owner's
                // own building-resource accumulation space use.
                crate::cards::CardEffect::AfterWorkerGainPerBuildingResourceTaken { .. } => {
                    EventKind::WorkerPlaced
                }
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
                        crate::cards::CardEffect::AfterWorkerGainBundle { spaces, goods } => {
                            if spaces.is_empty() || goods.iter().any(|(_, n)| *n == 0 || *n > 30) {
                                return true;
                            }
                            goods.iter().map(|(_, amount)| *amount).max().unwrap_or(0)
                        }
                        crate::cards::CardEffect::AfterWorkerGainByOtherAccumulation { tiers } =>
                            tiers.iter().map(|rule| rule.reward_amount).max().unwrap_or(0),
                        crate::cards::CardEffect::OnPlayGainAnimal { .. } => 1,
                        crate::cards::CardEffect::AfterImprovementGainAnimalIfMajor { amount, .. }
                        | crate::cards::CardEffect::AfterBakeBreadGainIfAnimal { amount, .. } => *amount,
                        crate::cards::CardEffect::OnPlayGainChoice { .. } => 1,
                        crate::cards::CardEffect::HarvestBreedingOptionalBuy {
                            gain_amount, ..
                        } => *gain_amount,
                        crate::cards::CardEffect::AfterWorkerOptionalBuyBuildingResource {
                            ..
                        } => 1,
                        crate::cards::CardEffect::AfterWorkerOptionalBuySpecificAnimal { food_cost, .. } => *food_cost,
                        // B139 森林科学者: the per-round gain is the larger of
                        // the two printed tiers (rounds 1-4 vs round 5+).
                        crate::cards::CardEffect::RoundEndGainIfBoardWoodEmpty {
                            food_rounds_1_4,
                            food_round_5_plus,
                        } => (*food_rounds_1_4).max(*food_round_5_plus),
                        crate::cards::CardEffect::AfterWorkerOptionalBuyAnimalFromTable {
                            ..
                        } => 1,
                        crate::cards::CardEffect::AfterAnimalMarketOptionalBuySameAnimal {
                            ..
                        } => 1,
                        crate::cards::CardEffect::AfterBuildRoomOptionalFamilyGrowth { .. } => 1,
                        crate::cards::CardEffect::OnPlayGain { amount, .. }
                        | crate::cards::CardEffect::AfterWorkerGain { amount, .. }
                        | crate::cards::CardEffect::AfterWorkerSpendPlowField { amount, .. }
                        | crate::cards::CardEffect::AfterWorkerSpendAnimalExchange {
                            give_amount: amount,
                            ..
                        }
                        | crate::cards::CardEffect::AfterWorkerGainPerAnimal {
                            per: amount, ..
                        }
                        | crate::cards::CardEffect::AfterWorkerPayToScheduleFood {
                            pay_amount: amount,
                            ..
                        }
                        | crate::cards::CardEffect::AfterWorkerOptionalExchange {
                            give_amount: amount,
                            ..
                        }
                        | crate::cards::CardEffect::AfterWorkerOptionalPayGoodGainAnimal {
                            amount,
                            ..
                        } => *amount,
                        crate::cards::CardEffect::OnPlayGainAmountEqualRound { .. } => 1,
                        crate::cards::CardEffect::EndGameBonus { .. }
                        | crate::cards::CardEffect::AllPlayerEndGameBonus { .. }
                        | crate::cards::CardEffect::Prerequisite { .. }
                        | crate::cards::CardEffect::PlayCost { .. }
                        | crate::cards::CardEffect::AdditionalPlayCostInRounds { .. } | crate::cards::CardEffect::PlayCostPerFamilyMember { .. }
                        | crate::cards::CardEffect::OnPlayPlowUpTo { .. }
                        | crate::cards::CardEffect::Passive { .. }
                        | crate::cards::CardEffect::PlaceClayOnUnusedFarmyard
                        | crate::cards::CardEffect::FreePlayRoundOneLaborStart
                        | crate::cards::CardEffect::OpenAirFarmer
                        | crate::cards::CardEffect::AfterWorkerScheduleFood { .. }
                        | crate::cards::CardEffect::AfterAnimalAcquisitionBonusPoints { .. }
                        | crate::cards::CardEffect::OnPlayFirstOccupationImprovementBonus
                        | crate::cards::CardEffect::OnPlayUnstartedStageBonus
                        | crate::cards::CardEffect::OnPlayPayAnimal { .. }
                        | crate::cards::CardEffect::OnPlayGainPerCompletedRoundDiv { .. }
                        | crate::cards::CardEffect::OnPlayDoubleChosenSupplyIfRoundAtMost { .. }
                        | crate::cards::CardEffect::OnPlayGainPerOtherOccupationIfFirstOwn { .. }
                        | crate::cards::CardEffect::HarvestFieldBonusExchange { .. }
                        | crate::cards::CardEffect::EndScoringGainVegetablesByCardSets
                        | crate::cards::CardEffect::HarvestFinalBonusExchange { .. } => 1,
                        | crate::cards::CardEffect::OnPlayGainIfOnlyOwnerWithRooms { .. } => 1,
                        | crate::cards::CardEffect::AfterWorkerOptionalMultiExchange { .. }
                        | crate::cards::CardEffect::AfterWorkerOptionalPayForFoodPerPersonAndGood {
                            ..
                        }
                        | crate::cards::CardEffect::AfterOccupationPlayOptionalPayForFoodPerOccupation {
                            ..
                        } => 1,
                                                // t_128d1f02 action-space trigger chapter: every tier row
                                                // grants one unit (or one animal), so the ceiling is 1.
                                                | crate::cards::CardEffect::AfterWorkerAnimalMarketAdjacentGain { .. }
                                                | crate::cards::CardEffect::AfterWorkerOrdinalAccumulationGain { .. }
                                                | crate::cards::CardEffect::AfterWorkerAccumulationCountGain { .. }
                                                | crate::cards::CardEffect::AfterWorkerUnusedAccumulationAtLeastGain { .. }
                                                | crate::cards::CardEffect::AfterWorkerGainAnimalIfHomeEmpty { .. }
                                                | crate::cards::CardEffect::AfterWorkerGainIfStockAtMost { .. }
                                                | crate::cards::CardEffect::AfterWorkerGainPerMarketAnimal { .. }
                                                | crate::cards::CardEffect::AfterWorkerGainPerBakingImprovement { .. } => 1,
                                                // t_45273004: fixed-amount before/after rows carry their
                                                // printed amount; choice rows are bounded option
                                                // lists reported as one unit.
                                                | crate::cards::CardEffect::BeforeWorkerGainIfRevealedInRounds { amount, .. }
                                                | crate::cards::CardEffect::BeforeWorkerGainIfAccumulatedWood { food: amount, .. }
                                                | crate::cards::CardEffect::StockProtectorFencing { wood: amount }
                                                | crate::cards::CardEffect::AfterWorkerGainIfRevealedInRounds { amount, .. }
                                                | crate::cards::CardEffect::BeforeWorkerGainIfMostRecentRoundCard { amount, .. }
                                                | crate::cards::CardEffect::AfterWorkerGainIfPreHarvestRevealedCard { amount, .. } => *amount,
                                                crate::cards::CardEffect::BeforeWorkerChoiceAndGainIfMostRecentRoundCard { .. }
                                                | crate::cards::CardEffect::AfterWorkerRoundGatedGain { .. }
                                                | crate::cards::CardEffect::AfterWorkerChoiceGain { .. }
                                                | crate::cards::CardEffect::AfterClaySpacePlaceClayToPlow
                                                | crate::cards::CardEffect::AfterReedBankExchangeReedForVegetable
                                                | crate::cards::CardEffect::BeforeFinalHarvestCollectAllBoardGoods
                                                | crate::cards::CardEffect::AfterGrainUtilizationPlaceFoodForBonusPoint => 1,
                                                #[cfg(test)]
                                                crate::cards::CardEffect::PendingProbe { .. } => 1,
                        | crate::cards::CardEffect::AnimalHolding { .. }
                        | crate::cards::CardEffect::AfterWorkerOptionalFamilyGrowthForPenalty { .. }
                        | crate::cards::CardEffect::OnAnyPlayerBuildingResourceConverterPlayed => 1,
                        crate::cards::CardEffect::OnPlayGainPerStored { amount, .. }
| crate::cards::CardEffect::OnPlayGainIfHouse { amount, .. }
                        | crate::cards::CardEffect::OnPlayGainIfRoomCount { amount, .. }
                        | crate::cards::CardEffect::OnPlayGainIfRemainingRounds { amount, .. }
                        | crate::cards::CardEffect::OnPlayGainEachWithAtLeast { amount, .. } => {
                            *amount
                        }
                        crate::cards::CardEffect::OnPlayGainByEmptyFields { tiers, .. }
                        | crate::cards::CardEffect::OnPlayGainByAnimalTiers { tiers, .. } => {
                            if tiers.is_empty() || tiers.iter().any(|(_, a)| *a == 0) {
                                0
                            } else {
                                tiers.iter().map(|(_, a)| *a).max().unwrap_or(0)
                            }
                        }
                        crate::cards::CardEffect::StartRoundGain { amount, .. }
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
                        | crate::cards::CardEffect::AfterWorkerGainPerNewAnimal { amount, .. }
                        | crate::cards::CardEffect::AfterWorkerSpaceIfOtherSpaceAccumulationGain {
                            amount,
                            ..
                        }
                        | crate::cards::CardEffect::AfterWorkerGainIfSameGoodAccumulationUsed {
                            amount,
                            ..
                        }
                        | crate::cards::CardEffect::AfterWorkerGainIfOwnsAnimal { amount, .. }
                        | crate::cards::CardEffect::AfterWorkerGainIfFencesAtLeastRound { amount, .. }
                        | crate::cards::CardEffect::AfterWorkerGainIfAnimalAccumulationAtLeast {
                            amount,
                            ..
                        } => *amount,
                        // E140: the food amount is read from the space use at
                        // resolution time, not fixed here; report the per
                        // resource multiplier so the sanity check still
                        // rejects a zero/absurd printed value.
                        crate::cards::CardEffect::AfterWorkerGainPerBuildingResourceTaken {
                            amount_per_resource,
                            ..
                        } => *amount_per_resource,
                        | crate::cards::CardEffect::AfterClayConstructionGain { amount, .. }
                        | crate::cards::CardEffect::AfterRoomBuildGain { amount, .. }
                                                                        | crate::cards::CardEffect::AfterRenovationGain { amount, .. }
                                                                        | crate::cards::CardEffect::AfterRoomBuildPlaceOnRoundSpaces { amount, .. }
                                                                        | crate::cards::CardEffect::AfterMajorImprovementPlaceOnRoundSpaces { amount, .. }
                                                                        | crate::cards::CardEffect::AfterRenovationPlaceOnRoundSpaces { amount, .. }
                                                                        | crate::cards::CardEffect::AfterRenovationPlaceOnRoundSpacesRepeating { amount, .. }
                                                                        | crate::cards::CardEffect::AfterHarvestBakeGain { amount }
                                                | crate::cards::CardEffect::OnPlayGainPerCount { amount, .. }
                                                | crate::cards::CardEffect::OnPlayGainIfHarvestsEqualOccupations { amount, .. }
                                                | crate::cards::CardEffect::AfterHarvestGain { amount, .. }
                                                | crate::cards::CardEffect::AfterHarvestGainIfAtLeast { amount, .. } => {
                                                    *amount
                                                }
                                                // C113 冬場の管理人: the purchased amount bounds the
                                                // gain; the paid food is a cost, not a grant.
                                                crate::cards::CardEffect::AfterHarvestOptionalExchange {
                                                    gain_amount,
                                                    ..
                                                } => {
                                                    *gain_amount
                                                }
                        // A041 キッチンスライサー: 一回の改良で二種の資源を得る。
                        // 両方の量が上限を超えるほど大きいことはないので、大きい量が上限となる。
                        crate::cards::CardEffect::AfterFireplaceUpgradeGain { wood, vegetable } => {
                            (*wood).max(*vegetable)
                        }
                        crate::cards::CardEffect::AfterHarvestChooseGainIfAtLeast {
                            amount,
                            upgrade_amount,
                            ..
                        } => (*amount).max(*upgrade_amount),
                        // E099: bonus points are not a supply resource; the
                        // printed 1 point still participates in the sanity cap.
                        crate::cards::CardEffect::AfterHarvestGainPointsIfHouse {
                            points,
                            ..
                        } => *points,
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
                        crate::cards::CardEffect::AfterRenovationBuildStable { .. }
                        | crate::cards::CardEffect::HarvestStartGainAnimalByFencedStables => 1,
                        crate::cards::CardEffect::BeforeBakeGainPerAccumulationWorker {
                            amount,
                            ..
                        } => *amount,
                        crate::cards::CardEffect::BeforeBakeOptionalExchange {
                            gain_amount,
                            ..
                        } => *gain_amount,
                        // C084 / B053 / D064: non-harvest round-end effects.
                        crate::cards::CardEffect::SpecialBreed { .. }
                        | crate::cards::CardEffect::NonHarvestRoundEndChooseExchange { .. }
                        | crate::cards::CardEffect::NonHarvestRoundEndBakeBread
                        | crate::cards::CardEffect::NonHarvestRoundEndFoodDebt => 1,
                        // B134: the food amount bounds the resource gain; the
                        // bonus points are not a supply resource.
                        crate::cards::CardEffect::AfterRenovationGainFoodAndPointsIfRoundInRange {
                            food,
                            ..
                        } => *food,
                        crate::cards::CardEffect::AfterWorkerGainAnimal { amount, .. }
                        | crate::cards::CardEffect::OnPlayGainIfRound { amount, .. }
                        | crate::cards::CardEffect::OnPlayGainIfPlayerCount { amount, .. }
                        | crate::cards::CardEffect::AfterRoomBuildPerRoomFoodPoints { food: amount, .. }
                        | crate::cards::CardEffect::AfterAnyWoodRoomBuildGain { amount, .. }
                        | crate::cards::CardEffect::AfterOtherPlayerRenovationGain { amount, .. }
                        | crate::cards::CardEffect::OnPlayGainEachOtherPlayer { amount, .. }
                        | crate::cards::CardEffect::AfterAnyWorkerGain { amount, .. }
                        | crate::cards::CardEffect::AfterAnyWorkerPigMarketGain { amount, .. }
                        | crate::cards::CardEffect::AfterAnyWorkerOthersGain { amount, .. }
                        | crate::cards::CardEffect::AfterOwnFamilyGrowthGain { amount, .. }
                        | crate::cards::CardEffect::AfterOtherPlayerFifthPersonGain { amount, .. }
                        | crate::cards::CardEffect::AfterOtherPlayerWorkerGain { amount, .. }
                        | crate::cards::CardEffect::AfterAnyWorkerWoodlandPairGain { amount, .. }
                        | crate::cards::CardEffect::AfterAnyWorkerGainByCountIfNotActor {
                            base_amount: amount, ..
                        }
                        | crate::cards::CardEffect::HarvestStartGainIfFields { amount, .. }
                        | crate::cards::CardEffect::HarvestStartGain { amount, .. }
                        | crate::cards::CardEffect::BeforeBakeBreadGainPerAccumulationWorker {
                            amount,
                            ..
                        }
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
                        }
                        // B054/B117/B160: fixed printed amounts (1) on the
                        // chapter-1 remaining-effect variants.
                        | crate::cards::CardEffect::AfterSowGainPerStable { amount, .. }
                        | crate::cards::CardEffect::AfterSowGainIfSownAtLeast { amount, .. }
                        | crate::cards::CardEffect::AfterSowExtraCropOnPastureAdjacent {
                            amount,
                        }
                        | crate::cards::CardEffect::AfterWorkPhaseGainIfResourceGreaterThan {
                            amount,
                            ..
                        }
                        | crate::cards::CardEffect::ReturningHomeGainIf { amount, .. }
                        | crate::cards::CardEffect::EndOfWorkPhaseGainIfOwnerUsedSpaces { amount, .. }
                        | crate::cards::CardEffect::EndOfWorkPhaseGainIfSpacesOccupied {
                            amount, ..
                        } => {
                            *amount
                        }
                        // C142: the owner's bundle total bounds the gain amount.
                        crate::cards::CardEffect::AfterWorkerOptionalBundleGain { owner_goods, .. } => {
                            owner_goods.iter().map(|(_, amount)| *amount).sum::<u32>()
                        }
                        // A137: one item moves from the paired space.
                        crate::cards::CardEffect::AfterWorkerOptionalTakeOtherAccumulation { .. } => {
                            1
                        }
                        crate::cards::CardEffect::OnPlayPlowField { fields, .. } => *fields,
                        crate::cards::CardEffect::OnPlayBuildPasture { .. } => 1,
                        // C135/E136: highest resource-tier amount (the optional
                        // fence half is non-resource metadata).
                        crate::cards::CardEffect::OnPlayUnstartedRoundsWoodAndFence {
                            thresholds, ..
                        } => thresholds.iter().map(|(_, amt)| *amt).max().unwrap_or(0),
                        crate::cards::CardEffect::OnPlayDrawPlayOrPassOccupation { food_cost } => {
                            *food_cost
                        }
                        crate::cards::CardEffect::OnPlayGainByHandOccupationCount { .. } => 1,
                        // A006 納屋: every matching pair grants one unit, so
                        // the per-effect ceiling is 1.
                        crate::cards::CardEffect::OnPlayGainPerMatchingImprovement { .. } => 1,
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
                        crate::cards::CardEffect::OnPlayDiscardGrainFieldForWood {
                            wood_per_grain,
                        } => *wood_per_grain,
                        crate::cards::CardEffect::OnPlayRebuildPasturesWithFreeFences {
                            free_fences,
                        } => u32::from(*free_fences),
                        crate::cards::CardEffect::OnPlayTakeDistinctBuildingResourcesFromAccumulations {
                            count,
                        } => u32::from(*count),
                        crate::cards::CardEffect::OnPlayAddGoodToSingleRemainingFields
                        | crate::cards::CardEffect::OnPlayPlowZigzagField
                        | crate::cards::CardEffect::OnPlayReturnWorkerFromSpace { .. } => 1,
                        crate::cards::CardEffect::OnPlayAddStoneToEmptyFields {
                            amount, ..
                        } => *amount,
                        crate::cards::CardEffect::OnPlayPayAlternativeCost { .. }
                        | crate::cards::CardEffect::OnPlaySowCrop { .. } => 1,
                        crate::cards::CardEffect::OnPlayGainWoodPerRoomPlusExtraIfRoomsExceedPeople
                        | crate::cards::CardEffect::OnPlayGainWoodPerAccumulationSpace => 6,
                        crate::cards::CardEffect::OnPlayExchangeAnimal { receive_amount, .. } => {
                            *receive_amount
                        }
                        crate::cards::CardEffect::OnPlayBuyAnimalWithFood { .. } => 1,
                        crate::cards::CardEffect::OnPlayExchangeUpTo { max_amount, .. } => {
                            *max_amount
                        }
                        crate::cards::CardEffect::OnPlayBarterBuildingResourcesForAnimals {
                            max_exchanges,
                        } => u32::from(*max_exchanges),
                        crate::cards::CardEffect::OnPlayChoiceGain { options } => {
                            options.iter().map(|o| o.amount).max().unwrap_or(1)
                        }
                        crate::cards::CardEffect::OnPlayReturnStablesForGood {
                            amount_per_stable,
                            ..
                        } => *amount_per_stable,
                        // Zone-move metadata carries no gain amount.
                        crate::cards::CardEffect::PostPlayPassLeft => 1,
                        // A001/C002/E001: the on-play stable build carries its
                        // stable amount in the effect params.
                        crate::cards::CardEffect::OnPlayBuildStable { amount, .. } => *amount,
                        crate::cards::CardEffect::AfterOccupationBuildStableAtCounts {
                            counts,
                            ..
                        } => counts.len().max(1) as u32,
                        crate::cards::CardEffect::OnPlayBuildFireplace
                        | crate::cards::CardEffect::OnPlaySiteManagerPurchase
                        | crate::cards::CardEffect::OnPlayFurrows
                        | crate::cards::CardEffect::OnPlayCarriageTrip
                        | crate::cards::CardEffect::OnPlayRenovate { .. } => 1,
                        // A027: the fixed substitute-cost bundle bounds the sanity
                        // check (twin of `cards::CardSet::validate`'s match).
                        crate::cards::CardEffect::OnPlayBuildMajorImprovement { cost, .. } => {
                            cost.iter().map(|(_, amount)| *amount).max().unwrap_or(1)
                        }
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
                        crate::cards::CardEffect::AfterSowGain { amount, .. }
                        | crate::cards::CardEffect::AfterSowGainPerDistinctCrop { amount }
                        | crate::cards::CardEffect::AfterSowGainPerDistinctCropIncludingGrants { amount }
                        | crate::cards::CardEffect::AfterWorkerBonusPoints { amount, .. } => {
                            *amount
                        }
                        // A079: bundle total; C073: larger round-switch amount.
                        crate::cards::CardEffect::AfterSowGainIfVegetableSown { gains } => {
                            gains.iter().map(|(_, amount)| *amount).sum()
                        }
                        crate::cards::CardEffect::AfterSowGainWithRoundAlternative {
                            primary_amount,
                            alternate_amount,
                            ..
                        } => (*primary_amount).max(*alternate_amount),
                        // A019/A044/A047/B020/B045/D043: the payoff is per placed
                        // payload; a field tile pays no good (neutral unit).
                        crate::cards::CardEffect::OnPlayPlaceAlternatingPayloads {
                            first,
                            second,
                            ..
                        } => {
                            let amount = |payload: &crate::model::RoundSpacePayload| match payload {
                                crate::model::RoundSpacePayload::Good { amount, .. }
                                | crate::model::RoundSpacePayload::Animal { amount, .. } => *amount,
                                _ => 1,
                            };
                            amount(first).max(amount(second))
                        },
                        crate::cards::CardEffect::OnPlayScheduleNonWoodHouse { amount, .. } => *amount,
                        crate::cards::CardEffect::OnPlayPlaceOnRoundSpaces { payloads, .. }
                        | crate::cards::CardEffect::AfterWorkerSpacePlaceOnRoundSpaces {
                            payloads,
                            ..
                        } => {
                            payloads
                                .iter()
                                .map(|payload| match payload {
                                    crate::model::RoundSpacePayload::Good { amount, .. }
                                    | crate::model::RoundSpacePayload::Animal {
                                        amount, ..
                                    } => *amount,
                                    crate::model::RoundSpacePayload::FieldTile
                                    | crate::model::RoundSpacePayload::Stable
                                    | crate::model::RoundSpacePayload::Room
                                    | crate::model::RoundSpacePayload::Marker => 1,
                                })
                                .max()
                                .unwrap_or(1)
                        }
                        // E139: the placed food amount is the chosen round
                        // offset, at most 13 (round 1 -> round 14).
                        crate::cards::CardEffect::OnPlayPlaceFoodOnChosenFutureRound => 13,
                        crate::cards::CardEffect::StartRoundCollectOwnRoundSpace => 1,
                        crate::cards::CardEffect::AfterRenovationInRounds {
                            goods, points, ..
                        }
                        | crate::cards::CardEffect::OnPlayGainInRounds { goods, points, .. }
                        | crate::cards::CardEffect::StartRoundGainInRounds {
                            goods, points, ..
                        }
                        | crate::cards::CardEffect::AfterWorkerGainInRounds {
                            goods, points, ..
                        } => goods
                            .iter()
                            .map(|(_, a)| *a)
                            .max()
                            .unwrap_or(0)
                            .max(*points),
                        // B132: no good-amount to validate (points only)
                        crate::cards::CardEffect::HarvestFieldGainPointsIfFarmyardFull { .. } => 1,
                        | crate::cards::CardEffect::HarvestFeedingGain { amount, .. } => *amount,
                        crate::cards::CardEffect::HarvestFeedingGainIfHouse {
                            clay_amount,
                            stone_amount,
                            ..
                        } => (*clay_amount).max(*stone_amount),
                                                | crate::cards::CardEffect::HarvestFeedingOptionalExchange { options, .. } => {
                                                    options
                                                        .iter()
                                                        .map(|option| {
                                                            option.receive_food
                                                                + option.receive_points.max(0)
                                                                    as u32
                                                                + if option.receive_animal {
                                                                    1
                                                                } else {
                                                                    0
                                                                }
                                                        })
                                                        .max()
                                                        .unwrap_or(1)
                                                }
                        | crate::cards::CardEffect::BreedingPhaseStartGainAnimalIfUnfencedEmptyStable {
                            amount, ..
                        } => *amount,
                        // A015/A018/A021/A023/A024 after_worker_space amounts
                        | crate::cards::CardEffect::AfterWorkerSpacePlowFields { amount, .. } => {
                            *amount
                        }
                        | crate::cards::CardEffect::AfterWorkerSpaceFamilyGrowth {
                            food_amount,
                            ..
                        } => *food_amount,
                        | crate::cards::CardEffect::AfterWorkerSpaceBuildStable {
                            wood_cost, ..
                        } => *wood_cost,
                        crate::cards::CardEffect::AfterWorkerSpaceBuildRooms {
                            reed_discount_per_room,
                            ..
                        } => *reed_discount_per_room,
                        | crate::cards::CardEffect::AfterWorkerSpaceImprovementAction { .. }
                        | crate::cards::CardEffect::AfterWorkerSpaceBakeBread { .. } => 1,
                                                // Round-start / preparation-phase cards (B070/B110/A096/B116/B089/
                        // C103/E102) and the work-phase-start card (A076): fixed printed
                        // amounts, so the sanity check reports them directly.
                        crate::cards::CardEffect::StartRoundGainIfStoneStock { amount, round14_amount, .. } => {
                            (*amount).max(*round14_amount)
                        }
                        | crate::cards::CardEffect::StartRoundGainIfStoneSpaceRevealed { amount, .. } => *amount,
                        | crate::cards::CardEffect::StartRoundGainIfReedBedReceivedReed { amount, .. } => *amount,
                        | crate::cards::CardEffect::StartRoundBuildStableIfStoneHouse { wood_cost } => *wood_cost,
                        | crate::cards::CardEffect::StartRoundBuyCropsIfHarvestRound { offers } => {
                            offers.iter().map(|o| o.gain_amount).max().unwrap_or(1)
                        }
                        | crate::cards::CardEffect::StartRoundChooseExchange { options } => options
                            .iter()
                            .flat_map(|o| o.receive.iter())
                            .map(|(_, amount)| *amount)
                            .max()
                            .unwrap_or(1),
                        | crate::cards::CardEffect::StartRoundBuyGoodForFamilyFood { .. } => 1,
                        | crate::cards::CardEffect::WorkPhaseStartOptionalExchange { give_amount, .. } => *give_amount,
                        | crate::cards::CardEffect::BeforeBakeBreadOptionalExchange { receive_amount, .. }
                        | crate::cards::CardEffect::AfterBakeBreadOptionalExchange { receive_amount, .. } => *receive_amount,
                        | crate::cards::CardEffect::WorkPhaseStartGain { amount, .. } => *amount,
                        | crate::cards::CardEffect::WorkPhaseStartGainPointsIfResources { points, .. } => *points,
                        crate::cards::CardEffect::OnPlayPlaceOnCard { amount, .. }
                        | crate::cards::CardEffect::AfterWorkerPlaceOnCard { amount, .. }
                        | crate::cards::CardEffect::AfterWorkerGainFromCard { amount, .. }
                        | crate::cards::CardEffect::AfterRenovationRestockCard {
                            refill_to: amount,
                            ..
                        }
                        | crate::cards::CardEffect::CardThresholdTrigger {
                            threshold: amount,
                            ..
                        }
                        | crate::cards::CardEffect::EndGameScoreFromCard {
                            points_per: amount,
                            ..
                        }
                        | crate::cards::CardEffect::StartRoundGainFromCard { amount, .. }
                        | crate::cards::CardEffect::AfterHarvestPlaceOnCard { amount, .. }
                        | crate::cards::CardEffect::OnPlayPlaceFieldTilesOnCard {
                            amount, ..
                        }
                        | crate::cards::CardEffect::AfterWorkerPlowExtraFromCard {
                            max: amount,
                            ..
                        }
                        | crate::cards::CardEffect::OnPlayPlaceFencesOnCard { amount, .. }
                        | crate::cards::CardEffect::BuildFenceFreeFromCard {
                            max: amount, ..
                        }
                        | crate::cards::CardEffect::StartRoundCardChoice {
                            food_move_amount: amount,
                            ..
                        }
                        | crate::cards::CardEffect::AfterCardPlayGainFromCard { amount, .. }
                        | crate::cards::CardEffect::AfterMajorImprovementPlaceOnCard {
                            amount,
                            ..
                        }
                        | crate::cards::CardEffect::AfterAnyWorkerPlaceOnCard { amount, .. }
                        | crate::cards::CardEffect::MajorImprovementFreeFromCard {
                            food_amount: amount,
                        }
                        | crate::cards::CardEffect::AfterRoomBuildPlaceOnCard { amount, .. }
                        | crate::cards::CardEffect::BeforeCookingImprovementMoveFromCard {
                            max: amount,
                        }
                        | crate::cards::CardEffect::AfterAnyImprovementPlaceOnCard {
                            amount, ..
                        }
                        | crate::cards::CardEffect::PlowField { amount, .. }
                        | crate::cards::CardEffect::AfterImprovementGain { amount, .. }
                        | crate::cards::CardEffect::AfterFenceBuildStable { amount, .. } => *amount,
                        crate::cards::CardEffect::AfterImprovementChooseGain { options } => {
                            options.iter().map(|(_, a)| *a).max().unwrap_or(0)
                        }
                        crate::cards::CardEffect::AfterFencePlaceSheepOnLargePasture {
                            amount,
                            ..
                        }
                        | crate::cards::CardEffect::AfterFenceNewPastureGain { amount, .. }
                        | crate::cards::CardEffect::AfterStableBuiltGainFood { amount, .. }
                        | crate::cards::CardEffect::AfterStableBuildPlaceFoodOnRoundSpaces { amount, .. }
                        | crate::cards::CardEffect::AfterTurnMultipleStablesGainAnimal {
                            amount,
                            ..
                        } => *amount,
                        crate::cards::CardEffect::AfterFenceBuildExchange {
                            food_amount,
                            points,
                            ..
                        } => (*food_amount).saturating_add((*points).max(0) as u32),
                        crate::cards::CardEffect::AfterStableOrdinalGain { .. } => 1,
                        crate::cards::CardEffect::OnPlayGainByMajorImprovementsThresholds {
                            tiers,
                            ..
                        } => tiers.iter().map(|(_, a)| *a).max().unwrap_or(0),
                        crate::cards::CardEffect::HarvestFieldOptionalAddCrop { rule } => u32::from(rule.amount_per_field) * u32::from(rule.max_fields),
                        crate::cards::CardEffect::OtherPlayerReactionCard { .. } => 1,
                        crate::cards::CardEffect::SkipNextHarvest
                        | crate::cards::CardEffect::ReplantLastCropAfterHarvest
                        | crate::cards::CardEffect::StableFertilizerExtraHarvest => 1,
                        crate::cards::CardEffect::SowYieldDelta { delta } => delta.unsigned_abs(),
                        crate::cards::CardEffect::OtherPlayerInterruptCard { .. } => 1,
                        crate::cards::CardEffect::HardCluster2Card { .. } => 1,
                        crate::cards::CardEffect::OnPlayBuildFences => 1,
                        crate::cards::CardEffect::OnPlayGainPerRemainingRound {
                            amount,
                            bonus_points,
                            ..
                        } => (*amount).max(*bonus_points),
                        crate::cards::CardEffect::AfterOccupationPlayOrderReward { rewards } => {
                            if rewards.is_empty()
                                || rewards.iter().any(|reward| match reward {
                                    crate::cards::OccupationOrderReward::Gain { amount, .. }
                                    | crate::cards::OccupationOrderReward::PlowField { amount } => {
                                        *amount == 0 || *amount > 30
                                    }
                                })
                            {
                                0
                            } else {
                                1
                            }
                        }
                        crate::cards::CardEffect::OnPlayGainBySpace {
                            on_space_amount,
                            other_amount,
                            ..
                        } => (*on_space_amount).max(*other_amount),
                        crate::cards::CardEffect::CardEmptyTrigger { .. }
                        | crate::cards::CardEffect::OnPlayOccupationGainAllFromCard { .. }
                        | crate::cards::CardEffect::FeedingPhaseGainFromCard { .. }
                        | crate::cards::CardEffect::FeedingPhaseGainPerCardCounter { .. }
                        | crate::cards::CardEffect::GrowFamilyNoRoom
                        | crate::cards::CardEffect::MoveAllCardCounterToSupply { .. }
                        | crate::cards::CardEffect::ExchangeCardCounterForBoarOnCard { .. }
                        | crate::cards::CardEffect::BeforeHarvestDiscardFieldGrainForBoars {
                            ..
                        }
                        | crate::cards::CardEffect::Anytime(_)
                        | crate::cards::CardEffect::HarvestStartBuyAnimalPerPasture { .. }
                        | crate::cards::CardEffect::HarvestStartBasketCarrierPurchase { .. }
                        | crate::cards::CardEffect::AfterWorkerBuildRoomAndStableGainAnimalByHouse {
                            ..
                        }
                        | crate::cards::CardEffect::OnPlayChooseAnimalDoubleIfRoundAtMost { .. } => 1,
                        // A095 釣り師 grants an action, not goods: the
                        // resource-amount sanity check reports the neutral
                        // unit like the sibling after-worker space effects.
                        crate::cards::CardEffect::AfterWorkerAccumulationAtMostGrantImprovementAction {
                            ..
                        }
                        // A115 森林官's granted sow grants no good either.
                        | crate::cards::CardEffect::AfterWorkerSpaceSowOneField { .. } => 1,
                        // D126 畑の耕作者: the effect places tokens on the card
                        // instead of granting them; the token count bounds the
                        // sanity check (the CardSet::validate twin).
                        crate::cards::CardEffect::CardStackLoad { tokens } => {
                            tokens.len().max(1) as u32
                        }
                        crate::cards::CardEffect::SpendResource { options, .. } => options
                            .iter()
                            .map(|opt| {
                                let g = opt
                                    .gain_goods
                                    .iter()
                                    .map(|(_, a)| a.max_static_hint())
                                    .max()
                                    .unwrap_or(0);
                                let a = opt.gain_animal.map(|(_, n)| n).unwrap_or(0);
                                let p = u32::try_from(opt.gain_points.max(0)).unwrap_or(0);
                                g.max(a).max(p).max(1)
                            })
                            .max()
                            .unwrap_or(1),
                    };
                    amount == 0 || amount > 30
                })
                || card.effects.iter().any(|effect| {
                    matches!(
                        effect,
                        crate::cards::CardEffect::OnPlayGainPerStored { divisor: 0, .. }
                    ) || match effect {
                        crate::cards::CardEffect::Prerequisite {
                            rule: crate::cards::CardRequirement::RoundIn(filter),
                        }
                        | crate::cards::CardEffect::AfterRenovationInRounds {
                            rounds: filter, ..
                        }
                        | crate::cards::CardEffect::OnPlayGainInRounds {
                            rounds: filter, ..
                        }
                        | crate::cards::CardEffect::StartRoundGainInRounds {
                            rounds: filter, ..
                        }
                        | crate::cards::CardEffect::AfterWorkerGainInRounds {
                            rounds: filter, ..
                        } => filter.validate().is_err(),
                        _ => false,
                    } || matches!(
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
        ..Default::default()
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
        ..Default::default()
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

/// The shared distribution pool for one player count.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CardPool {
    eligible: Vec<CardId>,
    players: usize,
    digest: String,
}

impl CardPool {
    pub fn new(registry: &CardRegistry, players: usize) -> Self {
        let mut eligible: Vec<_> = registry
            .iter()
            .filter(|card| {
                card.review.review_status != ReviewStatus::Rejected
                    && !card.has_unwired_gameplay_effect()
                    && matches!(card.review.eligibility_at(players), Some(Eligibility::Yes))
            })
            .map(|card| card.id)
            .collect();
        eligible.sort();
        let mut hash = Sha256::new();
        hash.update(b"agricola-deal-pool-v2\0");
        hash.update((players as u64).to_le_bytes());
        for id in &eligible {
            hash.update(id.raw().to_le_bytes());
        }
        let digest = format!("{:x}", hash.finalize());
        Self {
            eligible,
            players,
            digest,
        }
    }

    pub fn eligible(&self) -> &[CardId] {
        &self.eligible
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

    /// Count of eligible occupations.
    pub fn occupation_count(&self, registry: &CardRegistry) -> usize {
        self.eligible_kind(registry, CardKind::Occupation).len()
    }

    /// Count of eligible minor improvements.
    pub fn minor_improvement_count(&self, registry: &CardRegistry) -> usize {
        self.eligible_kind(registry, CardKind::MinorImprovement)
            .len()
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
    CardSet { definitions, ..Default::default() }
..Default::default()
}

/// Compat adapter: build a CardSet with all registry cards (for full-catalog observations).
pub fn card_set_from_registry(registry: &CardRegistry) -> CardSet {
    registry.to_card_set()
}

fn recorded_player_exclusions() -> &'static BTreeMap<&'static str, [bool; 3]> {
    static EXCLUSIONS: std::sync::OnceLock<BTreeMap<&'static str, [bool; 3]>> =
        std::sync::OnceLock::new();
    fn fields(line: &str) -> Vec<&str> {
        let mut quoted = false;
        line.split(|c| {
            if c == '"' {
                quoted = !quoted;
            }
            c == ',' && !quoted
        })
        .map(|field| field.trim_matches('"'))
        .collect()
    }
    EXCLUSIONS.get_or_init(|| {
        let mut lines = include_str!("../data/bga-card-base-ledger.csv").lines();
        let header = fields(lines.next().expect("card ledger header"));
        let columns = ["eligible_2", "eligible_3", "eligible_4"].map(|name| {
            header
                .iter()
                .position(|col| *col == name)
                .expect("ledger eligibility column")
        });
        lines
            .map(|line| {
                let values = fields(line);
                (values[0], columns.map(|column| values[column] == "no"))
            })
            .collect()
    })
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
    }

    // Collect player-count-independent cards (add for all player counts)
    let independent_cards = [
        crate::cards::verified_immediate_resource_cards(),
        crate::cards::verified_round_and_harvest_cards(),
        crate::cards::verified_passive_cards(),
        crate::cards::verified_extra_simple_cards(),
        // Chapter 1 round-start cards (A090/A151/A152/B097/B106/B135/C064)
        crate::cards::verified_round_start_cards(),
        // Chapter 2 round-start / preparation-phase / work-phase-start cards
        // (A076/A096/B070/B089/B110/B116/C103/E102).
        crate::cards::verified_round_start_phase_cards(),
        crate::cards::verified_band_c_cards(),
        crate::cards::verified_band_d_cards(),
        // D152 is restricted to four players by its own prerequisite.
        // D141 remains in verified_band_d_cards only.
        crate::cards::verified_band_d_three_plus_player_cards(),
        crate::cards::verified_band_e_cards(),
        crate::cards::verified_band_a_cards(),
        crate::cards::verified_band_b_cards(),
        // B-deck chapter 1: after_worker_space simple gain cards
        // (B017/B047/B051/B060/B063). Minor improvements with bga_checked
        // after_worker_space triggers. Kept out of the A/B two-player preset,
        // same as the band pools.
        crate::cards::verified_b_afterworker_simple_cards(),
        // on_play build_stable chapter (A001 雨除け / C002 厩 / E001 簡易納屋);
        // review stays Unverified, so these cards join the experimental pool
        // only and the A/B two-player preset is untouched.
        crate::cards::verified_build_stable_cards(),
        // B-deck chapter 1: on-play simple cards (B002/B003/B005/B008/B009).
        crate::cards::verified_b_onplay_simple_cards(),
        // A-deck after_worker_space cards (A015/A018/A021/A023/A024/A056).
        crate::cards::verified_after_worker_space_cards(),
        // Common animal-holding infrastructure (see card_animal_hold).
        crate::cards::verified_animal_holding_cards(),
        // Counter cards from task t_68066586 (21 cards)
        crate::cards::verified_band_b_counter_cards(),
        crate::cards::verified_band_c_counter_cards(),
        crate::cards::verified_band_d_counter_cards(),
        crate::cards::verified_band_e_counter_cards(),
    ];
    for cards in independent_cards {
        for players in 2..=4 {
            collect_cards(&mut cards_by_id, players, cards.clone());
        }
    }

    const LIVE_MECHANISM_CARD_IDS: &[&str] = &["A040", "B030", "B038", "B100"];
    for players in 2..=4 {
        collect_cards(
            &mut cards_by_id,
            players,
            crate::cards::new_mechanism_card_definitions(players)
                .into_iter()
                .filter(|card| LIVE_MECHANISM_CARD_IDS.contains(&card.id.as_str()))
                .collect(),
        );
    }

    // Now merge variants and build registry
    let mut builder = CardRegistryBuilder::new();

    for (external_id, variants) in cards_by_id {
        // Merge all variants for this external_id
        let (merged_card, eligibility) = merge_card_variants(&external_id, variants);

        let excluded = recorded_player_exclusions()
            .get(external_id.as_str())
            .copied()
            .unwrap_or([false; 3]);
        // Build review with eligibility
        let review = CardReview {
            card_id: external_id.clone(),
            review_status: ReviewStatus::Unverified,
            eligible_at_2: if eligibility.contains(&2) && !excluded[0] {
                Eligibility::Yes
            } else {
                Eligibility::No
            },
            eligible_at_3: if eligibility.contains(&3) && !excluded[1] {
                Eligibility::Yes
            } else {
                Eligibility::No
            },
            eligible_at_4: if eligibility.contains(&4) && !excluded[2] {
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

        let pool = CardPool::new(&registry, 2);
        assert_eq!(pool.eligible(), &[CardId::from_raw(1), CardId::from_raw(2)]);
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

        let pool1 = CardPool::new(&registry, 2);
        let pool2 = CardPool::new(&registry, 2);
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
        let pool = CardPool::new(&registry, 2);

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

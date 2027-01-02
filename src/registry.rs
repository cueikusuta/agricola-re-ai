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
use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::sync::Arc;

mod builder;
#[cfg(test)]
mod tests;

pub use builder::CardRegistryBuilder;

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
pub(super) fn canonical_external_ids() -> Vec<String> {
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
        // Multi-role cards (D025 魔女の踊り場) keep their catalog entry but stay
        // out of new games' deal pool until the multi-role foundation (per-
        // condition role choice, virtual card fields, fireplace exchange) is
        // live — the same fail-closed treatment the 40+40 gate applies to
        // `multi_type` (docs/rule-decisions.md 2026-12-14 Lane-C Batch C0).
        if self.kind == crate::cards::CardKind::MultiType
            && self.external_id != "D060"
            && self.external_id != "D059"
            && self.external_id != "A060"
            && self.external_id != "D025"
        {
            return true;
        }
        // The old Bucksaw definition has its printed price but no effect.
        // Keep it in the catalog, not in new games' card pool.
        if self.external_id == "A037" && self.effects.is_empty() {
            return true;
        }
        self.effects.iter().any(|effect| {
            // The typed minor baking slots (A060/D059/E063/E064) are live in
            // the ordinary bake action and the granted on-play bake, so they
            // stay in the normal deal pools (Issue #4134).
            if let Passive {
                rule: crate::cards::PassiveRule::ActionTiming(rule),
            } = effect
            {
                use crate::action_timing_ops::{
                    ActionTimingEffect, ActionTimingRule, AdjacentRoundSpaceLayout,
                };
                // E130 やり手 (Overachiever): the discounted additional
                // Major-or-Minor Improvement offer is opened from live
                // before-work dispatch (`card_events::dispatch_before_work_step`
                // -> `PendingKind::DiscountedImprovementAction`), so this rule
                // shape is wired even though it is not the Sweep income.
                if let ActionTimingEffect::GrantDiscountedImprovement { .. } = &rule.effect {
                    return false;
                }
                // D119 森の労役者: the gain-or-exchange offer is opened from
                // live before-work dispatch (`before_space_exchange`).
                if self.external_id == "D119"
                    && matches!(
                        &rule.effect,
                        ActionTimingEffect::OptionalGainOrOneForOneExchange { .. }
                    )
                {
                    return false;
                }
                // D016 木製ホエイ桶: the optional stable build before Sheep
                // Market / Cattle Market is handled by the before-worker
                // dispatch (`before_space_optional_stable`).
                if self.external_id == "D016"
                    && matches!(&rule.effect, ActionTimingEffect::OptionalBuildStable { .. })
                {
                    return false;
                }
                // Only Sweep has a live placement-income path for this timing rule.
                return self.external_id != "B120"
                    || *rule != ActionTimingRule::b120_sweep(AdjacentRoundSpaceLayout::BgaAbove);
            }
            if let OtherPlayerInterruptCard { kind } = effect {
                use crate::other_player_interrupt_t3_ops::OtherPlayerInterruptCardKind;
                // A142 Cord Maker, A159 Joiner of the Sea and C152 Puppeteer are
                // called from live worker-placement dispatch
                // (`cord_maker_offer` / `dispatch_a159_joiner_offer` / the C152
                // interrupt scan), and D139 Chairman from the pre-placement
                // income point (`placement_income` /
                // `grant_placement_income`); every other interrupt card
                // stays a helper-only catalog entry that is not dealt into
                // games. A128 Riparian Builder is dispatched from the live
                // after-worker optional tail when it is in play
                // (`dispatch_a128_riparian_builder_offer`), but it is
                // deliberately not allowlisted here: joining the dealt pools
                // is a separate change, so the pool hold (and the seeded
                // distributions built on it) is retained.
                return !matches!(
                    kind,
                    OtherPlayerInterruptCardKind::A142CordMaker
                        | OtherPlayerInterruptCardKind::A156Buyer
                        | OtherPlayerInterruptCardKind::A159JoinerOfTheSea
                        | OtherPlayerInterruptCardKind::C152Puppeteer
                        | OtherPlayerInterruptCardKind::D139Chairman
                        | OtherPlayerInterruptCardKind::E095Miller
                );
            }
            matches!(
                effect,
                // These helpers are not called from live event dispatch.
                OtherPlayerReactionCard { .. }
                    // Round-start handlers explicitly keep these dormant until
                    // a real decision and resume window exists.
                    | StartRoundPlowFieldIfHouse { .. }
                    | StartRoundCopyUnusedRoundSpace { .. }
                    | StartRoundExchangeForFoodAndPoints { .. }
                    | StartRoundPlaceFoodOnNextRoundSpaces { .. }
                    // E026 now has a live work-phase-end offer
                    // (`crate::e026_sundial`), but keeping it out of the
                    // shared deal pools preserves the seeded M1/M2/M7
                    // benchmark distributions; pool inclusion is a separate
                    // change.
                    | WorkPhaseEndOfferSow { .. }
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

    // D060 has a minor card back. Keep its catalog identity separate
    // from the hand slot it occupies (rule-decisions, multi_type_counting).
    fn deal_kind(&self) -> CardKind {
        // D060 大製陶所, D059 掘り土窯, A060 and D025 魔女の踊り場 carry a minor
        // card back in the deal pool while keeping their printed multi-type role.
        if matches!(self.external_id.as_str(), "D060" | "D059" | "A060" | "D025")
            && self.kind == CardKind::MultiType
        {
            CardKind::MinorImprovement
        } else {
            self.kind
        }
    }

    /// Convert to CardDefinition with effects filtered for the given player count.
    /// Only includes effects whose prerequisite guards are satisfied for `players`.
    pub fn to_card_definition_for_players(&self, players: usize) -> CardDefinition {
        let filtered_effects = filter_effects_for_players(&self.effects, players);
        CardDefinition {
            use_limit: self.use_limit,
            id: self.external_id.clone(),
            kind: self.deal_kind(),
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
    pub(super) fn new() -> Self {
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

/// Immutable, validated card registry. Shared via `Arc<CardRegistry>`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CardRegistry {
    pub(super) cards: Vec<RegisteredCard>,
    pub(super) external_to_id: BTreeMap<String, CardId>,
    pub(super) id_to_index: BTreeMap<CardId, usize>,
    pub(super) event_index: EventIndex,
    pub(super) rules_semantic_version: String,
    /// Canonical SHA256 digest of all definitions in canonical external ID order.
    pub(super) digest: String,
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
    pub(super) fn compute_digest(&self) -> String {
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

/// The shared distribution pool for one player count.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CardPool {
    pub(super) eligible: Vec<CardId>,
    pub(super) players: usize,
    pub(super) digest: String,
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
            .filter(|id| registry.get(*id).is_some_and(|c| c.deal_kind() == kind))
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
    CardSet { definitions }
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
    static DEFAULT_REGISTRY: std::sync::OnceLock<Arc<CardRegistry>> = std::sync::OnceLock::new();
    if let Some(cached) = DEFAULT_REGISTRY.get() {
        return Ok(Arc::clone(cached));
    }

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
        // C154: the 4+ player C-deck occupation, gated by table size the
        // same way (MinimumPlayers(4) projects to a dead card below 4).
        collect_cards(
            &mut cards_by_id,
            players,
            crate::cards::verified_band_c_high_count_cards(players),
        );
        collect_cards(
            &mut cards_by_id,
            players,
            crate::cards::verified_band_e_high_count_cards(players),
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
        // A-deck after_worker_space cards (A015/A018/A021/A023/A024; the
        // migrated A056 arrives through verified_band_a_cards' per-card
        // chain instead — src/cards/per_card/a056.rs).
        crate::cards::verified_after_worker_space_cards(),
        // Common animal-holding infrastructure (see card_animal_hold).
        crate::cards::verified_animal_holding_cards(),
        // Counter cards from task t_68066586 (21 cards)
        crate::cards::verified_band_b_counter_cards(),
        crate::cards::verified_band_c_counter_cards(),
        crate::cards::verified_band_d_counter_cards(),
        crate::cards::verified_band_e_counter_cards(),
        // Per-card definitions from src/cards/per_card/ (Issue #2772) arrive
        // through verified_band_a_cards, which appends
        // all_per_card_definitions() for the band-A CardSet fixtures.
    ];
    for cards in independent_cards {
        for players in 2..=4 {
            collect_cards(&mut cards_by_id, players, cards.clone());
        }
    }

    const LIVE_MECHANISM_CARD_IDS: &[&str] = &["A040", "B030", "B038", "B100", "C035"];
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
    let built = builder.freeze()?;
    let _ = DEFAULT_REGISTRY.set(Arc::clone(&built));
    Ok(DEFAULT_REGISTRY.get().map_or(built, Arc::clone))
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
        "B035" => {
            // B035 装蹄刀 (Hook Knife): per-player-count sheep threshold
            // (1p: 9, 2p: 8, 3p: 7, 4p: 6, 5/6p: 5). One
            // Minimum/MaximumPlayers-guarded run per printed player count
            // carries its threshold, so the global min/max scan in the
            // default arm below cannot derive a usable range from the
            // interleaved runs (it would fold to 5..=1 and drop the card
            // from every pool). Record the supported registry counts
            // directly, the same way B102/D035 do; the per-count guards
            // still project exactly one threshold at game entry
            // (`projected_for_players`), and the ledger's
            // eligible_2/3/4 = yes/yes/yes is honoured.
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

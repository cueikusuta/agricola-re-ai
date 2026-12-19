//! M11 draft foundation: normal 7-card deal, 7-7 draft, 10-7 simultaneous
//! draft, and 10-7 non-draft choice.
//!
//! The authoritative [`DraftState`] owns the private packets, the deck seed,
//! the private discard pile, and every viewer's observation history. Only
//! [`DraftObservation`] may be shown to an AI or a remote viewer.
//!
//! This module is deliberately self-contained: it never reads card effects,
//! card text, or any hidden game state. It only carries opaque card IDs from a
//! caller-supplied [`DraftPool`]. Card implementation and eligibility live in
//! the card subsystem (#115/#139); this module must not import them.
//!
//! ## Project defaults and custom conventions
//!
//! The 2016 Lookout rulebook documents the normal 7 + 7 deal only; variant
//! conventions are project decisions rather than official rules. The canonical
//! project defaults are available from [`DraftRuleset::project_default`], while
//! [`DraftRuleset::explicit`] remains available for deliberately customized
//! conventions.

mod checkpoint;
pub use checkpoint::{restore_draft_checkpoint, save_draft_checkpoint};

use rand::{seq::SliceRandom, Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

/// Version of the on-disk/server draft schema.
pub const DRAFT_SCHEMA_VERSION: u32 = 2;

/// Canonical project ruleset identifier for clockwise 10-7 drafts.
pub const DRAFT_10_7_CLOCKWISE_RULESET_ID: &str = "draft-10-7-clockwise";
/// Historical ruleset identifier retained for reading existing saves.
pub const LEGACY_OFFICIAL_4P_10_7_RULESET_ID: &str = "issue-155-4p-10-7-v1";
/// Backwards-compatible constant name, now referring to the canonical ID.
pub const OFFICIAL_4P_10_7_RULESET_ID: &str = DRAFT_10_7_CLOCKWISE_RULESET_ID;

/// A card is either an occupation or a minor improvement for draft purposes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardKind {
    Occupation,
    MinorImprovement,
}

impl CardKind {
    pub fn as_str(self) -> &'static str {
        match self {
            CardKind::Occupation => "occupation",
            CardKind::MinorImprovement => "minor_improvement",
        }
    }
}

/// Draft modes supported by Issue #104 (including Issue #155 / BGA 10-7 variants).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DraftMode {
    /// Normal 7 occupations + 7 minor improvements, no selection.
    Deal7,
    /// 7-7 draft: pick 1 per kind per round, pass the rest to the neighbour.
    Draft77,
    /// 10-7 simultaneous: pick occupation + minor together, pass both packets
    /// only after every seat has committed; remaining 3 + 3 cards per packet
    /// are privately discarded after round 7.
    Draft10_7Simultaneous,
    /// 10-7 sequential: draft 7 of 10 cards of one kind first (passing
    /// clockwise and privately discarding the remaining 3 per packet after
    /// round 7), then repeat for the other kind (BGA `OPTION_DRAFT_10_OCCUPATIONS`).
    Draft10_7Sequential,
    /// 10-7 non-draft: pick 7 of your own 10 per kind with no passing.
    Choose10_7,
}

impl DraftMode {
    pub fn id(self) -> &'static str {
        match self {
            DraftMode::Deal7 => "deal_7",
            DraftMode::Draft77 => "draft_7_7",
            DraftMode::Draft10_7Simultaneous => "draft_10_7_simultaneous",
            DraftMode::Draft10_7Sequential => "draft_10_7_sequential",
            DraftMode::Choose10_7 => "choose_10_7",
        }
    }

    /// Cards dealt to each player per kind.
    pub fn dealt_per_kind(self) -> usize {
        match self {
            DraftMode::Deal7 | DraftMode::Draft77 => 7,
            DraftMode::Draft10_7Simultaneous
            | DraftMode::Draft10_7Sequential
            | DraftMode::Choose10_7 => 10,
        }
    }

    /// Number of picks each player makes per kind in the draft phase.
    pub fn picks_per_kind(self) -> usize {
        match self {
            DraftMode::Deal7 => 0,
            _ => 7,
        }
    }

    /// Cards kept in the final hand per kind (always 7).
    pub fn final_hand_per_kind(self) -> usize {
        7
    }

    /// Whether this mode passes packets between seats (requiring clockwise direction).
    pub fn uses_clockwise_passing(self) -> bool {
        matches!(
            self,
            DraftMode::Draft77 | DraftMode::Draft10_7Simultaneous | DraftMode::Draft10_7Sequential
        )
    }
}

/// Direction a packet travels between seats.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    Left,
    Right,
}

impl Direction {
    pub fn step(self, seat: usize, players: usize) -> usize {
        match self {
            // Seats are numbered in clockwise order (1P -> 2P -> 3P -> 4P).
            Direction::Left => (seat + players - 1) % players,
            Direction::Right => (seat + 1) % players,
        }
    }
}

/// House-rule parameters for a draft. [`Default`] yields the project-adopted
/// conventions decided in Issue #155 (2026-12-18), so a caller no longer has to
/// state a convention to start a draft; [`DraftRuleset::explicit`] remains for
/// deliberately customized rules.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DraftRuleset {
    /// Free-form identifier shown to players, e.g. `custom-explicit`.
    pub id: String,
    pub direction_occupation: Direction,
    pub direction_minor: Direction,
    /// For 7-7 only: occupations are drafted before minor improvements.
    pub occupation_phase_first: bool,
    /// Optional host-enforced limit for a simultaneous 10-7 pick. Omission
    /// keeps existing untimed v2 saves and their hashes byte-compatible.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decision_time_limit_ms: Option<u64>,
}

impl DraftRuleset {
    pub fn explicit(
        id: impl Into<String>,
        direction_occupation: Direction,
        direction_minor: Direction,
        occupation_phase_first: bool,
    ) -> Self {
        Self {
            id: id.into(),
            direction_occupation,
            direction_minor,
            occupation_phase_first,
            decision_time_limit_ms: None,
        }
    }

    fn validate_pick_limit(&self, mode: DraftMode) -> Result<(), String> {
        if let Some(ms) = self.decision_time_limit_ms {
            if ms == 0 || mode != DraftMode::Draft10_7Simultaneous {
                return Err("a positive pick limit requires a simultaneous 10-7 draft".into());
            }
        }
        Ok(())
    }

    /// Project default for clockwise 10-7 drafts: both kinds pass clockwise,
    /// and occupations precede minors in sequential modes (including 7-7).
    /// Newly-created drafts use the canonical ID; the former ID remains valid
    /// when deserializing existing saves.
    pub fn project_default() -> Self {
        Self::explicit(
            DRAFT_10_7_CLOCKWISE_RULESET_ID,
            Direction::Right,
            Direction::Right,
            true,
        )
    }

    /// Backwards-compatible name for the former 4-player-specific factory.
    pub fn official_4p_10_7() -> Self {
        Self::project_default()
    }

    pub fn direction(&self, kind: CardKind) -> Direction {
        match kind {
            CardKind::Occupation => self.direction_occupation,
            CardKind::MinorImprovement => self.direction_minor,
        }
    }
}

impl Default for DraftRuleset {
    /// The conventions decided in Issue #155 (2026-12-18): both kinds pass
    /// clockwise, occupations precede minors in sequential modes, and the
    /// canonical `draft-10-7-clockwise` ruleset id. Customized conventions
    /// must still be stated through [`DraftRuleset::explicit`].
    fn default() -> Self {
        Self::project_default()
    }
}

/// Opaque, kind-separated candidate pools supplied by the caller.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DraftPool {
    pub occupations: Vec<String>,
    pub minors: Vec<String>,
}

impl DraftPool {
    pub fn new(occupations: Vec<String>, minors: Vec<String>) -> Self {
        Self {
            occupations,
            minors,
        }
    }

    pub fn kind_ids(&self, kind: CardKind) -> &[String] {
        match kind {
            CardKind::Occupation => &self.occupations,
            CardKind::MinorImprovement => &self.minors,
        }
    }

    /// Structural checks only. Individual card legality/provenance is the card
    /// subsystem's job (#115); this validator never marks a card "verified".
    pub fn validate(&self) -> Result<(), String> {
        if self.occupations.is_empty() || self.minors.is_empty() {
            return Err("draft pool needs occupations and minors".into());
        }
        let mut seen = BTreeSet::new();
        for id in self.occupations.iter().chain(self.minors.iter()) {
            if id.is_empty() {
                return Err("draft card id must not be empty".into());
            }
            if !seen.insert(id.clone()) {
                return Err(format!("duplicate draft card id: {id}"));
            }
        }
        Ok(())
    }

    pub fn check_supply(&self, mode: DraftMode, players: usize) -> Result<(), String> {
        self.validate()?;
        if !(2..=4).contains(&players) {
            return Err("draft players must be 2, 3 or 4".into());
        }
        let required = mode.dealt_per_kind() * players;
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let available = self.kind_ids(kind).len();
            if available < required {
                return Err(format!(
                    "{} pool has {available} cards but {} needs {required}",
                    kind.as_str(),
                    mode.id()
                ));
            }
        }
        Ok(())
    }
}

/// Immutable parameters needed to rebuild a draft deterministically.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DraftSetup {
    pub mode: DraftMode,
    pub ruleset: DraftRuleset,
    pub pool: DraftPool,
    pub player_count: usize,
    pub seed: u64,
    pub deck_version: String,
}

impl DraftSetup {
    pub fn validate(&self) -> Result<(), String> {
        self.pool.check_supply(self.mode, self.player_count)?;
        self.ruleset.validate_pick_limit(self.mode)?;
        if self.mode.uses_clockwise_passing()
            && (self.ruleset.direction_occupation != Direction::Right
                || self.ruleset.direction_minor != Direction::Right)
        {
            return Err("draft packets must pass clockwise (right) for both kinds".into());
        }
        if self.ruleset.id.trim().is_empty() {
            return Err("draft ruleset id must not be empty".into());
        }
        if self.deck_version.trim().is_empty() {
            return Err("draft deck_version must not be empty".into());
        }
        Ok(())
    }

    /// Build the initial state: deal, record what each seat has seen, and set
    /// the first phase. Deterministic for a fixed seed and pool order.
    pub fn start(&self) -> Result<DraftState, String> {
        self.validate()?;
        let players = self.player_count;
        let mode = self.mode;
        let dealt = mode.dealt_per_kind();
        // Separate the pre-draft starting-seat draw from both card shuffles.
        // A fixed seed reproduces the choice without leaking the deck RNG.
        let mut starter_rng = ChaCha8Rng::seed_from_u64(self.seed ^ 0x5354_4152_545F_5031);
        let start_player = starter_rng.gen_range(0..players);
        let occupations = shuffle(&self.pool.occupations, self.seed, 0x0CC0_0001);
        let minors = shuffle(&self.pool.minors, self.seed, 0x0CC0_0002);
        let mut kind_of = BTreeMap::new();
        for id in &occupations {
            kind_of.insert(id.clone(), CardKind::Occupation);
        }
        for id in &minors {
            kind_of.insert(id.clone(), CardKind::MinorImprovement);
        }
        let mut packets = Vec::new();
        let mut packet_id = 0u32;
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let deck = match kind {
                CardKind::Occupation => &occupations,
                CardKind::MinorImprovement => &minors,
            };
            for seat in 0..players {
                packets.push(DraftPacket {
                    packet_id,
                    kind,
                    owner_seat: seat,
                    cards: deck[seat * dealt..(seat + 1) * dealt].to_vec(),
                });
                packet_id += 1;
            }
        }
        let mut picked = vec![Vec::new(); players];
        let mut history: Vec<Vec<DraftHistoryEvent>> = vec![Vec::new(); players];
        if mode == DraftMode::Deal7 {
            for packet in &packets {
                picked[packet.owner_seat].extend(packet.cards.iter().cloned());
            }
            for packet in &mut packets {
                packet.cards.clear();
            }
        } else {
            // Every player has been dealt, and therefore legitimately seen,
            // their own starting packet for both kinds.
            for packet in &packets {
                history[packet.owner_seat].push(DraftHistoryEvent::SeenPacket {
                    round: 1,
                    kind: packet.kind,
                    ids: packet.cards.clone(),
                    packet_id: packet.packet_id,
                });
            }
        }
        let complete = mode == DraftMode::Deal7;
        let phase = match mode {
            DraftMode::Deal7 => DraftPhase::Complete,
            DraftMode::Choose10_7 => DraftPhase::Choosing,
            _ => DraftPhase::Drafting,
        };
        let active_kind = match mode {
            DraftMode::Draft77 | DraftMode::Draft10_7Sequential => {
                Some(if self.ruleset.occupation_phase_first {
                    CardKind::Occupation
                } else {
                    CardKind::MinorImprovement
                })
            }
            _ => None,
        };
        let state = DraftState {
            schema_version: DRAFT_SCHEMA_VERSION,
            mode,
            ruleset: self.ruleset.clone(),
            player_count: players,
            start_player,
            seed: self.seed,
            deck_version: self.deck_version.clone(),
            round: if complete { 0 } else { 1 },
            phase,
            active_kind,
            packets,
            picked,
            discarded: Vec::new(),
            commitments: vec![None; players],
            history,
            drafted_kinds: Vec::new(),
            kind_of,
            actions: Vec::new(),
            event_index: 0,
        };
        state.validate_invariants()?;
        Ok(state)
    }
}

/// A hand of cards currently owned (and possibly passed) by a seat.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DraftPacket {
    pub packet_id: u32,
    pub kind: CardKind,
    pub owner_seat: usize,
    pub cards: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DraftPhase {
    Drafting,
    Choosing,
    Complete,
}

/// A single seat's committed selection for the current round.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DraftCommit {
    pub occupation: Option<String>,
    pub minor: Option<String>,
}

/// Public timeout evidence: neither private card IDs nor a wall-clock
/// reading is needed to replay the deterministic replacement pick.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DraftTimeout {
    pub seat: usize,
    pub round: u8,
    pub limit_ms: u64,
}

/// Authoritative record of one accepted change, kept for replay.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DraftAction {
    TimeoutPick(DraftTimeout),
    Pick {
        seat: usize,
        occupation: Option<String>,
        minor: Option<String>,
    },
    Choice {
        seat: usize,
        occupations: Vec<String>,
        minors: Vec<String>,
    },
}

/// A privacy-preserving, per-viewer history entry.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum DraftHistoryEvent {
    SeenPacket {
        round: u8,
        kind: CardKind,
        ids: Vec<String>,
        packet_id: u32,
    },
    OwnPick {
        round: u8,
        kind: CardKind,
        id: String,
    },
    PassedPacket {
        round: u8,
        kind: CardKind,
        ids: Vec<String>,
        to_seat: usize,
    },
    PublicReveal {
        event_id: u64,
        player: usize,
        id: String,
    },
}

/// Public, non-secret card metadata that a [`DraftObservation`] may carry.
///
/// This mirrors the vocabulary the engine already exposes through
/// `Observation::card_definitions`: identity, kind, declared end-game points,
/// declared cost, and the *implemented* effect categories. It contains no
/// hidden location, hand, deck order, or seed information, and it never
/// invents an effect the card subsystem has not implemented (an unknown card
/// simply has no tags).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DraftCardInfo {
    pub id: String,
    pub kind: CardKind,
    pub points: i32,
    /// Declared cost as `(good, quantity)` with stable good names.
    #[serde(default)]
    pub cost: Vec<(String, u32)>,
    /// Implemented value-producing effect categories, e.g. `on_play_gain`.
    /// Empty means no implemented effect is known; the draft AI must not value
    /// such a card by guesswork.
    #[serde(default)]
    pub effect_tags: Vec<String>,
}

/// The only representation an AI or remote viewer may consume.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DraftObservation {
    pub viewer: usize,
    /// Public initial start-player seat, drawn before the draft begins.
    pub start_player: usize,
    pub mode: DraftMode,
    pub ruleset_id: String,
    pub phase: DraftPhase,
    pub round: u8,
    pub active_kind: Option<CardKind>,
    pub offered_occupation: Vec<String>,
    pub offered_minor: Vec<String>,
    pub own_picked: Vec<String>,
    pub own_observation_history: Vec<DraftHistoryEvent>,
    /// How many cards each seat has already picked. Public count, no identities.
    pub hand_counts: Vec<usize>,
    pub remaining_to_pick: u8,
    pub request_token: u64,
    /// Public card vocabulary for the offered and already-picked cards.
    /// Populated by [`DraftState::observe_with_catalog`]; empty otherwise, so
    /// policies fall back to legality rather than guessing card value.
    #[serde(default)]
    pub catalog: Vec<DraftCardInfo>,
}

impl DraftObservation {
    /// Public metadata for one card, if the coordinator supplied a catalog.
    pub fn card_info(&self, id: &str) -> Option<&DraftCardInfo> {
        self.catalog.iter().find(|info| info.id == id)
    }

    /// Offered card IDs that are legally selectable for `kind` in the current
    /// phase and mode. Returns an empty slice when `kind` cannot be chosen now.
    pub fn legal_pick_cards(&self, kind: CardKind) -> &[String] {
        match (self.phase, self.mode) {
            (DraftPhase::Drafting, DraftMode::Draft77 | DraftMode::Draft10_7Sequential) => {
                if self.active_kind == Some(kind) {
                    match kind {
                        CardKind::Occupation => &self.offered_occupation,
                        CardKind::MinorImprovement => &self.offered_minor,
                    }
                } else {
                    &[]
                }
            }
            (DraftPhase::Drafting, DraftMode::Draft10_7Simultaneous)
            | (DraftPhase::Choosing, DraftMode::Choose10_7) => match kind {
                CardKind::Occupation => &self.offered_occupation,
                CardKind::MinorImprovement => &self.offered_minor,
            },
            _ => &[],
        }
    }

    /// Enumerate every legal round-pick commitment for this viewer from
    /// observation data alone (usable by both human UI and AI/MCTS).
    /// Returns an empty vector outside [`DraftPhase::Drafting`].
    pub fn legal_picks(&self) -> Vec<DraftCommit> {
        if self.phase != DraftPhase::Drafting {
            return Vec::new();
        }
        match self.mode {
            DraftMode::Draft77 | DraftMode::Draft10_7Sequential => match self.active_kind {
                Some(CardKind::Occupation) => self
                    .offered_occupation
                    .iter()
                    .map(|id| DraftCommit {
                        occupation: Some(id.clone()),
                        minor: None,
                    })
                    .collect(),
                Some(CardKind::MinorImprovement) => self
                    .offered_minor
                    .iter()
                    .map(|id| DraftCommit {
                        occupation: None,
                        minor: Some(id.clone()),
                    })
                    .collect(),
                None => Vec::new(),
            },
            DraftMode::Draft10_7Simultaneous => {
                let mut picks =
                    Vec::with_capacity(self.offered_occupation.len() * self.offered_minor.len());
                for occ in &self.offered_occupation {
                    for minor in &self.offered_minor {
                        picks.push(DraftCommit {
                            occupation: Some(occ.clone()),
                            minor: Some(minor.clone()),
                        });
                    }
                }
                picks
            }
            DraftMode::Deal7 | DraftMode::Choose10_7 => Vec::new(),
        }
    }
}

/// Full private state. Serializing this is equivalent to a server-side save.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DraftState {
    pub schema_version: u32,
    pub mode: DraftMode,
    pub ruleset: DraftRuleset,
    pub player_count: usize,
    /// Public first start-player seat, chosen before the draft begins.
    pub start_player: usize,
    /// Server-only deck seed. Never placed in [`DraftObservation`].
    pub seed: u64,
    pub deck_version: String,
    pub round: u8,
    pub phase: DraftPhase,
    pub active_kind: Option<CardKind>,
    pub packets: Vec<DraftPacket>,
    /// Cards each seat has committed to its final hand, in pick order.
    pub picked: Vec<Vec<String>>,
    /// Private discards (e.g. the 3 unused cards in 10-7 modes).
    pub discarded: Vec<String>,
    pub commitments: Vec<Option<DraftCommit>>,
    pub history: Vec<Vec<DraftHistoryEvent>>,
    /// Which kinds have finished all seven 7-7 rounds (order-agnostic).
    #[serde(default)]
    pub drafted_kinds: Vec<CardKind>,
    /// Card identity lookup for this draft. Authoritative, not observed directly.
    pub kind_of: BTreeMap<String, CardKind>,
    pub actions: Vec<DraftAction>,
    pub event_index: u64,
}

impl DraftState {
    pub fn current_token(&self) -> u64 {
        self.event_index
    }

    pub fn is_complete(&self) -> bool {
        self.phase == DraftPhase::Complete
    }

    /// Returns whether `viewer` has already submitted a pick or choice for the
    /// current round.
    pub fn has_committed(&self, viewer: usize) -> Result<bool, String> {
        if viewer >= self.player_count {
            return Err("invalid draft viewer".into());
        }
        Ok(self.commitments[viewer].is_some())
    }

    /// Seat indices that still need to commit in the current round or phase.
    /// Empty once the draft is [`DraftPhase::Complete`].
    pub fn pending_seats(&self) -> Vec<usize> {
        if self.is_complete() {
            return Vec::new();
        }
        self.commitments
            .iter()
            .enumerate()
            .filter_map(|(seat, commit)| commit.is_none().then_some(seat))
            .collect()
    }

    /// Enumerate every legal round-pick commitment for `viewer` right now.
    /// Returns an empty vector if `viewer` has already committed this round or
    /// if the draft is not in [`DraftPhase::Drafting`].
    pub fn legal_picks(&self, viewer: usize) -> Result<Vec<DraftCommit>, String> {
        if viewer >= self.player_count {
            return Err("invalid draft viewer".into());
        }
        if self.phase != DraftPhase::Drafting || self.commitments[viewer].is_some() {
            return Ok(Vec::new());
        }
        Ok(self.observe(viewer, self.current_token())?.legal_picks())
    }

    /// Serialize the authoritative draft state after verifying all structural
    /// invariants.
    pub fn to_json(&self) -> Result<String, String> {
        self.validate_invariants()?;
        serde_json::to_string(self).map_err(|err| format!("failed to serialize draft state: {err}"))
    }

    /// Deserialize an authoritative draft state and verify all structural
    /// invariants before returning it.
    pub fn from_json_verified(json: &str) -> Result<Self, String> {
        let state: Self = serde_json::from_str(json)
            .map_err(|err| format!("failed to deserialize draft state: {err}"))?;
        state.validate_invariants()?;
        Ok(state)
    }

    /// The final 7 + 7 hand per seat, only meaningful once complete.
    pub fn final_hands(&self) -> Vec<(Vec<String>, Vec<String>)> {
        self.picked
            .iter()
            .map(|ids| {
                (
                    ids.iter()
                        .filter(|id| self.card_kind(id) == Some(CardKind::Occupation))
                        .cloned()
                        .collect(),
                    ids.iter()
                        .filter(|id| self.card_kind(id) == Some(CardKind::MinorImprovement))
                        .cloned()
                        .collect(),
                )
            })
            .collect()
    }

    pub fn card_kind(&self, id: &str) -> Option<CardKind> {
        self.kind_of.get(id).copied()
    }

    fn packet_for(&self, seat: usize, kind: CardKind) -> Result<&DraftPacket, String> {
        self.packets
            .iter()
            .find(|p| p.owner_seat == seat && p.kind == kind)
            .ok_or_else(|| format!("no {} packet for seat {seat}", kind.as_str()))
    }

    fn packet_for_mut(&mut self, seat: usize, kind: CardKind) -> Result<&mut DraftPacket, String> {
        self.packets
            .iter_mut()
            .find(|p| p.owner_seat == seat && p.kind == kind)
            .ok_or_else(|| format!("no {} packet for seat {seat}", kind.as_str()))
    }

    /// The public part of the state, plus the viewer's own private slice.
    pub fn observe(&self, viewer: usize, request_token: u64) -> Result<DraftObservation, String> {
        if viewer >= self.player_count {
            return Err("invalid draft viewer".into());
        }
        let active = self.phase == DraftPhase::Drafting || self.phase == DraftPhase::Choosing;
        let offered = |kind: CardKind| {
            if active {
                self.packets
                    .iter()
                    .find(|p| p.owner_seat == viewer && p.kind == kind)
                    .map(|p| p.cards.clone())
                    .unwrap_or_default()
            } else {
                Vec::new()
            }
        };
        let remaining_to_pick = if self.is_complete() {
            0
        } else {
            match self.mode {
                DraftMode::Deal7 => 0,
                DraftMode::Choose10_7 => 7,
                _ => (self.mode.picks_per_kind() as u8).saturating_sub(self.round - 1),
            }
        };
        Ok(DraftObservation {
            viewer,
            start_player: self.start_player,
            mode: self.mode,
            ruleset_id: self.ruleset.id.clone(),
            phase: self.phase,
            round: self.round,
            active_kind: self.active_kind,
            offered_occupation: offered(CardKind::Occupation),
            offered_minor: offered(CardKind::MinorImprovement),
            own_picked: self.picked[viewer].clone(),
            own_observation_history: self.history[viewer].clone(),
            hand_counts: self.picked.iter().map(Vec::len).collect(),
            remaining_to_pick,
            request_token,
            catalog: Vec::new(),
        })
    }

    /// The authoritative observation plus the coordinator-supplied public card
    /// catalog. The catalog is public vocabulary (the same information as
    /// `Observation::card_definitions`), never hidden state, so attaching it
    /// keeps the "policies only see a `DraftObservation`" boundary intact.
    pub fn observe_with_catalog(
        &self,
        viewer: usize,
        request_token: u64,
        catalog: &[DraftCardInfo],
    ) -> Result<DraftObservation, String> {
        let mut observation = self.observe(viewer, request_token)?;
        observation.catalog = catalog.to_vec();
        Ok(observation)
    }

    /// Commit one pick for `viewer`. All seats must commit before the packets
    /// move, matching the design's atomic transfer rule. The whole operation is
    /// transactional: any error leaves `self` untouched.
    pub fn commit_pick(
        &mut self,
        viewer: usize,
        token: u64,
        occupation: Option<String>,
        minor: Option<String>,
    ) -> Result<(), String> {
        self.commit_round_pick(viewer, token, DraftCommit { occupation, minor }, None)
    }

    /// The host detects lateness; the engine derives replacement cards only
    /// from the seat's own offer. The canonical project ruleset chooses a
    /// seeded-random legal pick; historical/custom rulesets retain the previous
    /// lexicographically-first fallback for replay compatibility.
    pub fn commit_timeout_pick(
        &mut self,
        viewer: usize,
        token: u64,
    ) -> Result<DraftCommit, String> {
        let limit_ms = self.ruleset.decision_time_limit_ms.ok_or("untimed draft")?;
        let obs = self.observe(viewer, token)?;
        let pick = if self.ruleset.id == DRAFT_10_7_CLOCKWISE_RULESET_ID {
            let mut rng = ChaCha8Rng::seed_from_u64(
                self.seed
                    ^ self.event_index.rotate_left(17)
                    ^ (viewer as u64).rotate_left(37)
                    ^ u64::from(self.round)
                    ^ 0x5449_4d45_4f55_5450,
            );
            DraftCommit {
                occupation: obs.offered_occupation.choose(&mut rng).cloned(),
                minor: obs.offered_minor.choose(&mut rng).cloned(),
            }
        } else {
            DraftCommit {
                occupation: obs.offered_occupation.into_iter().min(),
                minor: obs.offered_minor.into_iter().min(),
            }
        };
        let timeout = DraftTimeout {
            seat: viewer,
            round: self.round,
            limit_ms,
        };
        self.commit_round_pick(viewer, token, pick.clone(), Some(timeout))?;
        Ok(pick)
    }

    pub fn timeouts(&self) -> impl Iterator<Item = DraftTimeout> + '_ {
        self.actions.iter().filter_map(|action| match action {
            DraftAction::TimeoutPick(timeout) => Some(*timeout),
            _ => None,
        })
    }

    fn commit_round_pick(
        &mut self,
        viewer: usize,
        token: u64,
        pick: DraftCommit,
        timeout: Option<DraftTimeout>,
    ) -> Result<(), String> {
        let mut next = self.clone();
        next.commit_pick_inner(viewer, token, pick, timeout)?;
        next.validate_invariants()?;
        *self = next;
        Ok(())
    }

    fn commit_pick_inner(
        &mut self,
        viewer: usize,
        token: u64,
        pick: DraftCommit,
        timeout: Option<DraftTimeout>,
    ) -> Result<(), String> {
        let DraftCommit { occupation, minor } = pick;
        self.check_token(token)?;
        if self.phase != DraftPhase::Drafting {
            return Err("draft is not in the picking phase".into());
        }
        if viewer >= self.player_count {
            return Err("invalid draft viewer".into());
        }
        if self.commitments[viewer].is_some() {
            return Err("seat already committed this round".into());
        }
        match self.mode {
            DraftMode::Draft77 | DraftMode::Draft10_7Sequential => {
                let kind = self.active_kind.ok_or("missing active draft kind")?;
                let card = match kind {
                    CardKind::Occupation => {
                        if minor.is_some() {
                            return Err("unexpected minor pick in an occupation round".into());
                        }
                        occupation
                    }
                    CardKind::MinorImprovement => {
                        if occupation.is_some() {
                            return Err("unexpected occupation pick in a minor round".into());
                        }
                        minor
                    }
                };
                let card = card.ok_or("missing draft pick")?;
                if !self.packet_for(viewer, kind)?.cards.contains(&card) {
                    return Err(format!("card {card} is not offered to seat {viewer}"));
                }
                self.commitments[viewer] = Some(DraftCommit {
                    occupation: (kind == CardKind::Occupation).then(|| card.clone()),
                    minor: (kind == CardKind::MinorImprovement).then(|| card.clone()),
                });
            }
            DraftMode::Draft10_7Simultaneous => {
                let occ = occupation.ok_or("occupation pick is required")?;
                let min = minor.ok_or("minor pick is required")?;
                if !self
                    .packet_for(viewer, CardKind::Occupation)?
                    .cards
                    .contains(&occ)
                {
                    return Err(format!("occupation {occ} is not offered to seat {viewer}"));
                }
                if !self
                    .packet_for(viewer, CardKind::MinorImprovement)?
                    .cards
                    .contains(&min)
                {
                    return Err(format!("minor {min} is not offered to seat {viewer}"));
                }
                self.commitments[viewer] = Some(DraftCommit {
                    occupation: Some(occ),
                    minor: Some(min),
                });
            }
            _ => return Err("this mode does not use round picks".into()),
        }
        self.actions.push(match timeout {
            Some(timeout) => DraftAction::TimeoutPick(timeout),
            None => {
                let committed = self.commitments[viewer].clone().expect("just set");
                DraftAction::Pick {
                    seat: viewer,
                    occupation: committed.occupation,
                    minor: committed.minor,
                }
            }
        });
        if self.commitments.iter().all(Option::is_some) {
            self.resolve_round()?;
        }
        Ok(())
    }

    /// Choose 7 of 10 for both kinds (10-7 non-draft mode). Transactional.
    pub fn commit_choice(
        &mut self,
        viewer: usize,
        token: u64,
        occupations: Vec<String>,
        minors: Vec<String>,
    ) -> Result<(), String> {
        let mut next = self.clone();
        next.commit_choice_inner(viewer, token, occupations, minors)?;
        next.validate_invariants()?;
        *self = next;
        Ok(())
    }

    fn commit_choice_inner(
        &mut self,
        viewer: usize,
        token: u64,
        occupations: Vec<String>,
        minors: Vec<String>,
    ) -> Result<(), String> {
        self.check_token(token)?;
        if self.mode != DraftMode::Choose10_7 || self.phase != DraftPhase::Choosing {
            return Err("draft is not in the choosing phase".into());
        }
        if viewer >= self.player_count {
            return Err("invalid draft viewer".into());
        }
        if self.commitments[viewer].is_some() {
            return Err("seat already chose its hand".into());
        }
        validate_choice(self.packet_for(viewer, CardKind::Occupation)?, &occupations)?;
        validate_choice(
            self.packet_for(viewer, CardKind::MinorImprovement)?,
            &minors,
        )?;
        let leftover_occ = self
            .packet_for(viewer, CardKind::Occupation)?
            .cards
            .iter()
            .filter(|id| !occupations.contains(id))
            .cloned()
            .collect::<Vec<_>>();
        let leftover_minor = self
            .packet_for(viewer, CardKind::MinorImprovement)?
            .cards
            .iter()
            .filter(|id| !minors.contains(id))
            .cloned()
            .collect::<Vec<_>>();
        for id in &occupations {
            self.history[viewer].push(DraftHistoryEvent::OwnPick {
                round: 0,
                kind: CardKind::Occupation,
                id: id.clone(),
            });
        }
        for id in &minors {
            self.history[viewer].push(DraftHistoryEvent::OwnPick {
                round: 0,
                kind: CardKind::MinorImprovement,
                id: id.clone(),
            });
        }
        self.picked[viewer] = occupations.iter().chain(minors.iter()).cloned().collect();
        self.discarded.extend(leftover_occ);
        self.discarded.extend(leftover_minor);
        self.packet_for_mut(viewer, CardKind::Occupation)?
            .cards
            .clear();
        self.packet_for_mut(viewer, CardKind::MinorImprovement)?
            .cards
            .clear();
        self.commitments[viewer] = Some(DraftCommit {
            occupation: None,
            minor: None,
        });
        self.actions.push(DraftAction::Choice {
            seat: viewer,
            occupations,
            minors,
        });
        self.event_index += 1;
        if self.commitments.iter().all(Option::is_some) {
            self.phase = DraftPhase::Complete;
        }
        Ok(())
    }

    fn check_token(&self, token: u64) -> Result<(), String> {
        if token != self.event_index {
            return Err("stale or duplicate draft request token".into());
        }
        Ok(())
    }

    fn resolve_round(&mut self) -> Result<(), String> {
        let mut selections = Vec::new();
        for (seat, commit) in self.commitments.iter().enumerate() {
            let commit = commit.as_ref().expect("all committed");
            if let Some(id) = &commit.occupation {
                selections.push((seat, CardKind::Occupation, id.clone()));
            }
            if let Some(id) = &commit.minor {
                selections.push((seat, CardKind::MinorImprovement, id.clone()));
            }
        }
        for (seat, kind, id) in selections {
            let packet = self.packet_for_mut(seat, kind)?;
            let position = packet
                .cards
                .iter()
                .position(|c| c == &id)
                .ok_or_else(|| format!("card {id} is not in seat {seat}'s packet"))?;
            packet.cards.remove(position);
            self.picked[seat].push(id.clone());
            self.history[seat].push(DraftHistoryEvent::OwnPick {
                round: self.round,
                kind,
                id,
            });
        }
        match self.mode {
            DraftMode::Draft77 | DraftMode::Draft10_7Sequential => {
                let kind = self.active_kind.ok_or("missing active draft kind")?;
                if self.round < 7 {
                    self.pass_packets(kind)?;
                } else if self.mode == DraftMode::Draft10_7Sequential {
                    let mut leftovers = Vec::new();
                    for packet in self.packets.iter_mut().filter(|p| p.kind == kind) {
                        leftovers.append(&mut packet.cards);
                    }
                    self.discarded.append(&mut leftovers);
                }
                self.commitments = vec![None; self.player_count];
                if self.round >= 7 {
                    self.drafted_kinds.push(kind);
                    let other = match kind {
                        CardKind::Occupation => CardKind::MinorImprovement,
                        CardKind::MinorImprovement => CardKind::Occupation,
                    };
                    if self.drafted_kinds.contains(&other) {
                        self.phase = DraftPhase::Complete;
                    } else {
                        self.active_kind = Some(other);
                        self.round = 1;
                    }
                } else {
                    self.round += 1;
                }
            }
            DraftMode::Draft10_7Simultaneous => {
                if self.round < 7 {
                    self.pass_packets(CardKind::Occupation)?;
                    self.pass_packets(CardKind::MinorImprovement)?;
                } else {
                    let mut leftovers = Vec::new();
                    for packet in self.packets.iter_mut() {
                        leftovers.append(&mut packet.cards);
                    }
                    self.discarded.append(&mut leftovers);
                }
                self.commitments = vec![None; self.player_count];
                if self.round >= 7 {
                    self.phase = DraftPhase::Complete;
                } else {
                    self.round += 1;
                }
            }
            _ => return Err("unexpected resolve in this mode".into()),
        }
        self.event_index += 1;
        Ok(())
    }

    /// Move every packet of one kind to its neighbour, recording what each
    /// passer saw it pass and what each receiver now sees.
    fn pass_packets(&mut self, kind: CardKind) -> Result<(), String> {
        let direction = self.ruleset.direction(kind);
        let players = self.player_count;
        let round = self.round;
        let mut moves = Vec::new();
        for packet in self.packets.iter().filter(|p| p.kind == kind) {
            let from = packet.owner_seat;
            let to = direction.step(from, players);
            moves.push((packet.packet_id, from, to, packet.cards.clone()));
        }
        for (packet_id, from, to, remaining) in moves {
            self.history[from].push(DraftHistoryEvent::PassedPacket {
                round,
                kind,
                ids: remaining.clone(),
                to_seat: to,
            });
            if let Some(packet) = self.packets.iter_mut().find(|p| p.packet_id == packet_id) {
                packet.owner_seat = to;
            }
            self.history[to].push(DraftHistoryEvent::SeenPacket {
                round: round + 1,
                kind,
                ids: remaining,
                packet_id,
            });
        }
        Ok(())
    }

    /// Full authoritative-state hash (includes private data and the seed).
    pub fn state_hash(&self) -> String {
        let data = serde_json::to_vec(&(
            self.schema_version,
            self.mode,
            &self.ruleset,
            self.player_count,
            (self.start_player, self.seed),
            &self.deck_version,
            self.round,
            self.phase,
            self.active_kind,
            &self.packets,
            &self.picked,
            &self.discarded,
            &self.commitments,
            (&self.history, &self.drafted_kinds),
            &self.kind_of,
            self.event_index,
        ))
        .expect("draft state serialization");
        format!("{:x}", Sha256::digest(&data))
    }

    /// Server-side complete-log hash. Kept separate from the observable view.
    pub fn log_hash(&self) -> String {
        let data = serde_json::to_vec(&(
            self.seed,
            self.start_player,
            &self.deck_version,
            &self.actions,
            &self.history,
        ))
        .expect("draft log serialization");
        format!("{:x}", Sha256::digest(&data))
    }

    /// Structural invariants for every state change.
    pub fn validate_invariants(&self) -> Result<(), String> {
        if self.schema_version != DRAFT_SCHEMA_VERSION {
            return Err("draft schema version mismatch".into());
        }
        if !(2..=4).contains(&self.player_count) {
            return Err("draft player_count out of range".into());
        }
        if self.start_player >= self.player_count {
            return Err("draft initial start player out of range".into());
        }
        if self.mode.uses_clockwise_passing()
            && (self.ruleset.direction_occupation != Direction::Right
                || self.ruleset.direction_minor != Direction::Right)
        {
            return Err("draft packet direction is not clockwise".into());
        }
        self.ruleset.validate_pick_limit(self.mode)?;
        for (index, action) in self.actions.iter().enumerate() {
            if let DraftAction::TimeoutPick(timeout) = action {
                if timeout.seat >= self.player_count
                    || usize::from(timeout.round) != index / self.player_count + 1
                    || timeout.round > self.round
                    || Some(timeout.limit_ms) != self.ruleset.decision_time_limit_ms
                {
                    return Err("inconsistent draft timeout record".into());
                }
            }
        }
        // Re-derive the public draw from the server-only seed. Reject a
        // superficially valid but forged starter in a restored draft state.
        let mut starter_rng = ChaCha8Rng::seed_from_u64(self.seed ^ 0x5354_4152_545F_5031);
        if self.start_player != starter_rng.gen_range(0..self.player_count) {
            return Err("draft initial start player does not match seed".into());
        }
        if self.picked.len() != self.player_count
            || self.commitments.len() != self.player_count
            || self.history.len() != self.player_count
        {
            return Err("draft per-seat vectors have the wrong length".into());
        }
        // Each kind has exactly one packet per seat, including after completion
        // (when packets are empty). Detect duplicated owners and forged packet IDs.
        let expected_packets = 2 * self.player_count;
        if self.packets.len() != expected_packets {
            return Err("draft packet count does not match player_count".into());
        }
        let mut packet_ids = BTreeSet::new();
        let mut packet_owners = BTreeSet::new();
        for packet in &self.packets {
            if packet.packet_id as usize >= expected_packets || !packet_ids.insert(packet.packet_id)
            {
                return Err("draft packet IDs are missing, duplicated or out of range".into());
            }
            if packet.owner_seat >= self.player_count
                || !packet_owners.insert((packet.owner_seat, packet.kind))
            {
                return Err("draft has invalid or duplicated packet owner/kind".into());
            }
        }

        // Cards in each draft are conserved from their initial deal: exactly
        // dealt_per_kind * players of each kind must exist in packets, picked,
        // or private discards. Unused pool cards are intentionally not counted.
        let mut seen = BTreeSet::new();
        let mut counts = BTreeMap::<CardKind, usize>::new();
        for packet in &self.packets {
            for id in &packet.cards {
                if self.card_kind(id) != Some(packet.kind) {
                    return Err(format!("card {id} has the wrong packet kind"));
                }
            }
        }
        for id in self
            .packets
            .iter()
            .flat_map(|p| p.cards.iter())
            .chain(self.picked.iter().flatten())
            .chain(self.discarded.iter())
        {
            let kind = self
                .card_kind(id)
                .ok_or_else(|| format!("unknown draft card: {id}"))?;
            if !seen.insert(id.clone()) {
                return Err(format!("draft card appears twice: {id}"));
            }
            *counts.entry(kind).or_default() += 1;
        }
        let expected_kind_cards = self.mode.dealt_per_kind() * self.player_count;
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            if counts.get(&kind).copied().unwrap_or_default() != expected_kind_cards {
                return Err(format!("{} draft cards were lost or added", kind.as_str()));
            }
        }
        for ids in self.picked.iter() {
            let occ = ids
                .iter()
                .filter(|id| self.card_kind(id) == Some(CardKind::Occupation))
                .count();
            let minor = ids
                .iter()
                .filter(|id| self.card_kind(id) == Some(CardKind::MinorImprovement))
                .count();
            if occ > self.mode.final_hand_per_kind() || minor > self.mode.final_hand_per_kind() {
                return Err("seat picked too many cards".into());
            }
        }
        if self.phase == DraftPhase::Complete {
            for (seat, ids) in self.picked.iter().enumerate() {
                let occ = ids
                    .iter()
                    .filter(|id| self.card_kind(id) == Some(CardKind::Occupation))
                    .count();
                let minor = ids
                    .iter()
                    .filter(|id| self.card_kind(id) == Some(CardKind::MinorImprovement))
                    .count();
                if occ != self.mode.final_hand_per_kind()
                    || minor != self.mode.final_hand_per_kind()
                {
                    return Err(format!("seat {seat} final hand is not 7 + 7"));
                }
            }
        }
        Ok(())
    }
}

/// Rebuild a draft from the same setup and the recorded actions, then return
/// the replayed state. Callers compare [`DraftState::state_hash`].
pub fn replay_draft(setup: &DraftSetup, actions: &[DraftAction]) -> Result<DraftState, String> {
    let mut state = setup.start()?;
    for action in actions {
        let token = state.event_index;
        match action {
            DraftAction::TimeoutPick(timeout) => {
                if state.round != timeout.round
                    || state.ruleset.decision_time_limit_ms != Some(timeout.limit_ms)
                {
                    return Err("draft timeout does not match the round or limit".into());
                }
                state.commit_timeout_pick(timeout.seat, token)?;
            }
            DraftAction::Pick {
                seat,
                occupation,
                minor,
            } => state.commit_pick(*seat, token, occupation.clone(), minor.clone())?,
            DraftAction::Choice {
                seat,
                occupations,
                minors,
            } => state.commit_choice(*seat, token, occupations.clone(), minors.clone())?,
        }
    }
    Ok(state)
}

/// Deterministic CPU pick that reads only the viewer's own observation.
pub fn cpu_pick(obs: &DraftObservation) -> Result<DraftCommit, String> {
    if obs.phase != DraftPhase::Drafting {
        return Err("CPU is not in a picking phase".into());
    }
    let (occupation, minor) = match obs.mode {
        DraftMode::Draft77 | DraftMode::Draft10_7Sequential => match obs.active_kind {
            Some(CardKind::Occupation) => (obs.offered_occupation.first().cloned(), None),
            Some(CardKind::MinorImprovement) => (None, obs.offered_minor.first().cloned()),
            None => return Err("CPU draft round has no active kind".into()),
        },
        DraftMode::Draft10_7Simultaneous => (
            obs.offered_occupation.first().cloned(),
            obs.offered_minor.first().cloned(),
        ),
        _ => return Err("CPU pick not supported in this mode".into()),
    };
    if occupation.is_none() && minor.is_none() {
        return Err("CPU has no offered card".into());
    }
    Ok(DraftCommit { occupation, minor })
}

/// Deterministic CPU 7-of-10 choice from the viewer's own observation only.
pub fn cpu_choice(obs: &DraftObservation) -> Result<(Vec<String>, Vec<String>), String> {
    if obs.mode != DraftMode::Choose10_7 || obs.phase != DraftPhase::Choosing {
        return Err("CPU choice not supported in this mode".into());
    }
    let occupations = obs
        .offered_occupation
        .iter()
        .take(7)
        .cloned()
        .collect::<Vec<_>>();
    let minors = obs
        .offered_minor
        .iter()
        .take(7)
        .cloned()
        .collect::<Vec<_>>();
    if occupations.len() != 7 || minors.len() != 7 {
        return Err("CPU choice needs at least 7 offered cards per kind".into());
    }
    Ok((occupations, minors))
}

fn validate_choice(packet: &DraftPacket, chosen: &[String]) -> Result<(), String> {
    if chosen.len() != 7 {
        return Err(format!(
            "{} choice must select exactly 7 cards, got {}",
            packet.kind.as_str(),
            chosen.len()
        ));
    }
    let offered: BTreeSet<&String> = packet.cards.iter().collect();
    let mut unique = BTreeSet::new();
    for id in chosen {
        if !offered.contains(id) {
            return Err(format!("card {id} is not offered in this packet"));
        }
        if !unique.insert(id) {
            return Err(format!("duplicate card in choice: {id}"));
        }
    }
    Ok(())
}

fn shuffle(ids: &[String], seed: u64, salt: u64) -> Vec<String> {
    let mut rng = ChaCha8Rng::seed_from_u64(seed ^ salt);
    let mut deck = ids.to_vec();
    deck.shuffle(&mut rng);
    deck
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_pool(count_per_kind: usize) -> DraftPool {
        DraftPool::new(
            (0..count_per_kind).map(|i| format!("occ_{i:02}")).collect(),
            (0..count_per_kind).map(|i| format!("min_{i:02}")).collect(),
        )
    }

    fn test_setup(
        mode: DraftMode,
        players: usize,
        seed: u64,
        occupation_phase_first: bool,
    ) -> DraftSetup {
        DraftSetup {
            mode,
            ruleset: DraftRuleset::explicit(
                OFFICIAL_4P_10_7_RULESET_ID,
                Direction::Right,
                Direction::Right,
                occupation_phase_first,
            ),
            pool: test_pool(mode.dealt_per_kind() * players),
            player_count: players,
            seed,
            deck_version: "unit-test-v1".into(),
        }
    }

    fn complete_with_cpu(state: &mut DraftState) {
        match state.mode {
            DraftMode::Deal7 => {}
            DraftMode::Choose10_7 => {
                for seat in 0..state.player_count {
                    let token = state.current_token();
                    let obs = state.observe(seat, token).unwrap();
                    let (occ, minor) = cpu_choice(&obs).unwrap();
                    state.commit_choice(seat, token, occ, minor).unwrap();
                }
            }
            DraftMode::Draft77
            | DraftMode::Draft10_7Simultaneous
            | DraftMode::Draft10_7Sequential => {
                let mut steps = 0usize;
                while !state.is_complete() {
                    steps += 1;
                    assert!(steps <= 32, "draft did not terminate");
                    let token = state.current_token();
                    for seat in 0..state.player_count {
                        let obs = state.observe(seat, token).unwrap();
                        let pick = cpu_pick(&obs).unwrap();
                        state
                            .commit_pick(seat, token, pick.occupation, pick.minor)
                            .unwrap();
                    }
                }
            }
        }
    }

    #[test]
    fn default_ruleset_equals_project_default_without_explicit_input() {
        // Issue #104 remainder / Issue #155 (2026-12-18): a caller that states
        // no convention gets the decided defaults instead of a start refusal.
        assert_eq!(DraftRuleset::default(), DraftRuleset::project_default());
        assert_eq!(DraftRuleset::default().id, DRAFT_10_7_CLOCKWISE_RULESET_ID);
    }

    #[test]
    fn official_4p_10_7_ruleset_matches_issue_155() {
        let ruleset = DraftRuleset::official_4p_10_7();
        assert_eq!(ruleset.id, DRAFT_10_7_CLOCKWISE_RULESET_ID);
        assert_eq!(ruleset.direction_occupation, Direction::Right);
        assert_eq!(ruleset.direction_minor, Direction::Right);
        assert!(ruleset.occupation_phase_first);

        let setup = DraftSetup {
            mode: DraftMode::Draft10_7Simultaneous,
            ruleset,
            pool: test_pool(40),
            player_count: 4,
            seed: 155,
            deck_version: "official-4p-test".into(),
        };
        let mut state = setup.start().unwrap();
        complete_with_cpu(&mut state);
        assert!(state.is_complete());
        assert_eq!(state.discarded.len(), 24);

        // Existing serialized saves keep their historical ID and remain readable.
        let legacy = DraftRuleset::explicit(
            LEGACY_OFFICIAL_4P_10_7_RULESET_ID,
            Direction::Right,
            Direction::Right,
            true,
        );
        let legacy_json = serde_json::to_string(&legacy).unwrap();
        let restored: DraftRuleset = serde_json::from_str(&legacy_json).unwrap();
        assert_eq!(restored.id, LEGACY_OFFICIAL_4P_10_7_RULESET_ID);
        DraftSetup {
            mode: DraftMode::Draft10_7Simultaneous,
            ruleset: restored,
            pool: test_pool(40),
            player_count: 4,
            seed: 155,
            deck_version: "legacy-id-test".into(),
        }
        .start()
        .unwrap();
    }

    #[test]
    fn default_7_7_is_occupations_then_minors_for_2p_3p_and_4p() {
        for player_count in [2usize, 3, 4] {
            let setup = DraftSetup {
                mode: DraftMode::Draft77,
                ruleset: DraftRuleset::official_4p_10_7(),
                pool: test_pool(7 * player_count),
                player_count,
                seed: 77 + player_count as u64,
                deck_version: "default-7-7-test".into(),
            };
            let state = setup.start().unwrap();
            assert_eq!(state.active_kind, Some(CardKind::Occupation));
        }
    }

    #[test]
    fn canonical_timeout_pick_is_seeded_random_legal_and_replayable() {
        let make_setup = |seed| {
            let mut ruleset = DraftRuleset::official_4p_10_7();
            ruleset.decision_time_limit_ms = Some(1_000);
            DraftSetup {
                mode: DraftMode::Draft10_7Simultaneous,
                ruleset,
                pool: test_pool(40),
                player_count: 4,
                seed,
                deck_version: "timeout-default-test".into(),
            }
        };

        let setup = make_setup(42);
        let mut first = setup.start().unwrap();
        let token = first.current_token();
        let offered = first.observe(0, token).unwrap();
        let pick = first.commit_timeout_pick(0, token).unwrap();
        assert!(pick
            .occupation
            .as_ref()
            .is_some_and(|id| offered.offered_occupation.contains(id)));
        assert!(pick
            .minor
            .as_ref()
            .is_some_and(|id| offered.offered_minor.contains(id)));

        let mut repeated = setup.start().unwrap();
        assert_eq!(
            repeated
                .commit_timeout_pick(0, repeated.current_token())
                .unwrap(),
            pick
        );
        assert_eq!(replay_draft(&setup, &first.actions).unwrap(), first);

        let mut distinct_picks = BTreeSet::new();
        for seed in 43..75 {
            let mut state = make_setup(seed).start().unwrap();
            let pick = state.commit_timeout_pick(0, state.current_token()).unwrap();
            distinct_picks.insert((pick.occupation.unwrap(), pick.minor.unwrap()));
        }
        assert!(distinct_picks.len() > 1);
    }

    #[test]
    fn sequential_10_7_full_flow_2p_3p_4p_and_private_discards() {
        for players in [2usize, 3, 4] {
            for occ_first in [true, false] {
                let first_kind = if occ_first {
                    CardKind::Occupation
                } else {
                    CardKind::MinorImprovement
                };
                let second_kind = if occ_first {
                    CardKind::MinorImprovement
                } else {
                    CardKind::Occupation
                };
                let setup = test_setup(
                    DraftMode::Draft10_7Sequential,
                    players,
                    700 + players as u64 + u64::from(occ_first),
                    occ_first,
                );
                let mut state = setup.start().unwrap();
                assert_eq!(state.phase, DraftPhase::Drafting);
                assert_eq!(state.round, 1);
                assert_eq!(state.active_kind, Some(first_kind));

                // Capture round-1 packets to verify clockwise pass-next wraparound.
                let mut round1_remaining = Vec::with_capacity(players);
                let token_r1 = state.current_token();
                for seat in 0..players {
                    let obs = state.observe(seat, token_r1).unwrap();
                    let cards = obs.legal_pick_cards(first_kind).to_vec();
                    assert_eq!(cards.len(), 10);
                    assert!(obs.legal_pick_cards(second_kind).is_empty());
                    let pick = cpu_pick(&obs).unwrap();
                    let picked_id = pick
                        .occupation
                        .clone()
                        .or_else(|| pick.minor.clone())
                        .unwrap();
                    round1_remaining.push(
                        cards
                            .into_iter()
                            .filter(|id| id != &picked_id)
                            .collect::<Vec<_>>(),
                    );
                    state
                        .commit_pick(seat, token_r1, pick.occupation, pick.minor)
                        .unwrap();
                }

                // After round 1 resolves, each packet must have passed clockwise: seat -> (seat + 1) % players.
                assert_eq!(state.round, 2);
                assert_eq!(state.active_kind, Some(first_kind));
                for (from_seat, expected) in round1_remaining.iter().enumerate() {
                    let to_seat = (from_seat + 1) % players;
                    let obs = state.observe(to_seat, state.current_token()).unwrap();
                    assert_eq!(obs.legal_pick_cards(first_kind), expected.as_slice());
                }

                // Finish phase 1 (rounds 2..=7).
                for _ in 2..=7 {
                    let token = state.current_token();
                    for seat in 0..players {
                        let obs = state.observe(seat, token).unwrap();
                        let pick = cpu_pick(&obs).unwrap();
                        state
                            .commit_pick(seat, token, pick.occupation, pick.minor)
                            .unwrap();
                    }
                }

                // Phase 1 leftovers (3 per seat) are privately discarded and phase 2 begins.
                assert_eq!(state.phase, DraftPhase::Drafting);
                assert_eq!(state.active_kind, Some(second_kind));
                assert_eq!(state.round, 1);
                assert_eq!(state.discarded.len(), 3 * players);
                assert!(state
                    .discarded
                    .iter()
                    .all(|id| state.card_kind(id) == Some(first_kind)));

                // Finish phase 2 (rounds 1..=7).
                complete_with_cpu(&mut state);
                assert!(state.is_complete());
                assert_eq!(state.discarded.len(), 6 * players);
                let discarded_set: BTreeSet<&String> = state.discarded.iter().collect();
                let hands = state.final_hands();
                assert_eq!(hands.len(), players);
                for (seat, (occs, minors)) in hands.iter().enumerate() {
                    assert_eq!(occs.len(), 7);
                    assert_eq!(minors.len(), 7);
                    for id in occs.iter().chain(minors.iter()) {
                        assert!(!discarded_set.contains(id));
                    }
                    let obs = state.observe(seat, state.current_token()).unwrap();
                    assert!(obs.offered_occupation.is_empty());
                    assert!(obs.offered_minor.is_empty());
                    assert_eq!(obs.own_picked.len(), 14);
                }
            }
        }
    }

    #[test]
    fn sequential_10_7_rejects_counterclockwise_direction() {
        let mut setup = test_setup(DraftMode::Draft10_7Sequential, 4, 99, true);
        setup.ruleset.direction_occupation = Direction::Left;
        assert!(setup.validate().is_err());

        let mut setup2 = test_setup(DraftMode::Draft10_7Sequential, 4, 99, true);
        setup2.ruleset.direction_minor = Direction::Left;
        assert!(setup2.validate().is_err());
    }

    #[test]
    fn legal_picks_and_pending_seats_across_all_modes() {
        // Deal7: already complete.
        let deal7 = test_setup(DraftMode::Deal7, 3, 1, true).start().unwrap();
        assert!(deal7.pending_seats().is_empty());
        assert!(deal7.legal_picks(0).unwrap().is_empty());

        // Draft77: 7 single-kind picks; committing removes seat from pending_seats.
        let mut d77 = test_setup(DraftMode::Draft77, 3, 2, true).start().unwrap();
        assert_eq!(d77.pending_seats(), vec![0, 1, 2]);
        assert!(!d77.has_committed(0).unwrap());
        let picks_s0 = d77.legal_picks(0).unwrap();
        assert_eq!(picks_s0.len(), 7);
        assert!(picks_s0
            .iter()
            .all(|p| p.occupation.is_some() && p.minor.is_none()));
        let token = d77.current_token();
        d77.commit_pick(
            0,
            token,
            picks_s0[0].occupation.clone(),
            picks_s0[0].minor.clone(),
        )
        .unwrap();
        assert!(d77.has_committed(0).unwrap());
        assert_eq!(d77.pending_seats(), vec![1, 2]);
        assert!(d77.legal_picks(0).unwrap().is_empty());

        // Draft10_7Simultaneous: 10 x 10 = 100 pairs on round 1.
        let mut sim = test_setup(DraftMode::Draft10_7Simultaneous, 4, 3, true)
            .start()
            .unwrap();
        let sim_picks = sim.legal_picks(0).unwrap();
        assert_eq!(sim_picks.len(), 100);
        assert!(sim_picks
            .iter()
            .all(|p| p.occupation.is_some() && p.minor.is_some()));
        let token = sim.current_token();
        for seat in 0..4 {
            let pick = sim.legal_picks(seat).unwrap().remove(0);
            sim.commit_pick(seat, token, pick.occupation, pick.minor)
                .unwrap();
        }
        assert_eq!(sim.round, 2);
        assert_eq!(sim.legal_picks(0).unwrap().len(), 81);

        // Draft10_7Sequential: 10 single-kind picks on round 1.
        let seq = test_setup(DraftMode::Draft10_7Sequential, 4, 4, true)
            .start()
            .unwrap();
        assert_eq!(seq.legal_picks(0).unwrap().len(), 10);

        // Choose10_7: choosing phase exposes 10 cards per kind, no round picks.
        let choose = test_setup(DraftMode::Choose10_7, 2, 5, true)
            .start()
            .unwrap();
        assert!(choose.legal_picks(0).unwrap().is_empty());
        assert_eq!(choose.pending_seats(), vec![0, 1]);
        let obs = choose.observe(0, choose.current_token()).unwrap();
        assert_eq!(obs.legal_pick_cards(CardKind::Occupation).len(), 10);
        assert_eq!(obs.legal_pick_cards(CardKind::MinorImprovement).len(), 10);
    }

    #[test]
    fn observation_privacy_isolation_in_10_7_modes() {
        for mode in [
            DraftMode::Draft10_7Simultaneous,
            DraftMode::Draft10_7Sequential,
        ] {
            let mut state = test_setup(mode, 4, 404, true).start().unwrap();
            let obs0_r1 = state.observe(0, state.current_token()).unwrap();
            let obs0_json = serde_json::to_string(&obs0_r1).unwrap();
            // Round 1: seat 0 must never see cards currently in seats 1..=3's starting packets.
            for packet in state.packets.iter().filter(|p| p.owner_seat != 0) {
                for card in &packet.cards {
                    assert!(
                        !obs0_json.contains(card),
                        "seat 0 observation leaked unseen card {card}"
                    );
                }
            }
            complete_with_cpu(&mut state);
            let obs0_end = state.observe(0, state.current_token()).unwrap();
            let own_set: BTreeSet<&String> = obs0_end.own_picked.iter().collect();
            for other_hand in state.picked.iter().skip(1) {
                for card in other_hand {
                    assert!(!own_set.contains(card));
                }
            }
            for card in &state.discarded {
                assert!(!own_set.contains(card));
            }
        }
    }

    #[test]
    fn determinism_replay_and_verified_serde_roundtrip() {
        for mode in [
            DraftMode::Deal7,
            DraftMode::Draft77,
            DraftMode::Draft10_7Simultaneous,
            DraftMode::Draft10_7Sequential,
            DraftMode::Choose10_7,
        ] {
            let setup_a = test_setup(mode, 4, 2026, true);
            let setup_b = test_setup(mode, 4, 2026, true);
            let setup_c = test_setup(mode, 4, 2027, true);

            let mut state_a = setup_a.start().unwrap();
            let mut state_b = setup_b.start().unwrap();
            let mut state_c = setup_c.start().unwrap();
            complete_with_cpu(&mut state_a);
            complete_with_cpu(&mut state_b);
            complete_with_cpu(&mut state_c);

            assert_eq!(state_a.state_hash(), state_b.state_hash());
            assert_eq!(state_a.log_hash(), state_b.log_hash());
            assert_ne!(state_a.state_hash(), state_c.state_hash());

            let replayed = replay_draft(&setup_a, &state_a.actions).unwrap();
            assert_eq!(replayed.state_hash(), state_a.state_hash());
            assert_eq!(replayed.log_hash(), state_a.log_hash());

            let saved = state_a.to_json().unwrap();
            let restored = DraftState::from_json_verified(&saved).unwrap();
            assert_eq!(restored.state_hash(), state_a.state_hash());

            // Tampered JSON must be rejected by from_json_verified.
            let mut tampered = state_a.clone();
            tampered.start_player = (tampered.start_player + 1) % tampered.player_count;
            let tampered_json = serde_json::to_string(&tampered).unwrap();
            assert!(DraftState::from_json_verified(&tampered_json).is_err());
        }
    }
}

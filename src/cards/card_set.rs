//! `CardDefinition`, `CardSet`, `CardState`, and player-count effect projection.
//! Split from `src/cards/mod.rs` (Issue #2113) with no behavior changes.

use super::*;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardDefinition {
    /// A stable programmatic identifier, NOT the card's printed text.
    pub id: String,
    pub kind: CardKind,
    pub cost: Vec<(Good, u32)>,
    pub points: i32,
    pub effects: Vec<CardEffect>,
    /// Where the card goes after being played. `PlayedArea` (the default) is
    /// skipped when serializing, so existing card sets and saved games keep
    /// their exact bytes and `content_hash` is unchanged unless a card
    /// actually passes left.
    #[serde(default, skip_serializing_if = "post_play_is_played_area")]
    pub post_play: PostPlayDestination,
    /// Maximum times this card's effects may resolve per round, for cards
    /// printed with a per-round use limit. `None` = no limit (the default), and
    /// it is skipped when serializing, so existing card sets and saved games
    /// keep their exact bytes and `content_hash` is unchanged unless a limit is
    /// actually declared.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub use_limit: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardSet {
    pub definitions: Vec<CardDefinition>,
}

impl CardSet {
    /// Canonical constructor for building a [`CardSet`] from card definitions.
    pub fn new(definitions: Vec<CardDefinition>) -> Self {
        Self { definitions }
    }

    /// Seal this [`CardSet`] into an immutable, O(1)-indexed [`IndexedCardSet`].
    pub fn into_indexed(self) -> IndexedCardSet {
        IndexedCardSet::new(self)
    }

    /// Build an immutable, O(1)-indexed [`IndexedCardSet`] by cloning definitions.
    pub fn to_indexed(&self) -> IndexedCardSet {
        IndexedCardSet::new(self.clone())
    }

    pub fn definition(&self, id: &str) -> Option<&CardDefinition> {
        self.definitions.iter().find(|card| card.id == id)
    }

    pub fn enabled(&self) -> bool {
        !self.definitions.is_empty()
    }

    pub(crate) fn requires_worker_positions(&self) -> bool {
        self.definitions.iter().any(|card| {
            card.effects.iter().any(|effect| {
                matches!(
                    effect,
                    CardEffect::Prerequisite {
                        rule: CardRequirement::WorkerOnSpace(_),
                    }
                )
            })
        })
    }

    /// Order-independent content hash of the deck's public metadata.
    ///
    /// Experiment manifests (M12/M13) must show that two runs used the same
    /// card pool. Only `id`, `kind`, `cost`, `points` and `effects` are hashed:
    /// no seed, no dealt hand, no hidden state. The `agricola-card-set-v1`
    /// domain tag keeps an empty set distinct from any populated one.
    pub fn content_hash(&self) -> String {
        let mut entries = self
            .definitions
            .iter()
            .map(|card| {
                (
                    card.id.clone(),
                    serde_json::to_string(card).expect("card definition serialization"),
                )
            })
            .collect::<Vec<_>>();
        entries.sort();
        entries.dedup();
        let mut hasher = Sha256::new();
        hasher.update(b"agricola-card-set-v1\0");
        for (id, definition) in entries {
            hasher.update(id.as_bytes());
            hasher.update([0u8]);
            hasher.update(definition.as_bytes());
            hasher.update([0u8]);
        }
        format!("{:x}", hasher.finalize())
    }

    pub fn validate(&self, players: usize) -> Result<(), String> {
        if !self.enabled() {
            return Ok(());
        }
        let mut ids = std::collections::HashSet::with_capacity(self.definitions.len());
        for card in &self.definitions {
            if card.id.is_empty()
                || card.id.len() > 64
                || !card
                    .id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
                || !ids.insert(card.id.as_str())
            {
                return Err("invalid or duplicate card id".into());
            }
            if has_invalid_card_structure(card.points, &card.cost, &card.effects) {
                return Err("unsupported card cost, points, or effect".into());
            }
        }
        for card in &self.definitions {
            // Parse effects to find prerequisite guards for each effect.
            // A consecutive run of player-count prerequisites
            // (MinimumPlayers/MaximumPlayers) guards every following effect
            // UP TO the next player-count run or the end of the list. A
            // trailing run with no following effect is a whole-card
            // requirement. Non-player prerequisites (occupation/animal/field
            // counts) guard only the immediately following effect and are
            // evaluated at play time, not here.
            let Some(strict_err) = players_guarded_effects_valid(&card.id, &card.effects, players)
            else {
                continue;
            };
            return Err(strict_err);
        }
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let count = self.definitions.iter().filter(|c| c.kind == kind).count();
            // Minimum: one complete 7-card hand of each kind per player.
            // The 2-player verified preset (16 occ / 19 minor >= 14) meets the full
            // 7*players requirement. 3-4 player catalogs must have sufficient cards
            // to deal full hands; if they don't, the deck is invalid without new
            // card implementations (P1-2 scope excludes adding cards).
            if count < 7 * players {
                return Err(
                    "implemented card set needs at least seven cards of each kind per player"
                        .into(),
                );
            }
        }
        Ok(())
    }

    /// Project this card set to a specific player count, exactly once, at a
    /// game entry point (PR #368 close verdict: 人数投影を全ゲーム入口で固定し
    /// 未投影セットを拒否).
    ///
    /// A consecutive run of player-count prerequisites guards every following
    /// effect up to the next player-count run or the end of the list, and a
    /// trailing run is a whole-card requirement — the same grammar
    /// `CardSet::validate` enforces. Effects guarded for a different player
    /// count are removed. A card that originally had effects but would lose
    /// ALL of them for this player count is not playable here: the set is
    /// unprojectable and rejected rather than silently kept as a dead card
    /// (raw A155 in a 2-player game is the motivating case).
    ///
    /// The projection is idempotent: a set already projected for its player
    /// count (the verified 2-player preset, the v5 save fixtures, every
    /// `card_set_for_game` set) has no unsatisfied guards and passes through
    /// unchanged, so content hashes and recorded replays are preserved.
    pub fn projected_for_players(&self, players: usize) -> Result<CardSet, String> {
        let mut definitions = Vec::with_capacity(self.definitions.len());
        for card in &self.definitions {
            let effects = project_effects_for_players(&card.effects, players);
            if !card.effects.is_empty() && effects.is_empty() {
                return Err(format!(
                    "card {} has no active effects at {players} players",
                    card.id
                ));
            }
            definitions.push(CardDefinition {
                use_limit: card.use_limit,
                id: card.id.clone(),
                kind: card.kind,
                cost: card.cost.clone(),
                points: card.points,
                effects,
                // Preserve the printed pass-left destination: projection only
                // filters effects by player count, it never changes where the
                // card goes after play.
                post_play: card.post_play,
            });
        }
        Ok(CardSet { definitions })
    }
}

/// Whether a player-count requirement player guard is satisfied for `players`.
fn players_guard_satisfied(rule: &CardRequirement, players: usize) -> bool {
    match rule {
        CardRequirement::MinimumPlayers(min) => *min != 0 && usize::from(*min) <= players,
        CardRequirement::MaximumPlayers(max) => *max != 0 && usize::from(*max) >= players,
        _ => true,
    }
}

/// One segment of the player-count guard grammar: a consecutive run of
/// MinimumPlayers/MaximumPlayers prerequisites (`guards`) plus everything that
/// run covers (`covered`): every following effect up to the next player-count
/// run or the end of the list, including non-player play-time prerequisites
/// that stay attached to the effect they precede. The leading segment before
/// any player-count prerequisite has no guards.
#[derive(Default)]
struct PlayerGuardSegment {
    guards: Vec<CardEffect>,
    covered: Vec<CardEffect>,
}

impl PlayerGuardSegment {
    fn has_player_guard(&self) -> bool {
        !self.guards.is_empty()
    }

    fn guards_satisfied(&self, players: usize) -> bool {
        self.guards.iter().all(|effect| match effect {
            CardEffect::Prerequisite { rule } => players_guard_satisfied(rule, players),
            _ => true,
        })
    }

    fn regular_effect_count(&self) -> usize {
        self.covered
            .iter()
            .filter(|effect| !matches!(effect, CardEffect::Prerequisite { .. }))
            .count()
    }
}

/// Segment a card's effect list into player-count guard runs: consecutive
/// player-count prerequisites merge into one run, and a run ends at the next
/// player-count prerequisite once it has covered at least one effect.
fn player_guard_segments(effects: &[CardEffect]) -> Vec<PlayerGuardSegment> {
    let is_player_guard = |rule: &CardRequirement| {
        matches!(
            rule,
            CardRequirement::MinimumPlayers(_) | CardRequirement::MaximumPlayers(_)
        )
    };
    let mut segments: Vec<PlayerGuardSegment> = Vec::new();
    let mut current = PlayerGuardSegment {
        guards: Vec::new(),
        covered: Vec::new(),
    };
    for effect in effects {
        if let CardEffect::Prerequisite { rule } = effect {
            if is_player_guard(rule) {
                if !current.covered.is_empty() {
                    segments.push(std::mem::take(&mut current));
                }
                current.guards.push(effect.clone());
                continue;
            }
            // Non-player prerequisite: play-time guard on the next effect;
            // stays with the effect it precedes.
            current.covered.push(effect.clone());
            continue;
        }
        current.covered.push(effect.clone());
    }
    segments.push(current);
    segments
}

/// Strict player-count guard check for `CardSet::validate` (PR #368 close
/// verdict: 人数投影を全ゲーム入口で固定し未投影セットを拒否). A set handed to
/// a game entry is projected by [`CardSet::projected_for_players`] first, so
/// an unsatisfied player-count guard at validation time means an unprojected
/// (raw) set reached validation and must be rejected instead of being treated
/// as validated.
///
/// Grammar, shared with the entry projection: a consecutive run of
/// MinimumPlayers/MaximumPlayers prerequisites guards every following effect
/// up to the next player-count run or the end of the list; effects before the
/// first player-count run are unguarded; a trailing run with no following
/// regular effect is a whole-card requirement. Non-player prerequisites are
/// play-time checks on the effect they precede and are ignored here.
fn players_guarded_effects_valid(
    card_id: &str,
    effects: &[CardEffect],
    players: usize,
) -> Option<String> {
    for segment in player_guard_segments(effects) {
        if !segment.has_player_guard() || segment.guards_satisfied(players) {
            continue;
        }
        if segment.regular_effect_count() > 0 {
            return Some(format!(
                "card {card_id} carries an effect guarded for a different player count"
            ));
        }
        return Some(format!(
            "card {card_id} is not eligible for this player count"
        ));
    }
    None
}

/// Project a card's effects to `players` with the shared guard grammar
/// (PR #368: every game entry projects exactly once). A run whose guards are
/// unsatisfied loses its covered effects together with the run itself;
/// satisfied runs stay in place, so the projection is idempotent on sets that
/// were already projected (the verified 2-player preset, v5 save fixtures,
/// `card_set_for_game` output). A trailing run covering no effect is a
/// whole-card requirement: it is kept so [`CardSet::validate`] rejects the
/// set instead of silently stripping the requirement.
pub(crate) fn project_effects_for_players(
    effects: &[CardEffect],
    players: usize,
) -> Vec<CardEffect> {
    let mut result: Vec<CardEffect> = Vec::with_capacity(effects.len());
    for segment in player_guard_segments(effects) {
        let keep = !segment.has_player_guard()
            || segment.guards_satisfied(players)
            || segment.regular_effect_count() == 0;
        if keep {
            result.extend(segment.guards);
            result.extend(segment.covered);
        }
    }
    result
}

/// Immutable, O(1)-indexed wrapper around a [`CardSet`].
///
/// Because the inner [`CardSet`] is owned privately with no mutable accessors
/// (and deliberately no `DerefMut`), `definitions` and the ID lookup index can
/// never diverge after construction. `PartialEq`, `Eq`, `Serialize`, and
/// `Deserialize` depend solely on the underlying [`CardSet`], preserving
/// `definitions` ordering and `LOG_VERSION=5` `state_hash` compatibility.
#[derive(Clone)]
pub struct IndexedCardSet {
    set: CardSet,
    by_id: std::collections::HashMap<Box<str>, usize>,
}

impl std::fmt::Debug for IndexedCardSet {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IndexedCardSet")
            .field("set", &self.set)
            .finish()
    }
}

impl IndexedCardSet {
    /// Seal a [`CardSet`] behind an immutable boundary and build its O(1) ID index.
    ///
    /// When an unvalidated set contains duplicate IDs, the first definition index
    /// wins, matching [`CardSet::definition`]'s linear first-match semantics.
    pub fn new(set: CardSet) -> Self {
        let mut by_id = std::collections::HashMap::with_capacity(set.definitions.len());
        for (idx, card) in set.definitions.iter().enumerate() {
            if !by_id.contains_key(card.id.as_str()) {
                by_id.insert(card.id.as_str().into(), idx);
            }
        }
        Self { set, by_id }
    }

    /// Convenience constructor directly from a vector of definitions.
    pub fn from_definitions(definitions: Vec<CardDefinition>) -> Self {
        Self::new(CardSet::new(definitions))
    }

    /// Read-only view of the underlying [`CardSet`].
    pub fn card_set(&self) -> &CardSet {
        &self.set
    }

    /// Consume this indexed wrapper and return the underlying [`CardSet`],
    /// dropping the index so stale lookups are impossible.
    pub fn into_card_set(self) -> CardSet {
        self.set
    }

    /// Read-only slice of all card definitions in their original order.
    pub fn definitions(&self) -> &[CardDefinition] {
        &self.set.definitions
    }

    /// O(1) lookup by card ID.
    pub fn definition(&self, id: &str) -> Option<&CardDefinition> {
        self.by_id.get(id).map(|&idx| &self.set.definitions[idx])
    }

    /// O(1) index lookup into [`Self::definitions`] by card ID.
    pub fn definition_index(&self, id: &str) -> Option<usize> {
        self.by_id.get(id).copied()
    }

    pub fn enabled(&self) -> bool {
        self.set.enabled()
    }

    pub fn content_hash(&self) -> String {
        self.set.content_hash()
    }

    pub fn validate(&self, players: usize) -> Result<(), String> {
        self.set.validate(players)
    }

    /// Project the underlying set for `players` and return a freshly indexed wrapper.
    pub fn projected_for_players(&self, players: usize) -> Result<Self, String> {
        self.set.projected_for_players(players).map(Self::new)
    }
}

impl Default for IndexedCardSet {
    fn default() -> Self {
        Self::new(CardSet::default())
    }
}

impl std::ops::Deref for IndexedCardSet {
    type Target = CardSet;

    fn deref(&self) -> &Self::Target {
        &self.set
    }
}

impl AsRef<CardSet> for IndexedCardSet {
    fn as_ref(&self) -> &CardSet {
        &self.set
    }
}

impl From<CardSet> for IndexedCardSet {
    fn from(set: CardSet) -> Self {
        Self::new(set)
    }
}

impl From<IndexedCardSet> for CardSet {
    fn from(indexed: IndexedCardSet) -> Self {
        indexed.into_card_set()
    }
}

impl PartialEq for IndexedCardSet {
    fn eq(&self, other: &Self) -> bool {
        self.set == other.set
    }
}

impl Eq for IndexedCardSet {}

impl PartialEq<CardSet> for IndexedCardSet {
    fn eq(&self, other: &CardSet) -> bool {
        self.set == *other
    }
}

impl PartialEq<IndexedCardSet> for CardSet {
    fn eq(&self, other: &IndexedCardSet) -> bool {
        *self == other.set
    }
}

impl Serialize for IndexedCardSet {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        self.set.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for IndexedCardSet {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        CardSet::deserialize(deserializer).map(Self::new)
    }
}

/// Private: must never be serialized into a player's Observation.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardState {
    pub hands: Vec<Vec<String>>,
    pub undealt: Vec<String>,
    /// Unplayed cards removed from each player's hand, in discard order.
    /// Omit the empty zone so legacy v5 saves and state hashes are unchanged.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub discarded: BTreeMap<usize, Vec<String>>,
}

impl CardState {
    pub fn discarded_for(&self, player: usize) -> &[String] {
        self.discarded
            .get(&player)
            .map(Vec::as_slice)
            .unwrap_or_default()
    }

    pub fn discard_counts(&self) -> Vec<usize> {
        if self.discarded.is_empty() {
            return Vec::new();
        }
        (0..self.hands.len())
            .map(|player| self.discarded_for(player).len())
            .collect()
    }

    pub fn deal(set: &CardSet, seed: u64, players: usize) -> Self {
        let mut rng = ChaCha8Rng::seed_from_u64(seed ^ 0xA5E1_9C32_76D4_50BF);
        let mut hands = vec![Vec::new(); players];
        let mut undealt = Vec::new();
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut pool = set
                .definitions
                .iter()
                .filter(|c| c.kind == kind)
                .map(|c| c.id.clone())
                .collect::<Vec<_>>();
            pool.shuffle(&mut rng);
            for hand in &mut hands {
                for _ in 0..7.min(pool.len()) {
                    hand.push(pool.pop().expect("checked length"));
                }
            }
            undealt.extend(pool);
        }
        // MultiType cards never sit in a starting hand, but every implemented
        // card must still occupy exactly one zone (validate_location_invariant),
        // so the undistributed remainder starts as undealt.
        undealt.extend(
            set.definitions
                .iter()
                .filter(|c| c.kind == CardKind::MultiType)
                .map(|c| c.id.clone()),
        );
        Self {
            hands,
            undealt,
            ..Self::default()
        }
    }

    /// Build a card state from explicit, fully specified starting hands.
    ///
    /// This is the M11 draft-to-game bridge (#104): it never re-shuffles or
    /// deals randomly. Every card id must already exist in `set`, appear at
    /// most once across all seats, and each seat must hold exactly seven
    /// occupations and seven minor improvements. Cards that no seat was given
    /// become `undealt`, so the usual "every implemented card has exactly one
    /// location" invariant still holds.
    pub fn from_hands(set: &CardSet, hands: &[Vec<String>]) -> Result<Self, String> {
        if !set.enabled() {
            return Err("cannot seed hands from an empty card set".into());
        }
        if hands.is_empty() {
            return Err("at least one seat is required".into());
        }
        let mut seen = BTreeSet::new();
        for (seat, hand) in hands.iter().enumerate() {
            for id in hand {
                let definition = set
                    .definition(id)
                    .ok_or_else(|| format!("seat {seat} was given unknown card {id}"))?;
                if !seen.insert(id.clone()) {
                    return Err(format!("starting card {id} appears more than once"));
                }
                let _ = definition;
            }
            for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
                let count = hand
                    .iter()
                    .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                    .count();
                if count != 7 {
                    return Err(format!(
                        "seat {seat} must start with seven {}, got {count}",
                        match kind {
                            CardKind::Occupation => "occupations",
                            CardKind::MinorImprovement => "minor improvements",
                            // MultiType cards never sit in a starting hand
                            // (from_hands counts only the two printed kinds).
                            CardKind::MultiType => "multi type",
                        }
                    ));
                }
            }
        }
        let undealt = set
            .definitions
            .iter()
            .filter(|card| !seen.contains(&card.id))
            .map(|card| card.id.clone())
            .collect();
        Ok(Self {
            hands: hands.to_vec(),
            undealt,
            ..Self::default()
        })
    }

    /// In-game location validation: every implemented card ID occupies exactly
    /// one zone (undealt, hand, played area, or discard), with no duplicates and no
    /// orphans. This is the invariant every card move must preserve, so it
    /// holds for the whole game — including positions where cards changed hands
    /// or were acquired after the initial deal.
    pub fn validate_location_invariant(
        &self,
        set: &CardSet,
        players: &[Player],
    ) -> Result<(), String> {
        if self.hands.len() != players.len() {
            return Err("card hand count mismatch".into());
        }
        for (&seat, discarded) in &self.discarded {
            if discarded.is_empty() || players.get(seat).is_none_or(|p| !p.has_discarded_from_hand)
            {
                return Err("discard zone must belong to a player with discard history".into());
            }
        }
        let mut remaining: std::collections::HashSet<&str> = set
            .definitions
            .iter()
            .map(|card| card.id.as_str())
            .collect();
        // Duplicate definitions used to fail the final count check, but an
        // unknown or repeated location must still take precedence.
        let duplicate_definitions = remaining.len() != set.definitions.len();
        for id in self
            .undealt
            .iter()
            .chain(self.hands.iter().flatten())
            .chain(players.iter().flat_map(|player| player.played_cards.iter()))
            .chain(self.discarded.values().flatten())
        {
            if !remaining.remove(id.as_str()) {
                return Err("card missing, duplicate or unknown".into());
            }
        }
        if duplicate_definitions || !remaining.is_empty() {
            return Err("card partition is missing an implemented card".into());
        }
        Ok(())
    }

    /// Initial distribution validation: each player starts with exactly seven
    /// occupations and seven minor improvements across hand + played area.
    ///
    /// This is a *setup* property, not a running invariant: once play begins,
    /// cards change hands and can be acquired, so the per-player 7+7 count stops
    /// holding by design. Enforce it at deal/setup time only.
    pub fn validate_initial_distribution(
        &self,
        set: &CardSet,
        players: &[Player],
    ) -> Result<(), String> {
        if self.hands.len() != players.len() {
            return Err("card hand count mismatch".into());
        }
        if !self.discarded.is_empty() {
            return Err("initial card distribution cannot include discards".into());
        }
        for (hand, player) in self.hands.iter().zip(players) {
            let own = hand.iter().chain(player.played_cards.iter());
            for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
                let count = own
                    .clone()
                    .filter(|id| set.definition(id).is_some_and(|c| c.kind == kind))
                    .count();
                if count != if set.enabled() { 7 } else { 0 } {
                    return Err("player has incorrect original card allocation".into());
                }
            }
        }
        Ok(())
    }

    /// Card score invariant: a player's cached `card_points` equals the sum of
    /// the points printed on the cards in their played area.
    pub fn validate_card_points(&self, set: &CardSet, players: &[Player]) -> Result<(), String> {
        for (_hand, player) in self.hands.iter().zip(players) {
            let points: i32 = player
                .played_cards
                .iter()
                .filter_map(|id| set.definition(id))
                .map(|card| card.points)
                .sum();
            if points != player.card_points {
                return Err("card score mismatch".into());
            }
        }
        Ok(())
    }

    /// Running-position validation: location partition + card score. Use this
    /// for any state reached by play; it does not assume the initial 7+7 deal.
    pub fn validate_in_game(&self, set: &CardSet, players: &[Player]) -> Result<(), String> {
        self.validate_location_invariant(set, players)?;
        self.validate_card_points(set, players)
    }

    /// Full validation: the running invariants plus the initial-distribution
    /// count. Keep this for setup/deal state; in-game callers use
    /// [`Self::validate_in_game`], because a transfer or a newly acquired card
    /// legitimately breaks the per-player 7+7 count.
    pub fn validate(&self, set: &CardSet, players: &[Player]) -> Result<(), String> {
        self.validate_location_invariant(set, players)?;
        self.validate_initial_distribution(set, players)?;
        self.validate_card_points(set, players)
    }
}

#[cfg(test)]
mod location_tests {
    use super::*;
    use crate::card_zones::{
        discard_from_hand, handle_post_play_destination, play_from_hand, CardMoveCtx,
    };

    // Pre-#3405 implementation, including the order of errors on malformed inputs.
    fn reference(state: &CardState, set: &CardSet, players: &[Player]) -> Result<(), String> {
        if state.hands.len() != players.len() {
            return Err("card hand count mismatch".into());
        }
        for (&seat, discarded) in &state.discarded {
            if discarded.is_empty() || players.get(seat).is_none_or(|p| !p.has_discarded_from_hand)
            {
                return Err("discard zone must belong to a player with discard history".into());
            }
        }
        let mut all = BTreeSet::new();
        for id in state
            .undealt
            .iter()
            .chain(state.hands.iter().flatten())
            .chain(players.iter().flat_map(|player| player.played_cards.iter()))
            .chain(state.discarded.values().flatten())
        {
            if set.definition(id).is_none() || !all.insert(id.as_str()) {
                return Err("card missing, duplicate or unknown".into());
            }
        }
        if all.len() != set.definitions.len() {
            return Err("card partition is missing an implemented card".into());
        }
        Ok(())
    }

    #[track_caller]
    fn check(state: &CardState, set: &CardSet, players: &[Player], expected: Result<(), &str>) {
        let old = reference(state, set, players);
        assert_eq!(old, expected.map_err(str::to_owned));
        assert_eq!(state.validate_location_invariant(set, players), old);
    }

    fn card(id: &str, kind: CardKind) -> CardDefinition {
        CardDefinition {
            id: id.into(),
            kind,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
            use_limit: None,
        }
    }

    #[test]
    fn empty_and_dealt_partitions_match_reference() {
        let mut set = CardSet::default();
        for i in 0..30 {
            set.definitions
                .push(card(&format!("occ{i}"), CardKind::Occupation));
            set.definitions
                .push(card(&format!("minor{i}"), CardKind::MinorImprovement));
        }
        set.definitions.push(card("multi", CardKind::MultiType));

        for seats in 2..=4 {
            let players: Vec<_> = (0..seats).map(|seat| Player::new(seat, 0)).collect();
            let empty = CardSet::default();
            check(
                &CardState::deal(&empty, 3405, seats),
                &empty,
                &players,
                Ok(()),
            );

            let state = CardState::deal(&set, 3405, seats);
            assert!(state.undealt.iter().any(|id| id == "multi"));
            check(&state, &set, &players, Ok(()));
            state.validate(&set, &players).unwrap();
        }
    }

    #[test]
    fn played_passed_and_discarded_cards_match_reference() {
        let set = CardSet {
            definitions: vec![
                pass_left(card("pass", CardKind::MinorImprovement)),
                card("discard", CardKind::Occupation),
            ],
        };
        let mut state = CardState::deal(&set, 3405, 3);
        let mut players: Vec<_> = (0..3).map(|seat| Player::new(seat, 0)).collect();
        let mut ctx = CardMoveCtx {
            cards: &mut state,
            players: &mut players,
            improvement_market: &mut Vec::new(),
        };
        play_from_hand(&mut ctx, 0, "pass").unwrap();
        check(ctx.cards, &set, ctx.players, Ok(()));
        handle_post_play_destination(&mut ctx, &set, 0, "pass", 3).unwrap();
        assert_eq!(ctx.cards.hands[1], ["pass"]);
        check(ctx.cards, &set, ctx.players, Ok(()));
        discard_from_hand(&mut ctx, 0, "discard").unwrap();
        check(ctx.cards, &set, ctx.players, Ok(()));
        ctx.cards.validate_in_game(&set, ctx.players).unwrap();

        let bad_history = Err("discard zone must belong to a player with discard history");
        ctx.players[0].has_discarded_from_hand = false;
        check(ctx.cards, &set, ctx.players, bad_history);
        ctx.players[0].has_discarded_from_hand = true;
        ctx.cards.discarded.insert(0, vec![]);
        check(ctx.cards, &set, ctx.players, bad_history);
        ctx.cards.discarded.clear();
        ctx.cards.discarded.insert(3, vec!["discard".into()]);
        check(ctx.cards, &set, ctx.players, bad_history);
        check(
            ctx.cards,
            &set,
            &ctx.players[..2],
            Err("card hand count mismatch"),
        );
    }

    #[test]
    fn missing_unknown_and_duplicate_ids_match_reference() {
        let players = [Player::new(0, 0), Player::new(1, 0)];
        let definition = card("known", CardKind::Occupation);
        let mut set = CardSet {
            definitions: vec![definition.clone()],
        };
        let mut state = CardState::deal(&set, 3405, 2);
        let missing = Err("card partition is missing an implemented card");
        let invalid = Err("card missing, duplicate or unknown");
        state.hands[0].clear();
        check(&state, &set, &players, missing);
        state.undealt.push("unknown".into());
        check(&state, &set, &players, invalid);
        state.hands[0].push("known".into());
        state.undealt[0] = "known".into();
        check(&state, &set, &players, invalid);

        // With duplicate definitions, one location per distinct ID is still
        // short of the original definition count. Zone errors win first.
        set.definitions.push(definition);
        check(&state, &set, &players, invalid);
        state.undealt[0] = "unknown".into();
        check(&state, &set, &players, invalid);
        state.undealt.clear();
        check(&state, &set, &players, missing);
    }
}

#[cfg(test)]
mod indexed_card_set_tests {
    use super::*;

    fn sample_def(id: &str, kind: CardKind, points: i32) -> CardDefinition {
        CardDefinition {
            id: id.to_string(),
            kind,
            cost: vec![],
            points,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
            use_limit: None,
        }
    }

    #[test]
    fn indexed_lookup_matches_linear_for_known_unknown_and_duplicate_ids() {
        let first_dup = sample_def("DUP1", CardKind::Occupation, 1);
        let second_dup = sample_def("DUP1", CardKind::MinorImprovement, 5);
        let unique = sample_def("UNIQ", CardKind::MinorImprovement, 2);
        let raw = CardSet::new(vec![first_dup.clone(), unique.clone(), second_dup]);
        let indexed = raw.to_indexed();

        assert_eq!(indexed.definition("DUP1"), raw.definition("DUP1"));
        assert_eq!(indexed.definition("DUP1"), Some(&first_dup));
        assert_eq!(indexed.definition_index("DUP1"), Some(0));
        assert_eq!(indexed.definition("UNIQ"), raw.definition("UNIQ"));
        assert_eq!(indexed.definition_index("UNIQ"), Some(1));
        assert_eq!(indexed.definition("MISSING"), None);
        assert_eq!(indexed.definition_index("MISSING"), None);
        assert_eq!(indexed.definitions(), raw.definitions.as_slice());

        // Deserializing JSON containing duplicate IDs also rebuilds the index
        // with first-match semantics.
        let dup_json = serde_json::to_string(&raw).expect("serialize duplicate card_set");
        let dup_loaded: IndexedCardSet =
            serde_json::from_str(&dup_json).expect("deserialize duplicate indexed card_set");
        assert_eq!(dup_loaded.definition("DUP1"), Some(&first_dup));
        assert_eq!(dup_loaded.definition_index("DUP1"), Some(0));
        assert_eq!(dup_loaded.definition("UNIQ"), Some(&unique));
        assert_eq!(dup_loaded.definition("MISSING"), None);
    }

    #[test]
    fn indexed_preserves_equality_order_serde_json_and_content_hash() {
        let a = sample_def("C002", CardKind::Occupation, 0);
        let b = sample_def("C001", CardKind::MinorImprovement, 3);
        let set_ab = CardSet::new(vec![a.clone(), b.clone()]);
        let set_ba = CardSet::new(vec![b, a]);

        let idx_ab = IndexedCardSet::new(set_ab.clone());
        let idx_ba = IndexedCardSet::new(set_ba.clone());

        assert_eq!(idx_ab, set_ab);
        assert_eq!(set_ab, idx_ab);
        assert_ne!(idx_ab, idx_ba);
        assert_eq!(idx_ab.content_hash(), set_ab.content_hash());

        let raw_json = serde_json::to_string(&set_ab).expect("raw card_set json");
        let idx_json = serde_json::to_string(&idx_ab).expect("indexed card_set json");
        assert_eq!(idx_json, raw_json);

        let roundtrip: IndexedCardSet =
            serde_json::from_str(&idx_json).expect("deserialize indexed card_set");
        assert_eq!(roundtrip, idx_ab);
        assert_eq!(roundtrip.definition("C002"), set_ab.definition("C002"));
        assert_eq!(roundtrip.definition("C001"), set_ab.definition("C001"));
        assert_eq!(roundtrip.definition("NOPE"), None);
    }

    #[test]
    fn indexed_projection_matches_card_set_projection_across_player_counts() {
        for players in 2..=4 {
            let base = crate::cards::card_set_for_game(players, true);
            let indexed_base = base.to_indexed();
            let expected = base.projected_for_players(players).expect("raw projection");
            let actual = indexed_base
                .projected_for_players(players)
                .expect("indexed projection");
            assert_eq!(actual, expected);
            assert_eq!(actual.content_hash(), expected.content_hash());
            for def in &expected.definitions {
                assert_eq!(actual.definition(&def.id), expected.definition(&def.id));
            }
            assert_eq!(actual.definition("NON_EXISTENT_ID"), None);
        }

        // Non-vacuous error parity: projecting a 2p-only set onto 3p must fail
        // with the exact same error message.
        let mut two_player_only = sample_def("ONLY2P", CardKind::Occupation, 0);
        two_player_only.effects.push(CardEffect::Prerequisite {
            rule: CardRequirement::MaximumPlayers(2),
        });
        two_player_only.effects.push(CardEffect::OnPlayGain {
            good: Good::Food,
            amount: 1,
        });
        let raw_2p = CardSet::new(vec![two_player_only]);
        let expected_err = raw_2p
            .projected_for_players(3)
            .expect_err("2p-only card must reject 3p projection");
        let actual_err = raw_2p
            .to_indexed()
            .projected_for_players(3)
            .expect_err("indexed 2p-only card must reject 3p projection");
        assert_eq!(actual_err, expected_err);
    }

    #[test]
    fn indexed_game_state_hash_save_load_default_and_replace_non_staleness() {
        let config = crate::model::Config {
            players: 2,
            seed: 42,
            additional_action_space_enabled: false,
        };
        let card_set = crate::cards::verified_basic_card_set(2).expect("verified 2p pool");
        let mut game = crate::model::Game::with_cards(config, card_set).expect("game with cards");
        let hash_before = game.state_hash();
        let saved = game.save_json().expect("save json");
        let loaded = crate::model::Game::load_json(&saved).expect("load json");
        assert_eq!(loaded.state_hash(), hash_before);
        assert_eq!(loaded.card_set, game.card_set);
        for def in loaded.card_set.definitions() {
            assert_eq!(
                loaded.card_set.definition(&def.id),
                loaded.card_set.card_set().definition(&def.id)
            );
        }

        // Replacing card_set must invalidate CACHED_CARD_SET_JSON and match a
        // fresh game's state_hash with the same replacement set.
        let replacement = CardSet::new(vec![sample_def("FRESH1", CardKind::Occupation, 2)]);
        game.replace_card_set(replacement.clone());
        let hash_after = game.state_hash();
        assert_ne!(hash_after, hash_before);
        assert_eq!(
            game.card_set.definition("FRESH1").map(|c| c.points),
            Some(2)
        );
        let fresh_copy = game.clone();
        assert_eq!(fresh_copy.state_hash(), hash_after);

        // Omitting `card_set` from Game JSON (serde default path) must construct
        // an empty, valid Arc<IndexedCardSet>.
        let cardless = crate::model::Game::new(crate::model::Config::default());
        let mut val: serde_json::Value =
            serde_json::from_str(&cardless.save_json().expect("cardless save"))
                .expect("parse save json");
        let obj = val.as_object_mut().expect("game json object");
        obj.remove("card_set");
        if let Some(log) = obj.get_mut("log").and_then(|v| v.as_object_mut()) {
            log.remove("card_set");
        }
        let deserialized: crate::model::Game =
            serde_json::from_value(val).expect("deserialize Game with omitted card_set");
        assert!(!deserialized.card_set.enabled());
        assert_eq!(deserialized.card_set.definition("A001"), None);
    }
}

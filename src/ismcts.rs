//! M13 (#223): Information-Set PUCT / ISMCTS shared foundation.
//!
//! Provides observation-consistent belief tracking, deterministic hidden-world
//! determinization over unknown opponent hands, draft/pass observations, and
//! unrevealed stage round cards, plus multi-determinization availability-masked
//! Information-Set PUCT search.
//!
//! Privacy contract: no function in this module reads private fields of a real
//! [`Game`] (`cards`, `hidden_round_deck`, or `rng`). All belief construction
//! and search inputs come strictly from [`Observation`] and optional per-viewer
//! [`DraftHistoryEvent`] records.

use crate::cards::{CardKind, CardSet, CardState, IndexedCardSet};
use crate::draft::DraftHistoryEvent;
use crate::evaluation::{action_value_with_details, evaluate_player, WeightedEvaluationPolicy};
use crate::mcts::{
    finish_sampled_cards, played_kind_counts, rollout, short_hand_kind_counts,
    unshortened_hand_kind_counts, INITIAL_HAND_PER_KIND,
};
use crate::mcts_puct::LeafMode;
use crate::model::{
    default_event_budget, validate_search_public, Config, Game, Observation, RngStreams, RoundCard,
    Space,
};
use crate::policy::{weight, DetailPolicy, SimpleDetails, SpacePolicy};
use crate::score::standings_for_game;
use rand::{seq::SliceRandom, Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Instant;

/// Canonical, privacy-safe identity for a player's information set.
///
/// Two game states that are indistinguishable to `seat` (same public state,
/// same own hand and discard history, same public hand/discard counts, and
/// same draft observation history) produce the exact same [`InformationSetKey`].
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct InformationSetKey {
    pub seat: usize,
    pub round: u8,
    pub revealed_round_cards: Vec<RoundCard>,
    pub own_hand: Vec<String>,
    pub hand_counts: Vec<usize>,
    pub played_cards_by_seat: Vec<Vec<String>>,
    pub digest: String,
}

impl InformationSetKey {
    /// Build a canonical information-set key from an [`Observation`] alone.
    pub fn from_observation(obs: &Observation) -> Self {
        Self::from_observation_and_draft_history(obs, &[])
    }

    /// Build a canonical information-set key from an [`Observation`] and the
    /// viewer's privacy-preserving draft observation history.
    pub fn from_observation_and_draft_history(
        obs: &Observation,
        draft_history: &[DraftHistoryEvent],
    ) -> Self {
        let mut own_hand = obs.hand.clone();
        own_hand.sort();

        let played_cards_by_seat: Vec<Vec<String>> = obs
            .public
            .players
            .iter()
            .map(|player| {
                let mut played = player.played_cards.clone();
                played.sort();
                played
            })
            .collect();

        let mut hasher = Sha256::new();
        if let Ok(bytes) = serde_json::to_vec(&(
            obs.player_id,
            &obs.public,
            &own_hand,
            &obs.hand_counts,
            draft_history,
        )) {
            hasher.update(bytes);
        }
        // Preserve the previous digest exactly when there have been no
        // discards. Only the observer's ordered IDs may enter this key.
        if !obs.own_discarded.is_empty() || obs.discard_counts.iter().any(|&n| n != 0) {
            hasher.update(b"\0hand-discard-v1\0");
            let discard_material = serde_json::to_vec(&(&obs.own_discarded, &obs.discard_counts))
                .expect("observation discard serialization");
            hasher.update(discard_material);
        }
        let digest = format!("{:x}", hasher.finalize());

        Self {
            seat: obs.player_id,
            round: obs.public.round,
            revealed_round_cards: obs.public.revealed.clone(),
            own_hand,
            hand_counts: obs.hand_counts.clone(),
            played_cards_by_seat,
            digest,
        }
    }
}

/// Structured belief state over hidden hands, draft/pass observations, and
/// unrevealed round-deck cards for a single observing seat.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HiddenBeliefState {
    pub seat: usize,
    pub player_count: usize,
    pub own_hand: BTreeSet<String>,
    /// The observer's own ordered discards, never other seats' discard IDs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub own_discarded: Vec<String>,
    pub public_played_by_seat: Vec<BTreeSet<String>>,
    pub hand_counts: Vec<usize>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub discard_counts: Vec<usize>,
    pub remaining_round_cards_by_stage: BTreeMap<u8, Vec<RoundCard>>,
    pub unknown_occupations: Vec<String>,
    pub unknown_minors: Vec<String>,
    pub draft_seen_cards: BTreeSet<String>,
    pub draft_passed_to_seat: BTreeMap<usize, BTreeSet<String>>,
    pub draft_excluded_from_seat: BTreeMap<usize, BTreeSet<String>>,
}

fn observation_has_hidden_cards(obs: &Observation) -> bool {
    !obs.hand.is_empty()
        || !obs.own_discarded.is_empty()
        || obs.hand_counts.iter().any(|&n| n != 0)
        || obs.discard_counts.iter().any(|&n| n != 0)
}

/// Older records omit zero discards. An explicit zero for each seat has the
/// same meaning, but any other length must not be repaired.
fn normalize_discard_counts(counts: &[usize], players: usize) -> Option<&[usize]> {
    if counts.is_empty() {
        Some(&[])
    } else if counts.len() != players {
        None
    } else if counts.iter().all(|&count| count == 0) {
        Some(&[])
    } else {
        Some(counts)
    }
}

fn observed_discard_counts(obs: &Observation) -> Option<&[usize]> {
    let counts = normalize_discard_counts(&obs.discard_counts, obs.public.players.len())?;
    let own = counts.get(obs.player_id).copied().unwrap_or(0);
    (obs.own_discarded.len() == own
        && counts
            .iter()
            .zip(&obs.public.players)
            .all(|(&count, player)| count == 0 || player.has_discarded_from_hand))
    .then_some(counts)
}

impl HiddenBeliefState {
    /// Construct an observation-consistent belief state from [`Observation`].
    pub fn from_observation(obs: &Observation) -> Result<Self, String> {
        let player_count = obs.public.players.len();
        if obs.player_id >= player_count {
            return Err(format!(
                "observer seat {} out of bounds for {} players",
                obs.player_id, player_count
            ));
        }
        if obs.hand_counts.len() != player_count {
            return Err(format!(
                "hand_counts length {} does not match player count {}",
                obs.hand_counts.len(),
                player_count
            ));
        }

        let discard_counts =
            observed_discard_counts(obs).ok_or("discard counts do not match the observation")?;
        let set = CardSet {
            definitions: obs.card_definitions.clone(),
        };
        if !set.enabled() && observation_has_hidden_cards(obs) {
            return Err("cardless observation cannot contain hands or discarded cards".into());
        }

        let mut known = BTreeSet::new();
        let mut public_played_by_seat = Vec::with_capacity(player_count);
        for player in &obs.public.players {
            let mut played = BTreeSet::new();
            for id in &player.played_cards {
                if set.definition(id).is_none() {
                    return Err(format!("unknown played card id: {id}"));
                }
                if !known.insert(id.clone()) {
                    return Err(format!("duplicate known card id in public state: {id}"));
                }
                played.insert(id.clone());
            }
            public_played_by_seat.push(played);
        }

        let mut own_hand = BTreeSet::new();
        for id in &obs.hand {
            if set.definition(id).is_none() {
                return Err(format!("unknown card id in observer hand: {id}"));
            }
            if !known.insert(id.clone()) {
                return Err(format!("duplicate known card id in observer hand: {id}"));
            }
            own_hand.insert(id.clone());
        }
        if own_hand.len() != obs.hand_counts[obs.player_id] {
            return Err(format!(
                "observer hand len {} does not match hand_counts[{}] = {}",
                own_hand.len(),
                obs.player_id,
                obs.hand_counts[obs.player_id]
            ));
        }

        for id in &obs.own_discarded {
            if set.definition(id).is_none() || !known.insert(id.clone()) {
                return Err(format!(
                    "unknown or duplicate card in observer discards: {id}"
                ));
            }
        }

        let mut unknown_occupations: Vec<String> = set
            .definitions
            .iter()
            .filter(|def| def.kind == CardKind::Occupation && !known.contains(&def.id))
            .map(|def| def.id.clone())
            .collect();
        unknown_occupations.sort();

        let mut unknown_minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|def| def.kind == CardKind::MinorImprovement && !known.contains(&def.id))
            .map(|def| def.id.clone())
            .collect();
        unknown_minors.sort();

        let mut remaining_round_cards_by_stage = BTreeMap::new();
        for stage in 1..=6 {
            let remaining: Vec<RoundCard> = RoundCard::ALL
                .iter()
                .copied()
                .filter(|card| card.stage() == stage && !obs.public.revealed.contains(card))
                .collect();
            remaining_round_cards_by_stage.insert(stage, remaining);
        }

        Ok(Self {
            seat: obs.player_id,
            player_count,
            own_hand,
            own_discarded: obs.own_discarded.clone(),
            public_played_by_seat,
            hand_counts: obs.hand_counts.clone(),
            discard_counts: discard_counts.to_vec(),
            remaining_round_cards_by_stage,
            unknown_occupations,
            unknown_minors,
            draft_seen_cards: BTreeSet::new(),
            draft_passed_to_seat: BTreeMap::new(),
            draft_excluded_from_seat: BTreeMap::new(),
        })
    }

    /// Construct a belief state and fold in the viewer's draft history.
    pub fn from_observation_and_draft_history(
        obs: &Observation,
        history: &[DraftHistoryEvent],
    ) -> Result<Self, String> {
        let mut belief = Self::from_observation(obs)?;
        belief.record_draft_history(history);
        Ok(belief)
    }

    /// Incorporate privacy-preserving draft observation events into the belief
    /// state. Public/played cards and the observer's own hand and discards are
    /// automatically filtered out of opponent pass sets.
    pub fn record_draft_history(&mut self, history: &[DraftHistoryEvent]) {
        for event in history {
            match event {
                DraftHistoryEvent::SeenPacket { ids, .. } => {
                    for id in ids {
                        self.draft_seen_cards.insert(id.clone());
                    }
                }
                DraftHistoryEvent::OwnPick { id, .. } => {
                    self.draft_seen_cards.insert(id.clone());
                }
                DraftHistoryEvent::PassedPacket { ids, to_seat, .. } => {
                    for id in ids {
                        self.draft_seen_cards.insert(id.clone());
                        if *to_seat < self.player_count
                            && *to_seat != self.seat
                            && self.is_card_unknown(id)
                        {
                            self.draft_passed_to_seat
                                .entry(*to_seat)
                                .or_default()
                                .insert(id.clone());
                        }
                    }
                }
                DraftHistoryEvent::PublicReveal { id, .. } => {
                    for passed in self.draft_passed_to_seat.values_mut() {
                        passed.remove(id);
                    }
                }
            }
        }
    }

    /// Exclude `card_id` from the hidden hand of `seat`, not its discard pile.
    pub fn exclude_card_from_seat(&mut self, seat: usize, card_id: impl Into<String>) {
        if seat < self.player_count && seat != self.seat {
            let id = card_id.into();
            if let Some(passed) = self.draft_passed_to_seat.get_mut(&seat) {
                passed.remove(&id);
            }
            self.draft_excluded_from_seat
                .entry(seat)
                .or_default()
                .insert(id);
        }
    }

    /// Returns true if `card_id` is currently in the unknown card pool.
    pub fn is_card_unknown(&self, card_id: &str) -> bool {
        self.unknown_occupations
            .binary_search(&card_id.to_string())
            .is_ok()
            || self
                .unknown_minors
                .binary_search(&card_id.to_string())
                .is_ok()
    }

    /// Total number of unknown cards across occupations and minor improvements.
    pub fn total_unknown_cards(&self) -> usize {
        self.unknown_occupations.len() + self.unknown_minors.len()
    }

    /// Total number of unrevealed round cards remaining across stages 1..=6.
    pub fn remaining_round_cards_count(&self) -> usize {
        self.remaining_round_cards_by_stage
            .values()
            .map(Vec::len)
            .sum()
    }

    /// Check whether this belief state matches the given [`Observation`].
    pub fn is_consistent_with_observation(&self, obs: &Observation) -> bool {
        if self.seat != obs.player_id
            || self.player_count != obs.public.players.len()
            || obs.player_id >= self.player_count
            || obs.hand_counts.len() != self.player_count
            || obs.hand.len() != obs.hand_counts[obs.player_id]
            || self.hand_counts != obs.hand_counts
            || self.own_discarded != obs.own_discarded
        {
            return false;
        }
        let Some(observed_discards) = observed_discard_counts(obs) else {
            return false;
        };
        if normalize_discard_counts(&self.discard_counts, self.player_count)
            != Some(observed_discards)
        {
            return false;
        }
        let obs_hand: BTreeSet<String> = obs.hand.iter().cloned().collect();
        if self.own_hand != obs_hand {
            return false;
        }
        for (seat, player) in obs.public.players.iter().enumerate() {
            let played: BTreeSet<String> = player.played_cards.iter().cloned().collect();
            if self.public_played_by_seat.get(seat) != Some(&played) {
                return false;
            }
        }
        let expected_remaining = 14usize.saturating_sub(obs.public.revealed.len());
        self.remaining_round_cards_count() == expected_remaining
    }
}

/// A single sampled hidden world produced by [`DeterminizationSampler`].
#[derive(Clone, Debug)]
pub struct DeterminizedWorld {
    pub game: Game,
    pub sample_seed: u64,
    pub info_set_digest: String,
}

/// Observation-consistent sampler for hidden hands and unrevealed round cards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeterminizationSampler {
    /// When true, unknown cards recorded in `draft_passed_to_seat` are
    /// prioritized when sampling that opponent's hidden hand.
    pub prefer_draft_passed_cards: bool,
    /// When true, every sampled [`Game`] is verified against
    /// `Game::observation(obs.player_id)` before returning.
    pub verify_observation_consistency: bool,
}

impl Default for DeterminizationSampler {
    fn default() -> Self {
        Self {
            prefer_draft_passed_cards: true,
            verify_observation_consistency: true,
        }
    }
}

impl DeterminizationSampler {
    pub fn new() -> Self {
        Self::default()
    }

    /// Verify the same observation. Omitted and explicit all-seat zero discard
    /// counts are equivalent; every other field must match exactly.
    pub fn verify_consistency(obs: &Observation, sampled: &Game) -> Result<(), String> {
        let mut reconstructed = sampled.observation(obs.player_id)?;
        if reconstructed.discard_counts.is_empty()
            && !obs.discard_counts.is_empty()
            && observed_discard_counts(obs).is_some_and(<[usize]>::is_empty)
        {
            reconstructed.discard_counts.clone_from(&obs.discard_counts);
        }
        if reconstructed != *obs {
            return Err(format!(
                "sampled world observation mismatch for seat {}",
                obs.player_id
            ));
        }
        Ok(())
    }

    /// Sample one deterministic, observation-consistent hidden world from
    /// `obs` and `belief`.
    pub fn sample_world(
        &self,
        obs: &Observation,
        belief: &HiddenBeliefState,
        rng: &mut ChaCha8Rng,
    ) -> Result<DeterminizedWorld, String> {
        if !belief.is_consistent_with_observation(obs) {
            return Err("belief state is not consistent with observation".to_string());
        }

        let seed: u64 = rng.gen();
        let (set, cards) = self.sample_card_state(obs, belief, rng)?;

        let mut hidden_round_deck = Vec::with_capacity(belief.remaining_round_cards_count());
        for stage in 1..=6 {
            let mut stage_cards = belief
                .remaining_round_cards_by_stage
                .get(&stage)
                .cloned()
                .unwrap_or_default();
            stage_cards.shuffle(rng);
            hidden_round_deck.extend(stage_cards);
        }
        // Game::start_round pops the next round card from the end.
        hidden_round_deck.reverse();

        let round_seed = seed ^ 0x38DB_3BE3_DF45_3FAF;
        let action_seed = seed ^ 0x6A09_E667_F3BC_C909;
        let rng_streams = RngStreams {
            round: ChaCha8Rng::seed_from_u64(round_seed),
            ai: ChaCha8Rng::seed_from_u64(action_seed),
        };

        let card_set = Arc::new(IndexedCardSet::new(set));
        let delayed_well = obs.public.well_food_schedule.clone();
        let card_use_limits = obs
            .card_definitions
            .iter()
            .filter_map(|card| card.use_limit.map(|limit| (card.id.clone(), limit)))
            .collect();

        let config = Config {
            seed,
            additional_action_space_enabled: obs.public.additional_action_space_enabled,
            players: obs.public.players.len(),
        };

        let game = Game::search_from_parts(
            config,
            obs.public.clone(),
            hidden_round_deck,
            rng_streams,
            delayed_well,
            card_set,
            cards,
            None,
            default_event_budget(),
            card_use_limits,
            0,
        );

        validate_search_public(
            &game.public,
            game.config.players,
            game.config.additional_action_space_enabled,
            game.card_set.enabled(),
        )?;

        if self.verify_observation_consistency {
            Self::verify_consistency(obs, &game)?;
        }

        let info_set_digest = InformationSetKey::from_observation(obs).digest;
        Ok(DeterminizedWorld {
            game,
            sample_seed: seed,
            info_set_digest,
        })
    }

    /// Sample `count` independent observation-consistent hidden worlds.
    pub fn sample_worlds(
        &self,
        obs: &Observation,
        belief: &HiddenBeliefState,
        count: usize,
        rng: &mut ChaCha8Rng,
    ) -> Result<Vec<DeterminizedWorld>, String> {
        let mut worlds = Vec::with_capacity(count);
        for _ in 0..count {
            worlds.push(self.sample_world(obs, belief, rng)?);
        }
        Ok(worlds)
    }

    fn sample_card_state(
        &self,
        obs: &Observation,
        belief: &HiddenBeliefState,
        rng: &mut ChaCha8Rng,
    ) -> Result<(CardSet, CardState), String> {
        let players = obs.public.players.len();
        let set = CardSet {
            definitions: obs.card_definitions.clone(),
        };
        if !set.enabled() {
            if observation_has_hidden_cards(obs) {
                return Err("cardless state cannot have hands or discarded cards".into());
            }
            return Ok((
                set,
                CardState {
                    discarded: Default::default(),
                    hands: vec![Vec::new(); players],
                    undealt: Vec::new(),
                },
            ));
        }

        if obs.discard_counts.iter().any(|&count| count != 0) {
            let mut cards = self.sample_cards_with_discards(obs, belief, &set, rng)?;
            finish_sampled_cards(&mut cards, &set, obs)?;
            return Ok((set, cards));
        }

        // Keep the no-discard path, including RNG consumption, unchanged.
        let played_per_kind: Vec<_> = obs
            .public
            .players
            .iter()
            .map(|p| played_kind_counts(&set, &p.played_cards))
            .collect();

        let mut pool_occ = belief.unknown_occupations.clone();
        let mut pool_minor = belief.unknown_minors.clone();
        pool_occ.shuffle(rng);
        pool_minor.shuffle(rng);

        let mut hands = vec![Vec::new(); players];
        hands[obs.player_id] = obs.hand.clone();

        for (seat, hand) in hands.iter_mut().enumerate().take(players) {
            if seat == obs.player_id {
                continue;
            }
            let total_hand = obs.hand_counts[seat];
            let preferred = if self.prefer_draft_passed_cards {
                belief.draft_passed_to_seat.get(&seat)
            } else {
                None
            };
            let excluded = belief.draft_excluded_from_seat.get(&seat);
            let expected = played_per_kind[seat].map(|n| INITIAL_HAND_PER_KIND.saturating_sub(n));
            let stock = [pool_occ.len(), pool_minor.len()];
            let (target_occ, target_minor) = if total_hand < expected[0] + expected[1] {
                let eligible_count = |pool: &[String]| {
                    pool.iter()
                        .filter(|id| excluded.is_none_or(|excluded| !excluded.contains(*id)))
                        .count()
                };
                let eligible = [eligible_count(&pool_occ), eligible_count(&pool_minor)];
                let later: Vec<_> = ((seat + 1)..players)
                    .filter(|&later| later != obs.player_id)
                    .map(|later| {
                        (
                            played_per_kind[later].map(|n| INITIAL_HAND_PER_KIND.saturating_sub(n)),
                            obs.hand_counts[later],
                        )
                    })
                    .collect();
                short_hand_kind_counts(total_hand, expected, stock, eligible, &later)
                    .ok_or_else(|| format!("no feasible kind mix for seat {seat}'s shorter hand"))?
            } else {
                unshortened_hand_kind_counts(total_hand, expected, stock)
                    .ok_or_else(|| format!("insufficient unknown pool capacity for seat {seat}"))?
            };

            let occ_cards = draw_constrained_cards(&mut pool_occ, target_occ, preferred, excluded)?;
            let minor_cards =
                draw_constrained_cards(&mut pool_minor, target_minor, preferred, excluded)?;
            hand.extend(occ_cards);
            hand.extend(minor_cards);
        }

        let mut undealt = Vec::with_capacity(pool_occ.len() + pool_minor.len());
        undealt.extend(pool_occ);
        undealt.extend(pool_minor);

        for (seat, hand) in hands.iter().enumerate().take(players) {
            if hand.len() != obs.hand_counts[seat] {
                return Err(format!(
                    "sampled hand size {} for seat {} does not match hand_counts {}",
                    hand.len(),
                    seat,
                    obs.hand_counts[seat]
                ));
            }
        }

        let mut cards = CardState {
            hands,
            undealt,
            ..CardState::default()
        };
        finish_sampled_cards(&mut cards, &set, obs)?;
        Ok((set, cards))
    }

    fn sample_cards_with_discards(
        &self,
        obs: &Observation,
        belief: &HiddenBeliefState,
        set: &CardSet,
        rng: &mut ChaCha8Rng,
    ) -> Result<CardState, String> {
        let mut candidates: Vec<_> = belief
            .unknown_occupations
            .iter()
            .map(|id| (id, true))
            .chain(belief.unknown_minors.iter().map(|id| (id, false)))
            .collect();
        candidates.shuffle(rng);
        // The caller may supply a belief independently. Check both counts and
        // aggregate capacity before building slots, including with verification off.
        let hidden_slots =
            obs.public
                .players
                .iter()
                .enumerate()
                .try_fold(0usize, |total, (seat, _)| {
                    if seat == obs.player_id {
                        return Some(total);
                    }
                    total
                        .checked_add(obs.hand_counts[seat])?
                        .checked_add(obs.discard_counts[seat])
                });
        let hidden_slots = hidden_slots
            .filter(|&total| total <= candidates.len())
            .ok_or("insufficient unknown cards for observed hands and discards")?;

        let mut cards = CardState {
            hands: vec![Vec::new(); obs.public.players.len()],
            ..CardState::default()
        };
        cards.hands[obs.player_id] = obs.hand.clone();
        if !obs.own_discarded.is_empty() {
            cards
                .discarded
                .insert(obs.player_id, obs.own_discarded.clone());
        }

        // Card type and remembered passes rank candidates, but only public
        // totals and existing hand exclusions constrain the hidden slots. No
        // opponent IDs are read. Allocate hands and discards together: choosing
        // separately could consume the only legal card for another seat.
        let mut slots = Vec::with_capacity(hidden_slots);
        let mut choices = Vec::new();
        for (seat, public) in obs.public.players.iter().enumerate() {
            if seat == obs.player_id {
                continue;
            }
            let hand = obs.hand_counts[seat];
            let discarded = obs.discard_counts[seat];
            let total = hand + discarded; // The checked aggregate above bounds this sum.
            let [played_occ, played_minor] = played_kind_counts(set, &public.played_cards);
            let expected_occ = INITIAL_HAND_PER_KIND.saturating_sub(played_occ);
            let expected_minor = INITIAL_HAND_PER_KIND.saturating_sub(played_minor);
            let wanted_occ = total
                .saturating_mul(expected_occ)
                .checked_div(expected_occ + expected_minor)
                .unwrap_or(total / 2);
            let preferred = belief
                .draft_passed_to_seat
                .get(&seat)
                .filter(|_| self.prefer_draft_passed_cards);
            let excluded = belief.draft_excluded_from_seat.get(&seat);
            let eligible_hand: Vec<_> = candidates
                .iter()
                .enumerate()
                .filter(|(_, (id, _))| excluded.is_none_or(|excluded| !excluded.contains(*id)))
                .map(|(index, _)| index)
                .collect();
            if eligible_hand.len() < hand {
                return Err(format!(
                    "insufficient eligible hidden hand cards for seat {seat}"
                ));
            }
            for index in 0..total {
                let is_discard = index >= hand;
                // Spread the preferred kind across both zones, not just the
                // first slots. The actual kinds of hidden discards are unknown.
                let prefer_occ = ((index + 1) * wanted_occ / total) != (index * wanted_occ / total);
                let group = (seat, is_discard, prefer_occ);
                let options =
                    if let Some(existing) = choices.iter().position(|(key, _)| *key == group) {
                        existing
                    } else {
                        // A card known not to be in hand can still have been
                        // discarded. This is the existing hand-only exclusion.
                        let mut ranked = if is_discard {
                            (0..candidates.len()).collect()
                        } else {
                            eligible_hand.clone()
                        };
                        ranked.sort_by_key(|&id| {
                            let (card, occ) = candidates[id];
                            let was_passed = preferred.is_some_and(|ids| ids.contains(card));
                            let pass_rank = if is_discard { was_passed } else { !was_passed };
                            (pass_rank, occ != prefer_occ)
                        });
                        choices.push((group, ranked));
                        choices.len() - 1
                    };
                slots.push(HiddenSlot {
                    seat,
                    is_discard,
                    options,
                });
            }
        }

        let mut owner = vec![None; candidates.len()];
        let mut visiting = vec![false; candidates.len()];
        for slot in 0..slots.len() {
            visiting.fill(false);
            if !assign_hidden_slot(slot, &slots, &choices, &mut owner, &mut visiting) {
                return Err("no card allocation satisfies the observed hands and discards".into());
            }
        }
        let mut selected = vec![None; hidden_slots];
        for (index, who) in owner.into_iter().enumerate() {
            if let Some(slot) = who {
                selected[slot] = Some(index);
            } else {
                cards.undealt.push(candidates[index].0.clone());
            }
        }
        for (index, slot) in slots.into_iter().enumerate() {
            let assigned = selected[index].ok_or("matched allocation is missing a slot")?;
            let id = candidates[assigned].0.clone();
            if slot.is_discard {
                cards.discarded.entry(slot.seat).or_default().push(id);
            } else {
                cards.hands[slot.seat].push(id);
            }
        }
        Ok(cards)
    }
}

struct HiddenSlot {
    seat: usize,
    is_discard: bool,
    options: usize,
}

type HiddenSlotChoices = ((usize, bool, bool), Vec<usize>);

/// Augment a partial one-card-per-slot assignment. Reassigning earlier slots
/// as needed finds an allocation whenever the eligible cards can supply one.
fn assign_hidden_slot(
    slot: usize,
    slots: &[HiddenSlot],
    choices: &[HiddenSlotChoices],
    owner: &mut [Option<usize>],
    visiting: &mut [bool],
) -> bool {
    let preferred = &choices[slots[slot].options].1;
    if let Some(&card) = preferred
        .iter()
        .find(|&&card| !visiting[card] && owner[card].is_none())
    {
        owner[card] = Some(slot);
        return true;
    }
    for &card in preferred {
        if visiting[card] {
            continue;
        }
        visiting[card] = true;
        if let Some(previous) = owner[card] {
            if assign_hidden_slot(previous, slots, choices, owner, visiting) {
                owner[card] = Some(slot);
                return true;
            }
        }
    }
    false
}

fn draw_constrained_cards(
    pool: &mut Vec<String>,
    count: usize,
    preferred: Option<&BTreeSet<String>>,
    excluded: Option<&BTreeSet<String>>,
) -> Result<Vec<String>, String> {
    if count == 0 {
        return Ok(Vec::new());
    }
    let mut drawn = Vec::with_capacity(count);
    let mut remaining = Vec::with_capacity(pool.len());

    // Pass 1: draw preferred non-excluded cards first.
    if let Some(pref) = preferred {
        for card in pool.drain(..) {
            let is_excluded = excluded.is_some_and(|ex| ex.contains(&card));
            if drawn.len() < count && !is_excluded && pref.contains(&card) {
                drawn.push(card);
            } else {
                remaining.push(card);
            }
        }
        *pool = remaining;
        remaining = Vec::with_capacity(pool.len());
    }

    // Pass 2: fill remaining slots from non-excluded cards.
    for card in pool.drain(..) {
        let is_excluded = excluded.is_some_and(|ex| ex.contains(&card));
        if drawn.len() < count && !is_excluded {
            drawn.push(card);
        } else {
            remaining.push(card);
        }
    }
    *pool = remaining;

    if drawn.len() < count {
        return Err(format!(
            "unable to satisfy belief constraints: needed {count} cards, drew {}",
            drawn.len()
        ));
    }
    Ok(drawn)
}

/// Configuration for multi-determinization Information-Set PUCT search.
#[derive(Clone, Copy, Debug)]
pub struct IsPuctConfig {
    /// Number of observation-consistent determinizations (`K`) to sample.
    pub determinizations: usize,
    /// Number of PUCT simulations to run per sampled determinization.
    pub simulations_per_determinization: usize,
    /// Maximum ply depth of the information-set tree.
    pub tree_depth: usize,
    /// Exploration constant in availability-masked PUCT:
    /// `Q + c_puct * P * sqrt(avail + 1) / (1 + visits)`.
    pub c_puct: f64,
    /// Softmax temperature applied to evaluation priors.
    pub prior_temperature: f64,
    /// Softmax temperature converting leaf heuristic evaluations to credit.
    pub value_temperature: f64,
    /// Leaf evaluation strategy (heuristic or terminal rollout).
    pub leaf_mode: LeafMode,
    /// If > 0, restrict root search to the top-prior `root_candidate_limit` moves.
    pub root_candidate_limit: usize,
    /// Optional weight of root prior in final action selection.
    pub final_prior_weight: f64,
    /// Whether determinization prioritizes draft-passed opponent cards.
    pub prefer_draft_passed_cards: bool,
}

impl Default for IsPuctConfig {
    fn default() -> Self {
        Self {
            determinizations: 4,
            simulations_per_determinization: 8,
            tree_depth: 2,
            c_puct: 1.5,
            prior_temperature: 6.0,
            value_temperature: 8.0,
            leaf_mode: LeafMode::Heuristic,
            root_candidate_limit: 0,
            final_prior_weight: 0.0,
            prefer_draft_passed_cards: true,
        }
    }
}

/// Aggregated root statistics for one legal action across determinizations.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct IsPuctActionStats {
    pub space: Space,
    pub visits: u32,
    pub availability: u32,
    pub mean_value: f64,
    pub prior: f64,
    pub visit_share: f64,
}

/// Diagnostic summary returned alongside [`IsPuctResult`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IsPuctDiagnostics {
    pub determinizations_requested: usize,
    pub determinizations_sampled: usize,
    pub simulations_completed: usize,
    pub timed_out: bool,
    pub used_fallback: bool,
    pub elapsed_ms: u64,
    pub info_set_digest: String,
}

/// Result of a multi-determinization Information-Set PUCT search.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct IsPuctResult {
    pub best_action: Space,
    pub action_stats: Vec<IsPuctActionStats>,
    pub diagnostics: IsPuctDiagnostics,
}

#[derive(Clone, Debug)]
struct IsNode {
    visits: u32,
    availability: u32,
    values: Vec<f64>,
    prior: f64,
    children: BTreeMap<Space, usize>,
}

impl IsNode {
    fn new(players: usize, prior: f64) -> Self {
        Self {
            visits: 0,
            availability: 0,
            values: vec![0.0; players],
            prior,
            children: BTreeMap::new(),
        }
    }
}

/// Multi-determinization Information-Set PUCT search engine.
#[derive(Clone, Copy, Debug, Default)]
pub struct IsPuctSearch {
    pub config: IsPuctConfig,
}

impl IsPuctSearch {
    pub fn new(config: IsPuctConfig) -> Self {
        Self { config }
    }

    /// Run IS-PUCT using an explicit [`HiddenBeliefState`].
    pub fn search(
        &self,
        obs: &Observation,
        legal: &[Space],
        belief: &HiddenBeliefState,
        rng: &mut ChaCha8Rng,
        deadline: Option<Instant>,
    ) -> Option<IsPuctResult> {
        let started = Instant::now();
        let info_set_digest = InformationSetKey::from_observation(obs).digest;
        if legal.is_empty() {
            return None;
        }
        if legal.len() == 1
            || self.config.determinizations == 0
            || self.config.simulations_per_determinization == 0
        {
            let best_action = legal[0];
            let action_stats = legal
                .iter()
                .map(|&space| IsPuctActionStats {
                    space,
                    visits: 0,
                    availability: 0,
                    mean_value: 0.0,
                    prior: if space == best_action { 1.0 } else { 0.0 },
                    visit_share: 0.0,
                })
                .collect();
            return Some(IsPuctResult {
                best_action,
                action_stats,
                diagnostics: IsPuctDiagnostics {
                    determinizations_requested: self.config.determinizations,
                    determinizations_sampled: 0,
                    simulations_completed: 0,
                    timed_out: false,
                    used_fallback: false,
                    elapsed_ms: started.elapsed().as_millis().min(u128::from(u64::MAX)) as u64,
                    info_set_digest,
                },
            });
        }

        if let Some(limit) = deadline {
            if Instant::now() >= limit {
                let space = fallback_space(obs, legal, rng)?;
                return Some(IsPuctResult {
                    best_action: space,
                    action_stats: Vec::new(),
                    diagnostics: IsPuctDiagnostics {
                        determinizations_requested: self.config.determinizations,
                        determinizations_sampled: 0,
                        simulations_completed: 0,
                        timed_out: true,
                        used_fallback: true,
                        elapsed_ms: started.elapsed().as_millis().min(u128::from(u64::MAX)) as u64,
                        info_set_digest,
                    },
                });
            }
        }

        let players = obs.public.players.len();
        let details = SimpleDetails;
        let root_priors = action_priors(obs, legal, self.config.prior_temperature);
        let mut root_moves: Vec<Space> = legal.to_vec();
        if self.config.root_candidate_limit > 0
            && self.config.root_candidate_limit < root_moves.len()
        {
            let mut ranked: Vec<(Space, f64)> = root_moves
                .iter()
                .copied()
                .zip(root_priors.iter().copied())
                .collect();
            ranked.sort_by(|(space_a, prior_a), (space_b, prior_b)| {
                prior_b
                    .total_cmp(prior_a)
                    .then_with(|| space_a.cmp(space_b))
            });
            ranked.truncate(self.config.root_candidate_limit);
            root_moves = ranked.into_iter().map(|(space, _)| space).collect();
        }

        let mut nodes = vec![IsNode::new(players, 1.0)];
        let sampler = DeterminizationSampler {
            prefer_draft_passed_cards: self.config.prefer_draft_passed_cards,
            verify_observation_consistency: true,
        };

        let mut determinizations_sampled = 0usize;
        let mut simulations_completed = 0usize;
        let mut timed_out = false;

        'outer: for _ in 0..self.config.determinizations {
            if let Some(limit) = deadline {
                if Instant::now() >= limit {
                    timed_out = true;
                    break;
                }
            }
            let Ok(world) = sampler.sample_world(obs, belief, rng) else {
                continue;
            };
            determinizations_sampled += 1;

            for _ in 0..self.config.simulations_per_determinization {
                if let Some(limit) = deadline {
                    if Instant::now() >= limit {
                        timed_out = true;
                        break 'outer;
                    }
                }
                let mut game = world.game.clone();
                let mut path = vec![0usize];
                let mut node_id = 0usize;
                let mut valid = true;

                for _ in 0..self.config.tree_depth {
                    if let Some(limit) = deadline {
                        if Instant::now() >= limit {
                            timed_out = true;
                            valid = false;
                            break;
                        }
                    }
                    if game.public.finished {
                        break;
                    }
                    let actor = game.public.active_player;
                    let moves = if node_id == 0 {
                        root_moves.clone()
                    } else {
                        game.legal_spaces()
                    };
                    if moves.is_empty() {
                        valid = false;
                        break;
                    }

                    let needs_expand = moves
                        .iter()
                        .any(|space| !nodes[node_id].children.contains_key(space));
                    let actor_obs = match game.observation(actor) {
                        Ok(o) => o,
                        Err(_) => {
                            valid = false;
                            break;
                        }
                    };
                    if needs_expand {
                        let priors =
                            action_priors(&actor_obs, &moves, self.config.prior_temperature);
                        expand_missing(&mut nodes, node_id, &moves, &priors, players);
                    }

                    for space in &moves {
                        if let Some(&child_id) = nodes[node_id].children.get(space) {
                            nodes[child_id].availability += 1;
                        }
                    }

                    let Some(choice) =
                        select_is_puct_child(&nodes, node_id, &moves, actor, self.config.c_puct)
                    else {
                        valid = false;
                        break;
                    };

                    let Some(action) = details.produce(&actor_obs, choice) else {
                        valid = false;
                        break;
                    };
                    if game.apply(action).is_err() {
                        valid = false;
                        break;
                    }

                    let Some(&child_id) = nodes[node_id].children.get(&choice) else {
                        valid = false;
                        break;
                    };
                    path.push(child_id);
                    node_id = child_id;
                    if nodes[node_id].visits == 0 {
                        break;
                    }
                }

                if timed_out {
                    break 'outer;
                }
                if !valid {
                    continue;
                }

                let credit = match self.config.leaf_mode {
                    LeafMode::Heuristic => heuristic_credit(&game, self.config.value_temperature),
                    LeafMode::Terminal => match rollout(&mut game, rng, deadline) {
                        Ok(true) => match terminal_credit(&game) {
                            Ok(credit) => credit,
                            Err(_) => continue,
                        },
                        Ok(false) => {
                            timed_out = true;
                            break 'outer;
                        }
                        Err(_) => continue,
                    },
                };
                if credit.len() != players {
                    continue;
                }
                simulations_completed += 1;
                for &idx in &path {
                    let node = &mut nodes[idx];
                    node.visits += 1;
                    for (seat, value) in credit.iter().enumerate() {
                        node.values[seat] += value;
                    }
                }
            }
        }

        let total_root_visits: u32 = root_moves
            .iter()
            .filter_map(|space| nodes[0].children.get(space).map(|&id| nodes[id].visits))
            .sum();

        let mut action_stats: Vec<IsPuctActionStats> = root_moves
            .iter()
            .filter_map(|&space| {
                let &child_id = nodes[0].children.get(&space)?;
                let stats = &nodes[child_id];
                let mean_value = if stats.visits == 0 {
                    0.0
                } else {
                    stats.values[obs.player_id] / f64::from(stats.visits)
                };
                let visit_share = if total_root_visits == 0 {
                    0.0
                } else {
                    f64::from(stats.visits) / f64::from(total_root_visits)
                };
                Some(IsPuctActionStats {
                    space,
                    visits: stats.visits,
                    availability: stats.availability,
                    mean_value,
                    prior: stats.prior,
                    visit_share,
                })
            })
            .collect();

        action_stats.sort_by(|a, b| {
            b.visits
                .cmp(&a.visits)
                .then_with(|| b.mean_value.total_cmp(&a.mean_value))
                .then_with(|| a.space.cmp(&b.space))
        });

        let chosen = action_stats
            .iter()
            .filter(|entry| entry.visits > 0)
            .max_by(|a, b| {
                let score_a = a.mean_value + self.config.final_prior_weight * a.prior;
                let score_b = b.mean_value + self.config.final_prior_weight * b.prior;
                score_a
                    .total_cmp(&score_b)
                    .then_with(|| a.visits.cmp(&b.visits))
                    .then_with(|| b.space.cmp(&a.space))
            })
            .map(|entry| entry.space);

        let used_fallback = chosen.is_none();
        let best_action = chosen.or_else(|| fallback_space(obs, legal, rng))?;

        Some(IsPuctResult {
            best_action,
            action_stats,
            diagnostics: IsPuctDiagnostics {
                determinizations_requested: self.config.determinizations,
                determinizations_sampled,
                simulations_completed,
                timed_out,
                used_fallback,
                elapsed_ms: started.elapsed().as_millis().min(u128::from(u64::MAX)) as u64,
                info_set_digest,
            },
        })
    }

    /// Convenience wrapper that builds [`HiddenBeliefState`] directly from
    /// `obs` and `draft_history` before running IS-PUCT.
    pub fn search_from_observation(
        &self,
        obs: &Observation,
        legal: &[Space],
        draft_history: &[DraftHistoryEvent],
        rng: &mut ChaCha8Rng,
        deadline: Option<Instant>,
    ) -> Option<IsPuctResult> {
        let belief =
            HiddenBeliefState::from_observation_and_draft_history(obs, draft_history).ok()?;
        self.search(obs, legal, &belief, rng, deadline)
    }
}

impl SpacePolicy for IsPuctSearch {
    fn select(&self, obs: &Observation, legal: &[Space], rng: &mut ChaCha8Rng) -> Option<Space> {
        self.search_from_observation(obs, legal, &[], rng, None)
            .map(|result| result.best_action)
            .or_else(|| fallback_space(obs, legal, rng))
    }

    fn select_with_deadline(
        &self,
        obs: &Observation,
        legal: &[Space],
        rng: &mut ChaCha8Rng,
        deadline: Option<Instant>,
    ) -> Option<Space> {
        self.search_from_observation(obs, legal, &[], rng, deadline)
            .map(|result| result.best_action)
            .or_else(|| fallback_space(obs, legal, rng))
    }
}

fn expand_missing(
    nodes: &mut Vec<IsNode>,
    node_id: usize,
    moves: &[Space],
    priors: &[f64],
    players: usize,
) {
    for (index, space) in moves.iter().enumerate() {
        if nodes[node_id].children.contains_key(space) {
            continue;
        }
        let child_id = nodes.len();
        nodes.push(IsNode::new(
            players,
            priors.get(index).copied().unwrap_or(0.0),
        ));
        nodes[node_id].children.insert(*space, child_id);
    }
}

fn select_is_puct_child(
    nodes: &[IsNode],
    node_id: usize,
    moves: &[Space],
    actor: usize,
    c_puct: f64,
) -> Option<Space> {
    let parent = &nodes[node_id];
    moves
        .iter()
        .filter_map(|space| {
            let child_id = parent.children.get(space)?;
            let stats = &nodes[*child_id];
            let visits = f64::from(stats.visits);
            let avail = f64::from(stats.availability.max(1));
            let mean_value = if stats.visits == 0 {
                0.0
            } else {
                stats.values[actor] / visits
            };
            let exploration = c_puct * stats.prior * (avail + 1.0).sqrt() / (1.0 + visits);
            Some((*space, mean_value + exploration))
        })
        .max_by(|(space_a, score_a), (space_b, score_b)| {
            score_a
                .total_cmp(score_b)
                .then_with(|| space_b.cmp(space_a))
        })
        .map(|(space, _)| space)
}

fn softmax_prior(values: &[Option<f64>], temperature: f64) -> Vec<f64> {
    if values.is_empty() {
        return Vec::new();
    }
    let temperature = temperature.max(1e-6);
    let max = values
        .iter()
        .filter_map(|value| *value)
        .fold(f64::NEG_INFINITY, f64::max);
    let weights: Vec<f64> = values
        .iter()
        .map(|value| match value {
            Some(score) if score.is_finite() && max.is_finite() => {
                ((score - max) / temperature).exp()
            }
            _ => 0.0,
        })
        .collect();
    let sum: f64 = weights.iter().sum();
    if !sum.is_finite() || sum <= 0.0 {
        return vec![1.0 / weights.len() as f64; weights.len()];
    }
    weights.iter().map(|weight| weight / sum).collect()
}

fn tactical_value(obs: &Observation, space: Space) -> Option<f64> {
    let delta = action_value_with_details(obs, space, &SimpleDetails)?;
    Some(2.0 * delta + 0.5 * f64::from(weight(obs, space)))
}

fn action_priors(obs: &Observation, moves: &[Space], temperature: f64) -> Vec<f64> {
    let values: Vec<Option<f64>> = moves
        .iter()
        .map(|space| tactical_value(obs, *space))
        .collect();
    softmax_prior(&values, temperature)
}

fn heuristic_credit(game: &Game, temperature: f64) -> Vec<f64> {
    let players = game.public.players.len();
    let temperature = temperature.max(1e-6);
    let evaluations: Vec<f64> = game
        .public
        .players
        .iter()
        .map(|player| evaluate_player(player, game.public.round).total())
        .collect();
    let max = evaluations
        .iter()
        .copied()
        .fold(f64::NEG_INFINITY, f64::max);
    let weights: Vec<f64> = evaluations
        .iter()
        .map(|score| ((score - max) / temperature).exp())
        .collect();
    let sum: f64 = weights.iter().sum();
    if !sum.is_finite() || sum <= 0.0 {
        return vec![1.0 / players as f64; players];
    }
    weights.iter().map(|weight| weight / sum).collect()
}

fn terminal_credit(game: &Game) -> Result<Vec<f64>, crate::score::ScoringInputError> {
    let ranks = standings_for_game(game)?;
    let top_count = ranks.rank.iter().filter(|&&rank| rank == 1).count() as f64;
    Ok(ranks
        .rank
        .iter()
        .map(|&rank| if rank == 1 { 1.0 / top_count } else { 0.0 })
        .collect())
}

fn fallback_space(obs: &Observation, legal: &[Space], rng: &mut ChaCha8Rng) -> Option<Space> {
    let details = SimpleDetails;
    WeightedEvaluationPolicy {
        prior_weight: 0.5,
        state_weight: 2.0,
    }
    .select_with_details(obs, legal, rng, &details)
    .filter(|space| legal.contains(space))
    .or_else(|| legal.first().copied())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::verified_basic_card_set;

    fn carded_two_player_game(seed: u64) -> Game {
        Game::with_cards(
            Config {
                seed,
                players: 2,
                ..Config::default()
            },
            verified_basic_card_set(2).expect("verified basic card set"),
        )
        .expect("carded 2p game")
    }

    #[test]
    fn terminal_credit_rejects_misaligned_seats() {
        let mut game = carded_two_player_game(42);
        game.public.players[0].id = 1;
        assert!(terminal_credit(&game).is_err());
    }

    #[test]
    fn information_set_key_is_canonical_and_sensitive_to_draft_history() {
        let game = carded_two_player_game(42);
        let seat = game.public.active_player;
        let obs = game.observation(seat).expect("observation");

        let key_a = InformationSetKey::from_observation(&obs);
        let key_b = InformationSetKey::from_observation(&obs);
        assert_eq!(key_a, key_b);
        assert_eq!(key_a.seat, seat);
        assert_eq!(key_a.hand_counts, obs.hand_counts);

        let draft_event = DraftHistoryEvent::OwnPick {
            round: 1,
            kind: crate::draft::CardKind::Occupation,
            id: obs.hand[0].clone(),
        };
        let key_with_draft =
            InformationSetKey::from_observation_and_draft_history(&obs, &[draft_event]);
        assert_ne!(key_a.digest, key_with_draft.digest);
    }

    #[test]
    fn determinization_sampler_is_deterministic_and_observation_consistent() {
        let game = carded_two_player_game(99);
        let seat = game.public.active_player;
        let obs = game.observation(seat).expect("observation");
        let belief = HiddenBeliefState::from_observation(&obs).expect("belief");
        let sampler = DeterminizationSampler::new();

        let mut rng_a = ChaCha8Rng::seed_from_u64(0x1234_5678);
        let mut rng_b = ChaCha8Rng::seed_from_u64(0x1234_5678);
        let worlds_a = sampler
            .sample_worlds(&obs, &belief, 3, &mut rng_a)
            .expect("sample worlds a");
        let worlds_b = sampler
            .sample_worlds(&obs, &belief, 3, &mut rng_b)
            .expect("sample worlds b");

        assert_eq!(worlds_a.len(), 3);
        for (a, b) in worlds_a.iter().zip(worlds_b.iter()) {
            assert_eq!(a.sample_seed, b.sample_seed);
            assert_eq!(a.game.cards, b.game.cards);
            assert_eq!(a.game.hidden_round_deck, b.game.hidden_round_deck);
            assert_eq!(
                a.game.hidden_round_deck.len(),
                14 - obs.public.revealed.len()
            );
            DeterminizationSampler::verify_consistency(&obs, &a.game)
                .expect("observation consistency");
            let opponent = 1 - seat;
            for card in &a.game.cards.hands[opponent] {
                assert!(
                    !belief.own_hand.contains(card),
                    "opponent hand must never contain observer card {card}"
                );
            }
        }
    }

    #[test]
    fn determinization_keeps_multitype_out_of_hands_and_discards() {
        let mut base_obs = carded_two_player_game(99).observation(0).unwrap();
        base_obs
            .card_definitions
            .push(crate::cards::card_definition("D025").unwrap());
        let sampler = DeterminizationSampler::new();
        let mut rng = ChaCha8Rng::seed_from_u64(42);
        for with_discard in [false, true] {
            let mut obs = base_obs.clone();
            if with_discard {
                obs.hand_counts[1] -= 1;
                obs.discard_counts = vec![0, 1];
                obs.public.players[1].has_discarded_from_hand = true;
            }
            let mut belief = HiddenBeliefState::from_observation(&obs).unwrap();
            assert!(!belief.is_card_unknown("D025"));
            let world = sampler.sample_world(&obs, &belief, &mut rng).unwrap();
            assert_eq!(world.game.cards.undealt.last().unwrap(), "D025");

            // Publicly played MultiType stays out of undealt and must not consume a minor slot.
            let mut played_obs = obs.clone();
            played_obs.public.players[1]
                .played_cards
                .push("D025".into());
            let played_belief = HiddenBeliefState::from_observation(&played_obs).unwrap();
            let played_world = sampler
                .sample_world(&played_obs, &played_belief, &mut rng)
                .unwrap();
            assert!(!played_world
                .game
                .cards
                .undealt
                .iter()
                .any(|id| id == "D025"));
            assert!(
                DeterminizationSampler::verify_consistency(&played_obs, &played_world.game).is_ok()
            );

            // Even a caller-supplied pool cannot assign an unsupported role.
            belief.unknown_minors.push("D025".into());
            assert!(sampler.sample_world(&obs, &belief, &mut rng).is_err());

            // MultiType in observer hand fails closed on both discard and no-discard paths.
            let mut hand_obs = obs.clone();
            hand_obs.hand[0] = "D025".into();
            let hand_belief = HiddenBeliefState::from_observation(&hand_obs).unwrap();
            assert!(sampler
                .sample_world(&hand_obs, &hand_belief, &mut rng)
                .is_err());
        }

        // MultiType in observer's own discard pile also fails closed.
        let mut own_discard_obs = base_obs;
        own_discard_obs.own_discarded = vec!["D025".into()];
        own_discard_obs.discard_counts = vec![1, 0];
        own_discard_obs.public.players[0].has_discarded_from_hand = true;
        let own_discard_belief = HiddenBeliefState::from_observation(&own_discard_obs).unwrap();
        assert!(sampler
            .sample_world(&own_discard_obs, &own_discard_belief, &mut rng)
            .is_err());
    }

    #[test]
    fn determinization_sampler_respects_draft_passed_and_excluded_constraints() {
        let game = carded_two_player_game(123);
        let seat = game.public.active_player;
        let opponent = 1 - seat;
        let obs = game.observation(seat).expect("observation");

        let mut belief = HiddenBeliefState::from_observation(&obs).expect("belief");
        assert!(belief.unknown_occupations.len() >= 2);
        let passed_occ = belief.unknown_occupations[0].clone();
        let excluded_occ = belief.unknown_occupations[1].clone();

        belief.record_draft_history(&[DraftHistoryEvent::PassedPacket {
            round: 1,
            kind: crate::draft::CardKind::Occupation,
            ids: vec![passed_occ.clone()],
            to_seat: opponent,
        }]);
        belief.exclude_card_from_seat(opponent, excluded_occ.clone());

        let sampler = DeterminizationSampler::new();
        let mut rng = ChaCha8Rng::seed_from_u64(777);
        for _ in 0..4 {
            let world = sampler
                .sample_world(&obs, &belief, &mut rng)
                .expect("constrained sample");
            let opp_hand = &world.game.cards.hands[opponent];
            assert!(
                opp_hand.contains(&passed_occ),
                "passed card {passed_occ} should be prioritized for opponent {opponent}"
            );
            assert!(
                !opp_hand.contains(&excluded_occ),
                "excluded card {excluded_occ} must not be assigned to opponent {opponent}"
            );
            DeterminizationSampler::verify_consistency(&obs, &world.game)
                .expect("observation consistency");
        }
    }

    #[test]
    fn is_puct_search_is_deterministic_and_aggregates_root_stats() {
        let game = carded_two_player_game(314);
        let seat = game.public.active_player;
        let obs = game.observation(seat).expect("observation");
        let legal = game.legal_spaces();
        let belief = HiddenBeliefState::from_observation(&obs).expect("belief");

        let search = IsPuctSearch::new(IsPuctConfig {
            determinizations: 3,
            simulations_per_determinization: 4,
            tree_depth: 2,
            leaf_mode: LeafMode::Heuristic,
            ..IsPuctConfig::default()
        });

        let mut rng_a = ChaCha8Rng::seed_from_u64(2026);
        let mut rng_b = ChaCha8Rng::seed_from_u64(2026);
        let res_a = search
            .search(&obs, &legal, &belief, &mut rng_a, None)
            .expect("is-puct result a");
        let res_b = search
            .search(&obs, &legal, &belief, &mut rng_b, None)
            .expect("is-puct result b");

        assert_eq!(res_a.best_action, res_b.best_action);
        assert_eq!(res_a.action_stats, res_b.action_stats);
        assert!(legal.contains(&res_a.best_action));
        assert_eq!(res_a.diagnostics.determinizations_sampled, 3);
        assert_eq!(res_a.diagnostics.simulations_completed, 12);
        assert!(!res_a.diagnostics.used_fallback);

        let share_sum: f64 = res_a.action_stats.iter().map(|s| s.visit_share).sum();
        assert!((share_sum - 1.0).abs() < 1e-6);
    }

    #[test]
    fn is_puct_search_respects_expired_deadline_with_legal_fallback() {
        let game = carded_two_player_game(55);
        let seat = game.public.active_player;
        let obs = game.observation(seat).expect("observation");
        let legal = game.legal_spaces();

        let search = IsPuctSearch::new(IsPuctConfig {
            determinizations: 2,
            simulations_per_determinization: 4,
            ..IsPuctConfig::default()
        });
        let mut rng = ChaCha8Rng::seed_from_u64(99);
        let res = search
            .search_from_observation(&obs, &legal, &[], &mut rng, Some(Instant::now()))
            .expect("fallback result");

        assert!(legal.contains(&res.best_action));
        assert!(res.diagnostics.timed_out);
        assert!(res.diagnostics.used_fallback);
    }

    #[test]
    fn is_puct_search_handles_cardless_game_via_space_policy() {
        let game = Game::new(Config {
            seed: 7,
            players: 2,
            ..Config::default()
        });
        let seat = game.public.active_player;
        let obs = game.observation(seat).expect("observation");
        let legal = game.legal_spaces();

        let policy = IsPuctSearch::new(IsPuctConfig {
            determinizations: 2,
            simulations_per_determinization: 4,
            tree_depth: 2,
            leaf_mode: LeafMode::Heuristic,
            ..IsPuctConfig::default()
        });
        let mut rng = ChaCha8Rng::seed_from_u64(11);
        let chosen = policy.select(&obs, &legal, &mut rng).expect("legal move");
        assert!(legal.contains(&chosen));
    }
}

//! M3: information-safe, re-determinized Monte Carlo tree search.
//! A fresh hidden round order is sampled from the public revealed cards for
//! each simulation. No Game reference (or hidden RNG) enters SpacePolicy.
use crate::cards::{CardKind, CardSet, CardState};
use crate::evaluation::{DetailAwareEvaluationPolicy, WeightedEvaluationPolicy};
use crate::model::{
    default_event_budget, validate_search_public, Config, Game, Observation, RngStreams, RoundCard,
    Space,
};
use crate::policy::{CardChoiceDetails, GreedyPolicy, SpacePolicy};
#[cfg(test)]
use crate::registry::EventKind;
use crate::score::standings_for_game;
use rand::{seq::SliceRandom, Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use std::collections::BTreeMap;
#[cfg(test)]
use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Instant;

/// Win probability comes first; only empirically equivalent win rates
/// (absolute difference <= 2.5 percentage points) use score margin.
pub const WIN_RATE_TOLERANCE: f64 = 0.025;

#[derive(Clone, Copy, Debug)]
pub struct MctsPolicy {
    pub simulations: usize,
    pub tree_depth: usize,
}

impl Default for MctsPolicy {
    fn default() -> Self {
        Self {
            simulations: 48,
            tree_depth: 3,
        }
    }
}

#[derive(Clone, Debug)]
struct Node {
    visits: u32,
    wins: Vec<f64>,
    margins: Vec<f64>,
    children: BTreeMap<Space, usize>,
}

impl Node {
    fn new(players: usize) -> Self {
        Self {
            visits: 0,
            wins: vec![0.0; players],
            margins: vec![0.0; players],
            children: BTreeMap::new(),
        }
    }
}

/// Opening hand size for each of the two card kinds.
pub(crate) const INITIAL_HAND_PER_KIND: usize = 7;

/// Existing allocation for an unchanged or enlarged hand. Assign surplus
/// slots in proportion to remaining per-kind capacity.
pub(crate) fn unshortened_hand_kind_counts(
    total: usize,
    [mut occ, mut minor]: [usize; 2],
    stock: [usize; 2],
) -> Option<(usize, usize)> {
    let extra = total.checked_sub(occ + minor)?;
    let occ_cap = stock[0].checked_sub(occ)?;
    let minor_cap = stock[1].checked_sub(minor)?;
    if extra > occ_cap + minor_cap {
        return None;
    }
    if extra > 0 {
        let add_occ = extra * occ_cap / (occ_cap + minor_cap);
        occ += add_occ;
        minor += extra - add_occ;
    }
    Some((occ, minor))
}

// Publicly inferred base kind counts and observed number of hidden slots,
// in allocation order (excluding the observer).
pub(crate) type HiddenHandSlots = ([usize; 2], usize);

fn minimum_later_kind_slots(later: &[HiddenHandSlots]) -> [usize; 2] {
    let mut minimum = [0, 0];
    for &(expected, total) in later {
        let missing = (expected[0] + expected[1]).saturating_sub(total);
        for k in 0..2 {
            minimum[k] += expected[k].saturating_sub(missing);
        }
    }
    minimum
}

fn later_kind_slots_can_fit(stock: [usize; 2], later: &[HiddenHandSlots]) -> bool {
    let Some((&(expected, total), rest)) = later.split_first() else {
        return true;
    };
    if total < expected[0] + expected[1] {
        return short_hand_kind_counts(total, expected, stock, stock, rest).is_some();
    }
    unshortened_hand_kind_counts(total, expected, stock).is_some_and(|(occ, minor)| {
        later_kind_slots_can_fit([stock[0] - occ, stock[1] - minor], rest)
    })
}

/// Infer a plausible kind mix without knowing which cards moved. Start at the
/// usual proportion and try nearby splits if the current eligible stock or
/// the later seats' existing assignments cannot fit. This checks counts
/// only: identity constraints are still applied when drawing the cards.
pub(crate) fn short_hand_kind_counts(
    total: usize,
    expected: [usize; 2],
    stock: [usize; 2],
    eligible: [usize; 2],
    later: &[HiddenHandSlots],
) -> Option<(usize, usize)> {
    let minimum = minimum_later_kind_slots(later);
    let max_occ = stock[0].checked_sub(minimum[0])?.min(eligible[0]);
    let max_minor = stock[1].checked_sub(minimum[1])?.min(eligible[1]);
    let lower = total.saturating_sub(max_minor);
    let upper = total.min(max_occ);
    if lower > upper {
        return None;
    }

    let preference = total
        .saturating_mul(expected[0])
        .checked_div(expected[0] + expected[1])?
        .clamp(lower, upper);
    let distance = (preference - lower).max(upper - preference);
    std::iter::once(preference)
        .chain((1..=distance).flat_map(|n| {
            [preference.checked_sub(n), preference.checked_add(n)]
                .into_iter()
                .flatten()
        }))
        .filter(|n| (lower..=upper).contains(n))
        .map(|occ| (occ, total - occ))
        .find(|&(occ, minor)| later_kind_slots_can_fit([stock[0] - occ, stock[1] - minor], later))
}

/// Rebuild the hidden card partition from the observing player's information.
/// Unknown cards are shuffled separately by kind; opponent cards are never copied
/// from the real Game, even when the caller has a reference to that Game.
/// Precomputed per-seat draw targets derived solely from public observation counts.
struct OpponentDrawPlan {
    seat: usize,
    target_occ: usize,
    target_minor: usize,
    total_hand: usize,
    discard_count: usize,
}

/// Observation-invariant private-card sampling plan precomputed once per search decision.
enum PrecomputedSampling {
    Cardless {
        players: usize,
    },
    WithCards {
        players: usize,
        observer_id: usize,
        observer_hand: Vec<String>,
        observer_discarded: Vec<String>,
        base_pool_occ: Vec<String>,
        base_pool_minor: Vec<String>,
        base_undealt_multitype: Vec<String>,
        opponent_plans: Vec<OpponentDrawPlan>,
    },
}

/// Precomputed per-search card and round-deck metadata shared across all
/// simulations of a single MCTS/PUCT decision so `obs.card_definitions`,
/// known-card sets, per-kind pools, and unrevealed round stages are computed
/// once instead of per simulation.
pub struct SearchCardTemplate<'a> {
    obs: &'a Observation,
    pub(crate) card_set: Arc<CardSet>,
    card_use_limits: BTreeMap<String, u32>,
    unrevealed_by_stage: [Vec<RoundCard>; 6],
    sampling: Option<PrecomputedSampling>,
}

impl<'a> SearchCardTemplate<'a> {
    /// Precompute observation-invariant card pools, draw targets, and unrevealed
    /// round stages once for a single decision. Binding `&'a Observation` makes
    /// passing a mismatched observation to [`Self::sample_game`] unrepresentable.
    pub fn from_observation(obs: &'a Observation) -> Self {
        let card_set = Arc::new(CardSet {
            definitions: obs.card_definitions.clone(),
        });
        let card_use_limits = obs
            .card_definitions
            .iter()
            .filter_map(|card| card.use_limit.map(|limit| (card.id.clone(), limit)))
            .collect();
        let unrevealed_by_stage = std::array::from_fn(|idx| {
            let stage = (idx + 1) as u8;
            RoundCard::ALL
                .iter()
                .copied()
                .filter(|c| c.stage() == stage && !obs.public.revealed.contains(c))
                .collect::<Vec<_>>()
        });
        let sampling = precompute_sampling(obs, &card_set);
        Self {
            obs,
            card_set,
            card_use_limits,
            unrevealed_by_stage,
            sampling,
        }
    }

    /// Sample a full game state consistent with the bound observation while
    /// preserving the exact RNG sequence and distribution of [`sample_game`].
    pub fn sample_game(&self, rng: &mut ChaCha8Rng) -> Option<Game> {
        sample_game_with_template(self, rng)
    }
}

fn precompute_sampling(obs: &Observation, set: &CardSet) -> Option<PrecomputedSampling> {
    let players = obs.public.players.len();
    if obs.player_id >= players || obs.hand_counts.len() != players {
        return None;
    }
    let discard_count = |seat| obs.discard_counts.get(seat).copied().unwrap_or(0);
    if (!obs.discard_counts.is_empty() && obs.discard_counts.len() != players)
        || obs.own_discarded.len() != discard_count(obs.player_id)
    {
        return None;
    }
    if !set.enabled() {
        if obs.hand_counts.iter().any(|&n| n != 0)
            || !obs.hand.is_empty()
            || obs.discard_counts.iter().any(|&n| n != 0)
        {
            return None;
        }
        return Some(PrecomputedSampling::Cardless { players });
    }

    // Build an O(1) lookup table once for this decision while rejecting
    // duplicate card IDs in `set.definitions` (matching validate_location_invariant).
    let mut def_by_id =
        std::collections::HashMap::<&str, (CardKind, i32)>::with_capacity(set.definitions.len());
    for card in &set.definitions {
        if def_by_id
            .insert(card.id.as_str(), (card.kind, card.points))
            .is_some()
        {
            return None;
        }
    }

    // Other seats' discard counts are public, but their discard IDs are not.
    let mut known = std::collections::HashSet::<&str>::with_capacity(
        obs.hand.len()
            + obs.own_discarded.len()
            + obs
                .public
                .players
                .iter()
                .map(|p| p.played_cards.len())
                .sum::<usize>(),
    );
    for id in obs
        .public
        .players
        .iter()
        .flat_map(|p| p.played_cards.iter())
        .chain(&obs.hand)
        .chain(&obs.own_discarded)
    {
        if !def_by_id.contains_key(id.as_str()) || !known.insert(id.as_str()) {
            return None;
        }
    }

    // Verify public card_points and discard-history invariants (matching
    // `CardState::validate_in_game` / `validate_location_invariant`) and count
    // dealable played cards per seat.
    let mut played_per_kind = Vec::with_capacity(players);
    for (seat, player) in obs.public.players.iter().enumerate() {
        if discard_count(seat) > 0 && !player.has_discarded_from_hand {
            return None;
        }
        let mut counts = [0usize; 2];
        let mut points = 0i32;
        for id in &player.played_cards {
            let &(kind, pts) = def_by_id.get(id.as_str())?;
            points += pts;
            match kind {
                CardKind::Occupation => counts[0] += 1,
                CardKind::MinorImprovement => counts[1] += 1,
                CardKind::MultiType => {}
            }
        }
        if points != player.card_points {
            return None;
        }
        played_per_kind.push(counts);
    }

    // MultiType cards have no private hand/discard role; fail closed if present.
    let mut observer_hand_per_kind = [0usize; 2];
    for id in &obs.hand {
        let &(kind, _) = def_by_id.get(id.as_str())?;
        match kind {
            CardKind::Occupation => observer_hand_per_kind[0] += 1,
            CardKind::MinorImprovement => observer_hand_per_kind[1] += 1,
            CardKind::MultiType => return None,
        }
    }
    if observer_hand_per_kind[0] + observer_hand_per_kind[1] != obs.hand_counts[obs.player_id] {
        return None;
    }
    for id in &obs.own_discarded {
        let &(kind, _) = def_by_id.get(id.as_str())?;
        if kind == CardKind::MultiType {
            return None;
        }
    }

    // Single pass over definitions to partition unknown Occupation, MinorImprovement,
    // and unplayed MultiType IDs in exact definition order.
    let mut base_pool_occ = Vec::new();
    let mut base_pool_minor = Vec::new();
    let mut base_undealt_multitype = Vec::new();
    for card in &set.definitions {
        if known.contains(card.id.as_str()) {
            continue;
        }
        match card.kind {
            CardKind::Occupation => base_pool_occ.push(card.id.clone()),
            CardKind::MinorImprovement => base_pool_minor.push(card.id.clone()),
            CardKind::MultiType => base_undealt_multitype.push(card.id.clone()),
        }
    }

    // Precompute deterministic per-seat draw counts (independent of RNG).
    let mut remaining_occ = base_pool_occ.len();
    let mut remaining_minor = base_pool_minor.len();
    let mut opponent_plans = Vec::with_capacity(players.saturating_sub(1));
    for i in 0..players {
        if i == obs.player_id {
            continue;
        }
        let total_hand = obs.hand_counts[i];
        let seat_discards = discard_count(i);
        let total_hidden = total_hand.checked_add(seat_discards)?;
        let expected = played_per_kind[i].map(|n| INITIAL_HAND_PER_KIND.saturating_sub(n));
        let stock = [remaining_occ, remaining_minor];
        let (target_occ, target_minor) = if total_hidden < expected[0] + expected[1] {
            let later: Vec<_> = ((i + 1)..players)
                .filter(|&seat| seat != obs.player_id)
                .map(|seat| {
                    (
                        played_per_kind[seat].map(|n| INITIAL_HAND_PER_KIND.saturating_sub(n)),
                        obs.hand_counts[seat].saturating_add(discard_count(seat)),
                    )
                })
                .collect();
            short_hand_kind_counts(total_hidden, expected, stock, stock, &later)?
        } else {
            unshortened_hand_kind_counts(total_hidden, expected, stock)?
        };
        if target_occ > remaining_occ
            || target_minor > remaining_minor
            || target_occ + target_minor != total_hidden
        {
            return None;
        }
        remaining_occ -= target_occ;
        remaining_minor -= target_minor;
        opponent_plans.push(OpponentDrawPlan {
            seat: i,
            target_occ,
            target_minor,
            total_hand,
            discard_count: seat_discards,
        });
    }

    Some(PrecomputedSampling::WithCards {
        players,
        observer_id: obs.player_id,
        observer_hand: obs.hand.clone(),
        observer_discarded: obs.own_discarded.clone(),
        base_pool_occ,
        base_pool_minor,
        base_undealt_multitype,
        opponent_plans,
    })
}

fn sample_private_cards_from_template(
    template: &SearchCardTemplate<'_>,
    rng: &mut ChaCha8Rng,
) -> Option<CardState> {
    let plan = template.sampling.as_ref()?;
    match plan {
        PrecomputedSampling::Cardless { players } => Some(CardState {
            discarded: Default::default(),
            hands: vec![Vec::new(); *players],
            undealt: Vec::new(),
        }),
        PrecomputedSampling::WithCards {
            players,
            observer_id,
            observer_hand,
            observer_discarded,
            base_pool_occ,
            base_pool_minor,
            base_undealt_multitype,
            opponent_plans,
        } => {
            // Shuffle index slices rather than `Vec<String>`: `SliceRandom::shuffle`
            // depends solely on slice length, so RNG consumption and permutation
            // order are bit-for-bit identical while avoiding String swaps.
            let mut occ_idx: Vec<usize> = (0..base_pool_occ.len()).collect();
            let mut minor_idx: Vec<usize> = (0..base_pool_minor.len()).collect();
            occ_idx.shuffle(rng);
            minor_idx.shuffle(rng);

            let mut hands = vec![Vec::new(); *players];
            hands[*observer_id] = observer_hand.clone();
            let mut discarded = BTreeMap::new();
            if !observer_discarded.is_empty() {
                discarded.insert(*observer_id, observer_discarded.clone());
            }

            let mut occ_pos = 0usize;
            let mut minor_pos = 0usize;
            for draw in opponent_plans {
                let mut hand = Vec::with_capacity(draw.target_occ + draw.target_minor);
                for &idx in &occ_idx[occ_pos..occ_pos + draw.target_occ] {
                    hand.push(base_pool_occ[idx].clone());
                }
                occ_pos += draw.target_occ;
                for &idx in &minor_idx[minor_pos..minor_pos + draw.target_minor] {
                    hand.push(base_pool_minor[idx].clone());
                }
                minor_pos += draw.target_minor;
                if draw.discard_count > 0 {
                    hand.shuffle(rng);
                    discarded.insert(draw.seat, hand.split_off(draw.total_hand));
                }
                hands[draw.seat] = hand;
            }

            let mut undealt = Vec::with_capacity(
                (occ_idx.len() - occ_pos)
                    + (minor_idx.len() - minor_pos)
                    + base_undealt_multitype.len(),
            );
            for &idx in &occ_idx[occ_pos..] {
                undealt.push(base_pool_occ[idx].clone());
            }
            for &idx in &minor_idx[minor_pos..] {
                undealt.push(base_pool_minor[idx].clone());
            }
            undealt.extend(base_undealt_multitype.iter().cloned());

            let cards = CardState {
                hands,
                undealt,
                discarded,
            };
            debug_assert!(cards
                .validate_in_game(&template.card_set, &template.obs.public.players)
                .is_ok());
            Some(cards)
        }
    }
}

/// Count only the two dealable kinds. Public play of a MultiType card
/// does not establish which private slot it would have occupied.
pub(crate) fn played_kind_counts(set: &CardSet, played: &[String]) -> [usize; 2] {
    let mut counts = [0; 2];
    for id in played {
        if let Some(card) = set.definition(id) {
            match card.kind {
                CardKind::Occupation => counts[0] += 1,
                CardKind::MinorImprovement => counts[1] += 1,
                CardKind::MultiType => {}
            }
        }
    }
    counts
}

/// Mirror CardState::deal after sampling the two private pools. MultiType has
/// no private role, so only public play can remove it from the undealt tail.
/// Keep definition order without consuming RNG. A private copy (including in
/// a supplied ISMCTS belief) then fails the one-zone check as a duplicate.
pub(crate) fn finish_sampled_cards(
    cards: &mut CardState,
    set: &CardSet,
    obs: &Observation,
) -> Result<(), String> {
    let players = &obs.public.players;
    for card in &set.definitions {
        if card.kind == CardKind::MultiType
            && !players.iter().any(|p| p.played_cards.contains(&card.id))
        {
            cards.undealt.push(card.id.clone());
        }
    }
    cards.validate_in_game(set, players)
}

#[cfg(test)]
fn sample_private_cards_with_set(
    obs: &Observation,
    rng: &mut ChaCha8Rng,
    set: &CardSet,
) -> Option<CardState> {
    let players = obs.public.players.len();
    if obs.player_id >= players || obs.hand_counts.len() != players {
        return None;
    }
    let discard_count = |seat| obs.discard_counts.get(seat).copied().unwrap_or(0);
    if (!obs.discard_counts.is_empty() && obs.discard_counts.len() != players)
        || obs.own_discarded.len() != discard_count(obs.player_id)
    {
        return None;
    }
    if !set.enabled() {
        if obs.hand_counts.iter().any(|&n| n != 0)
            || !obs.hand.is_empty()
            || obs.discard_counts.iter().any(|&n| n != 0)
        {
            return None;
        }
        return Some(CardState {
            discarded: Default::default(),
            hands: vec![Vec::new(); players],
            undealt: Vec::new(),
        });
    }

    // Other seats' discard counts are public, but their discard IDs are not.
    let mut known = BTreeSet::new();
    for id in obs
        .public
        .players
        .iter()
        .flat_map(|p| p.played_cards.iter())
        .chain(&obs.hand)
        .chain(&obs.own_discarded)
    {
        if set.definition(id).is_none() || !known.insert(id.clone()) {
            return None;
        }
    }
    let mut hands = vec![Vec::new(); players];
    hands[obs.player_id] = obs.hand.clone();
    let mut discarded = BTreeMap::new();
    if !obs.own_discarded.is_empty() {
        discarded.insert(obs.player_id, obs.own_discarded.clone());
    }
    let mut undealt = Vec::new();

    // Infer the per-kind allocation for hand + hidden discards. The public
    // counts determine how many cards stay in each zone, not their identities.
    // We know played cards per kind from public state.
    // For the observer, we know the exact hand composition from obs.hand.
    // For opponents, we infer per-kind counts:
    //   expected_per_kind = INITIAL_HAND_PER_KIND.saturating_sub(played_per_kind)
    // Infer the kinds from public play, but trust the observed number of
    // cards even when a transfer has reduced a hidden hand.
    //
    // This handles non-standard states (draft variants, card draw effects) while
    // preserving the standard 7+7 deal as the baseline.

    // First, compute played cards per kind for each player.
    let played_per_kind: Vec<_> = obs
        .public
        .players
        .iter()
        .map(|p| played_kind_counts(set, &p.played_cards))
        .collect();

    // For the observer, compute actual hand composition from obs.hand.
    let mut observer_hand_per_kind = [0usize; 2];
    for id in &obs.hand {
        if let Some(def) = set.definition(id) {
            match def.kind {
                CardKind::Occupation => observer_hand_per_kind[0] += 1,
                CardKind::MinorImprovement => observer_hand_per_kind[1] += 1,
                CardKind::MultiType => return None,
            }
        }
    }

    // Build one shared pool per kind (unknown cards not in the known set).
    let mut pool_occ = set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::Occupation)
        .map(|c| c.id.clone())
        .filter(|id| !known.contains(id))
        .collect::<Vec<_>>();
    let mut pool_minor = set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::MinorImprovement)
        .map(|c| c.id.clone())
        .filter(|id| !known.contains(id))
        .collect::<Vec<_>>();
    pool_occ.shuffle(rng);
    pool_minor.shuffle(rng);

    // Assign cards to each player's hand per kind.
    for i in 0..players {
        if i == obs.player_id {
            // Observer's hand is already fixed (exact cards known).
            // Just verify the kind counts match hand_counts.
            let total_known = observer_hand_per_kind[0] + observer_hand_per_kind[1];
            if total_known != obs.hand_counts[i] {
                return None;
            }
            continue;
        }

        let total_hand = obs.hand_counts[i];
        let total_hidden = total_hand.checked_add(discard_count(i))?;
        let expected = played_per_kind[i].map(|n| INITIAL_HAND_PER_KIND.saturating_sub(n));
        let stock = [pool_occ.len(), pool_minor.len()];
        let (target_occ, target_minor) = if total_hidden < expected[0] + expected[1] {
            let later: Vec<_> = ((i + 1)..players)
                .filter(|&seat| seat != obs.player_id)
                .map(|seat| {
                    (
                        played_per_kind[seat].map(|n| INITIAL_HAND_PER_KIND.saturating_sub(n)),
                        obs.hand_counts[seat].saturating_add(discard_count(seat)),
                    )
                })
                .collect();
            short_hand_kind_counts(total_hidden, expected, stock, stock, &later)?
        } else {
            unshortened_hand_kind_counts(total_hidden, expected, stock)?
        };

        hands[i].extend(pool_occ.drain(..target_occ));
        hands[i].extend(pool_minor.drain(..target_minor));
        if discard_count(i) > 0 {
            // Neither the discarded kinds nor their order are known for this
            // seat. Each sampled card belongs to exactly one of the two zones.
            if hands[i].len() != total_hidden {
                return None;
            }
            hands[i].shuffle(rng);
            discarded.insert(i, hands[i].split_off(total_hand));
        }
    }

    undealt.extend(pool_occ);
    undealt.extend(pool_minor);

    // Validate that the constructed hands match the observed total hand counts.
    // (Observer already validated above; opponents constructed to match.)
    for (i, hand) in hands.iter().enumerate().take(players) {
        if hand.len() != obs.hand_counts[i] {
            return None;
        }
    }

    let mut cards = CardState {
        hands,
        undealt,
        discarded,
    };
    finish_sampled_cards(&mut cards, set, obs).ok()?;
    Some(cards)
}

/// Creates a plausible full state from *only* public information.
/// The remaining round cards are sampled independently within each stage, and
/// pending Well food reservations are reconstructed from
/// `obs.public.well_food_schedule`.
///
/// Public so the profiler (`src/bin/mcts_profile.rs`) can measure the
/// sampling cost separately from the rollout; policies must not use it to look
/// at hidden state.
pub fn sample_game(obs: &Observation, rng: &mut ChaCha8Rng) -> Option<Game> {
    let template = SearchCardTemplate::from_observation(obs);
    template.sample_game(rng)
}

/// Sample a full game state using a precomputed [`SearchCardTemplate`].
///
/// Precomputed card pools, draw targets, and stage lists are reused across
/// simulations while preserving the exact RNG sequence and distribution of
/// [`sample_game`].
pub fn sample_game_with_template(
    template: &SearchCardTemplate<'_>,
    rng: &mut ChaCha8Rng,
) -> Option<Game> {
    let obs = template.obs;
    let seed: u64 = rng.gen();
    let cards = sample_private_cards_from_template(template, rng)?;

    // Build the hidden round deck: all unrevealed cards, shuffled by stage.
    let mut deck = Vec::with_capacity(RoundCard::ALL.len());
    for stage_cards in &template.unrevealed_by_stage {
        let mut remaining = stage_cards.clone();
        remaining.shuffle(rng);
        deck.extend(remaining);
    }
    deck.reverse(); // Game::start_round pops the next card from the end.

    // Create RngStreams from the sampled seed (matching Game::from_card_state derivation).
    let round_seed = seed ^ 0x38DB_3BE3_DF45_3FAF;
    let action_seed = seed ^ 0x6A09_E667_F3BC_C909;
    let rng_streams = RngStreams {
        round: ChaCha8Rng::seed_from_u64(round_seed),
        ai: ChaCha8Rng::seed_from_u64(action_seed),
    };

    // CardSet shared via Arc across all simulations of one decision.
    let card_set = Arc::clone(&template.card_set);

    // well_food_schedule lives in obs.public.well_food_schedule; delayed_well
    // mirrors that schedule directly without an intermediate clone.
    let delayed_well = obs.public.well_food_schedule.clone();

    // Search positions are hypothetical: skip state hashing and event logging.
    let config = Config {
        seed,
        additional_action_space_enabled: obs.public.additional_action_space_enabled,
        players: obs.public.players.len(),
    };

    let game = Game::search_from_parts(
        config,
        obs.public.clone(),
        deck,
        rng_streams,
        delayed_well,
        card_set,
        cards,
        None,                   // pending
        default_event_budget(), // event_budget
        template.card_use_limits.clone(),
        0, // next_decision_id
    );

    // Validate the constructed position (public invariants only, no private validate).
    validate_search_public(
        &game.public,
        game.config.players,
        game.config.additional_action_space_enabled,
        game.card_set.enabled(),
    )
    .ok()?;

    Some(game)
}

/// The guaranteed-legal action used when the search produced nothing usable.
/// It never reads hidden state: only the observation and the legal list.
fn fallback_space(obs: &Observation, legal: &[Space], rng: &mut ChaCha8Rng) -> Option<Space> {
    let details = CardChoiceDetails;
    DetailAwareEvaluationPolicy {
        weights: WeightedEvaluationPolicy {
            prior_weight: 0.5,
            state_weight: 2.0,
        },
        details: &details,
    }
    .select(obs, legal, rng)
    .filter(|space| legal.contains(space))
    .or_else(|| legal.first().copied())
}

/// Compare every root action to the same best observed win rate.
/// A pairwise tolerance comparator is non-transitive and makes the result
/// dependent on the order of legal actions.
fn best_root_action(candidates: &[(Space, (f64, f64))]) -> Option<Space> {
    let highest_win = candidates
        .iter()
        .map(|(_, value)| value.0)
        .max_by(f64::total_cmp)?;
    candidates
        .iter()
        .filter(|(_, value)| highest_win - value.0 <= WIN_RATE_TOLERANCE)
        .max_by(|(space_a, a), (space_b, b)| {
            a.1.total_cmp(&b.1)
                .then_with(|| a.0.total_cmp(&b.0))
                .then_with(|| space_b.cmp(space_a))
        })
        .map(|(space, _)| *space)
}

/// Play one hypothetical game to the end with the search's playout policy.
/// Public for the profiler so the rollout cost can be measured on its own.
pub fn rollout(
    game: &mut Game,
    rng: &mut ChaCha8Rng,
    deadline: Option<Instant>,
) -> Result<bool, String> {
    let mut obs_cache = None;
    rollout_with_cache(game, rng, deadline, &mut obs_cache)
}

pub(crate) fn rollout_with_cache(
    game: &mut Game,
    rng: &mut ChaCha8Rng,
    deadline: Option<Instant>,
    obs_cache: &mut Option<(Arc<CardSet>, Vec<crate::cards::CardDefinition>)>,
) -> Result<bool, String> {
    let details = CardChoiceDetails;
    let evaluation_weights = WeightedEvaluationPolicy {
        prior_weight: 0.5,
        state_weight: 2.0,
    };
    let greedy = GreedyPolicy;
    for _ in 0..320 {
        // A single playout can be long; stop mid-playout too so the whole
        // decision budget is not overshot by one full rollout.
        if let Some(limit) = deadline {
            if Instant::now() >= limit {
                return Ok(false);
            }
        }
        if game.public.finished {
            return Ok(true);
        }
        let id = game.public.active_player;
        let obs = game.observation_cached(id, obs_cache)?;
        let legal = game.legal_spaces();
        if legal.is_empty() {
            game.recycle_observation_definitions(obs, obs_cache);
            return Err("rollout has no legal move".into());
        }
        // Evaluation-guided playout, with a cheaper tactical fallback.
        // Passing `Some(game.card_set.as_ref())` and recycling `obs.card_definitions`
        // avoids deep-cloning the full card definition vector on every ply and
        // every candidate action while keeping decisions bit-for-bit identical.
        let action_result = if rng.gen_range(0..4) == 0 {
            greedy
                .select(&obs, &legal, rng)
                .ok_or("rollout policy failed")
                .and_then(|space| {
                    details
                        .produce_with_card_set(&obs, space, Some(game.card_set.as_ref()))
                        .ok_or("rollout detail failed")
                })
        } else {
            evaluation_weights
                .select_action_with_card_choice(
                    &obs,
                    &legal,
                    rng,
                    &details,
                    Some(game.card_set.as_ref()),
                )
                .map(|(_, action)| action)
                .ok_or("rollout policy failed")
        };
        game.recycle_observation_definitions(obs, obs_cache);
        let action = action_result?;
        game.apply(action)?;
    }
    Err("rollout move limit reached".into())
}

/// How a search is allowed to stop (#164).
///
/// These two modes answer different questions and their results must never be
/// pooled: `SimulationCapped` caps the number of simulation attempts
/// (reproducible), while `TimeBudgeted` fixes the wall-clock cost (not
/// reproducible).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum SearchMode {
    /// Cap the search at N simulation *attempts*. No wall-clock limit is
    /// applied, so a fixed RNG seed reproduces the same choice. The number of
    /// **completed** simulations can be lower than N: a sampled simulation that
    /// turns out invalid is discarded and does not update the tree.
    #[default]
    SimulationCapped,
    /// Keep searching while the wall-clock deadline has not passed, up to a
    /// safety cap. The simulation count therefore depends on the machine.
    TimeBudgeted,
}

impl SearchMode {
    pub fn as_str(self) -> &'static str {
        match self {
            SearchMode::SimulationCapped => "simulation-capped",
            SearchMode::TimeBudgeted => "time-budgeted",
        }
    }
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "simulation-capped" | "simulations" => Some(SearchMode::SimulationCapped),
            "time-budgeted" | "time" => Some(SearchMode::TimeBudgeted),
            _ => None,
        }
    }
}

/// The stopping rule handed to [`MctsPolicy::select_with_limit`].
#[derive(Clone, Copy, Debug)]
pub enum SearchLimit {
    /// Stop after at most this many simulation attempts (`max_simulations`).
    /// Completed simulations can be fewer; see [`SearchMode::SimulationCapped`].
    Simulations(usize),
    /// Stop at `deadline`, and never run more than `max_simulations`.
    TimeBudget {
        deadline: Instant,
        max_simulations: usize,
    },
}

impl SearchLimit {
    pub fn mode(&self) -> SearchMode {
        match self {
            SearchLimit::Simulations(_) => SearchMode::SimulationCapped,
            SearchLimit::TimeBudget { .. } => SearchMode::TimeBudgeted,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MctsOutcome {
    pub simulations_completed: usize,
    pub used_fallback: bool,
    pub timed_out: bool,
    /// Wall-clock time this decision consumed inside the search.
    pub elapsed_ms: u64,
    /// How far past its deadline the decision ran. Always `0` when no deadline
    /// was in force. A non-zero value is a measurement, not a failure: the
    /// deadline can only be observed between simulations, so one simulation of
    /// overshoot is possible.
    pub overshoot_ms: u64,
    pub mode: SearchMode,
}

impl MctsPolicy {
    /// MCTS with an optional wall-clock deadline. When the deadline elapses it
    /// returns the best completed candidate, or a guaranteed legal fallback
    /// from the evaluation policy, never an illegal or panicking move. With
    /// `deadline = None` the result is deterministic for a fixed RNG seed.
    ///
    /// `Some(deadline)` keeps the historical meaning: the simulation count in
    /// `self.simulations` is a cap and the deadline may cut the search short.
    /// Prefer [`Self::select_with_limit`] when the mode must be explicit.
    pub fn select_with_budget(
        &self,
        obs: &Observation,
        legal: &[Space],
        rng: &mut ChaCha8Rng,
        deadline: Option<Instant>,
    ) -> Option<(Space, MctsOutcome)> {
        let limit = match deadline {
            None => SearchLimit::Simulations(self.simulations),
            Some(deadline) => SearchLimit::TimeBudget {
                deadline,
                max_simulations: self.simulations,
            },
        };
        self.select_with_limit(obs, legal, rng, limit)
    }

    /// Search under an explicit stopping rule (#164).
    ///
    /// In `TimeBudgeted` mode the loop keeps going after every completed
    /// simulation while time remains, so the budget is actually consumed. A
    /// simulation that is interrupted by the deadline is discarded: it is never
    /// counted and never updates the tree. The returned `Space` is always a
    /// member of `legal`.
    pub fn select_with_limit(
        &self,
        obs: &Observation,
        legal: &[Space],
        rng: &mut ChaCha8Rng,
        limit: SearchLimit,
    ) -> Option<(Space, MctsOutcome)> {
        let mode = limit.mode();
        let started = Instant::now();
        let (budget, deadline, max_simulations) = match limit {
            SearchLimit::Simulations(n) => (None, None, n),
            SearchLimit::TimeBudget {
                deadline,
                max_simulations,
            } => (
                Some(deadline.saturating_duration_since(started)),
                Some(deadline),
                max_simulations,
            ),
        };
        let outcome = |simulations_completed: usize,
                       used_fallback: bool,
                       timed_out: bool,
                       elapsed: std::time::Duration| MctsOutcome {
            simulations_completed,
            used_fallback,
            timed_out,
            elapsed_ms: elapsed.as_millis().min(u128::from(u64::MAX)) as u64,
            overshoot_ms: budget
                .map(|budget| elapsed.saturating_sub(budget).as_millis() as u64)
                .unwrap_or(0),
            mode,
        };
        let immediate = outcome(0, false, false, started.elapsed());
        if legal.is_empty() {
            return None;
        }
        if legal.len() == 1 || max_simulations == 0 {
            return Some((legal[0], immediate));
        }
        // A time budget that is already spent returns a legal fallback without
        // touching the tree.
        if let Some(deadline) = deadline {
            if Instant::now() >= deadline {
                let fallback = fallback_space(obs, legal, rng)?;
                return Some((fallback, outcome(0, true, true, started.elapsed())));
            }
        }
        let player_count = obs.public.players.len();
        let mut nodes = vec![Node::new(player_count)];
        let detail_policy = CardChoiceDetails;
        let card_template = SearchCardTemplate::from_observation(obs);
        let mut obs_cache = Some((
            Arc::clone(&card_template.card_set),
            obs.card_definitions.clone(),
        ));
        let mut simulations_completed = 0usize;
        let mut timed_out = false;

        for _ in 0..max_simulations {
            if let Some(limit) = deadline {
                if Instant::now() >= limit {
                    timed_out = true;
                    break;
                }
            }
            let Some(mut game) = card_template.sample_game(rng) else {
                continue;
            };
            let mut path = vec![0usize];
            let mut node_id = 0usize;
            let mut valid = true;
            for _ in 0..self.tree_depth {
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
                let moves = game.legal_spaces();
                if moves.is_empty() {
                    valid = false;
                    break;
                }
                let unexpanded: Vec<_> = moves
                    .iter()
                    .copied()
                    .filter(|s| !nodes[node_id].children.contains_key(s))
                    .collect();
                let choice = if let Some(&s) = unexpanded.choose(rng) {
                    s
                } else {
                    let total = (nodes[node_id].visits.max(1) as f64).ln();
                    let candidates = moves.iter().filter_map(|space| {
                        let child = nodes[node_id].children.get(space)?;
                        let stats = &nodes[*child];
                        let n = stats.visits.max(1) as f64;
                        let win = stats.wins[actor] / n;
                        let exploration = 1.414 * (total / n).sqrt();
                        Some((*space, win + exploration))
                    });
                    candidates
                        .max_by(|a, b| a.1.total_cmp(&b.1))
                        .map(|(space, _)| space)
                        .unwrap_or(moves[0])
                };
                let observation = match game.observation_cached(actor, &mut obs_cache) {
                    Ok(o) => o,
                    Err(_) => {
                        valid = false;
                        break;
                    }
                };
                let action = detail_policy.produce_with_card_set(
                    &observation,
                    choice,
                    Some(game.card_set.as_ref()),
                );
                game.recycle_observation_definitions(observation, &mut obs_cache);
                let Some(action) = action else {
                    valid = false;
                    break;
                };
                if game.apply(action).is_err() {
                    valid = false;
                    break;
                }
                let (next, created) = if let Some(&index) = nodes[node_id].children.get(&choice) {
                    (index, false)
                } else {
                    let index = nodes.len();
                    nodes.push(Node::new(player_count));
                    nodes[node_id].children.insert(choice, index);
                    (index, true)
                };
                path.push(next);
                node_id = next;
                if created {
                    break;
                }
            }
            if timed_out {
                break;
            }
            if !valid {
                continue;
            }
            match rollout_with_cache(&mut game, rng, deadline, &mut obs_cache) {
                Ok(true) => {}
                Ok(false) => {
                    timed_out = true;
                    break;
                }
                Err(_) => continue,
            }
            simulations_completed += 1;
            let Ok(ranks) = standings_for_game(&game) else {
                continue;
            };
            let top_count = ranks.rank.iter().filter(|&&rank| rank == 1).count() as f64;
            for &index in &path {
                let node = &mut nodes[index];
                node.visits += 1;
                for id in 0..player_count {
                    if ranks.rank[id] == 1 {
                        node.wins[id] += 1.0 / top_count;
                    }
                    let rival = ranks
                        .scores
                        .iter()
                        .enumerate()
                        .filter(|(rival_id, _)| *rival_id != id)
                        .map(|(_, s)| s.total)
                        .max()
                        .unwrap_or(ranks.scores[id].total);
                    node.margins[id] += f64::from(ranks.scores[id].total - rival);
                }
            }
        }
        let mut candidates = Vec::new();
        for &space in legal {
            let Some(&child) = nodes[0].children.get(&space) else {
                continue;
            };
            let n = nodes[child].visits;
            if n == 0 {
                continue;
            }
            let value = (
                nodes[child].wins[obs.player_id] / f64::from(n),
                nodes[child].margins[obs.player_id] / f64::from(n),
            );
            candidates.push((space, value));
        }
        let chosen = best_root_action(&candidates);
        let used_fallback = chosen.is_none();
        let space = chosen.or_else(|| fallback_space(obs, legal, rng))?;
        Some((
            space,
            outcome(
                simulations_completed,
                used_fallback,
                timed_out,
                started.elapsed(),
            ),
        ))
    }
}

impl SpacePolicy for MctsPolicy {
    fn select(&self, obs: &Observation, legal: &[Space], rng: &mut ChaCha8Rng) -> Option<Space> {
        self.select_with_budget(obs, legal, rng, None)
            .map(|(space, _outcome)| space)
    }

    /// Consume the search window of a whole-decision budget (#167 A). The
    /// simulation count stays the safety cap, so a slow machine still stops.
    fn select_with_deadline(
        &self,
        obs: &Observation,
        legal: &[Space],
        rng: &mut ChaCha8Rng,
        deadline: Option<Instant>,
    ) -> Option<Space> {
        self.select_with_budget(obs, legal, rng, deadline)
            .map(|(space, _outcome)| space)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    #[test]
    fn short_hand_kind_counts_preserve_later_slots_and_draft_capacity() {
        assert_eq!(
            minimum_later_kind_slots(&[([7, 7], 14), ([6, 7], 12)]),
            [12, 13]
        );
        // Without the late seat's seven occupation slots, the preferred
        // split would consume six of the twelve occupations here.
        assert_eq!(
            short_hand_kind_counts(13, [7, 7], [12, 16], [12, 16], &[([7, 7], 14)]),
            Some((5, 8))
        );
        assert_eq!(
            short_hand_kind_counts(13, [7, 7], [12, 16], [4, 16], &[([7, 7], 14)]),
            Some((4, 9))
        );
        assert_eq!(
            short_hand_kind_counts(13, [7, 7], [12, 16], [3, 16], &[([7, 7], 14)]),
            None
        );
        // A minimum reservation alone misses the extra minor consumed by
        // the enlarged middle hand's unchanged allocation.
        assert_eq!(
            short_hand_kind_counts(
                13,
                [7, 7],
                [21, 21],
                [21, 21],
                &[([7, 7], 15), ([7, 7], 14)]
            ),
            Some((7, 6))
        );
        // The public seen-card partition can force the actual kind counts.
        assert_eq!(
            short_hand_kind_counts(13, [7, 7], [7, 6], [7, 6], &[]),
            Some((7, 6))
        );
        assert_eq!(
            short_hand_kind_counts(12, [7, 7], [7, 5], [7, 5], &[]),
            Some((7, 5))
        );
    }

    #[test]
    fn search_mode_round_trips_and_rejects_unknown_names() {
        for mode in [SearchMode::SimulationCapped, SearchMode::TimeBudgeted] {
            assert_eq!(SearchMode::parse(mode.as_str()), Some(mode));
        }
        assert_eq!(
            SearchMode::parse("simulations"),
            Some(SearchMode::SimulationCapped)
        );
        assert_eq!(SearchMode::parse("time"), Some(SearchMode::TimeBudgeted));
        assert_eq!(SearchMode::parse("adaptive"), None);
        assert_eq!(SearchMode::default(), SearchMode::SimulationCapped);
    }

    #[test]
    fn simulation_capped_searches_a_fixed_amount_and_is_reproducible() {
        let policy = MctsPolicy {
            simulations: 6,
            tree_depth: 2,
        };
        let run = |rng_seed: u64| {
            let game = Game::new(Config {
                players: 2,
                seed: 5,
                additional_action_space_enabled: false,
            });
            let obs = game.observation(game.public.active_player).unwrap();
            let legal = game.legal_spaces();
            let mut rng = ChaCha8Rng::seed_from_u64(rng_seed);
            let (space, outcome) = policy
                .select_with_limit(&obs, &legal, &mut rng, SearchLimit::Simulations(6))
                .unwrap();
            assert!(legal.contains(&space), "the choice must stay legal");
            (space, outcome)
        };
        let (first_space, first) = run(9);
        let (second_space, second) = run(9);
        assert_eq!(first_space, second_space, "fixed seed must be reproducible");
        assert_eq!(first.simulations_completed, second.simulations_completed);
        assert!(first.simulations_completed <= 6);
        assert_eq!(first.mode, SearchMode::SimulationCapped);
        assert!(!first.timed_out);
        assert_eq!(first.overshoot_ms, 0, "no deadline is applied in this mode");
    }

    #[test]
    fn time_budgeted_search_consumes_the_budget_instead_of_stopping_at_the_cap() {
        let game = Game::new(Config {
            players: 4,
            seed: 21,
            additional_action_space_enabled: false,
        });
        let obs = game.observation(game.public.active_player).unwrap();
        let legal = game.legal_spaces();
        assert!(legal.len() > 1);
        // `simulations` is only a safety cap in time-budgeted mode. Setting it
        // to 1 proves the budget, not the cap, decides when to stop.
        let policy = MctsPolicy {
            simulations: 1,
            tree_depth: 2,
        };
        // Use a generous 2 second budget to accommodate slow CI runners while
        // still verifying the budget (not the cap) controls the search.
        let budget = std::time::Duration::from_millis(2000);
        let mut rng = ChaCha8Rng::seed_from_u64(7);
        let (space, outcome) = policy
            .select_with_limit(
                &obs,
                &legal,
                &mut rng,
                SearchLimit::TimeBudget {
                    deadline: Instant::now() + budget,
                    max_simulations: 100_000,
                },
            )
            .unwrap();
        assert!(legal.contains(&space), "the choice must stay legal");
        assert_eq!(outcome.mode, SearchMode::TimeBudgeted);
        assert!(
            outcome.simulations_completed > 0,
            "the budget was not used for any simulation"
        );
        assert!(
            outcome.timed_out,
            "a budgeted search must report that the deadline ended it"
        );
        assert!(
            outcome.elapsed_ms >= 1500,
            "the deadline should end the search near the budget, got {}ms",
            outcome.elapsed_ms
        );
        assert!(
            outcome.overshoot_ms <= 2_000,
            "overshoot must stay within roughly one simulation, got {}ms",
            outcome.overshoot_ms
        );
    }

    #[test]
    fn a_longer_budget_completes_at_least_as_many_simulations() {
        let game = Game::new(Config {
            players: 2,
            seed: 33,
            additional_action_space_enabled: false,
        });
        let obs = game.observation(game.public.active_player).unwrap();
        let legal = game.legal_spaces();
        let policy = MctsPolicy {
            simulations: 1,
            tree_depth: 2,
        };
        let measure = |millis: u64| {
            let mut rng = ChaCha8Rng::seed_from_u64(11);
            policy
                .select_with_limit(
                    &obs,
                    &legal,
                    &mut rng,
                    SearchLimit::TimeBudget {
                        deadline: Instant::now() + std::time::Duration::from_millis(millis),
                        max_simulations: 100_000,
                    },
                )
                .unwrap()
                .1
                .simulations_completed
        };
        // Use generous budgets to avoid flakiness on loaded CI runners.
        // The test only asserts monotonicity (long >= short), not absolute counts.
        let short = measure(1000);
        let long = measure(3000);
        assert!(short > 0 && long > 0);
        assert!(
            long >= short,
            "a longer budget must not complete fewer simulations ({short} then {long})"
        );
    }

    #[test]
    fn an_already_spent_budget_returns_a_legal_fallback() {
        let game = Game::new(Config {
            players: 2,
            seed: 5,
            additional_action_space_enabled: false,
        });
        let obs = game.observation(game.public.active_player).unwrap();
        let legal = game.legal_spaces();
        let policy = MctsPolicy {
            simulations: 50,
            tree_depth: 2,
        };
        let mut rng = ChaCha8Rng::seed_from_u64(3);
        let (space, outcome) = policy
            .select_with_limit(
                &obs,
                &legal,
                &mut rng,
                SearchLimit::TimeBudget {
                    deadline: Instant::now(),
                    max_simulations: 100_000,
                },
            )
            .unwrap();
        assert!(legal.contains(&space), "fallback must stay legal");
        assert!(outcome.timed_out);
        assert!(outcome.used_fallback);
        assert_eq!(outcome.simulations_completed, 0);
        assert_eq!(outcome.mode, SearchMode::TimeBudgeted);
    }

    #[test]
    fn sampler_obeys_public_state_and_stage_boundaries() {
        let mut game = Game::new(Config::default());
        let obs = game.observation(game.public.active_player).unwrap();
        let mut rng = ChaCha8Rng::seed_from_u64(11);
        for _ in 0..20 {
            let sampled = sample_game(&obs, &mut rng).unwrap();
            assert_eq!(sampled.public, obs.public);
            sampled.validate().unwrap();
            assert_eq!(
                sampled.hidden_round_deck.len(),
                14 - obs.public.revealed.len()
            );
        }
        game.public.revealed.clear(); // changing public info changes what is sampled
        let original = sample_game(&obs, &mut rng).unwrap();
        assert_eq!(original.public.revealed.len(), 1);
    }

    #[test]
    fn sampler_keeps_own_hand_and_never_reads_real_opponent_hand() {
        use crate::cards::{verified_basic_card_set, CardKind};
        use rand::SeedableRng;

        let game = Game::with_cards(
            Config {
                seed: 40,
                ..Config::default()
            },
            verified_basic_card_set(2).unwrap(),
        )
        .unwrap();
        let observed = game.observation(0).unwrap();
        let mut changed_hidden = game.clone();
        let old_index = changed_hidden.cards.hands[1]
            .iter()
            .position(|id| {
                changed_hidden.card_set.definition(id).unwrap().kind == CardKind::MinorImprovement
            })
            .unwrap();
        let replacement = changed_hidden.cards.undealt[0].clone();
        let old = std::mem::replace(&mut changed_hidden.cards.hands[1][old_index], replacement);
        changed_hidden.cards.undealt[0] = old;
        changed_hidden.validate().unwrap();
        assert_eq!(changed_hidden.observation(0).unwrap(), observed);

        let mut first_rng = ChaCha8Rng::seed_from_u64(99);
        let mut second_rng = ChaCha8Rng::seed_from_u64(99);
        for _ in 0..5 {
            let first = sample_game(&observed, &mut first_rng).unwrap();
            let second =
                sample_game(&changed_hidden.observation(0).unwrap(), &mut second_rng).unwrap();
            first.validate().unwrap();
            second.validate().unwrap();
            assert_eq!(first.public, observed.public);
            assert_eq!(first.cards.hands[0], observed.hand);
            assert_eq!(first.cards, second.cards);
            assert_eq!(first.hidden_round_deck, second.hidden_round_deck);
        }
        assert_ne!(game.cards, changed_hidden.cards);
    }

    #[test]
    fn sampler_survives_a_publicly_played_card() {
        use crate::cards::verified_basic_card_set;
        use crate::engine::{Action, Detail};
        use rand::SeedableRng;

        let mut game = Game::with_cards(
            Config {
                seed: 33,
                ..Config::default()
            },
            verified_basic_card_set(2).unwrap(),
        )
        .unwrap();
        let acting = game.public.active_player;
        let card_id = game
            .observation(acting)
            .unwrap()
            .hand
            .into_iter()
            .find(|id| game.card_set.definition(id).unwrap().kind == CardKind::Occupation)
            .unwrap();
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation { card_id },
        })
        .unwrap();
        let obs = game.observation(game.public.active_player).unwrap();
        let mut rng = ChaCha8Rng::seed_from_u64(115);
        for _ in 0..3 {
            let simulated = sample_game(&obs, &mut rng).unwrap();
            simulated.validate().unwrap();
            assert_eq!(simulated.public, obs.public);
            assert_eq!(simulated.cards.hands[obs.player_id], obs.hand);
            assert_eq!(
                simulated
                    .cards
                    .hands
                    .iter()
                    .map(Vec::len)
                    .collect::<Vec<_>>(),
                obs.hand_counts
            );
        }
    }

    #[test]
    fn sampled_card_game_can_finish_a_real_rollout() {
        use crate::cards::verified_basic_card_set;
        use rand::SeedableRng;

        let game = Game::with_cards(
            Config {
                seed: 77,
                ..Config::default()
            },
            verified_basic_card_set(2).unwrap(),
        )
        .unwrap();
        let obs = game.observation(game.public.active_player).unwrap();
        let mut rng = ChaCha8Rng::seed_from_u64(5);
        let mut sampled = sample_game(&obs, &mut rng).unwrap();
        rollout(&mut sampled, &mut rng, None).unwrap();
        assert!(sampled.public.finished);
        assert_eq!(sampled.public.round, 14);
        sampled.validate().unwrap();
    }

    #[test]
    fn mcts_can_select_a_legal_move_with_private_cards() {
        use crate::cards::verified_basic_card_set;
        use rand::SeedableRng;

        let game = Game::with_cards(
            Config {
                seed: 52,
                ..Config::default()
            },
            verified_basic_card_set(2).unwrap(),
        )
        .unwrap();
        let obs = game.observation(game.public.active_player).unwrap();
        let legal = game.legal_spaces();
        let policy = MctsPolicy {
            simulations: 4,
            tree_depth: 2,
        };
        let mut rng_a = ChaCha8Rng::seed_from_u64(6);
        let mut rng_b = ChaCha8Rng::seed_from_u64(6);
        let selected = policy.select(&obs, &legal, &mut rng_a);
        assert_eq!(selected, policy.select(&obs, &legal, &mut rng_b));
        assert!(legal.contains(&selected.unwrap()));
    }

    #[test]
    fn score_margin_only_breaks_nearly_equal_win_rates() {
        let clear_winner = [
            (Space::Forest, (0.6, -10.0)),
            (Space::ClayPit, (0.5, 100.0)),
        ];
        assert_eq!(best_root_action(&clear_winner), Some(Space::Forest));
        let close = [(Space::Forest, (0.50, 4.0)), (Space::ClayPit, (0.51, 1.0))];
        assert_eq!(best_root_action(&close), Some(Space::Forest));
    }

    #[test]
    fn win_rate_tolerance_is_order_independent_and_anchored_to_best() {
        let scores = [
            (Space::Forest, (0.56, 1000.0)),
            (Space::ClayPit, (0.58, 50.0)),
            (Space::ReedBank, (0.60, -1.0)),
        ];
        assert_eq!(best_root_action(&scores), Some(Space::ClayPit));
        let reversed = scores.iter().copied().rev().collect::<Vec<_>>();
        assert_eq!(best_root_action(&reversed), Some(Space::ClayPit));
        assert_eq!(best_root_action(&[]), None);
    }

    #[test]
    fn returns_legal_and_seed_reproducible_choice() {
        for enabled in [false, true] {
            let game = Game::new(Config {
                players: 2,
                seed: 37,
                additional_action_space_enabled: enabled,
            });
            let legal = game.legal_spaces();
            let obs = game.observation(game.public.active_player).unwrap();
            let policy = MctsPolicy {
                simulations: 8,
                tree_depth: 2,
            };
            let mut a = ChaCha8Rng::seed_from_u64(23);
            let mut b = ChaCha8Rng::seed_from_u64(23);
            let one = policy.select(&obs, &legal, &mut a);
            let two = policy.select(&obs, &legal, &mut b);
            assert_eq!(one, two);
            assert!(legal.contains(&one.unwrap()));
        }
    }

    #[test]
    fn elapsed_budget_falls_back_to_a_legal_move() {
        let game = Game::new(Config {
            players: 4,
            seed: 9,
            additional_action_space_enabled: false,
        });
        let obs = game.observation(game.public.active_player).unwrap();
        let legal = game.legal_spaces();
        assert!(legal.len() > 1);
        let policy = MctsPolicy {
            simulations: 10_000,
            tree_depth: 2,
        };
        let mut rng = ChaCha8Rng::seed_from_u64(3);
        let (space, outcome) = policy
            .select_with_budget(&obs, &legal, &mut rng, Some(Instant::now()))
            .unwrap();
        assert!(legal.contains(&space), "fallback must stay legal");
        assert!(outcome.timed_out, "an elapsed deadline must be reported");
        assert_eq!(outcome.simulations_completed, 0);
        assert!(outcome.used_fallback);
    }

    #[test]
    fn rollout_stops_when_the_deadline_has_passed() {
        let game = Game::new(Config {
            players: 2,
            seed: 5,
            additional_action_space_enabled: false,
        });
        let mut rng = ChaCha8Rng::seed_from_u64(1);
        let obs = game.observation(game.public.active_player).unwrap();
        let mut sampled = sample_game(&obs, &mut rng).unwrap();
        assert!(
            !rollout(&mut sampled, &mut rng, Some(Instant::now())).unwrap(),
            "an elapsed deadline must abort the playout, not finish it"
        );
    }

    #[test]
    fn sample_game_keeps_multitype_undealt_unless_publicly_played() {
        use crate::cards::{card_definition, verified_basic_card_set};

        let mut set = verified_basic_card_set(2).unwrap();
        set.definitions.push(card_definition("D025").unwrap());
        let game = Game::with_cards(Config::default(), set).unwrap();
        let mut obs = game.observation(0).unwrap();
        let mut rng = ChaCha8Rng::seed_from_u64(42);
        let sampled = sample_game(&obs, &mut rng).unwrap();
        assert_eq!(sampled.cards.undealt.last().unwrap(), "D025");

        // D025 is worth zero points and consumes neither kind of hand slot.
        obs.public.players[1].played_cards.push("D025".into());
        let played = sample_game(&obs, &mut rng).unwrap();
        assert!(!played.cards.undealt.iter().any(|id| id == "D025"));
        assert_eq!(played.observation(0).unwrap(), obs);

        obs.public.players[1].played_cards.clear();

        let mut hand_obs = obs.clone();
        hand_obs.hand[0] = "D025".into();
        assert!(sample_game(&hand_obs, &mut rng).is_none());

        let mut discarded_obs = obs;
        discarded_obs.own_discarded = vec!["D025".into()];
        discarded_obs.discard_counts = vec![1, 0];
        discarded_obs.public.players[0].has_discarded_from_hand = true;
        assert!(sample_game(&discarded_obs, &mut rng).is_none());
    }

    /// Property test: current `sample_game` output distribution is fixed for a
    /// given observation and seed. This digest must stay identical after the
    /// Phase C replacement (SearchPosition direct construction).
    #[test]
    fn sample_game_distribution_digest_is_stable() {
        use crate::cards::verified_basic_card_set;
        use sha2::{Digest, Sha256};
        let game = Game::with_cards(
            Config {
                seed: 42,
                ..Config::default()
            },
            verified_basic_card_set(2).unwrap(),
        )
        .unwrap();
        let obs = game.observation(game.public.active_player).unwrap();
        let mut rng = ChaCha8Rng::seed_from_u64(0xCAFE_BABE_DEAD_BEEF);
        let mut hasher = Sha256::new();
        for _ in 0..64 {
            let sampled = sample_game(&obs, &mut rng).expect("sample_game must succeed");
            // Hash only the hidden partition + round deck; public is identical.
            let data = serde_json::to_vec(&(
                &sampled.cards.hands,
                &sampled.cards.undealt,
                &sampled.hidden_round_deck,
            ))
            .expect("serialize sampled");
            hasher.update(&data);
        }
        let digest = format!("{:x}", hasher.finalize());
        // This value was recorded from the current implementation.
        // DO NOT CHANGE unless the implementation is intentionally replaced.
        // Updated: added A077 Hod to verified_immediate_resource_cards (pool size 30->31)
        // Updated: added A051 Drift-Net Boat to verified_minor_worker_cards (pool size 31->32)
        // Updated: added A122 Pot-Hash Pfannkuchen to verified_worker_bonus_cards (pool size 32->33)
        // Updated: added E007/E008 to verified_immediate_resource_cards — E-prefixed cards are
        // excluded from the verified pool, so the sample_game distribution is unchanged.
        // Updated: added A042 Forest Lake Hut to verified_minor_worker_cards (pool size 33->34)
        // Updated: added A121 Brick Stamping to verified_minor_worker_cards (pool size 34->35)
        // Updated: added A118/A145/C066 to verified_round_and_harvest_cards (pool size 35->38)
        // Updated: PR #385 review fix (e) — A145 removed from the two-player
        // preset (spec eligibility "2": "no"), pool size 38->37.
        // Updated: StartRoundGainIf* wave — B114/A049/C067/D054 joined the
        // two-player preset (A157 stays out, 4 players only), pool size 37->41.
        // Updated: D026 大工の敷地 / E024 野心 added to the preset
        // (PR #501, intentional pool change: 45 -> 47 total cards).
        // Updated (PR #487 merge): C013 Wood Slide Hammer added to
        // verified_passive_cards — it enters the two-player preset for all
        // player counts (47 -> 48 total), shifting the sample_game
        // distribution (intentional: C013 is implemented).
        // Updated (union with PR #452): D081/B016/A037 joined
        // verified_round_and_harvest_cards and therefore the two-player
        // verified preset (48 -> 51 total); digest re-measured on the merge
        // tree.
        // Updated (PR #472 merge): A025 Bassinet / A026 Sleeping Corner /
        // A085 Homekeeper / A087 Conservator added to
        // verified_passive_cards — they enter the two-player preset for all
        // player counts (51 -> 55 total); digest re-measured on the merge
        // tree.
        // Updated (PR #671 merge): A040/B030/B038/B100 joined the two-player
        // verified preset via new_mechanism_card_definitions (55 -> 59 total);
        // digest re-measured on the merge tree.
        // #2161 removes the 3+ C141 from the two-player preset (59 -> 58).
        assert_eq!(
            digest, "afc3d7d5356802288076a9915d04be46e652edbcb386ceee1c0244491fa92a46",
            "sample_game distribution changed — update this test only if intentional"
        );
    }

    /// Compare two observations for public-information equality (shared by the
    /// sample_game acceptance tests below). The well-food schedule and the
    /// per-card use ledger are compared as part of `public` (Layer-0
    /// aggregation: they are canonical PublicState fields now).
    fn obs_eq_public(a: &Observation, b: &Observation) {
        assert_eq!(a.player_id, b.player_id);
        assert_eq!(a.public, b.public);
        assert_eq!(a.hand, b.hand);
        assert_eq!(a.hand_counts, b.hand_counts);
        assert_eq!(a.card_definitions, b.card_definitions);
    }

    /// Acceptance (c) + roundtrip: sample_game reconstructs a game whose
    /// Observation matches the original across several seeds and in-progress
    /// rounds. The loop really plays cards (Lessons -> PlayOccupation), so the
    /// reconstructed states include non-empty `played_cards`.
    #[test]
    fn sample_game_reconstructs_observation_roundtrip() {
        use crate::cards::verified_basic_card_set;
        use crate::engine::{Action, Detail};
        use rand::SeedableRng;
        use rand_chacha::ChaCha8Rng;

        // Test multiple seeds and multiple rounds.
        for seed in [1, 42, 99, 123, 456] {
            let mut game = Game::with_cards(
                Config {
                    seed,
                    ..Config::default()
                },
                verified_basic_card_set(2).unwrap(),
            )
            .unwrap();
            let mut played_cards_seen = false;

            // Play a few rounds to create in-progress states.
            for round in 1..=5 {
                // Get observation for current player and test roundtrip.
                let acting = game.public.active_player;
                let obs = game.observation(acting).unwrap();
                let mut rng = ChaCha8Rng::seed_from_u64(seed * 1000 + round);
                let sampled = sample_game(&obs, &mut rng).expect("sample_game must succeed");
                let reconstructed_obs = sampled.observation(acting).unwrap();
                obs_eq_public(&obs, &reconstructed_obs);
                if obs
                    .public
                    .players
                    .iter()
                    .any(|p| !p.played_cards.is_empty())
                {
                    played_cards_seen = true;
                }

                // Take a legal action to advance the game. Prefer really playing
                // a cost-free occupation at Lessons so `played_cards` grows;
                // otherwise fall back to DayLaborer or the first legal space.
                let legal = game.legal_spaces();
                if legal.is_empty() {
                    break;
                }
                let mut applied = false;
                if legal.contains(&Space::Lessons) {
                    let playable = obs.hand.iter().find(|id| {
                        game.card_set
                            .definition(id)
                            .is_some_and(|c| c.kind == CardKind::Occupation && c.cost.is_empty())
                    });
                    if let Some(card_id) = playable {
                        let play = Action {
                            space: Space::Lessons,
                            detail: Detail::PlayOccupation {
                                card_id: card_id.clone(),
                            },
                        };
                        if game.apply(play).is_ok() {
                            applied = true;
                        }
                    }
                }
                if !applied {
                    // A card-specific refusal (cost/prerequisite) must not end
                    // the loop: fall back to a plain legal action.
                    let space = legal
                        .iter()
                        .find(|&&s| s == Space::DayLaborer)
                        .copied()
                        .unwrap_or(legal[0]);
                    if game
                        .apply(Action {
                            space,
                            detail: Detail::None,
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            }
            assert!(
                played_cards_seen,
                "seed {seed}: the loop must reach a state with played cards"
            );
        }
    }

    /// Acceptance (a): a hand that grew beyond the standard `14 - played` count
    /// (an undealt card moved into a hand through [`CardZone::Hand`]) must
    /// reconstruct, because `hand_counts` is the information source, not a
    /// fixed 7 per kind. The previous fixed-7 reconstruction returned `None`
    /// for exactly this state.
    #[test]
    fn sample_game_restores_a_hand_larger_than_the_standard_deal() {
        use crate::card_zones::{move_card, validate_card_partition, CardMoveCtx, CardZone};
        use crate::cards::verified_basic_card_set;
        use rand::SeedableRng;
        use rand_chacha::ChaCha8Rng;

        let mut game = Game::with_cards(
            Config {
                seed: 8,
                ..Config::default()
            },
            verified_basic_card_set(2).unwrap(),
        )
        .unwrap();

        // Move one undealt occupation into player 1's hand. This is the engine's
        // own hand mutation (`hands[player].push` via move_card), so the running
        // invariants hold while hand_counts[1] leaves the standard 7+7 deal.
        let acquired = game
            .cards
            .undealt
            .iter()
            .find(|id| {
                game.card_set
                    .definition(id)
                    .is_some_and(|c| c.kind == CardKind::Occupation)
            })
            .cloned()
            .expect("the verified pool keeps undealt occupations");
        {
            let mut ctx = CardMoveCtx {
                cards: &mut game.cards,
                players: &mut game.public.players,
                improvement_market: &mut game.public.improvement_market,
            };
            move_card(
                &mut ctx,
                &acquired,
                CardZone::Undealt,
                CardZone::Hand { player: 1 },
            )
            .unwrap();
        }
        validate_card_partition(&game.card_set, &game.cards, &game.public.players).unwrap();

        let obs = game.observation(0).unwrap();
        assert_eq!(obs.hand_counts[1], 15, "the hand grew beyond 14 - played");
        assert_eq!(obs.public.players[1].played_cards.len(), 0);

        let mut rng = ChaCha8Rng::seed_from_u64(0xABCD_1234);
        let sampled = sample_game(&obs, &mut rng).expect("a grown hand must reconstruct");
        let reconstructed = sampled.observation(0).unwrap();
        obs_eq_public(&obs, &reconstructed);
        assert_eq!(
            sampled.cards.hands.iter().map(Vec::len).collect::<Vec<_>>(),
            obs.hand_counts,
            "the sampled hands must match the observed hand counts"
        );
        // The sampled position only owes the running invariants: the 7+7 count
        // is a setup property this legitimately-acquired card breaks.
        validate_card_partition(&sampled.card_set, &sampled.cards, &sampled.public.players)
            .unwrap();
    }

    /// Acceptance (b): a state with eight played occupations in front of one
    /// player (played > 7 for a single kind) must sample instead of being
    /// discarded, and the policy must turn it into completed simulations. The
    /// previous `checked_sub(7 - played)` reconstruction returned `None` here,
    /// which made `MctsPolicy` throw away every simulation.
    #[test]
    fn sample_game_survives_many_played_cards_and_the_policy_simulates() {
        use crate::card_zones::{move_card, validate_card_partition, CardMoveCtx, CardZone};
        use crate::cards::verified_basic_card_set;
        use rand::SeedableRng;
        use rand_chacha::ChaCha8Rng;

        let mut game = Game::with_cards(
            Config {
                seed: 7,
                ..Config::default()
            },
            verified_basic_card_set(2).unwrap(),
        )
        .unwrap();

        // Give the opponent an eighth occupation from the undealt pool, then
        // move all eight occupations from their hand to their played area —
        // a public state the engine can reach (play + acquisition), where
        // played(Occupation) = 8 exceeds the fixed 7.
        let eighth = game
            .cards
            .undealt
            .iter()
            .find(|id| {
                game.card_set
                    .definition(id)
                    .is_some_and(|c| c.kind == CardKind::Occupation)
            })
            .cloned()
            .expect("the verified pool keeps undealt occupations");
        {
            let mut ctx = CardMoveCtx {
                cards: &mut game.cards,
                players: &mut game.public.players,
                improvement_market: &mut game.public.improvement_market,
            };
            move_card(
                &mut ctx,
                &eighth,
                CardZone::Undealt,
                CardZone::Hand { player: 1 },
            )
            .unwrap();
        }
        // Now the opponent's hand holds eight occupations: move them all to the
        // played area through the canonical zone API.
        let played: Vec<String> = game.cards.hands[1]
            .iter()
            .filter(|id| {
                game.card_set
                    .definition(id)
                    .is_some_and(|c| c.kind == CardKind::Occupation)
            })
            .cloned()
            .collect();
        {
            let mut ctx = CardMoveCtx {
                cards: &mut game.cards,
                players: &mut game.public.players,
                improvement_market: &mut game.public.improvement_market,
            };
            for id in &played {
                move_card(
                    &mut ctx,
                    id,
                    CardZone::Hand { player: 1 },
                    CardZone::Played { player: 1 },
                )
                .unwrap();
            }
        }
        // Keep the card-points cache consistent with the direct zone move.
        let points: i32 = played
            .iter()
            .filter_map(|id| game.card_set.definition(id))
            .map(|c| c.points)
            .sum();
        game.public.players[1].card_points = points;
        validate_card_partition(&game.card_set, &game.cards, &game.public.players).unwrap();

        let obs = game.observation(0).unwrap();
        assert_eq!(
            played.len(),
            8,
            "the opponent really played eight occupations"
        );
        assert_eq!(obs.hand_counts[1], 7, "hand = 14 + 1 acquired - 8 played");
        assert_eq!(
            obs.public.players[1]
                .played_cards
                .iter()
                .filter(|id| game
                    .card_set
                    .definition(id)
                    .is_some_and(|c| c.kind == CardKind::Occupation))
                .count(),
            8
        );

        let mut rng = ChaCha8Rng::seed_from_u64(0x0F0F_0F0F);
        let sampled = sample_game(&obs, &mut rng)
            .expect("a state with played > 7 must sample, not return None");
        obs_eq_public(&obs, &sampled.observation(0).unwrap());
        validate_card_partition(&sampled.card_set, &sampled.cards, &sampled.public.players)
            .unwrap();

        // The policy must convert this state into simulations instead of the
        // simulations_completed = 0 fallback.
        let legal = game.legal_spaces();
        let policy = MctsPolicy {
            simulations: 6,
            tree_depth: 2,
        };
        let (_space, outcome) = policy
            .select_with_limit(&obs, &legal, &mut rng, SearchLimit::Simulations(6))
            .expect("the policy must select a legal move");
        assert!(
            outcome.simulations_completed > 0,
            "played >= 8 must feed the search instead of discarding every simulation"
        );
    }

    /// Test with well reservations (delayed_well / well_food_schedule).
    #[test]
    fn sample_game_reconstructs_well_reservations() {
        use crate::cards::verified_basic_card_set;
        use rand::SeedableRng;
        use rand_chacha::ChaCha8Rng;

        let mut game = Game::with_cards(
            Config {
                seed: 77,
                ..Config::default()
            },
            verified_basic_card_set(2).unwrap(),
        )
        .unwrap();

        // Install a reservation for round 3 in the exact shape a real Well
        // purchase produces (both maps written together, one recipient). A full
        // purchase path needs resource setup that is irrelevant to what this
        // test pins: sample_game must carry the schedule across the rebuild.
        game.delayed_well.entry(3).or_default().push(0);
        game.public.well_food_schedule.entry(3).or_default().push(0);

        let obs = game.observation(0).unwrap();
        assert!(obs.public.well_food_schedule.contains_key(&3));

        let mut rng = ChaCha8Rng::seed_from_u64(0xDEAD_BEEF);
        let sampled = sample_game(&obs, &mut rng).expect("sample_game must succeed");
        let reconstructed_obs = sampled.observation(0).unwrap();

        assert_eq!(
            reconstructed_obs.public.well_food_schedule,
            obs.public.well_food_schedule
        );
        assert_eq!(sampled.delayed_well, game.delayed_well);
        assert_eq!(
            sampled.public.well_food_schedule,
            game.public.well_food_schedule
        );
    }

    /// Acceptance (e): a synthetic `use_limit` card that is really played and
    /// really used this round (card_uses non-empty and exactly at its limit)
    /// must reconstruct with identical card_uses and limits. The sampled game's
    /// card_use_limits is derived from the card definitions, not copied from
    /// the observation mirror.
    #[test]
    fn sample_game_reconstructs_card_use_limits() {
        use crate::cards::{verified_basic_card_set, CardDefinition, CardEffect, CardSet};
        use crate::engine::{Action, Detail};
        use crate::model::Good;
        use rand::SeedableRng;
        use rand_chacha::ChaCha8Rng;

        // Synthetic card: fires on DayLaborer, at most once per round.
        let mut definitions = verified_basic_card_set(2).unwrap().definitions;
        definitions.push(CardDefinition {
            id: "TEST_LIMITED".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterWorkerGain {
                space: Space::DayLaborer,
                good: Good::Wood,
                amount: 1,
            }],
            use_limit: Some(1),
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        });
        let card_set = CardSet { definitions };

        // Explicit hands put TEST_LIMITED in player 0's hand and make them the
        // start player, so the real engine play path is exercised.
        let mut occupations: Vec<String> = card_set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation && c.id != "TEST_LIMITED")
            .map(|c| c.id.clone())
            .collect();
        let minors: Vec<String> = card_set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement)
            .map(|c| c.id.clone())
            .collect();
        let first_hand = [
            vec!["TEST_LIMITED".to_string()],
            occupations.drain(..6).collect(),
            minors[..7].to_vec(),
        ]
        .concat();
        let second_hand = [occupations.drain(..7).collect(), minors[7..14].to_vec()].concat();
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                seed: 88,
                ..Config::default()
            },
            card_set,
            vec![first_hand, second_hand],
            0,
        )
        .unwrap();

        // Round 1: play the limited card, let player 1 take a different space
        // (a space is usable once per round, so player 0 must not take
        // DayLaborer for them), then trigger the card once on DayLaborer. The
        // use ledger is still inside round 1, so card_uses is non-empty and
        // exactly at the declared limit.
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "TEST_LIMITED".into(),
            },
        })
        .unwrap();
        game.apply(Action {
            space: Space::GrainSeeds,
            detail: Detail::None,
        })
        .unwrap();
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();

        let obs = game.observation(0).unwrap();
        assert_eq!(
            obs.public
                .card_uses
                .get(&format!("TEST_LIMITED:{:?}", EventKind::WorkerPlaced)),
            Some(&1),
            "the card was really used once this round"
        );
        // The observation does not carry a limits mirror (Layer-0 aggregation);
        // the limit is derivable from the public card definitions alone.
        assert_eq!(
            obs.card_definitions
                .iter()
                .find(|c| c.id == "TEST_LIMITED")
                .and_then(|c| c.use_limit),
            Some(1)
        );

        let mut rng = ChaCha8Rng::seed_from_u64(0xBEEF_CAFE);
        let sampled = sample_game(&obs, &mut rng).expect("sample_game must succeed");
        let reconstructed_obs = sampled.observation(0).unwrap();

        obs_eq_public(&obs, &reconstructed_obs);
        assert_eq!(sampled.public.card_uses, game.public.card_uses);
        assert_eq!(
            sampled.card_use_limits, game.card_use_limits,
            "limits must derive from the card definitions identically"
        );
        sampled.validate().unwrap();

        // P2-A: card_use_limits is not observation state at all, so an
        // observation whose definitions still declare the limit always
        // reconstructs a Game with the declared limits — there is no mirror
        // that could go stale or be dropped.
        let mut rng2 = ChaCha8Rng::seed_from_u64(0xCAFE_0001);
        let sampled_stripped =
            sample_game(&obs, &mut rng2).expect("a definition-derived observation must sample");
        assert_eq!(
            sampled_stripped.card_use_limits.get("TEST_LIMITED"),
            Some(&1),
            "limits must come from CardDefinition::use_limit, not an observation mirror"
        );
    }

    /// Test that start_round transition preserves public rewards for well and
    /// limited cards (card_uses cleared, well_food_schedule mirror maintained).
    #[test]
    fn start_round_preserves_well_and_card_limits() {
        use crate::cards::verified_basic_card_set;
        use rand::SeedableRng;
        use rand_chacha::ChaCha8Rng;

        let mut game = Game::with_cards(
            Config {
                seed: 99,
                ..Config::default()
            },
            verified_basic_card_set(2).unwrap(),
        )
        .unwrap();

        // Set up well reservation for round 2.
        game.delayed_well.entry(2).or_default().push(0);
        game.public.well_food_schedule.entry(2).or_default().push(0);

        // Set up some card_uses (simulating a card was used this round).
        game.public
            .card_uses
            .insert(format!("TEST_CARD:{:?}", EventKind::RoundStart), 1);

        // Save card_use_limits before start_round.
        let card_use_limits_before = game.card_use_limits.clone();

        // Advance to round 2.
        game.start_round().expect("start_round must succeed");
        assert_eq!(game.public.round, 2);

        // Well food should have been granted.
        // Player 0 is start player with 2 initial food + 1 from well = 3.
        assert_eq!(game.public.players[0].supply.food, 2 + 1);

        // delayed_well and the public well_food_schedule for round 2 should be
        // consumed.
        assert!(!game.delayed_well.contains_key(&2));
        assert!(!game.public.well_food_schedule.contains_key(&2));

        // card_uses should be cleared at round boundary.
        assert!(game.public.card_uses.is_empty());

        // card_use_limits should persist unchanged.
        assert_eq!(game.card_use_limits, card_use_limits_before);

        // Acceptance (d) + round boundary: the post-start_round state round-trips
        // through sample_game — supply, public state and every Observation field
        // (well mirror consumed, card_uses cleared, limits intact) must match.
        let obs = game.observation(0).unwrap();
        assert!(obs.public.well_food_schedule.is_empty());
        let mut rng = ChaCha8Rng::seed_from_u64(0x5EED_0002);
        let sampled =
            sample_game(&obs, &mut rng).expect("the post-start_round state must reconstruct");
        obs_eq_public(&obs, &sampled.observation(0).unwrap());
        assert_eq!(sampled.public.players[0].supply.food, 2 + 1);
        sampled.validate().unwrap();
    }

    /// P3 invariant: a legacy save can carry a well_food_schedule entry whose
    /// delayed_well entry is already gone. start_round must still drop the
    /// schedule entry for the consumed round instead of feeding the orphan
    /// mirror forever, while a real paired reservation still grants its food.
    #[test]
    fn start_round_drops_an_orphan_well_schedule_entry() {
        use crate::cards::verified_basic_card_set;

        let mut game = Game::with_cards(
            Config {
                seed: 101,
                ..Config::default()
            },
            verified_basic_card_set(2).unwrap(),
        )
        .unwrap();
        // Orphan: schedule entry without a delayed_well twin (legacy save shape).
        game.public.well_food_schedule.entry(2).or_default().push(1);

        game.start_round().expect("start_round must succeed");
        assert_eq!(game.public.round, 2);
        assert!(
            !game.public.well_food_schedule.contains_key(&2),
            "the orphan schedule entry must be dropped unconditionally"
        );
        assert!(
            !game.delayed_well.contains_key(&2),
            "nothing may appear in delayed_well for a schedule-only entry"
        );
        // No grant may have fired from the orphan: both players keep their
        // initial food (start player 2, other 3).
        assert_eq!(game.public.players[0].supply.food, 2);
        assert_eq!(game.public.players[1].supply.food, 3);
    }

    #[test]
    fn template_sampling_matches_direct_sampling_bit_for_bit_across_variants() {
        use crate::cards::{
            card_set_for_game, verified_basic_card_set, CardDefinition, CardKind,
            PostPlayDestination,
        };

        // 1. Standard 2p/3p/4p pools (including MultiType cards in the full catalog).
        for players in 2..=4 {
            let card_set = card_set_for_game(players, true);
            let game = Game::with_cards(
                Config {
                    players,
                    seed: 700 + players as u64,
                    additional_action_space_enabled: false,
                },
                card_set,
            )
            .expect("valid game");
            let obs = game.observation(0).expect("obs");
            let template = SearchCardTemplate::from_observation(&obs);

            let mut rng_a = ChaCha8Rng::seed_from_u64(0xCAFE_0000 + players as u64);
            let mut rng_b = ChaCha8Rng::seed_from_u64(0xCAFE_0000 + players as u64);
            for _ in 0..8 {
                let direct_cards =
                    sample_private_cards_with_set(&obs, &mut rng_a, &template.card_set)
                        .expect("direct sample");
                let fast_cards = sample_private_cards_from_template(&template, &mut rng_b)
                    .expect("template sample");
                assert_eq!(fast_cards, direct_cards);
                assert_eq!(rng_a.gen::<u64>(), rng_b.gen::<u64>());
            }

            // Full sample_game parity (including unrevealed_by_stage round deck & state_hash).
            let mut full_a = ChaCha8Rng::seed_from_u64(0xBEEF_0000 + players as u64);
            let mut full_b = ChaCha8Rng::seed_from_u64(0xBEEF_0000 + players as u64);
            let g_direct = sample_game(&obs, &mut full_a).expect("direct sample_game");
            let g_template = template
                .sample_game(&mut full_b)
                .expect("template sample_game");
            assert_eq!(g_template.state_hash(), g_direct.state_hash());
            assert_eq!(g_template.hidden_round_deck, g_direct.hidden_round_deck);
            assert_eq!(g_template.cards, g_direct.cards);
            assert_eq!(full_a.gen::<u64>(), full_b.gen::<u64>());
        }

        // 2. Mid-game position with played cards, revealed round cards, observer
        // own_discarded, and opponent discard_counts > 0 (exercises hand.shuffle + split_off).
        let base_game = Game::with_cards(
            Config {
                players: 2,
                seed: 91,
                additional_action_space_enabled: false,
            },
            verified_basic_card_set(2).expect("2p pool"),
        )
        .expect("game");
        let base_obs = base_game.observation(0).expect("obs");

        let mut mid_obs = base_obs.clone();
        let played_card = mid_obs.hand.remove(0);
        let played_pts = mid_obs
            .card_definitions
            .iter()
            .find(|c| c.id == played_card)
            .expect("played def")
            .points;
        mid_obs.public.players[0].played_cards.push(played_card);
        mid_obs.public.players[0].card_points += played_pts;
        let own_disc = mid_obs.hand.remove(0);
        mid_obs.own_discarded = vec![own_disc];
        mid_obs.hand_counts = vec![mid_obs.hand.len(), base_obs.hand_counts[1] - 2];
        mid_obs.discard_counts = vec![1, 2];
        mid_obs.public.players[0].has_discarded_from_hand = true;
        mid_obs.public.players[1].has_discarded_from_hand = true;
        mid_obs.public.revealed.push(RoundCard::SheepMarket);
        mid_obs.public.revealed.push(RoundCard::Fencing);
        let mid_tpl = SearchCardTemplate::from_observation(&mid_obs);
        let mut mid_rng_a = ChaCha8Rng::seed_from_u64(0xD15C_A12D);
        let mut mid_rng_b = ChaCha8Rng::seed_from_u64(0xD15C_A12D);
        for _ in 0..8 {
            let direct_cards =
                sample_private_cards_with_set(&mid_obs, &mut mid_rng_a, &mid_tpl.card_set)
                    .expect("mid direct sample");
            let fast_cards = sample_private_cards_from_template(&mid_tpl, &mut mid_rng_b)
                .expect("mid template sample");
            assert_eq!(fast_cards, direct_cards);
            assert_eq!(mid_rng_a.gen::<u64>(), mid_rng_b.gen::<u64>());
        }

        // 3. Fail-closed cases: missing has_discarded_from_hand (observer & opponent),
        // wrong card_points, duplicate definitions, and MultiType in hand/discard.
        let mut rng_err = ChaCha8Rng::seed_from_u64(11);

        // Observer discard without has_discarded_from_hand must fail closed.
        let mut no_hist_obs = mid_obs.clone();
        no_hist_obs.public.players[0].has_discarded_from_hand = false;
        assert!(SearchCardTemplate::from_observation(&no_hist_obs)
            .sample_game(&mut rng_err)
            .is_none());

        // Opponent discard without has_discarded_from_hand must fail closed.
        let mut no_hist_opp = mid_obs.clone();
        no_hist_opp.public.players[1].has_discarded_from_hand = false;
        assert!(SearchCardTemplate::from_observation(&no_hist_opp)
            .sample_game(&mut rng_err)
            .is_none());

        // Wrong card_points must be rejected.
        let mut bad_points_obs = base_obs.clone();
        bad_points_obs.public.players[0].card_points += 5;
        assert!(SearchCardTemplate::from_observation(&bad_points_obs)
            .sample_game(&mut rng_err)
            .is_none());

        // Duplicate definition IDs must be rejected.
        let mut dup_def_obs = base_obs.clone();
        let dup = dup_def_obs.card_definitions[0].clone();
        dup_def_obs.card_definitions.push(dup);
        assert!(SearchCardTemplate::from_observation(&dup_def_obs)
            .sample_game(&mut rng_err)
            .is_none());

        // MultiType injected into own_discarded (with valid discard history) must fail closed.
        let mut mt_discard_obs = base_obs.clone();
        mt_discard_obs.card_definitions.push(CardDefinition {
            id: "MT_TEST".into(),
            kind: CardKind::MultiType,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
            use_limit: None,
        });
        mt_discard_obs.own_discarded = vec!["MT_TEST".into()];
        mt_discard_obs.discard_counts = vec![1, 0];
        mt_discard_obs.public.players[0].has_discarded_from_hand = true;
        assert!(SearchCardTemplate::from_observation(&mt_discard_obs)
            .sample_game(&mut rng_err)
            .is_none());

        // MultiType injected into obs.hand must also fail closed.
        let mut mt_hand_obs = base_obs.clone();
        mt_hand_obs.card_definitions.push(CardDefinition {
            id: "MT_HAND".into(),
            kind: CardKind::MultiType,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
            use_limit: None,
        });
        mt_hand_obs.hand.push("MT_HAND".into());
        mt_hand_obs.hand_counts[0] += 1;
        assert!(SearchCardTemplate::from_observation(&mt_hand_obs)
            .sample_game(&mut rng_err)
            .is_none());

        // 3. Cached observation reuse produces field-for-field identical Observation.
        let mut cache = None;
        for _ in 0..4 {
            let cached_obs = base_game
                .observation_cached(0, &mut cache)
                .expect("cached obs");
            let fresh_obs = base_game.observation(0).expect("fresh obs");
            assert_eq!(cached_obs, fresh_obs);
            base_game.recycle_observation_definitions(cached_obs, &mut cache);
        }
    }
}

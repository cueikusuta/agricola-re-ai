//! Shared foundation for Issue #106: card-synergy scoring and seat-rotated
//! 4-player draft + match evaluation harness.
//!
//! All draft and synergy calculations consume strictly public metadata
//! ([`DraftCardInfo`] and [`DraftObservation`]) without reading hidden hands,
//! deck order, or opponent secrets.

use crate::cards::{
    CardDefinition, CardEffect, CardKind as DefinitionKind, CardSet, PostPlayDestination,
};
use crate::draft::{
    cpu_pick, CardKind, Direction, DraftCardInfo, DraftMode, DraftObservation, DraftPhase,
    DraftRuleset, DraftSetup, DraftState,
};
use crate::draft_ai::{decision_rng, DraftAiKind};
use crate::draft_game::{card_catalog, pool_from_card_set, start_game_from_draft};
use crate::eval_harness::first_credit;
use crate::evaluation::EvaluationPolicy;
use crate::model::{Config, Good, House, Observation, Space};
use crate::policy::{play_to_end, CardChoiceDetails, GreedyPolicy, RandomPolicy, SpacePolicy};
use crate::score::standings_with_cards;
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Complementary strategic synergy axes derived purely from public card
/// metadata (`kind`, `points`, `cost`, `effect_tags`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardSynergyTag {
    GrainBakeSow,
    WoodFencePasture,
    ClayStoneRenovation,
    FoodEngine,
    OccupationTempo,
    BonusPointScaling,
}

impl CardSynergyTag {
    /// All supported synergy axes in deterministic order.
    pub fn all() -> [Self; 6] {
        [
            Self::GrainBakeSow,
            Self::WoodFencePasture,
            Self::ClayStoneRenovation,
            Self::FoodEngine,
            Self::OccupationTempo,
            Self::BonusPointScaling,
        ]
    }

    /// Within-axis cohesion weight applied when multiple cards share this axis.
    pub fn cohesion_weight(self) -> f64 {
        match self {
            Self::GrainBakeSow => 2.2,
            Self::WoodFencePasture => 2.0,
            Self::ClayStoneRenovation => 1.9,
            Self::FoodEngine => 2.4,
            Self::OccupationTempo => 1.6,
            Self::BonusPointScaling => 1.8,
        }
    }
}

/// Extract deterministic synergy axes for a card from public [`DraftCardInfo`].
///
/// Cards with no known effect tags, zero points, and no relevant cost cues
/// yield only `OccupationTempo` when they are occupations, or an empty vector
/// for neutral minor improvements.
pub fn extract_synergy_tags(card: &DraftCardInfo) -> Vec<CardSynergyTag> {
    let mut tags = Vec::new();
    let has_tag = |needles: &[&str]| {
        card.effect_tags
            .iter()
            .any(|tag| needles.iter().any(|needle| tag.contains(needle)))
    };
    let has_cost = |good: &str| card.cost.iter().any(|(name, qty)| name == good && *qty > 0);

    if has_tag(&["sow", "bake", "grain", "field", "plow", "crop"])
        || has_cost("grain")
        || has_cost("vegetable")
    {
        tags.push(CardSynergyTag::GrainBakeSow);
    }

    if has_tag(&["pasture", "fence", "stable", "animal"])
        || (card.kind == CardKind::MinorImprovement && has_cost("wood"))
    {
        tags.push(CardSynergyTag::WoodFencePasture);
    }

    if has_tag(&["renovat", "clay", "stone", "house", "room"])
        || has_cost("clay")
        || has_cost("stone")
    {
        tags.push(CardSynergyTag::ClayStoneRenovation);
    }

    if has_tag(&["food", "feeding", "harvest", "exchange", "cook"]) {
        tags.push(CardSynergyTag::FoodEngine);
    }

    if card.kind == CardKind::Occupation
        || has_tag(&[
            "occupation",
            "lessons",
            "start_round",
            "after_worker",
            "round_one",
            "remaining_rounds",
            "pass_left",
        ])
    {
        tags.push(CardSynergyTag::OccupationTempo);
    }

    if card.points >= 2
        || has_tag(&[
            "bonus",
            "points",
            "improvement",
            "per_count",
            "per_stored",
            "farmyard_full",
        ])
    {
        tags.push(CardSynergyTag::BonusPointScaling);
    }

    tags.sort();
    tags.dedup();
    tags
}

/// Complementary cross-axis synergy weight for two distinct axes.
pub fn pair_synergy_weight(a: CardSynergyTag, b: CardSynergyTag) -> f64 {
    if a == b {
        return a.cohesion_weight();
    }
    let (lo, hi) = if a < b { (a, b) } else { (b, a) };
    match (lo, hi) {
        (CardSynergyTag::GrainBakeSow, CardSynergyTag::FoodEngine) => 2.5,
        (CardSynergyTag::WoodFencePasture, CardSynergyTag::FoodEngine) => 2.2,
        (CardSynergyTag::ClayStoneRenovation, CardSynergyTag::BonusPointScaling) => 2.0,
        (CardSynergyTag::FoodEngine, CardSynergyTag::OccupationTempo) => 1.8,
        (CardSynergyTag::OccupationTempo, CardSynergyTag::BonusPointScaling) => 1.5,
        (CardSynergyTag::GrainBakeSow, CardSynergyTag::BonusPointScaling) => 1.4,
        (CardSynergyTag::WoodFencePasture, CardSynergyTag::ClayStoneRenovation) => 1.2,
        (CardSynergyTag::WoodFencePasture, CardSynergyTag::BonusPointScaling) => 1.2,
        (CardSynergyTag::GrainBakeSow, CardSynergyTag::OccupationTempo) => 1.0,
        (CardSynergyTag::ClayStoneRenovation, CardSynergyTag::FoodEngine) => 0.9,
        _ => 0.4,
    }
}

/// Summary of a hand's synergy composition and score decomposition.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SynergyProfile {
    pub card_count: usize,
    pub tag_counts: BTreeMap<CardSynergyTag, usize>,
    pub base_card_score: f64,
    pub axis_cohesion_score: f64,
    pub cross_axis_synergy_score: f64,
    pub total_score: f64,
    pub dominant_axes: Vec<CardSynergyTag>,
}

fn standalone_card_score(card: &DraftCardInfo) -> f64 {
    let cost_penalty: f64 = card
        .cost
        .iter()
        .map(|(good, qty)| {
            let unit = match good.as_str() {
                "stone" | "vegetable" => 1.2,
                "reed" | "grain" => 0.9,
                _ => 0.6,
            };
            unit * f64::from(*qty)
        })
        .sum();
    f64::from(card.points) * 3.0 + (card.effect_tags.len() as f64) * 1.1 - cost_penalty
}

/// Evaluate the synergy profile of a hand of cards from public metadata.
pub fn evaluate_hand_synergy(hand: &[DraftCardInfo]) -> SynergyProfile {
    let mut tag_counts: BTreeMap<CardSynergyTag, usize> = BTreeMap::new();
    let mut base_card_score = 0.0;

    for card in hand {
        base_card_score += standalone_card_score(card);
        for tag in extract_synergy_tags(card) {
            *tag_counts.entry(tag).or_insert(0) += 1;
        }
    }

    // Diminishing returns for additional cards on the same synergy axis:
    // 1st card establishes the axis (0 cohesion), 2nd adds 1.0x, 3rd adds 0.75x,
    // 4th adds 0.5x, and further cards add 0.25x each (capped at 6).
    let mut axis_cohesion_score = 0.0;
    for (&tag, &count) in &tag_counts {
        if count <= 1 {
            continue;
        }
        let capped = count.min(6);
        let mut factor = 0.0;
        for step in 2..=capped {
            factor += match step {
                2 => 1.0,
                3 => 0.75,
                4 => 0.5,
                _ => 0.25,
            };
        }
        axis_cohesion_score += factor * tag.cohesion_weight();
    }

    // Cross-axis complementarity over unordered pairs of distinct present axes.
    let present: Vec<(CardSynergyTag, usize)> = tag_counts.iter().map(|(&t, &c)| (t, c)).collect();
    let mut cross_axis_synergy_score = 0.0;
    for (idx, &(tag_a, count_a)) in present.iter().enumerate() {
        for &(tag_b, count_b) in present.iter().skip(idx + 1) {
            let depth = count_a.min(count_b).min(3) as f64;
            cross_axis_synergy_score += depth * pair_synergy_weight(tag_a, tag_b);
        }
    }

    let max_count = tag_counts.values().copied().max().unwrap_or(0);
    let dominant_axes = if max_count == 0 {
        Vec::new()
    } else {
        tag_counts
            .iter()
            .filter_map(|(&tag, &count)| if count == max_count { Some(tag) } else { None })
            .collect()
    };

    let total_score = base_card_score + axis_cohesion_score + cross_axis_synergy_score;
    SynergyProfile {
        card_count: hand.len(),
        tag_counts,
        base_card_score,
        axis_cohesion_score,
        cross_axis_synergy_score,
        total_score,
        dominant_axes,
    }
}

/// Marginal synergy value of adding `candidate` to `current_hand`.
///
/// Defined as `evaluate_hand_synergy(current_hand + candidate).total_score -
/// evaluate_hand_synergy(current_hand).total_score`.
pub fn evaluate_card_marginal_synergy(
    current_hand: &[DraftCardInfo],
    candidate: &DraftCardInfo,
) -> f64 {
    let before = evaluate_hand_synergy(current_hand).total_score;
    let mut extended = Vec::with_capacity(current_hand.len() + 1);
    extended.extend_from_slice(current_hand);
    extended.push(candidate.clone());
    let after = evaluate_hand_synergy(&extended).total_score;
    after - before
}

/// Rank offered draft candidates of `kind` from a public [`DraftObservation`]
/// using marginal synergy against the viewer's already-picked cards.
///
/// Ties preserve the offered order so ranking is strictly deterministic.
pub fn rank_draft_candidates_with_synergy(
    obs: &DraftObservation,
    kind: CardKind,
) -> Vec<(String, f64)> {
    let offered = match kind {
        CardKind::Occupation => &obs.offered_occupation,
        CardKind::MinorImprovement => &obs.offered_minor,
    };
    let current_hand: Vec<DraftCardInfo> = obs
        .own_picked
        .iter()
        .filter_map(|id| obs.card_info(id).cloned())
        .collect();

    let mut ranked: Vec<(usize, String, f64)> = offered
        .iter()
        .enumerate()
        .map(|(index, id)| {
            let score = match obs.card_info(id) {
                Some(info) => evaluate_card_marginal_synergy(&current_hand, info),
                None => 0.0,
            };
            (index, id.clone(), score)
        })
        .collect();

    ranked.sort_by(|a, b| b.2.total_cmp(&a.2).then_with(|| a.0.cmp(&b.0)));
    ranked
        .into_iter()
        .map(|(_, id, score)| (id, score))
        .collect()
}

/// Draft policy selector supported by the seat-rotated synergy harness.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DraftPolicyChoice {
    Random,
    CardValue,
    LegacySynergy,
    AxisSynergy,
}

impl DraftPolicyChoice {
    fn to_baseline_ai(self) -> Option<DraftAiKind> {
        match self {
            Self::Random => Some(DraftAiKind::Random),
            Self::CardValue => Some(DraftAiKind::CardValue),
            Self::LegacySynergy => Some(DraftAiKind::Synergy),
            Self::AxisSynergy => None,
        }
    }
}

/// In-game action-space policy selector for seat-rotated match evaluation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MatchPlayPolicy {
    Random,
    Greedy,
    Eval,
}

/// Configuration for a 4-player (or N-player) seat-rotated draft + card-synergy
/// evaluation run.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SynergyMatchConfig {
    pub players: usize,
    pub seeds: Vec<u64>,
    pub draft_mode: DraftMode,
    pub baseline_draft: DraftPolicyChoice,
    pub candidate_draft: DraftPolicyChoice,
    pub baseline_play: MatchPlayPolicy,
    pub candidate_play: MatchPlayPolicy,
}

impl SynergyMatchConfig {
    /// Standard 4-player 10-7 simultaneous draft configuration comparing
    /// standalone `CardValue` drafting against `AxisSynergy` drafting under
    /// deterministic `Greedy` play.
    pub fn default_4p(seeds: Vec<u64>) -> Self {
        Self {
            players: 4,
            seeds,
            draft_mode: DraftMode::Draft10_7Simultaneous,
            baseline_draft: DraftPolicyChoice::CardValue,
            candidate_draft: DraftPolicyChoice::AxisSynergy,
            baseline_play: MatchPlayPolicy::Greedy,
            candidate_play: MatchPlayPolicy::Greedy,
        }
    }

    /// Validate configuration invariants before running any matches.
    pub fn validate(&self) -> Result<(), String> {
        if !(2..=4).contains(&self.players) {
            return Err(format!(
                "players must be between 2 and 4, got {}",
                self.players
            ));
        }
        if self.seeds.is_empty() {
            return Err("at least one deterministic seed is required".into());
        }
        Ok(())
    }
}

/// Summary statistics with a 95% normal-approximation confidence interval.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ConfidenceInterval {
    pub mean: f64,
    pub std_dev: f64,
    pub standard_error: f64,
    pub ci95_low: f64,
    pub ci95_high: f64,
    pub sample_count: usize,
}

/// Compute mean, sample standard deviation, standard error, and 95% CI.
pub fn compute_confidence_interval(values: &[f64]) -> ConfidenceInterval {
    let n = values.len();
    if n == 0 {
        return ConfidenceInterval {
            mean: 0.0,
            std_dev: 0.0,
            standard_error: 0.0,
            ci95_low: 0.0,
            ci95_high: 0.0,
            sample_count: 0,
        };
    }
    let mean = values.iter().sum::<f64>() / (n as f64);
    if n == 1 {
        return ConfidenceInterval {
            mean,
            std_dev: 0.0,
            standard_error: 0.0,
            ci95_low: mean,
            ci95_high: mean,
            sample_count: 1,
        };
    }
    let variance = values
        .iter()
        .map(|v| {
            let diff = v - mean;
            diff * diff
        })
        .sum::<f64>()
        / ((n - 1) as f64);
    let std_dev = variance.sqrt();
    let standard_error = std_dev / (n as f64).sqrt();
    let half_width = 1.96 * standard_error;
    ConfidenceInterval {
        mean,
        std_dev,
        standard_error,
        ci95_low: mean - half_width,
        ci95_high: mean + half_width,
        sample_count: n,
    }
}

/// Paired baseline vs candidate outcome for one `(seed, focus_seat)` rotation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SeatRotationOutcome {
    pub seed: u64,
    pub focus_seat: usize,
    pub baseline_score: i32,
    pub candidate_score: i32,
    pub score_delta: f64,
    pub baseline_rank: usize,
    pub candidate_rank: usize,
    /// Positive when candidate finishes in a better (numerically smaller) rank.
    pub rank_delta: f64,
    pub baseline_first_credit: f64,
    pub candidate_first_credit: f64,
    pub first_credit_delta: f64,
    pub baseline_hand_synergy: f64,
    pub candidate_hand_synergy: f64,
    pub hand_synergy_delta: f64,
}

/// Per-seat summary across all evaluated seeds to surface seat-order bias.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SeatSummary {
    pub seat: usize,
    pub games: usize,
    pub mean_score_delta: f64,
    pub mean_first_credit_delta: f64,
    pub mean_rank_delta: f64,
    pub mean_hand_synergy_delta: f64,
}

/// Aggregate JSON-serializable report from [`run_seat_rotated_synergy_eval`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SynergyEvalReport {
    pub config: SynergyMatchConfig,
    pub total_paired_games: usize,
    pub baseline_mean_score: f64,
    pub candidate_mean_score: f64,
    pub score_delta_ci: ConfidenceInterval,
    pub baseline_first_rate: f64,
    pub candidate_first_rate: f64,
    pub first_rate_delta_ci: ConfidenceInterval,
    pub baseline_mean_rank: f64,
    pub candidate_mean_rank: f64,
    pub rank_delta_ci: ConfidenceInterval,
    pub hand_synergy_delta_ci: ConfidenceInterval,
    pub per_seat: Vec<SeatSummary>,
    pub outcomes: Vec<SeatRotationOutcome>,
}

struct SeatMatchPolicy {
    focus_seat: usize,
    focus_policy: MatchPlayPolicy,
    opponent_policy: MatchPlayPolicy,
}

impl SpacePolicy for SeatMatchPolicy {
    fn select(&self, obs: &Observation, legal: &[Space], rng: &mut ChaCha8Rng) -> Option<Space> {
        let policy = if obs.player_id == self.focus_seat {
            self.focus_policy
        } else {
            self.opponent_policy
        };
        match policy {
            MatchPlayPolicy::Random => RandomPolicy.select(obs, legal, rng),
            MatchPlayPolicy::Greedy => GreedyPolicy.select(obs, legal, rng),
            MatchPlayPolicy::Eval => EvaluationPolicy.select(obs, legal, rng),
        }
    }
}

struct EvalContext<'a> {
    setup: &'a DraftSetup,
    card_set: &'a CardSet,
    catalog: &'a [DraftCardInfo],
    catalog_by_id: &'a BTreeMap<String, DraftCardInfo>,
    game_seed: u64,
}

fn pick_seven_axis_synergy(obs: &DraftObservation, kind: CardKind) -> Result<Vec<String>, String> {
    let offered = match kind {
        CardKind::Occupation => &obs.offered_occupation,
        CardKind::MinorImprovement => &obs.offered_minor,
    };
    if offered.len() < 7 {
        return Err(format!(
            "axis synergy choice needs at least 7 offered {} cards",
            kind.as_str()
        ));
    }
    let mut remaining = offered.clone();
    let mut chosen_ids = Vec::with_capacity(7);
    let mut chosen_infos: Vec<DraftCardInfo> = obs
        .own_picked
        .iter()
        .filter_map(|id| obs.card_info(id).cloned())
        .collect();

    for _ in 0..7 {
        let mut best_idx = 0;
        let mut best_score = f64::NEG_INFINITY;
        for (idx, id) in remaining.iter().enumerate() {
            let score = match obs.card_info(id) {
                Some(info) => evaluate_card_marginal_synergy(&chosen_infos, info),
                None => 0.0,
            };
            if score > best_score {
                best_score = score;
                best_idx = idx;
            }
        }
        let picked_id = remaining.remove(best_idx);
        if let Some(info) = obs.card_info(&picked_id) {
            chosen_infos.push(info.clone());
        }
        chosen_ids.push(picked_id);
    }
    Ok(chosen_ids)
}

fn decide_axis_synergy_pick(
    obs: &DraftObservation,
) -> Result<(Option<String>, Option<String>), String> {
    if obs.phase != DraftPhase::Drafting {
        return Err("draft is not in picking phase".into());
    }
    match obs.mode {
        DraftMode::Draft10_7Simultaneous => {
            let occ = rank_draft_candidates_with_synergy(obs, CardKind::Occupation)
                .into_iter()
                .next()
                .map(|(id, _)| id)
                .ok_or_else(|| "no offered occupation candidates".to_owned())?;
            let minor = rank_draft_candidates_with_synergy(obs, CardKind::MinorImprovement)
                .into_iter()
                .next()
                .map(|(id, _)| id)
                .ok_or_else(|| "no offered minor candidates".to_owned())?;
            Ok((Some(occ), Some(minor)))
        }
        DraftMode::Draft77 => match obs.active_kind {
            Some(CardKind::Occupation) => {
                let occ = rank_draft_candidates_with_synergy(obs, CardKind::Occupation)
                    .into_iter()
                    .next()
                    .map(|(id, _)| id)
                    .ok_or_else(|| "no offered occupation candidates".to_owned())?;
                Ok((Some(occ), None))
            }
            Some(CardKind::MinorImprovement) => {
                let minor = rank_draft_candidates_with_synergy(obs, CardKind::MinorImprovement)
                    .into_iter()
                    .next()
                    .map(|(id, _)| id)
                    .ok_or_else(|| "no offered minor candidates".to_owned())?;
                Ok((None, Some(minor)))
            }
            None => Err("draft round has no active kind".into()),
        },
        _ => Err("draft mode does not use round picks".into()),
    }
}

fn run_draft_with_policies(
    setup: &DraftSetup,
    seat_policies: &[DraftPolicyChoice],
    catalog: &[DraftCardInfo],
) -> Result<DraftState, String> {
    if seat_policies.len() != setup.player_count {
        return Err("seat draft policy list must match player count".into());
    }
    let mut state = setup.start()?;
    match state.mode {
        DraftMode::Deal7 => return Ok(state),
        DraftMode::Choose10_7 => {
            for (seat, &policy) in seat_policies.iter().enumerate() {
                let token = state.current_token();
                let obs = state.observe_with_catalog(seat, token, catalog)?;
                let (occupations, minors) = match policy.to_baseline_ai() {
                    Some(ai) => {
                        let decision =
                            ai.decide_choice(&obs, &mut decision_rng(setup.seed, seat, token, ai))?;
                        (decision.occupations, decision.minors)
                    }
                    None => (
                        pick_seven_axis_synergy(&obs, CardKind::Occupation)?,
                        pick_seven_axis_synergy(&obs, CardKind::MinorImprovement)?,
                    ),
                };
                state
                    .commit_choice(seat, token, occupations, minors)
                    .map_err(|e| e.to_string())?;
            }
            return Ok(state);
        }
        DraftMode::Draft77 | DraftMode::Draft10_7Simultaneous | DraftMode::Draft10_7Sequential => {}
    }

    let mut guard = 0usize;
    while !state.is_complete() {
        guard += 1;
        if guard > 128 {
            return Err("draft did not terminate within 128 rounds".into());
        }
        let token = state.current_token();
        for (seat, &policy) in seat_policies.iter().enumerate() {
            let obs = state.observe_with_catalog(seat, token, catalog)?;
            let pick = match policy.to_baseline_ai() {
                Some(ai) => ai
                    .decide_pick(&obs, &mut decision_rng(setup.seed, seat, token, ai))
                    .map(|d| (d.occupation, d.minor)),
                None => decide_axis_synergy_pick(&obs),
            };
            let committed = match pick {
                Ok((occ, minor)) => state
                    .commit_pick(seat, token, occ, minor)
                    .map_err(|e| e.to_string()),
                Err(err) => Err(err),
            };
            if committed.is_err() {
                let fallback = cpu_pick(&obs)?;
                state
                    .commit_pick(seat, token, fallback.occupation, fallback.minor)
                    .map_err(|e| e.to_string())?;
            }
        }
    }
    Ok(state)
}

fn hand_synergy_for_seat(
    state: &DraftState,
    seat: usize,
    catalog_by_id: &BTreeMap<String, DraftCardInfo>,
) -> Result<f64, String> {
    let (occupations, minors) = state
        .final_hands()
        .into_iter()
        .nth(seat)
        .ok_or_else(|| format!("missing drafted hand for seat {seat}"))?;
    let cards: Vec<DraftCardInfo> = occupations
        .into_iter()
        .chain(minors)
        .filter_map(|id| catalog_by_id.get(&id).cloned())
        .collect();
    Ok(evaluate_hand_synergy(&cards).total_score)
}

struct ArmResult {
    score: i32,
    rank: usize,
    first_credit: f64,
    hand_synergy: f64,
}

fn run_single_arm(
    ctx: &EvalContext<'_>,
    seat_draft_policies: &[DraftPolicyChoice],
    focus_seat: usize,
    focus_play: MatchPlayPolicy,
    opponent_play: MatchPlayPolicy,
) -> Result<ArmResult, String> {
    let draft_state = run_draft_with_policies(ctx.setup, seat_draft_policies, ctx.catalog)?;
    let hand_synergy = hand_synergy_for_seat(&draft_state, focus_seat, ctx.catalog_by_id)?;
    let game_config = Config {
        seed: ctx.game_seed,
        additional_action_space_enabled: false,
        players: ctx.setup.player_count,
    };
    let mut game = start_game_from_draft(&draft_state, ctx.card_set.clone(), game_config)?;
    let policy = SeatMatchPolicy {
        focus_seat,
        focus_policy: focus_play,
        opponent_policy: opponent_play,
    };
    play_to_end(&mut game, &policy, &CardChoiceDetails)?;
    let standings = standings_with_cards(&game.public.players, &game.card_set);
    let score = standings
        .scores
        .get(focus_seat)
        .map(|s| s.total)
        .ok_or_else(|| format!("missing final score for seat {focus_seat}"))?;
    let rank = standings
        .rank
        .get(focus_seat)
        .copied()
        .ok_or_else(|| format!("missing final rank for seat {focus_seat}"))?;
    let credit = first_credit(&standings.rank, focus_seat)?;
    Ok(ArmResult {
        score,
        rank,
        first_credit: credit,
        hand_synergy,
    })
}

/// Run the symmetric all-baseline mirror game once per seed and extract each
/// seat's `ArmResult`. Because all seats share `baseline_draft` and
/// `baseline_play`, the draft and play trajectories are identical for every
/// `focus_seat` in `0..player_count`.
fn run_baseline_seed(
    ctx: &EvalContext<'_>,
    baseline_draft: DraftPolicyChoice,
    baseline_play: MatchPlayPolicy,
) -> Result<Vec<ArmResult>, String> {
    let player_count = ctx.setup.player_count;
    let baseline_draft_seats = vec![baseline_draft; player_count];
    let draft_state = run_draft_with_policies(ctx.setup, &baseline_draft_seats, ctx.catalog)?;
    let game_config = Config {
        seed: ctx.game_seed,
        additional_action_space_enabled: false,
        players: player_count,
    };
    let mut game = start_game_from_draft(&draft_state, ctx.card_set.clone(), game_config)?;
    let policy = SeatMatchPolicy {
        focus_seat: 0,
        focus_policy: baseline_play,
        opponent_policy: baseline_play,
    };
    play_to_end(&mut game, &policy, &CardChoiceDetails)?;
    let standings = standings_with_cards(&game.public.players, &game.card_set);
    let mut results = Vec::with_capacity(player_count);
    for focus_seat in 0..player_count {
        let hand_synergy = hand_synergy_for_seat(&draft_state, focus_seat, ctx.catalog_by_id)?;
        let score = standings
            .scores
            .get(focus_seat)
            .map(|s| s.total)
            .ok_or_else(|| format!("missing final score for seat {focus_seat}"))?;
        let rank = standings
            .rank
            .get(focus_seat)
            .copied()
            .ok_or_else(|| format!("missing final rank for seat {focus_seat}"))?;
        let credit = first_credit(&standings.rank, focus_seat)?;
        results.push(ArmResult {
            score,
            rank,
            first_credit: credit,
            hand_synergy,
        });
    }
    Ok(results)
}

/// Run a paired, seat-rotated draft + match evaluation across all seeds in
/// `config.seeds` and all seats `0..config.players`.
///
/// For each `(seed, focus_seat)` pair:
///
/// - **Baseline arm**: all seats use `config.baseline_draft` and
///   `config.baseline_play`.
/// - **Candidate arm**: `focus_seat` uses `config.candidate_draft` and
///   `config.candidate_play`, while all other seats keep the baseline policies,
///   on the exact same draft deal and game seed.
pub fn run_seat_rotated_synergy_eval(
    config: &SynergyMatchConfig,
    card_set: &CardSet,
) -> Result<SynergyEvalReport, String> {
    config.validate()?;
    card_set.validate(config.players)?;

    let pool = pool_from_card_set(card_set);
    let catalog = card_catalog(card_set);
    let catalog_by_id: BTreeMap<String, DraftCardInfo> = catalog
        .iter()
        .map(|info| (info.id.clone(), info.clone()))
        .collect();

    let total_pairs = config.seeds.len() * config.players;
    let mut outcomes = Vec::with_capacity(total_pairs);

    for &seed in &config.seeds {
        let setup = DraftSetup {
            mode: config.draft_mode,
            ruleset: DraftRuleset::explicit(
                "synergy-eval-right-v1",
                Direction::Right,
                Direction::Right,
                true,
            ),
            pool: pool.clone(),
            player_count: config.players,
            seed,
            deck_version: "synergy-eval-v1".into(),
        };
        setup.validate()?;

        let game_seed = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xA5A5_5A5A;
        let ctx = EvalContext {
            setup: &setup,
            card_set,
            catalog: &catalog,
            catalog_by_id: &catalog_by_id,
            game_seed,
        };
        let baseline_results =
            run_baseline_seed(&ctx, config.baseline_draft, config.baseline_play)?;

        for (focus_seat, baseline) in baseline_results.into_iter().enumerate() {
            let mut candidate_draft_seats = vec![config.baseline_draft; config.players];
            candidate_draft_seats[focus_seat] = config.candidate_draft;

            let candidate = run_single_arm(
                &ctx,
                &candidate_draft_seats,
                focus_seat,
                config.candidate_play,
                config.baseline_play,
            )?;

            let score_delta = f64::from(candidate.score - baseline.score);
            let rank_delta = (baseline.rank as f64) - (candidate.rank as f64);
            let first_credit_delta = candidate.first_credit - baseline.first_credit;
            let hand_synergy_delta = candidate.hand_synergy - baseline.hand_synergy;

            outcomes.push(SeatRotationOutcome {
                seed,
                focus_seat,
                baseline_score: baseline.score,
                candidate_score: candidate.score,
                score_delta,
                baseline_rank: baseline.rank,
                candidate_rank: candidate.rank,
                rank_delta,
                baseline_first_credit: baseline.first_credit,
                candidate_first_credit: candidate.first_credit,
                first_credit_delta,
                baseline_hand_synergy: baseline.hand_synergy,
                candidate_hand_synergy: candidate.hand_synergy,
                hand_synergy_delta,
            });
        }
    }

    let n = outcomes.len() as f64;
    let baseline_mean_score = outcomes
        .iter()
        .map(|o| f64::from(o.baseline_score))
        .sum::<f64>()
        / n;
    let candidate_mean_score = outcomes
        .iter()
        .map(|o| f64::from(o.candidate_score))
        .sum::<f64>()
        / n;
    let baseline_first_rate = outcomes
        .iter()
        .map(|o| o.baseline_first_credit)
        .sum::<f64>()
        / n;
    let candidate_first_rate = outcomes
        .iter()
        .map(|o| o.candidate_first_credit)
        .sum::<f64>()
        / n;
    let baseline_mean_rank = outcomes.iter().map(|o| o.baseline_rank as f64).sum::<f64>() / n;
    let candidate_mean_rank = outcomes
        .iter()
        .map(|o| o.candidate_rank as f64)
        .sum::<f64>()
        / n;

    let score_deltas: Vec<f64> = outcomes.iter().map(|o| o.score_delta).collect();
    let first_deltas: Vec<f64> = outcomes.iter().map(|o| o.first_credit_delta).collect();
    let rank_deltas: Vec<f64> = outcomes.iter().map(|o| o.rank_delta).collect();
    let synergy_deltas: Vec<f64> = outcomes.iter().map(|o| o.hand_synergy_delta).collect();

    let mut per_seat = Vec::with_capacity(config.players);
    for seat in 0..config.players {
        let seat_rows: Vec<&SeatRotationOutcome> =
            outcomes.iter().filter(|o| o.focus_seat == seat).collect();
        let count = seat_rows.len();
        let denom = count.max(1) as f64;
        per_seat.push(SeatSummary {
            seat,
            games: count,
            mean_score_delta: seat_rows.iter().map(|o| o.score_delta).sum::<f64>() / denom,
            mean_first_credit_delta: seat_rows.iter().map(|o| o.first_credit_delta).sum::<f64>()
                / denom,
            mean_rank_delta: seat_rows.iter().map(|o| o.rank_delta).sum::<f64>() / denom,
            mean_hand_synergy_delta: seat_rows.iter().map(|o| o.hand_synergy_delta).sum::<f64>()
                / denom,
        });
    }

    Ok(SynergyEvalReport {
        config: config.clone(),
        total_paired_games: outcomes.len(),
        baseline_mean_score,
        candidate_mean_score,
        score_delta_ci: compute_confidence_interval(&score_deltas),
        baseline_first_rate,
        candidate_first_rate,
        first_rate_delta_ci: compute_confidence_interval(&first_deltas),
        baseline_mean_rank,
        candidate_mean_rank,
        rank_delta_ci: compute_confidence_interval(&rank_deltas),
        hand_synergy_delta_ci: compute_confidence_interval(&synergy_deltas),
        per_seat,
        outcomes,
    })
}

/// Synthetic 40+40 fixture card set with diverse implemented effects across
/// synergy axes for deterministic 4-player draft + synergy evaluation tests.
///
/// Ids are prefixed `SYN-FIX-` so this fixture can never be confused with the
/// officially verified card pool.
pub fn synergy_fixture_4p_card_set() -> Result<CardSet, String> {
    let mut definitions = Vec::with_capacity(80);
    for idx in 0..40 {
        let occ_effects = match idx % 5 {
            0 => vec![CardEffect::AfterHarvestBakeGain { amount: 1 }],
            1 => vec![CardEffect::AfterWorkerGain {
                space: Space::Forest,
                good: Good::Wood,
                amount: 1,
            }],
            2 => vec![CardEffect::AfterClayConstructionGain {
                good: Good::Food,
                amount: 1,
            }],
            3 => vec![CardEffect::StartRoundGain {
                good: Good::Food,
                amount: 1,
                house: None,
                rooms: None,
            }],
            _ => vec![CardEffect::OnPlayGain {
                good: Good::Grain,
                amount: 1,
            }],
        };
        definitions.push(CardDefinition {
            id: format!("SYN-FIX-OCC-{idx:02}"),
            kind: DefinitionKind::Occupation,
            cost: Vec::new(),
            points: if idx % 4 == 0 { 1 } else { 0 },
            effects: occ_effects,
            use_limit: None,
            post_play: PostPlayDestination::PlayedArea,
        });

        let (minor_cost, minor_points, minor_effects) = match idx % 5 {
            0 => (
                vec![(Good::Grain, 1)],
                1,
                vec![CardEffect::AfterHarvestBakeGain { amount: 1 }],
            ),
            1 => (
                vec![(Good::Wood, 1)],
                1,
                vec![CardEffect::OnPlayGain {
                    good: Good::Food,
                    amount: 2,
                }],
            ),
            2 => (
                vec![(Good::Clay, 1)],
                2,
                vec![CardEffect::OnPlayGainIfHouse {
                    house: House::Clay,
                    rooms: 2,
                    good: Good::Food,
                    amount: 2,
                }],
            ),
            3 => (
                vec![(Good::Wood, 1)],
                2,
                vec![CardEffect::HarvestFieldGainPointsIfFarmyardFull {
                    points_per_vegetable: 1,
                }],
            ),
            _ => (
                vec![(Good::Food, 1)],
                0,
                vec![CardEffect::OnPlayGain {
                    good: Good::Clay,
                    amount: 1,
                }],
            ),
        };
        definitions.push(CardDefinition {
            id: format!("SYN-FIX-MIN-{idx:02}"),
            kind: DefinitionKind::MinorImprovement,
            cost: minor_cost,
            points: minor_points,
            effects: minor_effects,
            use_limit: None,
            post_play: PostPlayDestination::PlayedArea,
        });
    }
    let set = CardSet { definitions };
    set.validate(4)?;
    Ok(set)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_card(
        id: &str,
        kind: CardKind,
        points: i32,
        cost: &[(&str, u32)],
        effect_tags: &[&str],
    ) -> DraftCardInfo {
        DraftCardInfo {
            id: id.to_owned(),
            kind,
            points,
            cost: cost.iter().map(|(g, q)| ((*g).to_owned(), *q)).collect(),
            effect_tags: effect_tags.iter().map(|t| (*t).to_owned()).collect(),
        }
    }

    #[test]
    fn synergy_tags_and_marginal_scoring_capture_complementary_axes() {
        let baker = sample_card(
            "TEST-BAKER",
            CardKind::Occupation,
            0,
            &[],
            &["after_harvest_bake_gain"],
        );
        let grain_mill = sample_card(
            "TEST-MILL",
            CardKind::MinorImprovement,
            2,
            &[("grain", 1)],
            &["harvest_feeding_gain", "end_game_bonus"],
        );
        let unrelated = sample_card("TEST-PLAIN", CardKind::MinorImprovement, 0, &[], &[]);

        let baker_tags = extract_synergy_tags(&baker);
        assert!(baker_tags.contains(&CardSynergyTag::GrainBakeSow));
        assert!(baker_tags.contains(&CardSynergyTag::FoodEngine));
        assert!(baker_tags.contains(&CardSynergyTag::OccupationTempo));

        let mill_marginal =
            evaluate_card_marginal_synergy(std::slice::from_ref(&baker), &grain_mill);
        let plain_marginal =
            evaluate_card_marginal_synergy(std::slice::from_ref(&baker), &unrelated);
        assert!(
            mill_marginal > plain_marginal,
            "complementary grain/food/bonus card should outscore neutral card: {mill_marginal} vs {plain_marginal}"
        );
    }

    #[test]
    fn marginal_synergy_equals_profile_delta() {
        let hand = vec![
            sample_card(
                "H1",
                CardKind::Occupation,
                0,
                &[],
                &["after_worker_gain", "start_round_gain"],
            ),
            sample_card(
                "H2",
                CardKind::MinorImprovement,
                1,
                &[("wood", 1)],
                &["on_play_build_pasture"],
            ),
        ];
        let candidate = sample_card(
            "C1",
            CardKind::MinorImprovement,
            2,
            &[("clay", 1)],
            &["after_renovation_gain", "end_game_bonus"],
        );
        let marginal = evaluate_card_marginal_synergy(&hand, &candidate);
        let before = evaluate_hand_synergy(&hand);
        let mut combined = hand;
        combined.push(candidate);
        let after = evaluate_hand_synergy(&combined);

        let diff = after.total_score - before.total_score;
        assert!((marginal - diff).abs() < 1e-9);
        assert_eq!(after.card_count, 3);
        assert!(!after.dominant_axes.is_empty());
    }

    #[test]
    fn rank_draft_candidates_is_observation_only_and_deterministic() {
        let catalog = vec![
            sample_card(
                "PICKED-BAKE",
                CardKind::Occupation,
                0,
                &[],
                &["after_harvest_bake_gain"],
            ),
            sample_card("OFFER-NEUTRAL", CardKind::MinorImprovement, 0, &[], &[]),
            sample_card(
                "OFFER-SYNERGY",
                CardKind::MinorImprovement,
                1,
                &[("grain", 1)],
                &["harvest_feeding_gain"],
            ),
        ];
        let obs = DraftObservation {
            viewer: 0,
            start_player: 0,
            mode: DraftMode::Draft10_7Simultaneous,
            ruleset_id: "test-v1".into(),
            phase: DraftPhase::Drafting,
            round: 2,
            active_kind: None,
            offered_occupation: Vec::new(),
            offered_minor: vec!["OFFER-NEUTRAL".into(), "OFFER-SYNERGY".into()],
            own_picked: vec!["PICKED-BAKE".into()],
            own_observation_history: Vec::new(),
            hand_counts: vec![1, 1, 1, 1],
            remaining_to_pick: 6,
            request_token: 1,
            catalog,
        };

        let first = rank_draft_candidates_with_synergy(&obs, CardKind::MinorImprovement);
        let second = rank_draft_candidates_with_synergy(&obs, CardKind::MinorImprovement);
        assert_eq!(first, second);
        assert_eq!(first[0].0, "OFFER-SYNERGY");
        assert!(first[0].1 > first[1].1);
    }

    #[test]
    fn seat_rotated_4p_synergy_eval_is_deterministic_and_json_roundtrips() {
        let card_set = synergy_fixture_4p_card_set().expect("valid 4p synergy fixture");
        let config = SynergyMatchConfig::default_4p(vec![106, 206]);

        let report_a =
            run_seat_rotated_synergy_eval(&config, &card_set).expect("first eval run succeeds");
        let report_b =
            run_seat_rotated_synergy_eval(&config, &card_set).expect("second eval run succeeds");

        assert_eq!(report_a, report_b);
        assert_eq!(report_a.total_paired_games, 8);
        assert_eq!(report_a.per_seat.len(), 4);
        assert!(report_a.per_seat.iter().all(|s| s.games == 2));
        assert!(
            report_a.score_delta_ci.ci95_low <= report_a.score_delta_ci.mean
                && report_a.score_delta_ci.mean <= report_a.score_delta_ci.ci95_high
        );
        assert!(
            report_a.first_rate_delta_ci.ci95_low <= report_a.first_rate_delta_ci.mean
                && report_a.first_rate_delta_ci.mean <= report_a.first_rate_delta_ci.ci95_high
        );

        let json = serde_json::to_string(&report_a).expect("report serializes to json");
        let decoded: SynergyEvalReport =
            serde_json::from_str(&json).expect("report deserializes cleanly");
        assert_eq!(decoded.total_paired_games, report_a.total_paired_games);
        assert_eq!(decoded.outcomes.len(), report_a.outcomes.len());
    }

    #[test]
    fn synergy_eval_rejects_invalid_config() {
        let card_set = synergy_fixture_4p_card_set().expect("valid 4p synergy fixture");
        let empty_seeds = SynergyMatchConfig::default_4p(Vec::new());
        assert!(run_seat_rotated_synergy_eval(&empty_seeds, &card_set).is_err());

        let mut bad_players = SynergyMatchConfig::default_4p(vec![1]);
        bad_players.players = 1;
        assert!(run_seat_rotated_synergy_eval(&bad_players, &card_set).is_err());
    }
}

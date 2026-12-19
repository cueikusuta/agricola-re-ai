//! Design-aligned evaluation harness support (PR #400 `docs/ai-evaluation-design.md` §1.7, §2, §3, §5).
//!
//! The seat-rotation selection/search code lives here instead of in
//! `bin/paired_eval.rs` so the legacy A/B binary and the design-aligned
//! `bin/eval_harness.rs` cannot drift apart. Moving it changed no behaviour:
//! `paired_eval` imports the same types and functions from this module.
//!
//! This module also owns the **test-fixture** 10-7 pool and the draft runner
//! used by the harness. The fixture pool exists because the official 4-player
//! gate (G1: 40 verified occupations + 40 verified minor improvements) is not
//! met: `card_pool_report` currently counts zero officially verified cards.
//! Fixture games exercise the draft→game wiring; they are never a strength or
//! official-rules claim (design §4.1).

use crate::cards::{CardDefinition, CardKind as DefinitionKind, CardSet};
use crate::draft::{
    cpu_pick, replay_draft, Direction, DraftMode, DraftPool, DraftRuleset, DraftSetup, DraftState,
};
use crate::draft_ai::{decision_rng, DraftAiKind};
use crate::draft_game::card_catalog;
use crate::evaluation::{EvaluationPolicy, EvaluationVariant, VariantEvaluationPolicy};
use crate::mcts::{MctsOutcome, MctsPolicy, SearchLimit, SearchMode};
use crate::mcts_puct::{LeafMode, PuctConfig, PuctPolicy};
use crate::model::{Config, Game, Observation, Space};
use crate::policy::{
    play_to_end, CardChoiceDetails, DetailPolicy, GreedyPolicy, RandomPolicy, SimpleDetails,
    SpacePolicy,
};
use crate::score::standings_with_cards;
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ai {
    Random,
    Greedy,
    Eval,
    EvalVeg,
    EvalFood,
    EvalVegConditional,
    EvalRoom,
    Mcts,
    Puct,
}

impl Ai {
    pub fn parse(name: &str) -> Result<Self, String> {
        match name {
            "random" => Ok(Ai::Random),
            "greedy" => Ok(Ai::Greedy),
            "eval" => Ok(Ai::Eval),
            "eval_veg" => Ok(Ai::EvalVeg),
            "eval_food" => Ok(Ai::EvalFood),
            "eval_veg_cond" => Ok(Ai::EvalVegConditional),
            "eval_room" => Ok(Ai::EvalRoom),
            "mcts" => Ok(Ai::Mcts),
            "puct" => Ok(Ai::Puct),
            _ => Err(format!("unsupported AI: {name}")),
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Ai::Random => "random",
            Ai::Greedy => "greedy",
            Ai::Eval => "eval",
            Ai::EvalVeg => "eval_veg",
            Ai::EvalFood => "eval_food",
            Ai::EvalVegConditional => "eval_veg_cond",
            Ai::EvalRoom => "eval_room",
            Ai::Mcts => "mcts",
            Ai::Puct => "puct",
        }
    }
    pub fn is_search(self) -> bool {
        matches!(self, Ai::Mcts | Ai::Puct)
    }
}

/// A stable identity for one PUCT configuration (#219). Historical runs all
/// logged the policy name `puct`, so two very different configurations are
/// indistinguishable in the archives; every new record carries these IDs so
/// an ablation never compares two unnamed variants.
pub fn puct_config_id(config: &PuctConfig) -> String {
    let leaf = match config.leaf_mode {
        LeafMode::Heuristic => "heuristic",
        LeafMode::Terminal => "terminal",
    };
    format!(
        "puct-s{}-d{}-c{}-pt{}-vt{}-{}-rl{}-fp{}",
        config.simulations,
        config.tree_depth,
        config.c_puct,
        config.prior_temperature,
        config.value_temperature,
        leaf,
        config.root_candidate_limit,
        config.final_prior_weight
    )
}

/// Per-decision search settings shared by every seat (#164).
///
/// The fixed simulation count is **per policy**: MCTS and PUCT each keep the
/// value the caller configured, so a PUCT focus is never silently run with
/// MCTS's count (and the recorded config never disagrees with what ran).
#[derive(Clone, Copy, Debug)]
pub struct SearchSettings {
    pub mode: SearchMode,
    pub mcts_simulations: usize,
    pub puct_simulations: usize,
    pub budget: Duration,
    pub time_budget_max_simulations: usize,
}

impl SearchSettings {
    pub fn rule_for(self, ai: Ai) -> Option<SearchRule> {
        let fixed = match ai {
            Ai::Mcts => self.mcts_simulations,
            Ai::Puct => self.puct_simulations,
            Ai::Random
            | Ai::Greedy
            | Ai::Eval
            | Ai::EvalVeg
            | Ai::EvalFood
            | Ai::EvalVegConditional
            | Ai::EvalRoom => return None,
        };
        Some(match self.mode {
            SearchMode::SimulationCapped => SearchRule::Simulations(fixed),
            SearchMode::TimeBudgeted => SearchRule::TimeBudget {
                budget: self.budget,
                max_simulations: self.time_budget_max_simulations,
            },
        })
    }

    /// The stopping rule for one decision (#167 A).
    ///
    /// `search_deadline` comes from the whole-decision budget and is the
    /// decision deadline minus the detail reserve. It must override the
    /// template clock: using the full budget here was the defect this function
    /// fixes, because the search then consumed the reserve and every decision
    /// ended after its own budget with the detail policy skipped.
    pub fn limit_for(self, ai: Ai, search_deadline: Option<Instant>) -> Option<SearchLimit> {
        Some(self.rule_for(ai)?.resolve(search_deadline))
    }
}

#[derive(Default)]
pub struct FocusOutcomes {
    pub timeouts: u32,
    pub fallbacks: u32,
    pub simulations: u64,
    /// Largest deadline overshoot reported by the search itself.
    pub overshoot_ms: u64,
    /// Largest search-internal decision time reported by the search itself.
    pub elapsed_ms: u64,
}

pub struct SeatSelector<'a> {
    pub focus: usize,
    pub focus_ai: Ai,
    pub opponent_ai: Ai,
    pub random: &'a RandomPolicy,
    pub greedy: &'a GreedyPolicy,
    pub eval: &'a EvaluationPolicy,
    pub eval_veg: &'a VariantEvaluationPolicy,
    pub eval_food: &'a VariantEvaluationPolicy,
    pub eval_veg_cond: &'a VariantEvaluationPolicy,
    pub eval_room: &'a VariantEvaluationPolicy,
    pub mcts: &'a MctsPolicy,
    /// PUCT configuration of the seat in this slot. The focus seat receives
    /// the candidate configuration in the candidate arm and the frozen
    /// baseline configuration in the baseline arm (#219); every opponent PUCT
    /// seat always receives the frozen baseline configuration.
    pub puct: &'a PuctPolicy,
    /// Frozen baseline PUCT configuration used by opponent PUCT seats.
    pub puct_baseline: &'a PuctPolicy,
    /// Stopping rule for the focus seat. `None` for heuristic policies and for
    /// the opponent seats, which always run the policy's own deterministic
    /// default.
    pub search: Option<SearchSettings>,
    pub decision_ns: RefCell<Vec<u64>>,
    pub focus_outcomes: RefCell<FocusOutcomes>,
}

/// Per-decision stopping rule template (#164). The absolute deadline is
/// resolved at the moment the decision starts.
#[derive(Clone, Copy, Debug)]
pub enum SearchRule {
    Simulations(usize),
    TimeBudget {
        budget: Duration,
        max_simulations: usize,
    },
}

impl SearchRule {
    /// Resolve the template into a search limit. `search_deadline` is the
    /// whole-decision budget's search window and wins over the template clock,
    /// so the search stops before the detail reserve is touched (#167 A).
    pub fn resolve(self, search_deadline: Option<Instant>) -> SearchLimit {
        match self {
            SearchRule::Simulations(n) => SearchLimit::Simulations(n),
            SearchRule::TimeBudget {
                budget,
                max_simulations,
            } => SearchLimit::TimeBudget {
                deadline: search_deadline.unwrap_or_else(|| Instant::now() + budget),
                max_simulations,
            },
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn select_ai(
    ai: Ai,
    random: &RandomPolicy,
    greedy: &GreedyPolicy,
    eval: &EvaluationPolicy,
    eval_veg: &VariantEvaluationPolicy,
    eval_food: &VariantEvaluationPolicy,
    eval_veg_cond: &VariantEvaluationPolicy,
    eval_room: &VariantEvaluationPolicy,
    mcts: &MctsPolicy,
    puct: &PuctPolicy,
    obs: &Observation,
    legal: &[Space],
    rng: &mut ChaCha8Rng,
    search: Option<SearchLimit>,
) -> (Option<Space>, MctsOutcome) {
    match ai {
        Ai::Random => (random.select(obs, legal, rng), MctsOutcome::default()),
        Ai::Greedy => (greedy.select(obs, legal, rng), MctsOutcome::default()),
        Ai::Eval => (eval.select(obs, legal, rng), MctsOutcome::default()),
        Ai::EvalVeg => (eval_veg.select(obs, legal, rng), MctsOutcome::default()),
        Ai::EvalFood => (eval_food.select(obs, legal, rng), MctsOutcome::default()),
        Ai::EvalVegConditional => (
            eval_veg_cond.select(obs, legal, rng),
            MctsOutcome::default(),
        ),
        Ai::EvalRoom => (eval_room.select(obs, legal, rng), MctsOutcome::default()),
        Ai::Mcts => {
            let limit = search.unwrap_or(SearchLimit::Simulations(mcts.simulations));
            match mcts.select_with_limit(obs, legal, rng, limit) {
                Some((space, outcome)) => (Some(space), outcome),
                None => (None, MctsOutcome::default()),
            }
        }
        Ai::Puct => {
            let limit = search.unwrap_or(SearchLimit::Simulations(puct.config.simulations));
            match puct.select_with_limit(obs, legal, rng, limit) {
                Some((space, outcome)) => (Some(space), outcome),
                None => (None, MctsOutcome::default()),
            }
        }
    }
}

impl SeatSelector<'_> {
    fn choose(
        &self,
        obs: &Observation,
        legal: &[Space],
        rng: &mut ChaCha8Rng,
        search_deadline: Option<Instant>,
    ) -> Option<Space> {
        let is_focus = obs.player_id == self.focus;
        let search = if is_focus {
            self.search
                .and_then(|settings| settings.limit_for(self.focus_ai, search_deadline))
        } else {
            None
        };
        let before = Instant::now();
        let (selected, outcome) = if is_focus {
            select_ai(
                self.focus_ai,
                self.random,
                self.greedy,
                self.eval,
                self.eval_veg,
                self.eval_food,
                self.eval_veg_cond,
                self.eval_room,
                self.mcts,
                self.puct,
                obs,
                legal,
                rng,
                search,
            )
        } else {
            select_ai(
                self.opponent_ai,
                self.random,
                self.greedy,
                self.eval,
                self.eval_veg,
                self.eval_food,
                self.eval_veg_cond,
                self.eval_room,
                self.mcts,
                // Opponent PUCT seats always play the frozen baseline
                // configuration, whatever the candidate arm explores (#219).
                self.puct_baseline,
                obs,
                legal,
                rng,
                None,
            )
        };
        let ns = before.elapsed().as_nanos().min(u128::from(u64::MAX)) as u64;
        self.decision_ns.borrow_mut().push(ns);
        if is_focus {
            let mut outcomes = self.focus_outcomes.borrow_mut();
            if self.focus_ai.is_search() {
                // `timed_out` means the wall-clock deadline ended the decision,
                // which is the normal case for a time-budgeted run.
                if outcome.timed_out {
                    outcomes.timeouts += 1;
                }
                if outcome.used_fallback {
                    outcomes.fallbacks += 1;
                }
                outcomes.simulations += outcome.simulations_completed as u64;
                outcomes.overshoot_ms = outcomes.overshoot_ms.max(outcome.overshoot_ms);
                outcomes.elapsed_ms = outcomes.elapsed_ms.max(outcome.elapsed_ms);
            }
        }
        selected
    }
}

impl SpacePolicy for SeatSelector<'_> {
    fn select(&self, obs: &Observation, legal: &[Space], rng: &mut ChaCha8Rng) -> Option<Space> {
        self.choose(obs, legal, rng, None)
    }

    /// The focus seat searches only inside the budget's search window, so the
    /// detail generation gets its reserve (#167 A).
    fn select_with_deadline(
        &self,
        obs: &Observation,
        legal: &[Space],
        rng: &mut ChaCha8Rng,
        deadline: Option<Instant>,
    ) -> Option<Space> {
        self.choose(obs, legal, rng, deadline)
    }
}

pub fn first_credit(ranks: &[usize], seat: usize) -> Result<f64, String> {
    let tied = ranks.iter().filter(|&&rank| rank == 1).count();
    if tied == 0 || seat >= ranks.len() {
        return Err("invalid standings".into());
    }
    Ok(if ranks[seat] == 1 {
        1.0 / tied as f64
    } else {
        0.0
    })
}

// ---------------------------------------------------------------------------
// 10-7 draft fixture (functional verification only)
// ---------------------------------------------------------------------------

/// Cards dealt per kind and per seat by `draft_10_7_simultaneous`.
const DRAFT_107_DEALT_PER_KIND: usize = 10;
/// Final hand size per kind after a 10-7 draft.
const DRAFT_107_HAND_PER_KIND: usize = 7;
/// A four-player 10-7 draft deals this many cards of each kind in total.
pub const FIXTURE_DRAFT_POOL_PER_KIND: usize = DRAFT_107_DEALT_PER_KIND * 4;

/// Synthetic 40+40 pool used by the harness.
///
/// The ids are prefixed `FIX-` and the definitions deliberately have no cost,
/// no points and no effects. A fixture game therefore cannot be mistaken for a
/// test of any real card, and it can never be confused with the officially
/// verified pool (which is empty for four players at the time of writing).
pub fn fixture_4p_card_set() -> Result<CardSet, String> {
    let definition = |id: String, kind: DefinitionKind| CardDefinition {
        use_limit: None,
        post_play: crate::cards::PostPlayDestination::PlayedArea,
        id,
        kind,
        cost: vec![],
        points: 0,
        effects: vec![],
    };
    let mut definitions = Vec::with_capacity(FIXTURE_DRAFT_POOL_PER_KIND * 2);
    for index in 0..FIXTURE_DRAFT_POOL_PER_KIND {
        definitions.push(definition(
            format!("FIX-OCC-{index:02}"),
            DefinitionKind::Occupation,
        ));
        definitions.push(definition(
            format!("FIX-MIN-{index:02}"),
            DefinitionKind::MinorImprovement,
        ));
    }
    let set = CardSet { definitions, ..Default::default() };
    set.validate(4)?;
    Ok(set)
}

/// A `draft_10_7_simultaneous` setup over the fixture pool.
///
/// The ruleset is the project's already-implemented right/right pass with the
/// occupation phase first. It is **not** a new ruling on the open #155 draft
/// conventions: those stay undecided (design U1), and the manifest records the
/// open items.
pub fn fixture_draft_setup(seed: u64) -> Result<DraftSetup, String> {
    let set = fixture_4p_card_set()?;
    let occupations = set
        .definitions
        .iter()
        .filter(|card| card.kind == DefinitionKind::Occupation)
        .map(|card| card.id.clone())
        .collect::<Vec<_>>();
    let minors = set
        .definitions
        .iter()
        .filter(|card| card.kind == DefinitionKind::MinorImprovement)
        .map(|card| card.id.clone())
        .collect::<Vec<_>>();
    let setup = DraftSetup {
        mode: DraftMode::Draft10_7Simultaneous,
        ruleset: DraftRuleset::explicit(
            "eval-4p-10-7-right-v1",
            Direction::Right,
            Direction::Right,
            true,
        ),
        pool: DraftPool::new(occupations, minors),
        player_count: 4,
        seed,
        deck_version: "eval-fixture-4p-v1".into(),
    };
    setup.validate()?;
    Ok(setup)
}

/// Per-seat draft execution record (design §5.3 draft extension).
pub struct DraftRun {
    pub state: DraftState,
    /// One lifetime in nanoseconds per pick decision, keyed by seat.
    pub pick_ns_by_seat: Vec<Vec<u64>>,
    /// Illegal-pick fallbacks per seat, so a row never attributes another
    /// seat's fallback to the focus seat. This is **not** a deadline fallback:
    /// the draft AI has no enforced deadline yet.
    pub fallbacks_by_seat: Vec<u32>,
    pub replay_hash: String,
}

/// Run the draft with one observation-only policy per seat.
///
/// Every decision is timed and recorded. A policy that errors, or whose pick is
/// rejected by the draft state, is replaced by the engine's deterministic
/// `cpu_pick` fallback for that decision; the fallback is counted, never hidden.
/// The completed draft is replayed from its action log and must reproduce the
/// same state hash before the harness starts a game from it.
pub fn play_draft(setup: &DraftSetup, seat_ais: &[DraftAiKind]) -> Result<DraftRun, String> {
    if seat_ais.len() != setup.player_count {
        return Err("draft seat policy list must match the player count".into());
    }
    // This runner is only valid for the harness fixture deck. The catalog is
    // rebuilt from that deck, so accepting another setup would silently score
    // its cards against the wrong catalog.
    if setup.deck_version != "eval-fixture-4p-v1" {
        return Err("play_draft only supports the eval fixture deck".into());
    }
    let set = fixture_4p_card_set()?;
    let catalog = card_catalog(&set);
    let mut state = setup.start()?;
    let mut pick_ns_by_seat = vec![Vec::new(); setup.player_count];
    let mut fallbacks_by_seat = vec![0u32; setup.player_count];
    if state.mode == DraftMode::Deal7 {
        return Ok(DraftRun {
            replay_hash: state.log_hash(),
            state,
            pick_ns_by_seat,
            fallbacks_by_seat,
        });
    }
    let mut guard = 0;
    while !state.is_complete() {
        guard += 1;
        if guard > 128 {
            return Err("draft did not terminate".into());
        }
        let token = state.current_token();
        for (seat, &ai) in seat_ais.iter().enumerate() {
            let obs = state.observe_with_catalog(seat, token, &catalog)?;
            let started = Instant::now();
            let decision = ai.decide_pick(&obs, &mut decision_rng(setup.seed, seat, token, ai));
            let mut used_fallback = false;
            // A rejected pick is retried once through the guaranteed-legal
            // deterministic fallback, exactly like the search fallback path.
            let mut commit = match decision {
                Ok(decision) => state
                    .commit_pick(seat, token, decision.occupation, decision.minor)
                    .map_err(|error| error.to_string()),
                Err(error) => Err(error),
            };
            if commit.is_err() {
                used_fallback = true;
                let fallback = cpu_pick(&obs)?;
                state.commit_pick(seat, token, fallback.occupation, fallback.minor)?;
                commit = Ok(());
            }
            commit?;
            let ns = started.elapsed().as_nanos().min(u128::from(u64::MAX)) as u64;
            pick_ns_by_seat[seat].push(ns);
            if used_fallback {
                fallbacks_by_seat[seat] += 1;
            }
        }
    }
    for (occupations, minors) in state.final_hands() {
        if occupations.len() != DRAFT_107_HAND_PER_KIND || minors.len() != DRAFT_107_HAND_PER_KIND {
            return Err("draft finished without the 7 + 7 hand invariant".into());
        }
    }
    let replay = replay_draft(setup, &state.actions)?;
    if replay.state_hash() != state.state_hash() {
        return Err("draft replay mismatch".into());
    }
    Ok(DraftRun {
        replay_hash: state.log_hash(),
        state,
        pick_ns_by_seat,
        fallbacks_by_seat,
    })
}

/// Deterministic decision name for a seat's game policy. PUCT is identified by
/// its full configuration id so two unnamed `puct` variants can never be pooled.
pub fn game_policy_id(ai: Ai, puct: &PuctConfig) -> String {
    match ai {
        Ai::Puct => puct_config_id(puct),
        other => other.name().to_string(),
    }
}

// ---------------------------------------------------------------------------
// Condition identity and run manifest (design §5.2)
// ---------------------------------------------------------------------------

/// Canonical JSON hashing for `condition_id`: keys are sorted and values are
/// serialized without whitespace, so the same condition always yields the same
/// digest on every machine.
pub fn condition_id(parts: &BTreeMap<String, String>) -> String {
    let canonical = Value::Object(
        parts
            .iter()
            .map(|(key, value)| (key.clone(), Value::String(value.clone())))
            .collect(),
    );
    let bytes = serde_json::to_vec(&canonical).unwrap_or_default();
    crate::dataset_split::sha256_hex(&bytes)
}

/// The 4-player official gate snapshot recorded in the manifest (design U12).
/// Counts are measured from the code-side registry, never copied from docs.
pub fn pool_gate_snapshot(players: usize, measured_at_sha: Option<&str>) -> Value {
    use crate::card_pool::{
        builtin_implemented_cards, builtin_review_registry, usable_minor_improvements,
        usable_occupations,
    };
    let set = CardSet {
        definitions: builtin_implemented_cards(),
    };
    let registry = builtin_review_registry();
    let occupations = usable_occupations(&set, &registry, players);
    let minors = usable_minor_improvements(&set, &registry, players);
    let mut snapshot = json!({
        "players": players,
        "usable_occupations_verified": occupations,
        "usable_minor_improvements_verified": minors,
        "g1_required_per_kind": crate::card_pool::G1_MIN_PER_KIND,
        "g1_met": occupations >= crate::card_pool::G1_MIN_PER_KIND
            && minors >= crate::card_pool::G1_MIN_PER_KIND,
        "measured_from": "src/card_pool.rs builtin_review_registry (fail closed: absent or unverified = not usable)",
        "measured_at_sha": measured_at_sha,
    });
    if players == 4 {
        snapshot["usable_occupations_4p"] = json!(occupations);
        snapshot["usable_minor_improvements_4p"] = json!(minors);
    }
    snapshot
}

/// Versioned draft policy identity (design §2.5, §4.6, U11). The heuristic is
/// fixed for now; if it changes, this version must change with it.
pub const DRAFT_POLICY_VERSION: &str = "draft-ai-v1";

pub fn draft_policy_id(ai: DraftAiKind) -> String {
    format!("{}@{DRAFT_POLICY_VERSION}", ai.id())
}

// ---------------------------------------------------------------------------
// M8-3 foundation (Issue #110): 2-4p mass replay, hidden-info audit, and
// seat-rotated initial AI evaluation harness
// ---------------------------------------------------------------------------

/// Configuration for a multi-seed deterministic 2-4 player mass-replay run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MassReplayConfig {
    pub players: usize,
    pub additional_action_space_enabled: bool,
    pub first_seed: u64,
    pub seed_count: usize,
    pub policy: Ai,
    pub mcts_simulations: usize,
    pub puct_simulations: usize,
    pub verify_save_restore: bool,
}

impl Default for MassReplayConfig {
    fn default() -> Self {
        Self {
            players: 4,
            additional_action_space_enabled: false,
            first_seed: 1,
            seed_count: 10,
            policy: Ai::Eval,
            mcts_simulations: 8,
            puct_simulations: 8,
            verify_save_restore: true,
        }
    }
}

/// Per-seat score and first-place credit summary across a mass-replay batch.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SeatScoreStats {
    pub seat: usize,
    pub games: usize,
    pub mean_score: f64,
    pub min_score: i32,
    pub max_score: i32,
    pub first_credit_sum: f64,
    pub first_credit_rate: f64,
}

/// Per-seed execution and verification outcome recorded by [`run_mass_replay`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MassReplaySeedOutcome {
    pub seed: u64,
    pub completed: bool,
    pub rounds_completed: u8,
    pub action_count: usize,
    pub replay_hash_matched: bool,
    pub save_restore_matched: bool,
    pub invariants_valid: bool,
    pub illegal_actions: usize,
    pub final_state_hash: String,
    pub scores: Vec<i32>,
    pub ranks: Vec<usize>,
    pub error: Option<String>,
}

/// Aggregated metrics from a deterministic 2-4 player mass-replay batch.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MassReplaySummary {
    pub players: usize,
    pub additional_action_space_enabled: bool,
    pub policy: String,
    pub first_seed: u64,
    pub seed_count: usize,
    pub completed_games: usize,
    pub completion_rate: f64,
    pub replay_hash_matches: usize,
    pub replay_hash_match_rate: f64,
    pub save_restore_matches: usize,
    pub save_restore_match_rate: f64,
    pub invariant_failures: usize,
    pub illegal_action_count: usize,
    pub avg_rounds: f64,
    pub avg_actions: f64,
    pub elapsed_ms: u64,
    pub games_per_sec: f64,
    pub decisions_per_sec: f64,
    pub max_game_ms: u64,
    pub anomalous_seeds: Vec<u64>,
    pub seat_stats: Vec<SeatScoreStats>,
    pub outcomes: Vec<MassReplaySeedOutcome>,
}

struct PolicyBundle {
    random: RandomPolicy,
    greedy: GreedyPolicy,
    eval: EvaluationPolicy,
    eval_veg: VariantEvaluationPolicy,
    eval_food: VariantEvaluationPolicy,
    eval_veg_cond: VariantEvaluationPolicy,
    eval_room: VariantEvaluationPolicy,
    mcts: MctsPolicy,
    puct: PuctPolicy,
    puct_baseline: PuctPolicy,
}

impl PolicyBundle {
    fn new(mcts_simulations: usize, puct_simulations: usize) -> Self {
        let mcts = MctsPolicy {
            simulations: mcts_simulations.max(1),
            ..MctsPolicy::default()
        };
        let puct = PuctPolicy {
            config: PuctConfig {
                simulations: puct_simulations.max(1),
                ..PuctConfig::default()
            },
        };
        Self {
            random: RandomPolicy,
            greedy: GreedyPolicy,
            eval: EvaluationPolicy,
            eval_veg: VariantEvaluationPolicy {
                variant: EvaluationVariant::VegetableFirst,
            },
            eval_food: VariantEvaluationPolicy {
                variant: EvaluationVariant::FoodBuffer,
            },
            eval_veg_cond: VariantEvaluationPolicy {
                variant: EvaluationVariant::VegetableConditional,
            },
            eval_room: VariantEvaluationPolicy {
                variant: EvaluationVariant::GrowthRoomPriority,
            },
            mcts,
            puct,
            puct_baseline: puct,
        }
    }

    fn selector(&self, focus: usize, focus_ai: Ai, opponent_ai: Ai) -> SeatSelector<'_> {
        SeatSelector {
            focus,
            focus_ai,
            opponent_ai,
            random: &self.random,
            greedy: &self.greedy,
            eval: &self.eval,
            eval_veg: &self.eval_veg,
            eval_food: &self.eval_food,
            eval_veg_cond: &self.eval_veg_cond,
            eval_room: &self.eval_room,
            mcts: &self.mcts,
            puct: &self.puct,
            puct_baseline: &self.puct_baseline,
            search: None,
            decision_ns: RefCell::new(Vec::new()),
            focus_outcomes: RefCell::new(FocusOutcomes::default()),
        }
    }
}

fn new_eval_game(config: Config, card_set: Option<&CardSet>) -> Result<Game, String> {
    match card_set {
        Some(set) => Game::with_cards(config, set.clone()),
        None => Ok(Game::new(config)),
    }
}

fn detail_policy_for(card_set: Option<&CardSet>) -> &'static dyn DetailPolicy {
    if card_set.is_some() {
        &CardChoiceDetails
    } else {
        &SimpleDetails
    }
}

/// Run a deterministic multi-seed 2-4 player mass-replay batch and verify
/// completion, replay hash agreement, optional save/restore round-trip, and
/// state invariants.
pub fn run_mass_replay(
    config: &MassReplayConfig,
    card_set: Option<&CardSet>,
) -> Result<MassReplaySummary, String> {
    if !(2..=4).contains(&config.players) {
        return Err("players must be 2..=4".into());
    }
    if config.seed_count == 0 {
        return Err("seed_count must be at least 1".into());
    }
    if let Some(set) = card_set {
        set.validate(config.players)?;
    }

    let bundle = PolicyBundle::new(config.mcts_simulations, config.puct_simulations);
    let details = detail_policy_for(card_set);
    let batch_start = Instant::now();

    let mut outcomes = Vec::with_capacity(config.seed_count);
    let mut completed_games = 0usize;
    let mut replay_hash_matches = 0usize;
    let mut save_restore_matches = 0usize;
    let mut invariant_failures = 0usize;
    let mut illegal_action_count = 0usize;
    let mut total_rounds = 0u64;
    let mut total_actions = 0u64;
    let mut max_game_ms = 0u64;
    let mut anomalous_seeds = Vec::new();

    let mut seat_games = vec![0usize; config.players];
    let mut seat_score_sums = vec![0i64; config.players];
    let mut seat_min_scores = vec![i32::MAX; config.players];
    let mut seat_max_scores = vec![i32::MIN; config.players];
    let mut seat_first_credits = vec![0.0f64; config.players];

    for offset in 0..config.seed_count {
        let seed = config.first_seed.wrapping_add(offset as u64);
        let game_start = Instant::now();
        let game_cfg = Config {
            seed,
            additional_action_space_enabled: config.additional_action_space_enabled,
            players: config.players,
        };
        let mut game = new_eval_game(game_cfg, card_set)?;
        let selector = bundle.selector(0, config.policy, config.policy);
        let play_res = play_to_end(&mut game, &selector, details);

        let mut illegal_actions = 0usize;
        let mut error = None;
        if let Err(err) = play_res {
            illegal_actions = 1;
            error = Some(err);
        }

        let completed = error.is_none() && game.public.finished && game.public.round == 14;
        let rounds_completed = game.public.round;
        let action_count = game.log.events.len();
        let final_state_hash = game.state_hash();
        let invariants_valid = game.validate().is_ok();

        let replay_hash_matched = match Game::replay_with_cards(
            game.config.clone(),
            (*game.card_set).clone(),
            &game.log.events,
        ) {
            Ok(replayed) => replayed.state_hash() == final_state_hash,
            Err(err) => {
                if error.is_none() {
                    error = Some(format!("replay failed: {err}"));
                }
                false
            }
        };

        let save_restore_matched = if config.verify_save_restore {
            match game.save_json().and_then(|json| Game::load_json(&json)) {
                Ok(restored) => restored.state_hash() == final_state_hash,
                Err(err) => {
                    if error.is_none() {
                        error = Some(format!("save/restore failed: {err}"));
                    }
                    false
                }
            }
        } else {
            true
        };

        let standings = standings_with_cards(&game.public.players, &game.card_set);
        let scores = standings
            .scores
            .iter()
            .map(|entry| entry.total)
            .collect::<Vec<_>>();
        let ranks = standings.rank.clone();

        if completed {
            completed_games += 1;
        }
        if replay_hash_matched {
            replay_hash_matches += 1;
        }
        if save_restore_matched {
            save_restore_matches += 1;
        }
        if !invariants_valid {
            invariant_failures += 1;
        }
        illegal_action_count += illegal_actions;
        total_rounds += u64::from(rounds_completed);
        total_actions += action_count as u64;

        let game_ms = game_start.elapsed().as_millis().min(u128::from(u64::MAX)) as u64;
        max_game_ms = max_game_ms.max(game_ms);

        if !completed
            || !replay_hash_matched
            || !save_restore_matched
            || !invariants_valid
            || illegal_actions > 0
        {
            anomalous_seeds.push(seed);
        }

        for (seat, &seat_score) in scores.iter().enumerate() {
            seat_games[seat] += 1;
            seat_score_sums[seat] += i64::from(seat_score);
            seat_min_scores[seat] = seat_min_scores[seat].min(seat_score);
            seat_max_scores[seat] = seat_max_scores[seat].max(seat_score);
            if let Ok(credit) = first_credit(&ranks, seat) {
                seat_first_credits[seat] += credit;
            }
        }

        outcomes.push(MassReplaySeedOutcome {
            seed,
            completed,
            rounds_completed,
            action_count,
            replay_hash_matched,
            save_restore_matched,
            invariants_valid,
            illegal_actions,
            final_state_hash,
            scores,
            ranks,
            error,
        });
    }

    let elapsed = batch_start.elapsed();
    let elapsed_secs = elapsed.as_secs_f64();
    let elapsed_ms = elapsed.as_millis().min(u128::from(u64::MAX)) as u64;
    let denom = config.seed_count as f64;

    let seat_stats = (0..config.players)
        .map(|seat| {
            let games = seat_games[seat];
            let seat_denom = games.max(1) as f64;
            SeatScoreStats {
                seat,
                games,
                mean_score: seat_score_sums[seat] as f64 / seat_denom,
                min_score: if games > 0 { seat_min_scores[seat] } else { 0 },
                max_score: if games > 0 { seat_max_scores[seat] } else { 0 },
                first_credit_sum: seat_first_credits[seat],
                first_credit_rate: seat_first_credits[seat] / seat_denom,
            }
        })
        .collect::<Vec<_>>();

    Ok(MassReplaySummary {
        players: config.players,
        additional_action_space_enabled: config.additional_action_space_enabled,
        policy: config.policy.name().into(),
        first_seed: config.first_seed,
        seed_count: config.seed_count,
        completed_games,
        completion_rate: completed_games as f64 / denom,
        replay_hash_matches,
        replay_hash_match_rate: replay_hash_matches as f64 / denom,
        save_restore_matches,
        save_restore_match_rate: save_restore_matches as f64 / denom,
        invariant_failures,
        illegal_action_count,
        avg_rounds: total_rounds as f64 / denom,
        avg_actions: total_actions as f64 / denom,
        elapsed_ms,
        games_per_sec: if elapsed_secs > 0.0 {
            denom / elapsed_secs
        } else {
            0.0
        },
        decisions_per_sec: if elapsed_secs > 0.0 {
            total_actions as f64 / elapsed_secs
        } else {
            0.0
        },
        max_game_ms,
        anomalous_seeds,
        seat_stats,
        outcomes,
    })
}

/// Keys that must never appear anywhere in a serialized [`Observation`].
const FORBIDDEN_OBSERVATION_KEYS: &[&str] = &[
    "hidden_round_deck",
    "undealt",
    "rng",
    "hands",
    "round_seed",
    "seed",
];

fn collect_json_keys<'a>(value: &'a Value, out: &mut BTreeSet<&'a str>) {
    match value {
        Value::Object(map) => {
            for (k, v) in map {
                out.insert(k.as_str());
                collect_json_keys(v, out);
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_json_keys(item, out);
            }
        }
        _ => {}
    }
}

fn collect_json_strings<'a>(value: &'a Value, out: &mut BTreeSet<&'a str>) {
    match value {
        Value::String(text) => {
            out.insert(text.as_str());
        }
        Value::Object(map) => {
            for v in map.values() {
                collect_json_strings(v, out);
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_json_strings(item, out);
            }
        }
        _ => {}
    }
}

/// Hidden-information redaction audit result for a single viewer seat.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HiddenInfoSeatAudit {
    pub viewer: usize,
    pub own_hand_visible: bool,
    pub played_cards_visible: bool,
    pub opponent_unplayed_hands_redacted: bool,
    pub undealt_cards_redacted: bool,
    pub structural_secrets_absent: bool,
    pub hand_counts_accurate: bool,
    pub leaked_card_ids: Vec<String>,
    pub leaked_secret_keys: Vec<String>,
    pub missing_own_hand_cards: Vec<String>,
    pub missing_played_cards: Vec<String>,
    pub passed: bool,
}

/// Hidden-information audit report covering every seat in a [`Game`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HiddenInfoAuditReport {
    pub players: usize,
    pub round: u8,
    pub all_passed: bool,
    pub seats: Vec<HiddenInfoSeatAudit>,
}

/// Audit a specific [`Observation`] against the authoritative [`Game`] state
/// for `viewer`.
///
/// Verifies that:
/// - `viewer`'s own unplayed hand is completely visible in `obs.hand`,
/// - every seat's played cards remain visible in `obs.public`,
/// - opponents' unplayed hand cards and undealt cards do not leak into
///   `obs.hand` or `obs.public`,
/// - `obs.hand_counts` matches authoritative hand lengths, and
/// - no hidden-state JSON key appears anywhere in the serialized observation.
pub fn audit_observation_for_seat(
    game: &Game,
    viewer: usize,
    obs: &Observation,
) -> Result<HiddenInfoSeatAudit, String> {
    let player_count = game.public.players.len();
    if viewer >= player_count {
        return Err("invalid viewer seat".into());
    }

    let own_hand: BTreeSet<&str> = game.cards.hands[viewer]
        .iter()
        .map(String::as_str)
        .collect();
    let obs_hand: BTreeSet<&str> = obs.hand.iter().map(String::as_str).collect();
    let missing_own_hand_cards = own_hand
        .iter()
        .filter(|id| !obs_hand.contains(*id))
        .map(|id| (*id).to_string())
        .collect::<Vec<_>>();
    let own_hand_visible = obs.player_id == viewer
        && missing_own_hand_cards.is_empty()
        && obs.hand.len() == own_hand.len();

    let hand_counts_accurate = obs.hand_counts.len() == game.cards.hands.len()
        && obs
            .hand_counts
            .iter()
            .zip(game.cards.hands.iter())
            .all(|(&reported, hand)| reported == hand.len());

    let mut all_played: BTreeSet<&str> = BTreeSet::new();
    let mut missing_played_cards = Vec::new();
    let mut played_cards_visible = obs.public.players.len() == player_count;
    for (seat, auth_player) in game.public.players.iter().enumerate() {
        for card_id in &auth_player.played_cards {
            all_played.insert(card_id.as_str());
        }
        if let Some(obs_player) = obs.public.players.get(seat) {
            for card_id in &auth_player.played_cards {
                if !obs_player.played_cards.contains(card_id) {
                    played_cards_visible = false;
                    missing_played_cards.push(card_id.clone());
                }
            }
            if obs_player.played_cards.len() != auth_player.played_cards.len() {
                played_cards_visible = false;
            }
        } else {
            played_cards_visible = false;
        }
    }

    let public_value = serde_json::to_value(&obs.public)
        .map_err(|err| format!("serialize public observation: {err}"))?;
    let mut public_strings = BTreeSet::new();
    collect_json_strings(&public_value, &mut public_strings);

    let mut leaked_card_set: BTreeSet<String> = BTreeSet::new();
    let mut opponent_unplayed_hands_redacted = true;
    for (seat, hand) in game.cards.hands.iter().enumerate() {
        if seat == viewer {
            continue;
        }
        for card_id in hand {
            let id = card_id.as_str();
            if own_hand.contains(id) || all_played.contains(id) {
                continue;
            }
            if obs_hand.contains(id) || public_strings.contains(id) {
                opponent_unplayed_hands_redacted = false;
                leaked_card_set.insert(card_id.clone());
            }
        }
    }

    let mut undealt_cards_redacted = true;
    for card_id in &game.cards.undealt {
        let id = card_id.as_str();
        if own_hand.contains(id) || all_played.contains(id) {
            continue;
        }
        if obs_hand.contains(id) || public_strings.contains(id) {
            undealt_cards_redacted = false;
            leaked_card_set.insert(card_id.clone());
        }
    }

    let obs_value =
        serde_json::to_value(obs).map_err(|err| format!("serialize observation: {err}"))?;
    let mut obs_keys = BTreeSet::new();
    collect_json_keys(&obs_value, &mut obs_keys);
    let leaked_secret_keys = FORBIDDEN_OBSERVATION_KEYS
        .iter()
        .copied()
        .filter(|key| obs_keys.contains(key))
        .map(String::from)
        .collect::<Vec<_>>();
    let structural_secrets_absent = leaked_secret_keys.is_empty();

    let leaked_card_ids = leaked_card_set.into_iter().collect::<Vec<_>>();
    let passed = own_hand_visible
        && played_cards_visible
        && opponent_unplayed_hands_redacted
        && undealt_cards_redacted
        && structural_secrets_absent
        && hand_counts_accurate;

    Ok(HiddenInfoSeatAudit {
        viewer,
        own_hand_visible,
        played_cards_visible,
        opponent_unplayed_hands_redacted,
        undealt_cards_redacted,
        structural_secrets_absent,
        hand_counts_accurate,
        leaked_card_ids,
        leaked_secret_keys,
        missing_own_hand_cards,
        missing_played_cards,
        passed,
    })
}

/// Audit [`Game::observation`] for every seat in `game`.
pub fn audit_hidden_information(game: &Game) -> Result<HiddenInfoAuditReport, String> {
    let players = game.public.players.len();
    let mut seats = Vec::with_capacity(players);
    for viewer in 0..players {
        let obs = game.observation(viewer)?;
        seats.push(audit_observation_for_seat(game, viewer, &obs)?);
    }
    let all_passed = seats.iter().all(|seat| seat.passed);
    Ok(HiddenInfoAuditReport {
        players,
        round: game.public.round,
        all_passed,
        seats,
    })
}

/// Configuration for a seat-rotated, fixed-seed AI evaluation match.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EvalMatchConfig {
    pub players: usize,
    pub additional_action_space_enabled: bool,
    pub first_seed: u64,
    pub seed_count: usize,
    pub focus_ai: Ai,
    pub opponent_ai: Ai,
    pub mcts_simulations: usize,
    pub puct_simulations: usize,
}

impl Default for EvalMatchConfig {
    fn default() -> Self {
        Self {
            players: 4,
            additional_action_space_enabled: false,
            first_seed: 1,
            seed_count: 4,
            focus_ai: Ai::Eval,
            opponent_ai: Ai::Random,
            mcts_simulations: 8,
            puct_simulations: 8,
        }
    }
}

/// One seat-rotated game record produced by [`run_seat_rotated_eval_match`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EvalMatchGameRecord {
    pub seed: u64,
    pub focus_seat: usize,
    pub focus_score: i32,
    pub opponent_mean_score: f64,
    pub score_margin: f64,
    pub focus_rank: usize,
    pub focus_first_credit: f64,
    pub rounds_completed: u8,
    pub action_count: usize,
    pub replay_hash_matched: bool,
    pub final_state_hash: String,
}

/// Per-seat summary of the focus AI across all seeds in an evaluation match.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EvalMatchSeatBreakdown {
    pub seat: usize,
    pub games: usize,
    pub mean_score: f64,
    pub mean_margin: f64,
    pub first_credit_rate: f64,
}

/// Structured JSON-serializable report from a seat-rotated AI evaluation match.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EvalMatchReport {
    pub players: usize,
    pub additional_action_space_enabled: bool,
    pub focus_ai: String,
    pub opponent_ai: String,
    pub first_seed: u64,
    pub seed_count: usize,
    pub total_games: usize,
    pub focus_mean_score: f64,
    pub opponent_mean_score: f64,
    pub focus_mean_margin: f64,
    pub focus_first_credit_rate: f64,
    pub replay_hash_match_rate: f64,
    pub seat_breakdown: Vec<EvalMatchSeatBreakdown>,
    pub games: Vec<EvalMatchGameRecord>,
}

/// Compare `config.focus_ai` against `config.opponent_ai` across every seat
/// rotation (`0..config.players`) for each deterministic seed.
pub fn run_seat_rotated_eval_match(
    config: &EvalMatchConfig,
    card_set: Option<&CardSet>,
) -> Result<EvalMatchReport, String> {
    if !(2..=4).contains(&config.players) {
        return Err("players must be 2..=4".into());
    }
    if config.seed_count == 0 {
        return Err("seed_count must be at least 1".into());
    }
    if let Some(set) = card_set {
        set.validate(config.players)?;
    }

    let bundle = PolicyBundle::new(config.mcts_simulations, config.puct_simulations);
    let details = detail_policy_for(card_set);
    let total_games = config.seed_count * config.players;

    let mut games = Vec::with_capacity(total_games);
    let mut focus_score_sum = 0.0f64;
    let mut opponent_score_sum = 0.0f64;
    let mut margin_sum = 0.0f64;
    let mut first_credit_sum = 0.0f64;
    let mut replay_matches = 0usize;

    let mut seat_score_sums = vec![0.0f64; config.players];
    let mut seat_margin_sums = vec![0.0f64; config.players];
    let mut seat_credit_sums = vec![0.0f64; config.players];

    for offset in 0..config.seed_count {
        let seed = config.first_seed.wrapping_add(offset as u64);
        for focus_seat in 0..config.players {
            let game_cfg = Config {
                seed,
                additional_action_space_enabled: config.additional_action_space_enabled,
                players: config.players,
            };
            let mut game = new_eval_game(game_cfg, card_set)?;
            let selector = bundle.selector(focus_seat, config.focus_ai, config.opponent_ai);
            play_to_end(&mut game, &selector, details)?;

            let final_state_hash = game.state_hash();
            let replay_hash_matched = Game::replay_with_cards(
                game.config.clone(),
                (*game.card_set).clone(),
                &game.log.events,
            )
            .map(|replayed| replayed.state_hash() == final_state_hash)
            .unwrap_or(false);
            if replay_hash_matched {
                replay_matches += 1;
            }

            let standings = standings_with_cards(&game.public.players, &game.card_set);
            let focus_score = standings.scores[focus_seat].total;
            let opp_sum: i64 = standings
                .scores
                .iter()
                .enumerate()
                .filter(|(seat, _)| *seat != focus_seat)
                .map(|(_, entry)| i64::from(entry.total))
                .sum();
            let opponent_mean = opp_sum as f64 / (config.players - 1) as f64;
            let score_margin = f64::from(focus_score) - opponent_mean;
            let focus_rank = standings.rank[focus_seat];
            let focus_credit = first_credit(&standings.rank, focus_seat)?;

            focus_score_sum += f64::from(focus_score);
            opponent_score_sum += opponent_mean;
            margin_sum += score_margin;
            first_credit_sum += focus_credit;

            seat_score_sums[focus_seat] += f64::from(focus_score);
            seat_margin_sums[focus_seat] += score_margin;
            seat_credit_sums[focus_seat] += focus_credit;

            games.push(EvalMatchGameRecord {
                seed,
                focus_seat,
                focus_score,
                opponent_mean_score: opponent_mean,
                score_margin,
                focus_rank,
                focus_first_credit: focus_credit,
                rounds_completed: game.public.round,
                action_count: game.log.events.len(),
                replay_hash_matched,
                final_state_hash,
            });
        }
    }

    let total_denom = total_games as f64;
    let seed_denom = config.seed_count as f64;
    let seat_breakdown = (0..config.players)
        .map(|seat| EvalMatchSeatBreakdown {
            seat,
            games: config.seed_count,
            mean_score: seat_score_sums[seat] / seed_denom,
            mean_margin: seat_margin_sums[seat] / seed_denom,
            first_credit_rate: seat_credit_sums[seat] / seed_denom,
        })
        .collect::<Vec<_>>();

    Ok(EvalMatchReport {
        players: config.players,
        additional_action_space_enabled: config.additional_action_space_enabled,
        focus_ai: config.focus_ai.name().into(),
        opponent_ai: config.opponent_ai.name().into(),
        first_seed: config.first_seed,
        seed_count: config.seed_count,
        total_games,
        focus_mean_score: focus_score_sum / total_denom,
        opponent_mean_score: opponent_score_sum / total_denom,
        focus_mean_margin: margin_sum / total_denom,
        focus_first_credit_rate: first_credit_sum / total_denom,
        replay_hash_match_rate: replay_matches as f64 / total_denom,
        seat_breakdown,
        games,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pool_gate_4p_keys_only_appear_for_four_players() {
        let four = pool_gate_snapshot(4, None);
        assert!(four.get("usable_occupations_4p").is_some());
        assert_eq!(four["measured_at_sha"], Value::Null);
        let two = pool_gate_snapshot(2, None);
        assert!(two.get("usable_occupations_4p").is_none());
        assert!(two.get("usable_minor_improvements_4p").is_none());
    }

    #[test]
    fn dealt_per_kind_matches_the_engine() {
        assert_eq!(
            DRAFT_107_DEALT_PER_KIND,
            crate::draft::DraftMode::Draft10_7Simultaneous.dealt_per_kind()
        );
    }

    #[test]
    fn fixture_pool_has_the_four_player_10_7_supply() {
        let set = fixture_4p_card_set().unwrap();
        assert_eq!(
            set.definitions
                .iter()
                .filter(|card| card.kind == DefinitionKind::Occupation)
                .count(),
            40
        );
        assert_eq!(
            set.definitions
                .iter()
                .filter(|card| card.kind == DefinitionKind::MinorImprovement)
                .count(),
            40
        );
        // A fixture card must never look like an official card id.
        assert!(set
            .definitions
            .iter()
            .all(|card| card.id.starts_with("FIX-")));
    }

    #[test]
    fn fixture_draft_is_four_player_10_7_and_completes() {
        let setup = fixture_draft_setup(4242).unwrap();
        assert_eq!(setup.player_count, 4);
        assert_eq!(setup.mode, DraftMode::Draft10_7Simultaneous);
        let ais = [DraftAiKind::CardValue; 4];
        let run = play_draft(&setup, &ais).unwrap();
        assert!(run.state.is_complete());
        assert_eq!(run.pick_ns_by_seat.len(), 4);
        assert_eq!(run.fallbacks_by_seat, vec![0, 0, 0, 0]);
        for (occupations, minors) in run.state.final_hands() {
            assert_eq!(occupations.len(), 7);
            assert_eq!(minors.len(), 7);
        }
        assert_eq!(run.replay_hash, run.state.log_hash());
    }

    #[test]
    fn fixture_draft_is_deterministic_for_a_fixed_seed() {
        let setup = fixture_draft_setup(77).unwrap();
        let ais = [
            DraftAiKind::CardValue,
            DraftAiKind::Random,
            DraftAiKind::Synergy,
            DraftAiKind::CardValue,
        ];
        let first = play_draft(&setup, &ais).unwrap();
        let second = play_draft(&setup, &ais).unwrap();
        assert_eq!(first.state.state_hash(), second.state.state_hash());
        assert_eq!(first.state.final_hands(), second.state.final_hands());
    }

    #[test]
    fn condition_id_is_order_independent_and_changes_with_a_part() {
        let mut first = BTreeMap::new();
        first.insert("players".to_string(), "4".to_string());
        first.insert("draft_mode".to_string(), "none".to_string());
        let mut second = BTreeMap::new();
        second.insert("draft_mode".to_string(), "none".to_string());
        second.insert("players".to_string(), "4".to_string());
        assert_eq!(condition_id(&first), condition_id(&second));
        let mut third = second.clone();
        third.insert(
            "draft_mode".to_string(),
            "draft_10_7_simultaneous".to_string(),
        );
        assert_ne!(condition_id(&second), condition_id(&third));
        assert_eq!(condition_id(&first).len(), 64);
    }

    #[test]
    fn game_policy_ids_name_puct_by_its_full_configuration() {
        let default = PuctConfig::default();
        assert_eq!(game_policy_id(Ai::Eval, &default), "eval");
        assert_eq!(game_policy_id(Ai::Puct, &default), puct_config_id(&default));
        let mut changed = default;
        changed.prior_temperature = 3.0;
        assert_ne!(
            game_policy_id(Ai::Puct, &default),
            game_policy_id(Ai::Puct, &changed)
        );
    }
}

#[cfg(test)]
mod fixture_contract_tests {
    use super::*;

    #[test]
    fn fixture_cards_have_no_cost_points_or_effects() {
        let set = fixture_4p_card_set().unwrap();
        assert!(set.definitions.iter().all(|card| card.cost.is_empty()));
        assert!(set.definitions.iter().all(|card| card.points == 0));
        assert!(set.definitions.iter().all(|card| card.effects.is_empty()));
    }

    #[test]
    fn fixture_deck_setup_is_the_only_accepted_draft_deck() {
        let mut setup = fixture_draft_setup(1).unwrap();
        assert!(play_draft(&setup, &[DraftAiKind::CardValue; 4]).is_ok());
        setup.deck_version = "some-other-deck".into();
        assert!(play_draft(&setup, &[DraftAiKind::CardValue; 4]).is_err());
    }

    #[test]
    fn draft_policy_ids_carry_their_version() {
        assert_eq!(draft_policy_id(DraftAiKind::Synergy), "synergy@draft-ai-v1");
        assert_eq!(draft_policy_id(DraftAiKind::Random), "random@draft-ai-v1");
    }
}

#[cfg(test)]
mod m8_eval_foundation_tests {
    use super::*;

    #[test]
    fn mass_replay_2p_3p_4p_completes_and_matches_replay_hash() {
        for players in [2usize, 3, 4] {
            let cfg = MassReplayConfig {
                players,
                additional_action_space_enabled: players == 2,
                first_seed: 100 + players as u64,
                seed_count: 2,
                policy: Ai::Random,
                mcts_simulations: 4,
                puct_simulations: 4,
                verify_save_restore: true,
            };
            let first = run_mass_replay(&cfg, None).unwrap();
            assert_eq!(first.players, players);
            assert_eq!(first.completed_games, 2);
            assert_eq!(first.completion_rate, 1.0);
            assert_eq!(first.replay_hash_match_rate, 1.0);
            assert_eq!(first.save_restore_match_rate, 1.0);
            assert_eq!(first.invariant_failures, 0);
            assert_eq!(first.illegal_action_count, 0);
            assert!(first.anomalous_seeds.is_empty());
            assert_eq!(first.avg_rounds, 14.0);
            assert!(first.avg_actions > 0.0);
            assert_eq!(first.seat_stats.len(), players);

            // Re-running with the same seeds must yield identical hashes and scores.
            let second = run_mass_replay(&cfg, None).unwrap();
            assert_eq!(first.outcomes, second.outcomes);
            assert_eq!(first.seat_stats, second.seat_stats);
        }
    }

    #[test]
    fn mass_replay_rejects_invalid_config() {
        let bad_players = MassReplayConfig {
            players: 5,
            ..MassReplayConfig::default()
        };
        assert!(run_mass_replay(&bad_players, None).is_err());

        let zero_seeds = MassReplayConfig {
            players: 2,
            seed_count: 0,
            ..MassReplayConfig::default()
        };
        assert!(run_mass_replay(&zero_seeds, None).is_err());
    }

    #[test]
    fn hidden_info_audit_masks_opponent_unplayed_hands_and_preserves_own_and_played_cards() {
        let set = fixture_4p_card_set().unwrap();
        let cfg = Config {
            seed: 42,
            additional_action_space_enabled: false,
            players: 4,
        };
        let mut game = Game::with_cards(cfg, set).unwrap();

        // Confirm every seat has a non-empty hand and undealt cards exist.
        assert!(game.cards.hands.iter().all(|hand| !hand.is_empty()));
        assert!(!game.cards.undealt.is_empty());

        let initial_report = audit_hidden_information(&game).unwrap();
        assert!(initial_report.all_passed);
        assert_eq!(initial_report.players, 4);
        assert!(initial_report.seats.iter().all(|seat| {
            seat.own_hand_visible
                && seat.played_cards_visible
                && seat.opponent_unplayed_hands_redacted
                && seat.undealt_cards_redacted
                && seat.structural_secrets_absent
                && seat.hand_counts_accurate
        }));

        // Move one card from seat 0's hand into played_cards and re-audit:
        // played cards must remain visible to all seats while opponents'
        // unplayed hands remain redacted.
        let played_card = game.cards.hands[0].remove(0);
        game.public.players[0]
            .played_cards
            .push(played_card.clone());
        let after_play = audit_hidden_information(&game).unwrap();
        assert!(after_play.all_passed);
        for viewer in 0..4 {
            let obs = game.observation(viewer).unwrap();
            assert!(obs.public.players[0].played_cards.contains(&played_card));
        }

        // Negative test: leaking an opponent's unplayed card into seat 0's
        // observation must fail the redaction audit.
        let leaked_card = game.cards.hands[1][0].clone();
        let mut tampered_obs = game.observation(0).unwrap();
        tampered_obs.hand.push(leaked_card.clone());
        let tampered_audit = audit_observation_for_seat(&game, 0, &tampered_obs).unwrap();
        assert!(!tampered_audit.passed);
        assert!(!tampered_audit.opponent_unplayed_hands_redacted);
        assert!(tampered_audit.leaked_card_ids.contains(&leaked_card));
    }

    #[test]
    fn seat_rotated_eval_match_is_deterministic_and_json_serializable() {
        let eval_vs_random = EvalMatchConfig {
            players: 2,
            additional_action_space_enabled: false,
            first_seed: 7,
            seed_count: 2,
            focus_ai: Ai::Eval,
            opponent_ai: Ai::Random,
            mcts_simulations: 4,
            puct_simulations: 4,
        };
        let report_a = run_seat_rotated_eval_match(&eval_vs_random, None).unwrap();
        let report_b = run_seat_rotated_eval_match(&eval_vs_random, None).unwrap();
        assert_eq!(report_a, report_b);
        assert_eq!(report_a.total_games, 4);
        assert_eq!(report_a.seat_breakdown.len(), 2);
        assert_eq!(report_a.replay_hash_match_rate, 1.0);

        let json_text = serde_json::to_string(&report_a).unwrap();
        let decoded: EvalMatchReport = serde_json::from_str(&json_text).unwrap();
        assert_eq!(decoded, report_a);

        // Verify 3-player seat rotation and MCTS policy integration stay fast and deterministic.
        let mcts_vs_random_3p = EvalMatchConfig {
            players: 3,
            additional_action_space_enabled: true,
            first_seed: 19,
            seed_count: 1,
            focus_ai: Ai::Mcts,
            opponent_ai: Ai::Random,
            mcts_simulations: 4,
            puct_simulations: 4,
        };
        let mcts_report = run_seat_rotated_eval_match(&mcts_vs_random_3p, None).unwrap();
        assert_eq!(mcts_report.total_games, 3);
        assert_eq!(mcts_report.seat_breakdown.len(), 3);
        assert_eq!(mcts_report.replay_hash_match_rate, 1.0);
        assert_eq!(mcts_report.focus_ai, "mcts");
        assert_eq!(mcts_report.opponent_ai, "random");
    }
}

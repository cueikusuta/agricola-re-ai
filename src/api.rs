//! M12 unified evaluation/learning episode API.
//!
//! `Episode` is a deliberately thin, observation-first wrapper around the
//! existing rule engine. It provides the stable boundary named in
//! `docs/ai-experiments-m12-m14.md` (`reset / observe / legal_actions / step /
//! clone / replay`) without reimplementing any rule.
//!
//! Guarantees:
//! * The engine validates and applies every action; this module never
//!   duplicates legality, scoring, harvest or card logic.
//! * **Trusted coordinator / untrusted policy boundary**: the coordinator owns
//!   [`Episode`], which can expose private replay metadata through `config()`
//!   and `events()`. Only pass [`PolicyInput`] (or its `observation` field) to
//!   AI policies. `PolicyInput` contains public state, that viewer's hand, and
//!   candidate/available action spaces, never the seed or event log.
//! * A fixed [`Config::seed`] reproduces the whole episode, and
//!   [`Episode::state_hash`]/[`Episode::replay`] stay compatible with the CLI
//!   and browser save/replay paths.
//! * Existing [`crate::mcts::MctsPolicy`] and
//!   [`crate::evaluation::EvaluationPolicy`] policies keep working because the
//!   observation type is unchanged.

use crate::cards::CardSet;
use crate::engine::{Action, ActionWindow, DetailHints, FreeAction, MAX_FREE_ACTIONS_PER_TURN};
use crate::harvest::{HarvestDetailPolicy, SimpleHarvestDetails};
use crate::hints::{free_action_hints, FenceHints, FreeActionHints};
use crate::legal_action_api::{
    classify_work_space, dry_run_free_action, dry_run_work_action, ActionCategory, DryRunReport,
};
use crate::model::{Config, Event, Game, Observation, Space, Supply};
use crate::score::{standings_with_cards, Standings};
use serde::Serialize;

/// A reproducible game owned by a **trusted** coordinator.
///
/// Do not pass an `Episode` to an untrusted AI: `observe(other_player)`,
/// `config()` and `events()` are intentionally available to the coordinator
/// and can reveal private information or permit reconstruction from the seed.
/// Give policies only [`PolicyInput`] from [`Self::policy_input`].
#[derive(Clone, Debug)]
pub struct Episode {
    game: Game,
    last_action_detail_commit: Option<LastActionDetailCommit>,
}

/// Whitelisted input safe to hand to an untrusted policy for one active turn.
///
/// Unlike `Episode`, this standalone value contains neither the initial seed
/// nor the full replay log. Construct it via [`Episode::policy_input`]; keep
/// `Episode`, `config()`, `events()` and `state_hash()` with the trusted host.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PolicyInput {
    /// Public state and the viewing player's own private hand only.
    pub observation: Observation,
    /// AI-generated candidates; not the complete legal action set.
    pub legal_actions: Vec<Space>,
    /// All structurally available spaces, including those outside AI candidates.
    pub available_actions: Vec<Space>,
}

/// Terminal summary for one episode.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct EpisodeResult {
    /// Round reached at the end of the game (14 in a completed game).
    pub rounds: u8,
    pub standings: Standings,
    /// Official-rank first-place credit: `1/k` for each of the `k` tied
    /// leaders, `0` otherwise. This is an evaluation credit only and does not
    /// change the official ranking.
    pub first_credit: Vec<f64>,
}

/// Staged description of the next detail parameters for one worker space
/// (Issue #2651, the `describe` step of the action-details contract).
///
/// The hints are read-only suggestions from the same engine queries the web
/// UI uses. They are not a legality definition: a detail the hints omit may
/// still be committed, and a hinted parameter still has to pass
/// [`Episode::preview_action_details`] / the engine check inside
/// [`Episode::commit_action_details`]. This value is coordinator/UI input,
/// not a [`PolicyInput`]; it carries no seed, hidden hand, or state hash.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ActionDetailDescription {
    pub player: usize,
    pub space: Space,
    pub category: ActionCategory,
    /// Always `"query_parameters"`: the action has not been validated yet.
    pub stage: &'static str,
    /// Version a later commit must present. See
    /// [`Episode::action_detail_observation_version`].
    pub observation_version: String,
    /// Structurally reachable right now ([`Game::available_spaces`]).
    pub structurally_available: bool,
    /// Included in the AI-narrowed candidate list ([`Game::legal_spaces`]).
    /// `false` here never makes a detail illegal.
    pub in_ai_candidates: bool,
    /// Always `true`: human-supplied details outside `SimpleDetails` are
    /// accepted whenever the engine validates them.
    pub allow_non_simple_details: bool,
    /// Hint field names the UI normally asks for next for this space. This is
    /// a staging aid, not a closed request schema.
    pub required_hint_fields: Vec<String>,
    pub hints: DetailHints,
    /// Present only for [`Space::Fencing`].
    pub fence_hints: Option<FenceHints>,
}

/// Description of the free-action channel for one player (Issue #2651).
///
/// `FreeAction` is a separate type from worker placement (`Action`): it is
/// submitted through [`Episode::preview_free_action_details`] /
/// [`Episode::commit_free_action_details`] and never consumes a worker
/// placement. The reported window is diagnostic; the engine's
/// `validate_free` / `apply_free` path remains the authority (some basic
/// variants are checked variant-by-variant in `execute_free`, while
/// `CardAnytime` effects are gated on `allowed_windows`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct FreeActionDescription {
    pub player: usize,
    pub observation_version: String,
    pub window: ActionWindow,
    pub free_actions_used_this_turn: u16,
    pub free_actions_remaining_this_turn: u16,
    pub hints: FreeActionHints,
    /// Engine-enumerated legal `CardAnytime` candidates right now. This is a
    /// candidate list, not a closed set of submittable free actions.
    pub legal_anytime_actions: Vec<FreeAction>,
}

/// Read-only preview result shared by worker and free actions (Issue #2651).
///
/// Preview runs the same engine core on a discarded clone as commit
/// (`Game::apply` / `Game::apply_free`); it never mutates the episode and
/// never authorizes a later commit, which re-validates on the live state.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ActionDetailPreview {
    pub legal: bool,
    pub category: ActionCategory,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// Supply of the acting player after the discarded preview apply.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub projected_supply: Option<Supply>,
}

impl From<DryRunReport> for ActionDetailPreview {
    fn from(report: DryRunReport) -> Self {
        Self {
            legal: report.legal,
            category: report.category,
            error: report.error,
            projected_supply: report.projected_supply,
        }
    }
}

/// Receipt of one successful action-details commit (Issue #2651).
///
/// Replaying the same `request_id` with the identical action returns this
/// receipt again without applying anything twice. `state_hash_after` is
/// trusted-coordinator metadata, consistent with [`Episode::state_hash`];
/// it must not be forwarded to an untrusted policy.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ActionDetailCommitReceipt {
    pub request_id: String,
    pub player: usize,
    /// `"work"` for a worker placement, `"free"` for a `FreeAction`.
    pub kind: &'static str,
    pub observation_version_before: String,
    pub state_hash_after: String,
}

/// The last successful commit, remembered only for `request_id` replay.
#[derive(Clone, Debug)]
struct LastActionDetailCommit {
    receipt: ActionDetailCommitReceipt,
    /// Serialized action payload, so reusing a `request_id` for a different
    /// action can be rejected instead of silently returning the old receipt.
    fingerprint: String,
}

/// Hint field names the staged UI normally asks for next, by space.
fn required_hint_fields(space: Space) -> Vec<&'static str> {
    match space {
        Space::Fencing => vec!["pastures", "fence_hints"],
        Space::Farmland => vec!["plow_cells"],
        Space::Cultivation => vec!["plow_cells", "sow_fields", "plantings"],
        Space::GrainUtilization => vec!["sow_fields", "plantings"],
        Space::FarmExpansion => vec!["room_cells", "stable_cells"],
        Space::Lessons | Space::ExtraLessons => vec!["occupations"],
        Space::MajorImprovement | Space::MeetingPlace => vec!["improvements", "minors"],
        Space::FamilyGrowthWithRoom | Space::ModestFamilyGrowth => vec!["minors"],
        Space::HouseRedevelopment | Space::FarmRedevelopment => {
            vec!["renovation_targets", "pastures"]
        }
        _ => vec![],
    }
}

impl Episode {
    /// Start a card-less episode from a fixed configuration.
    pub fn reset(config: Config) -> Result<Self, String> {
        Game::with_cards(config, CardSet::default()).map(|game| Self {
            game,
            last_action_detail_commit: None,
        })
    }

    /// Start an episode with an explicit, already validated card set.
    pub fn reset_with_cards(config: Config, cards: CardSet) -> Result<Self, String> {
        Game::with_cards(config, cards).map(|game| Self {
            game,
            last_action_detail_commit: None,
        })
    }

    /// Public state plus only this viewer's private hand.
    ///
    /// Opponent hands, the undealt round order and the internal RNG are never
    /// included, matching the M5/M8 observation contract.
    pub fn observe(&self, player: usize) -> Result<Observation, String> {
        self.game.observation(player)
    }

    /// Produce the *only* input a trusted coordinator should give to an AI.
    ///
    /// `Episode` itself is not a policy interface: its `config()` and
    /// `events()` can expose seed/replay data, and `observe()` can view any
    /// player's private hand. Policies receive this detached, serialized-safe
    /// snapshot for the current actor instead.
    pub fn policy_input(&self, player: usize) -> Result<PolicyInput, String> {
        self.require_turn(player)?;
        Ok(PolicyInput {
            observation: self.observe(player)?,
            legal_actions: self.game.legal_spaces(),
            available_actions: self.game.available_spaces(),
        })
    }

    pub fn player_count(&self) -> usize {
        self.game.public.players.len()
    }

    pub fn active_player(&self) -> usize {
        self.game.public.active_player
    }

    pub fn round(&self) -> u8 {
        self.game.public.round
    }

    pub fn is_terminal(&self) -> bool {
        self.game.public.finished
    }

    /// Candidate-narrowed action list for the active player.
    ///
    /// This is a subset of [`Self::available_actions`] and must not be treated
    /// as the definition of the legal action set.
    pub fn legal_actions(&self, player: usize) -> Result<Vec<Space>, String> {
        self.require_turn(player)?;
        Ok(self.game.legal_spaces())
    }

    /// Every structurally available action space for the active player.
    ///
    /// The engine accepts any legal detail here even when the candidate
    /// generator would never propose it (M8-2 contract).
    pub fn available_actions(&self, player: usize) -> Result<Vec<Space>, String> {
        self.require_turn(player)?;
        Ok(self.game.available_spaces())
    }

    /// Read-only validation through the exact transactional path used by
    /// [`Self::step`]. It never modifies the episode.
    pub fn validate(&self, player: usize, action: &Action) -> Result<(), String> {
        self.require_turn(player)?;
        self.game.validate_action(action)
    }

    /// Apply one action for the active player, resolving any harvest with the
    /// engine's default detail policy.
    pub fn step(&mut self, player: usize, action: Action) -> Result<(), String> {
        self.step_with_harvest_policy(player, action, &SimpleHarvestDetails)
    }

    /// Apply one action for the active player with an explicit harvest policy.
    /// Search code can supply its own feeding/breeding decisions while the
    /// engine still validates the action.
    ///
    /// Single validated transition (#255 Phase B): `apply_with_harvest_policy`
    /// is itself transactional — it only commits after its own validation
    /// passes, so a separate `validate_action` probe would run the whole
    /// clone+apply path twice. `require_turn` still guards turn ownership,
    /// and a rejected action leaves the state completely unchanged.
    pub fn step_with_harvest_policy(
        &mut self,
        player: usize,
        action: Action,
        harvest: &dyn HarvestDetailPolicy,
    ) -> Result<(), String> {
        self.require_turn(player)?;
        self.game.apply_with_harvest_policy(action, harvest)
    }

    /// Apply a worker-free action. The engine still checks legality, so the
    /// episode can call this even when it is not `player`'s placement turn.
    pub fn apply_free(&mut self, player: usize, free: FreeAction) -> Result<(), String> {
        if self.game.public.finished {
            return Err("game is finished".into());
        }
        if player >= self.game.public.players.len() {
            return Err("invalid player".into());
        }
        self.game.apply_free(player, free)
    }

    /// Read-only validation of a free action through the exact transactional
    /// path used by [`Self::apply_free`]. The episode is never modified.
    pub fn validate_free(&self, player: usize, free: &FreeAction) -> Result<(), String> {
        if self.game.public.finished {
            return Err("game is finished".into());
        }
        if player >= self.game.public.players.len() {
            return Err("invalid player".into());
        }
        self.game.validate_free(player, free)
    }

    /// Opaque version token for the action-details contract: round, active
    /// player, and committed-event count. It deliberately is *not*
    /// [`Self::state_hash`], which mixes in the seed, RNG, and hidden cards
    /// and therefore stays trusted-coordinator metadata.
    pub fn action_detail_observation_version(&self) -> String {
        format!(
            "round{}:active{}:events{}",
            self.game.public.round,
            self.game.public.active_player,
            self.game.log.events.len()
        )
    }

    /// `describe` step: staged hints for the active player's next detail
    /// input on `space`. Read-only; identical engine hint queries back the
    /// web UI, and omission from the hints never rejects a detail.
    pub fn describe_action_details(
        &self,
        player: usize,
        space: Space,
    ) -> Result<ActionDetailDescription, String> {
        self.require_turn(player)?;
        let available = self.game.available_spaces();
        let legal = self.game.legal_spaces();
        Ok(ActionDetailDescription {
            player,
            space,
            category: classify_work_space(space),
            stage: "query_parameters",
            observation_version: self.action_detail_observation_version(),
            structurally_available: available.contains(&space),
            in_ai_candidates: legal.contains(&space),
            allow_non_simple_details: true,
            required_hint_fields: required_hint_fields(space)
                .into_iter()
                .map(str::to_string)
                .collect(),
            hints: self.game.detail_hints(space),
            fence_hints: (space == Space::Fencing).then(|| self.game.fence_hints()),
        })
    }

    /// `describe` step for the separate free-action channel: current window,
    /// per-turn execution count, own holdings, and engine-enumerated
    /// `CardAnytime` candidates. Read-only and own-player scoped.
    pub fn describe_free_action_details(
        &self,
        player: usize,
    ) -> Result<FreeActionDescription, String> {
        if self.game.public.finished {
            return Err("game is finished".into());
        }
        if player >= self.game.public.players.len() {
            return Err("invalid player".into());
        }
        let used = self.game.free_actions_this_turn;
        Ok(FreeActionDescription {
            player,
            observation_version: self.action_detail_observation_version(),
            window: self.game.current_action_window(player),
            free_actions_used_this_turn: used,
            free_actions_remaining_this_turn: MAX_FREE_ACTIONS_PER_TURN.saturating_sub(used),
            hints: free_action_hints(&self.game.public.players[player]),
            legal_anytime_actions: self.game.legal_anytime_actions(player),
        })
    }

    /// `preview` step for a worker placement. An illegal action is reported
    /// as `legal: false` (not an `Err`); `Err` is reserved for a wrong or
    /// invalid player. Runs `Game::apply` on a discarded clone — the same
    /// one-shot core [`Self::step`] commits through — so preview and commit
    /// cannot disagree, and the episode (hash, log, turn) is unchanged.
    ///
    /// Deliberately not [`Self::validate`]: `Game::validate_action` uses
    /// `apply_with_decisions`, which accepts actions that pause on an
    /// interrupt decision, while the one-shot commit rejects those pauses.
    /// Callers that drive pauses use the web staging path instead.
    pub fn preview_action_details(
        &self,
        player: usize,
        action: &Action,
    ) -> Result<ActionDetailPreview, String> {
        self.require_turn(player)?;
        Ok(ActionDetailPreview::from(dry_run_work_action(
            &self.game, action,
        )))
    }

    /// `preview` step for a free action, through the same `apply_free` core
    /// as [`Self::apply_free`]. Illegal actions report `legal: false`;
    /// `Err` is reserved for a finished game or an out-of-range player.
    /// Unlike worker placement, a free action is not required to be the
    /// active player's placement turn — the engine decides (window,
    /// pending decision, per-card frequency, per-turn cap).
    pub fn preview_free_action_details(
        &self,
        player: usize,
        free: &FreeAction,
    ) -> Result<ActionDetailPreview, String> {
        if self.game.public.finished {
            return Err("game is finished".into());
        }
        if player >= self.game.public.players.len() {
            return Err("invalid player".into());
        }
        Ok(ActionDetailPreview::from(dry_run_free_action(
            &self.game, player, free,
        )))
    }

    /// `commit` step for a worker placement. Replays of the same
    /// `request_id` with the identical action return the previous receipt
    /// without applying twice; reusing the id for a different action, or
    /// presenting a stale `expected_observation_version`, is rejected with
    /// no state change. On a fresh request the engine re-validates inside
    /// [`Self::step`] — a prior preview never authorizes the commit.
    pub fn commit_action_details(
        &mut self,
        player: usize,
        request_id: &str,
        expected_observation_version: &str,
        action: Action,
    ) -> Result<ActionDetailCommitReceipt, String> {
        let fingerprint = format!(
            "work:{}",
            serde_json::to_string(&action).map_err(|e| e.to_string())?
        );
        self.commit_action_detail(
            player,
            request_id,
            expected_observation_version,
            "work",
            fingerprint,
            |episode| episode.step(player, action),
        )
    }

    /// `commit` step for a free action, with the same `request_id` replay
    /// and stale-version rules as [`Self::commit_action_details`]. The
    /// engine re-validates through [`Self::apply_free`]; a free action never
    /// consumes the worker placement.
    pub fn commit_free_action_details(
        &mut self,
        player: usize,
        request_id: &str,
        expected_observation_version: &str,
        free: FreeAction,
    ) -> Result<ActionDetailCommitReceipt, String> {
        let fingerprint = format!(
            "free:{}",
            serde_json::to_string(&free).map_err(|e| e.to_string())?
        );
        self.commit_action_detail(
            player,
            request_id,
            expected_observation_version,
            "free",
            fingerprint,
            |episode| episode.apply_free(player, free),
        )
    }

    fn commit_action_detail(
        &mut self,
        player: usize,
        request_id: &str,
        expected_observation_version: &str,
        kind: &'static str,
        fingerprint: String,
        apply: impl FnOnce(&mut Self) -> Result<(), String>,
    ) -> Result<ActionDetailCommitReceipt, String> {
        if request_id.is_empty() {
            return Err("request_id is required".into());
        }
        if let Some(last) = &self.last_action_detail_commit {
            if last.receipt.request_id == request_id {
                if last.receipt.player == player && last.fingerprint == fingerprint {
                    return Ok(last.receipt.clone());
                }
                return Err(
                    "request_id was already used for a different action_detail commit".into(),
                );
            }
        }
        if expected_observation_version != self.action_detail_observation_version() {
            return Err("stale action_detail observation version".into());
        }
        let version_before = self.action_detail_observation_version();
        apply(self)?;
        let receipt = ActionDetailCommitReceipt {
            request_id: request_id.to_string(),
            player,
            kind,
            observation_version_before: version_before,
            state_hash_after: self.state_hash(),
        };
        self.last_action_detail_commit = Some(LastActionDetailCommit {
            receipt: receipt.clone(),
            fingerprint,
        });
        Ok(receipt)
    }

    /// Full private-state hash, identical to the CLI and browser value.
    /// This is trusted-coordinator metadata, not a policy input.
    pub fn state_hash(&self) -> String {
        self.game.state_hash()
    }

    /// Committed event log for trusted replay/verification only.
    /// Never provide this to a policy (its history and hashes are not an
    /// observation-scoped information boundary).
    pub fn events(&self) -> &[Event] {
        &self.game.log.events
    }

    /// Trusted-coordinator configuration, including the **private seed**.
    /// Never provide to a policy: the seed can reconstruct hidden card order.
    pub fn config(&self) -> &Config {
        &self.game.config
    }

    /// Trusted-coordinator view of the underlying engine.
    ///
    /// This exists so the coordinator can serialise a complete
    /// [`crate::episode_data::EpisodeRecord`] (engine/rules versions, the
    /// initial state hash, the card set and the full event log) from an
    /// episode. Like [`Self::events`] and [`Self::config`], it exposes private
    /// state and must never be handed to an untrusted policy; give policies
    /// only [`Self::policy_input`].
    pub fn game(&self) -> &Game {
        &self.game
    }

    /// Terminal reward summary, or `None` while the game is still running.
    pub fn result(&self) -> Option<EpisodeResult> {
        if !self.is_terminal() {
            return None;
        }
        let standings = standings_with_cards(&self.game.public.players, &self.game.card_set);
        Some(EpisodeResult {
            rounds: self.game.public.round,
            first_credit: first_credit(&standings.rank),
            standings,
        })
    }

    /// Rebuild an episode from a committed event log, preserving the exact
    /// state-hash chain.
    pub fn replay(config: Config, cards: CardSet, events: &[Event]) -> Result<Self, String> {
        Game::replay_with_cards(config, cards, events).map(|game| Self {
            game,
            last_action_detail_commit: None,
        })
    }

    fn require_turn(&self, player: usize) -> Result<(), String> {
        if player >= self.game.public.players.len() {
            return Err("invalid player".into());
        }
        if self.game.public.finished {
            return Err("game is finished".into());
        }
        if player != self.game.public.active_player {
            return Err("not the active player".into());
        }
        Ok(())
    }
}

/// `1/k` first-place credit for `k` tied leaders, `0` for every other rank.
fn first_credit(rank: &[usize]) -> Vec<f64> {
    let leaders = rank.iter().filter(|&&r| r == 1).count().max(1);
    rank.iter()
        .map(|&r| if r == 1 { 1.0 / leaders as f64 } else { 0.0 })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::verified_basic_card_set;
    use crate::evaluation::EvaluationPolicy;
    use crate::mcts::MctsPolicy;
    use crate::policy::{DetailPolicy, SimpleDetails, SpacePolicy};
    use rand::SeedableRng;
    use rand_chacha::ChaCha8Rng;

    fn config(seed: u64) -> Config {
        Config {
            seed,
            players: 2,
            additional_action_space_enabled: false,
        }
    }

    #[test]
    fn reset_is_deterministic_and_observation_hides_private_state() {
        let a = Episode::reset(config(31)).unwrap();
        let b = Episode::reset(config(31)).unwrap();
        assert_eq!(a.state_hash(), b.state_hash());

        let obs = a.observe(0).unwrap();
        let json = serde_json::to_string(&obs).unwrap();
        for secret in [
            "hidden_round_deck",
            "round_seed",
            "action_seed",
            "delayed_well",
            "\"rng\"",
        ] {
            assert!(!json.contains(secret), "observation leaked {secret}");
        }
        // Only the viewer's own hand is present.
        assert_eq!(obs.hand, a.game.cards.hands[0]);
        assert_eq!(obs.hand_counts[0], obs.hand.len());
    }

    #[test]
    fn legal_and_available_actions_require_the_active_player() {
        let episode = Episode::reset(config(9)).unwrap();
        let active = episode.active_player();
        let other = (active + 1) % episode.player_count();
        let legal = episode.legal_actions(active).unwrap();
        let available = episode.available_actions(active).unwrap();
        assert!(legal.iter().all(|space| available.contains(space)));
        assert!(episode.legal_actions(other).is_err());
        assert!(episode.observe(episode.player_count()).is_err());
    }

    #[test]
    fn wrong_player_step_is_rejected_without_changing_state() {
        let mut episode = Episode::reset(config(9)).unwrap();
        let active = episode.active_player();
        let other = (active + 1) % episode.player_count();
        let obs = episode.observe(active).unwrap();
        let space = episode.legal_actions(active).unwrap()[0];
        let action = SimpleDetails.produce(&obs, space).unwrap();
        let before = episode.state_hash();
        assert!(episode.step(other, action.clone()).is_err());
        assert_eq!(episode.state_hash(), before);
        episode.step(active, action).unwrap();
        assert_ne!(episode.state_hash(), before);
    }

    #[test]
    fn a_full_episode_replays_byte_for_byte_and_reports_first_credit() {
        let mut episode = Episode::reset(config(275)).unwrap();
        let mut rng = ChaCha8Rng::seed_from_u64(275);
        for _ in 0..320 {
            if episode.is_terminal() {
                break;
            }
            let active = episode.active_player();
            let obs = episode.observe(active).unwrap();
            let legal = episode.legal_actions(active).unwrap();
            let space = EvaluationPolicy.select(&obs, &legal, &mut rng).unwrap();
            let action = SimpleDetails.produce(&obs, space).unwrap();
            episode.step(active, action).unwrap();
        }
        assert!(episode.is_terminal());
        let result = episode.result().unwrap();
        assert_eq!(result.rounds, 14);
        assert_eq!(result.first_credit.len(), 2);
        let total: f64 = result.first_credit.iter().sum();
        assert!((total - 1.0).abs() < 1e-9, "first credit must sum to 1");

        let replay = Episode::replay(
            episode.config().clone(),
            CardSet::default(),
            episode.events(),
        )
        .unwrap();
        assert_eq!(replay.state_hash(), episode.state_hash());
        assert!(Episode::reset(config(275)).unwrap().result().is_none());
    }

    #[test]
    fn clone_is_independent_and_search_policies_can_drive_the_api() {
        let mut episode = Episode::reset(config(64)).unwrap();
        let snapshot = episode.clone();
        let active = episode.active_player();
        let obs = episode.observe(active).unwrap();
        let legal = episode.legal_actions(active).unwrap();
        let mut rng = ChaCha8Rng::seed_from_u64(1);
        let space = MctsPolicy {
            simulations: 1,
            tree_depth: 1,
        }
        .select(&obs, &legal, &mut rng)
        .unwrap();
        let action = SimpleDetails.produce(&obs, space).unwrap();
        episode.step(active, action).unwrap();
        assert_ne!(episode.state_hash(), snapshot.state_hash());
        assert_eq!(
            snapshot.state_hash(),
            Episode::reset(config(64)).unwrap().state_hash()
        );
    }

    #[test]
    fn verified_card_episode_exposes_only_the_viewers_hand() {
        let cards = verified_basic_card_set(2).unwrap();
        let episode = Episode::reset_with_cards(config(12), cards).unwrap();
        let obs = episode.observe(0).unwrap();
        assert_eq!(obs.hand, episode.game.cards.hands[0]);
        assert!(!obs.hand.is_empty());
        let opponent = &episode.game.cards.hands[1];
        assert!(!opponent.is_empty());
        for id in opponent {
            assert!(
                !obs.hand.contains(id),
                "opponent card {id} leaked into the viewer's hand"
            );
        }
        assert_eq!(obs.hand_counts[1], opponent.len());
        // The vocabulary is public, but the opponent's concrete hand is not.
        assert!(serde_json::to_string(&obs)
            .unwrap()
            .contains("card_definitions"));
    }

    #[test]
    fn action_details_describe_preview_commit_share_the_engine_path() {
        let mut episode = Episode::reset(config(0)).unwrap();
        let active = episode.active_player();
        let other = (active + 1) % episode.player_count();

        // describe is read-only, active-player scoped, and its hints come
        // from the engine query the web UI uses.
        let desc = episode
            .describe_action_details(active, Space::Farmland)
            .unwrap();
        assert_eq!(desc.player, active);
        assert_eq!(
            desc.category,
            crate::legal_action_api::ActionCategory::Fields
        );
        assert!(desc.structurally_available);
        assert!(desc.allow_non_simple_details);
        assert_eq!(
            desc.observation_version,
            episode.action_detail_observation_version()
        );
        assert!(episode
            .describe_action_details(other, Space::Farmland)
            .is_err());
        let observation = episode.observe(active).unwrap();
        let proposed = SimpleDetails
            .produce(&observation, Space::Farmland)
            .unwrap();
        let proposed_cell = match &proposed.detail {
            crate::engine::Detail::Plow { cell } => Some(*cell),
            _ => None,
        };
        let cell = desc
            .hints
            .plow_cells
            .iter()
            .copied()
            .find(|candidate| Some(*candidate) != proposed_cell)
            .expect("a legal plow cell outside the default candidate");
        let action = Action {
            space: Space::Farmland,
            detail: crate::engine::Detail::Plow { cell },
        };

        // preview accepts the non-default legal detail and the illegal room
        // cell, without mutating anything.
        let before = episode.state_hash();
        let preview = episode.preview_action_details(active, &action).unwrap();
        assert!(
            preview.legal,
            "non-default legal detail previewed: {preview:?}"
        );
        assert_eq!(episode.state_hash(), before);
        let illegal = Action {
            space: Space::Farmland,
            detail: crate::engine::Detail::Plow { cell: 0 },
        };
        let bad_preview = episode.preview_action_details(active, &illegal).unwrap();
        assert!(!bad_preview.legal);
        assert!(bad_preview.error.is_some());
        assert_eq!(episode.state_hash(), before);
        assert!(episode.preview_action_details(other, &action).is_err());
        assert_eq!(episode.state_hash(), before);

        // A stale version is rejected before anything is applied.
        assert!(episode
            .commit_action_details(
                active,
                "req-stale",
                "round0:active0:events0",
                action.clone()
            )
            .is_err());
        assert_eq!(episode.state_hash(), before);

        // Commit re-validates through the engine and applies exactly once.
        let version = episode.action_detail_observation_version();
        let receipt = episode
            .commit_action_details(active, "req-1", &version, action.clone())
            .unwrap();
        assert_eq!(receipt.kind, "work");
        assert_eq!(receipt.observation_version_before, version);
        let after = episode.state_hash();
        assert_ne!(after, before);
        assert_eq!(receipt.state_hash_after, after);

        // Replaying the same request returns the same receipt unchanged,
        // even though the version is now stale; reusing the id for a
        // different action is rejected.
        let replay = episode
            .commit_action_details(active, "req-1", &version, action)
            .unwrap();
        assert_eq!(replay, receipt);
        assert_eq!(episode.state_hash(), after);
        let different = Action {
            space: Space::Farmland,
            detail: crate::engine::Detail::Plow { cell: 0 },
        };
        assert!(episode
            .commit_action_details(active, "req-1", &version, different)
            .is_err());
        assert_eq!(episode.state_hash(), after);
    }

    #[test]
    fn free_action_details_are_a_separate_read_only_previewable_channel() {
        let mut episode = Episode::reset(config(0)).unwrap();
        let active = episode.active_player();
        episode.game.public.players[active].supply.grain = 2;

        let desc = episode.describe_free_action_details(active).unwrap();
        assert_eq!(desc.window, ActionWindow::OwnTurnBeforeWork);
        assert_eq!(desc.free_actions_used_this_turn, 0);
        assert_eq!(
            desc.free_actions_remaining_this_turn,
            MAX_FREE_ACTIONS_PER_TURN
        );
        assert!(episode.describe_free_action_details(99).is_err());

        let legal = FreeAction::ConvertCrop {
            good: crate::model::Good::Grain,
            quantity: 1,
        };
        let illegal = FreeAction::ConvertCrop {
            good: crate::model::Good::Grain,
            quantity: 5,
        };
        let before = episode.state_hash();
        assert!(episode.validate_free(active, &legal).is_ok());
        assert!(episode.validate_free(active, &illegal).is_err());
        assert!(episode.validate_free(99, &legal).is_err());
        let preview = episode.preview_free_action_details(active, &legal).unwrap();
        assert!(preview.legal);
        assert_eq!(
            preview.category,
            crate::legal_action_api::ActionCategory::FreeAction
        );
        assert_eq!(preview.projected_supply.unwrap().grain, 1);
        assert!(
            !episode
                .preview_free_action_details(active, &illegal)
                .unwrap()
                .legal
        );
        assert_eq!(episode.state_hash(), before);
        assert_eq!(episode.game.public.players[active].supply.grain, 2);

        // Committing a free action does not consume the worker placement:
        // the same player can still describe and commit worker actions.
        let version = desc.observation_version.clone();
        let food_before = episode.game.public.players[active].supply.food;
        let receipt = episode
            .commit_free_action_details(active, "free-1", &version, legal.clone())
            .unwrap();
        assert_eq!(receipt.kind, "free");
        assert_eq!(episode.game.public.players[active].supply.grain, 1);
        assert_eq!(
            episode.game.public.players[active].supply.food,
            food_before + 1
        );
        let replay = episode
            .commit_free_action_details(active, "free-1", &version, legal)
            .unwrap();
        assert_eq!(replay, receipt);
        assert_eq!(episode.game.public.players[active].supply.grain, 1);
        let after = episode.describe_free_action_details(active).unwrap();
        assert_eq!(after.free_actions_used_this_turn, 1);
        assert_eq!(episode.active_player(), active);
    }

    #[test]
    fn action_detail_hints_only_come_from_the_active_players_own_hand() {
        let cards = verified_basic_card_set(2).unwrap();
        let episode = Episode::reset_with_cards(config(12), cards).unwrap();
        let active = episode.active_player();
        let own = episode.game.cards.hands[active].clone();
        let desc = episode
            .describe_action_details(active, Space::Lessons)
            .unwrap();
        assert!(desc.hints.occupations.iter().all(|id| own.contains(id)));
        // The version token must not be the private state hash.
        assert_ne!(desc.observation_version, episode.state_hash());
    }
}
